//! 임시 그림을 그리는 작은 도화지입니다. 점 하나가 그림의 픽셀 하나이고, 도형은 점의 가운데가 도형 안에 있으면 채웁니다.

use bevy::prelude::Color;

/// 빨강, 초록, 파랑, 투명도를 8비트씩 쓴 점의 색입니다.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rgba(pub [u8; 4]);

impl Rgba {
    pub const CLEAR: Rgba = Rgba([0, 0, 0, 0]);

    pub const fn rgb(red: u8, green: u8, blue: u8) -> Rgba {
        Rgba([red, green, blue, 255])
    }

    /// 회색의 점입니다.
    pub const fn grey(level: u8) -> Rgba {
        Rgba::rgb(level, level, level)
    }

    /// 화면에서 쓰는 색(`config`)을 8비트로 옮깁니다.
    pub fn of(color: Color) -> Rgba {
        let srgb = color.to_srgba();
        let byte = |channel: f32| (channel.clamp(0.0, 1.0) * 255.0).round() as u8;
        Rgba([byte(srgb.red), byte(srgb.green), byte(srgb.blue), 255])
    }

    /// 빨강, 초록, 파랑에 `factor`를 곱한 색입니다. 1보다 작으면 어두워지고 1보다 크면 밝아집니다.
    pub fn scaled(self, factor: f32) -> Rgba {
        let [red, green, blue, alpha] = self.0;
        let scale = |channel: u8| (f32::from(channel) * factor).round().clamp(0.0, 255.0) as u8;
        Rgba([scale(red), scale(green), scale(blue), alpha])
    }

    /// `other` 쪽으로 `amount`(0에서 1)만큼 섞은 색입니다.
    pub fn mixed(self, other: Rgba, amount: f32) -> Rgba {
        let mix = |from: u8, to: u8| {
            (f32::from(from) + (f32::from(to) - f32::from(from)) * amount)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        let [r, g, b, a] = self.0;
        let [r2, g2, b2, _] = other.0;
        Rgba([mix(r, r2), mix(g, g2), mix(b, b2), a])
    }

    pub fn is_clear(self) -> bool {
        self.0[3] == 0
    }
}

/// 가로 `width`, 세로 `height` 점의 도화지입니다. 왼쪽 위가 (0, 0)이고 y는 아래로 늘어납니다. 도화지 밖의 점은 그리지 않습니다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    pixels: Vec<Rgba>,
}

impl Canvas {
    pub fn new(width: u32, height: u32) -> Canvas {
        Canvas {
            width,
            height,
            pixels: vec![Rgba::CLEAR; (width * height) as usize],
        }
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let inside = x >= 0 && y >= 0 && (x as u32) < self.width && (y as u32) < self.height;
        inside.then(|| (y as u32 * self.width + x as u32) as usize)
    }

    pub fn at(&self, x: i32, y: i32) -> Rgba {
        self.index(x, y)
            .map_or(Rgba::CLEAR, |index| self.pixels[index])
    }

    pub fn set(&mut self, x: i32, y: i32, color: Rgba) {
        if let Some(index) = self.index(x, y) {
            self.pixels[index] = color;
        }
    }

    /// 왼쪽 위가 (`x`, `y`)이고 가로 `w`, 세로 `h`인 사각형을 채웁니다.
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Rgba) {
        for row in y..y + h {
            for column in x..x + w {
                self.set(column, row, color);
            }
        }
    }

    /// 가운데가 (`cx`, `cy`)이고 반지름이 (`rx`, `ry`)인 타원을 채웁니다. 점의 가운데가 (정수 + 0.5)입니다.
    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, color: Rgba) {
        for y in 0..self.height as i32 {
            for x in 0..self.width as i32 {
                let dx = (x as f32 + 0.5 - cx) / rx;
                let dy = (y as f32 + 0.5 - cy) / ry;
                if dx * dx + dy * dy <= 1.0 {
                    self.set(x, y, color);
                }
            }
        }
    }

    /// 꼭짓점이 `points`인 볼록한 도형을 채웁니다.
    pub fn polygon(&mut self, points: &[(f32, f32)], color: Rgba) {
        for y in 0..self.height as i32 {
            for x in 0..self.width as i32 {
                let at = (x as f32 + 0.5, y as f32 + 0.5);
                if contains(points, at) {
                    self.set(x, y, color);
                }
            }
        }
    }

    /// `from`에서 `to`까지 점으로 이은 선을 긋습니다.
    pub fn line(&mut self, from: (i32, i32), to: (i32, i32), color: Rgba) {
        let (mut x, mut y) = from;
        let (dx, dy) = ((to.0 - x).abs(), -(to.1 - y).abs());
        let (step_x, step_y) = ((to.0 - x).signum(), (to.1 - y).signum());
        let mut error = dx + dy;
        loop {
            self.set(x, y, color);
            if (x, y) == to {
                break;
            }
            let doubled = 2 * error;
            if doubled >= dy {
                error += dy;
                x += step_x;
            }
            if doubled <= dx {
                error += dx;
                y += step_y;
            }
        }
    }

    /// 그려진 점에 네 방향으로 닿은 빈 점을 `color`로 칠해서 테두리를 만듭니다. 테두리가 도화지 밖으로 나가는 점은 그리지 않습니다.
    pub fn outline(&mut self, color: Rgba) {
        let solid: Vec<bool> = self.pixels.iter().map(|pixel| !pixel.is_clear()).collect();
        for y in 0..self.height as i32 {
            for x in 0..self.width as i32 {
                let touches = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|(dx, dy)| self.index(x + dx, y + dy).is_some_and(|index| solid[index]));
                let own = self.index(x, y).is_some_and(|index| solid[index]);
                if touches && !own {
                    self.set(x, y, color);
                }
            }
        }
    }

    /// `other`의 그려진 점을 (`x`, `y`)를 왼쪽 위로 해서 덮어씁니다.
    pub fn paste(&mut self, other: &Canvas, x: i32, y: i32) {
        for row in 0..other.height as i32 {
            for column in 0..other.width as i32 {
                let color = other.at(column, row);
                if !color.is_clear() {
                    self.set(x + column, y + row, color);
                }
            }
        }
    }

    /// 점마다 빨강, 초록, 파랑, 투명도의 순서로 쓴 바이트입니다.
    pub fn bytes(&self) -> Vec<u8> {
        self.pixels.iter().flat_map(|pixel| pixel.0).collect()
    }

    /// 가운데가 아닌 점의 수입니다.
    pub fn solid_count(&self) -> usize {
        self.pixels.iter().filter(|pixel| !pixel.is_clear()).count()
    }
}

/// 볼록한 도형 안에 점이 있는지입니다. 꼭짓점이 시계 방향이든 반시계 방향이든 맞습니다.
fn contains(points: &[(f32, f32)], at: (f32, f32)) -> bool {
    let mut positive = false;
    let mut negative = false;
    for (index, from) in points.iter().enumerate() {
        let to = points[(index + 1) % points.len()];
        let cross = (to.0 - from.0) * (at.1 - from.1) - (to.1 - from.1) * (at.0 - from.0);
        positive |= cross > 0.0;
        negative |= cross < 0.0;
    }
    !(positive && negative)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgba = Rgba::rgb(255, 0, 0);

    #[test]
    fn a_rect_fills_exactly_its_points_and_ignores_the_ones_outside_the_canvas() {
        let mut canvas = Canvas::new(4, 3);
        canvas.rect(-1, 1, 3, 5, RED);
        assert_eq!(canvas.solid_count(), 2 * 2);
        assert_eq!(canvas.at(0, 1), RED);
        assert_eq!(canvas.at(1, 2), RED);
        assert_eq!(canvas.at(2, 1), Rgba::CLEAR);
    }

    #[test]
    fn an_ellipse_is_symmetric_and_a_circle_of_radius_two_has_twelve_points() {
        let mut canvas = Canvas::new(4, 4);
        canvas.ellipse(2.0, 2.0, 2.0, 2.0, RED);
        assert_eq!(canvas.solid_count(), 12);
        for y in 0..4 {
            for x in 0..4 {
                assert_eq!(canvas.at(x, y), canvas.at(3 - x, y));
                assert_eq!(canvas.at(x, y), canvas.at(x, 3 - y));
            }
        }
    }

    #[test]
    fn a_polygon_fills_the_points_whose_centre_is_inside_whichever_way_it_turns() {
        let diamond = [(2.0, 0.0), (4.0, 2.0), (2.0, 4.0), (0.0, 2.0)];
        let mut clockwise = Canvas::new(4, 4);
        clockwise.polygon(&diamond, RED);
        let mut counter = Canvas::new(4, 4);
        let reversed: Vec<_> = diamond.iter().rev().copied().collect();
        counter.polygon(&reversed, RED);
        assert_eq!(clockwise, counter);
        // 변 위에 가운데가 놓인 점도 채우므로, 점의 가운데가 마름모의 변에 닿은 여덟 점이 더해집니다.
        assert_eq!(clockwise.solid_count(), 12);
    }

    #[test]
    fn a_line_touches_both_ends_and_has_one_point_per_step_of_the_longer_side() {
        let mut canvas = Canvas::new(8, 8);
        canvas.line((1, 1), (6, 3), RED);
        assert_eq!(canvas.at(1, 1), RED);
        assert_eq!(canvas.at(6, 3), RED);
        assert_eq!(canvas.solid_count(), 6);
    }

    #[test]
    fn the_outline_surrounds_the_drawing_one_point_wide_and_stays_inside_the_canvas() {
        let mut canvas = Canvas::new(5, 5);
        canvas.rect(1, 1, 3, 3, RED);
        canvas.outline(Rgba::grey(10));
        assert_eq!(canvas.solid_count(), 9 + 12);
        assert_eq!(canvas.at(0, 0), Rgba::CLEAR, "the corner is not touched");
        assert_eq!(canvas.at(2, 0), Rgba::grey(10));

        let mut edge = Canvas::new(3, 3);
        edge.rect(0, 0, 3, 3, RED);
        edge.outline(Rgba::grey(10));
        assert_eq!(edge.solid_count(), 9, "nothing fits outside");
    }

    #[test]
    fn scaled_and_mixed_colours_stay_within_a_byte() {
        assert_eq!(
            Rgba::rgb(200, 100, 50).scaled(2.0),
            Rgba::rgb(255, 200, 100)
        );
        assert_eq!(Rgba::rgb(200, 100, 50).scaled(0.5), Rgba::rgb(100, 50, 25));
        assert_eq!(
            Rgba::rgb(0, 100, 200).mixed(Rgba::rgb(100, 200, 0), 0.5),
            Rgba::rgb(50, 150, 100)
        );
    }
}
