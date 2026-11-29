//! 임시 그림의 캐릭터입니다. 플레이어와 몬스터 다섯 종류를 도형으로 그립니다. 오른쪽을 보고 서 있고, 칸이 둘인 그림의 둘째 칸은 걷는 모습입니다.
//! 몸통은 한 가지 색으로 넓게 칠하고, 테두리와 얼굴과 발만 다른 색으로 그립니다. 그래서 몸통의 색이 그림에서 가장 많이 쓰인 색입니다.

use bevy::prelude::Color;

use super::canvas::{Canvas, Rgba};
use super::colors;
use crate::sheets::Sheet;

/// 몸통의 색에서 테두리, 그늘, 밝은 곳의 색을 만듭니다.
struct Shades {
    body: Rgba,
    edge: Rgba,
    shade: Rgba,
    light: Rgba,
}

impl Shades {
    fn of(color: Color) -> Shades {
        let body = Rgba::of(color);
        Shades {
            body,
            edge: body.scaled(0.38),
            shade: body.scaled(0.72),
            light: body.mixed(Rgba::rgb(255, 255, 255), 0.45),
        }
    }
}

/// 몬스터의 눈입니다.
fn eye() -> Rgba {
    Rgba::of(colors::EYE)
}

/// 흰색 바탕의 그림에 쓰는 회색들입니다. 몸통이 흰색이고 그늘이 질수록 어두운 회색입니다.
struct Greys;

impl Greys {
    const WHITE: Rgba = Rgba::grey(255);
    const LIGHT: Rgba = Rgba::grey(214);
    const MID: Rgba = Rgba::grey(160);
    const DARK: Rgba = Rgba::grey(96);
    const EDGE: Rgba = Rgba::grey(40);
}

/// 플레이어의 서 있는 모습(`step`이 거짓)과 걷는 모습(`step`이 참)입니다. 14 x 30 칸입니다.
pub fn player_upright(step: bool) -> Canvas {
    let mut canvas = Canvas::new(14, 30);
    // 다리: 서 있으면 나란히, 걸으면 앞다리는 벌리고 뒷다리는 들어 올립니다.
    let (back_leg, front_leg) = if step {
        ((3, 20, 3, 6), (9, 20, 3, 7))
    } else {
        ((4, 20, 3, 8), (8, 20, 3, 8))
    };
    for (x, y, w, h) in [back_leg, front_leg] {
        canvas.rect(x, y, w, h, Greys::LIGHT);
        canvas.rect(x, y + h - 2, w, 2, Greys::DARK);
    }
    // 몸통과 팔. 걸으면 팔이 반대로 흔들립니다.
    canvas.rect(3, 10, 8, 10, Greys::WHITE);
    canvas.rect(9, 11, 2, 8, Greys::LIGHT);
    canvas.rect(3, 16, 8, 1, Greys::DARK);
    let (arm_back, arm_front) = if step { (11, 9) } else { (10, 10) };
    canvas.rect(1, arm_back, 2, 8, Greys::MID);
    canvas.rect(11, arm_front, 2, 8, Greys::LIGHT);
    // 머리와 모자, 눈.
    canvas.ellipse(7.0, 6.0, 3.6, 4.0, Greys::WHITE);
    for y in 2..5 {
        for x in 3..11 {
            if canvas.at(x, y) == Greys::WHITE {
                canvas.set(x, y, Greys::DARK);
            }
        }
    }
    canvas.set(7, 6, Greys::EDGE);
    canvas.set(9, 6, Greys::EDGE);
    canvas.outline(Greys::EDGE);
    canvas
}

/// 플레이어의 쓰러진 모습입니다. 칸의 아래에 낮게 누워서 머리가 왼쪽에 있습니다. 높이 10 픽셀입니다.
pub fn player_downed() -> Canvas {
    let mut canvas = Canvas::new(14, 30);
    canvas.rect(5, 23, 8, 6, Greys::WHITE);
    canvas.rect(5, 27, 8, 2, Greys::MID);
    canvas.rect(12, 24, 1, 5, Greys::DARK);
    canvas.ellipse(4.0, 25.5, 3.0, 3.0, Greys::WHITE);
    canvas.rect(2, 22, 5, 2, Greys::DARK);
    canvas.set(5, 25, Greys::EDGE);
    canvas.outline(Greys::EDGE);
    canvas
}

/// 플레이어의 죽은 모습입니다. 칸의 바닥에 납작하게 놓인 몸입니다. 높이 5 픽셀입니다.
pub fn player_dead() -> Canvas {
    let mut canvas = Canvas::new(14, 30);
    canvas.rect(2, 27, 10, 2, Greys::MID);
    canvas.rect(2, 26, 4, 1, Greys::LIGHT);
    canvas.rect(6, 28, 5, 1, Greys::DARK);
    canvas.outline(Greys::EDGE);
    canvas
}

/// 기본 몬스터입니다. 12 x 20 칸이고 둘째 칸은 걷는 모습입니다.
pub fn grunt(step: bool) -> Canvas {
    let shades = Shades::of(colors::MONSTER);
    let mut canvas = Canvas::new(12, 20);
    let (left, right) = if step {
        ((2, 15, 3, 4), (8, 15, 3, 3))
    } else {
        ((3, 15, 3, 4), (7, 15, 3, 4))
    };
    for (x, y, w, h) in [left, right] {
        canvas.rect(x, y, w, h, shades.body);
        canvas.rect(x, y + h - 1, w, 1, shades.edge);
    }
    canvas.rect(2, 8, 8, 8, shades.body);
    canvas.rect(8, 9, 2, 6, shades.shade);
    let (arm_back, arm_front) = if step { (10, 8) } else { (9, 9) };
    canvas.rect(0, arm_back, 2, 6, shades.shade);
    canvas.rect(10, arm_front, 2, 6, shades.body);
    canvas.set(10, arm_front + 5, shades.light);
    canvas.ellipse(6.0, 5.0, 3.6, 3.6, shades.body);
    canvas.set(2, 2, shades.body);
    canvas.set(9, 2, shades.body);
    canvas.set(6, 4, eye());
    canvas.set(8, 4, eye());
    canvas.rect(6, 7, 3, 1, shades.light);
    canvas.outline(shades.edge);
    canvas
}

/// 돌격병입니다. 몬스터보다 작고 앞으로 기울어서 달립니다. 9 x 15 칸이고 둘째 칸은 다리를 크게 벌린 모습입니다.
pub fn runner(step: bool) -> Canvas {
    let shades = Shades::of(colors::RUNNER);
    let mut canvas = Canvas::new(9, 15);
    // 다리.
    if step {
        canvas.line((3, 10), (1, 13), shades.shade);
        canvas.line((4, 10), (7, 13), shades.body);
        canvas.line((5, 10), (8, 12), shades.body);
    } else {
        canvas.rect(3, 10, 2, 4, shades.shade);
        canvas.rect(5, 10, 2, 4, shades.body);
    }
    // 앞으로 기울어진 몸통과 뒤로 젖힌 팔.
    canvas.rect(2, 5, 4, 3, shades.body);
    canvas.rect(3, 8, 4, 2, shades.body);
    canvas.line((2, 6), (1, 9), shades.shade);
    // 머리와 눈.
    canvas.rect(3, 1, 4, 4, shades.body);
    canvas.set(6, 2, eye());
    canvas.outline(shades.edge);
    canvas
}

/// 파괴병입니다. 몬스터보다 크고 등에 불붙은 폭탄을 졌습니다. 17 x 26 칸이고 둘째 칸은 걷는 모습입니다.
pub fn sapper(step: bool) -> Canvas {
    let shades = Shades::of(colors::SAPPER);
    let mut canvas = Canvas::new(17, 26);
    let (left, right) = if step {
        ((4, 20, 4, 5), (10, 20, 4, 4))
    } else {
        ((5, 20, 4, 5), (9, 20, 4, 5))
    };
    for (x, y, w, h) in [left, right] {
        canvas.rect(x, y, w, h, shades.body);
        canvas.rect(x, y + h - 1, w, 1, shades.edge);
    }
    // 넓은 몸통과 팔.
    canvas.rect(3, 10, 11, 11, shades.body);
    canvas.rect(11, 11, 3, 9, shades.shade);
    canvas.rect(3, 15, 11, 1, shades.edge);
    canvas.rect(1, if step { 12 } else { 11 }, 3, 8, shades.shade);
    canvas.rect(13, if step { 11 } else { 12 }, 3, 8, shades.body);
    // 머리와 눈.
    canvas.ellipse(9.0, 6.0, 4.2, 4.2, shades.body);
    canvas.rect(5, 3, 8, 1, shades.shade);
    canvas.set(9, 6, eye());
    canvas.set(12, 6, eye());
    canvas.rect(10, 9, 3, 1, shades.edge);
    // 등의 폭탄과 심지. 폭탄은 어두운 색이고 심지의 불꽃은 밝은 노랑입니다.
    canvas.ellipse(3.5, 9.0, 3.0, 3.0, Rgba::grey(36));
    canvas.set(2, 8, Rgba::grey(90));
    canvas.line((3, 6), (2, 4), Rgba::rgb(210, 180, 120));
    canvas.set(2, 3, Rgba::rgb(255, 230, 90));
    canvas.set(1, 3, Rgba::rgb(255, 150, 40));
    canvas.outline(shades.edge);
    canvas
}

/// 허수아비입니다. 막대기에 걸린 모습이어서 가늘고 키가 큽니다. 10 x 34 칸이고 칸이 하나입니다.
pub fn scarecrow() -> Canvas {
    let shades = Shades::of(colors::SCARECROW);
    let mut canvas = Canvas::new(10, 34);
    let stick = Rgba::rgb(120, 84, 48);
    // 막대기.
    canvas.rect(4, 12, 2, 21, stick);
    canvas.rect(3, 31, 4, 2, stick);
    // 가로 막대기와 밀짚 팔.
    canvas.rect(0, 13, 10, 2, stick);
    canvas.rect(0, 15, 2, 3, shades.body);
    canvas.rect(8, 15, 2, 3, shades.body);
    // 밀짚 몸통.
    canvas.rect(2, 13, 6, 11, shades.body);
    canvas.rect(6, 14, 2, 9, shades.shade);
    canvas.rect(2, 19, 6, 1, stick);
    for x in [3, 5, 7] {
        canvas.set(x, 24, shades.body);
        canvas.set(x, 25, shades.shade);
    }
    // 머리와 모자.
    canvas.ellipse(5.0, 8.5, 3.0, 3.0, shades.light);
    canvas.rect(1, 5, 8, 1, stick.scaled(0.8));
    canvas.rect(3, 1, 4, 4, stick.scaled(0.8));
    canvas.set(4, 8, Rgba::grey(40));
    canvas.set(6, 8, Rgba::grey(40));
    canvas.set(5, 10, Rgba::grey(40));
    canvas.outline(shades.edge);
    canvas
}

/// 보스입니다. 플레이어보다 두 배쯤 크고 뿔이 있습니다. 40 x 56 칸이고 둘째 칸은 걷는 모습입니다.
pub fn boss(step: bool) -> Canvas {
    let shades = Shades::of(colors::BOSS);
    let mut canvas = Canvas::new(40, 56);
    let horn = Rgba::rgb(232, 220, 190);
    // 다리.
    let (left, right) = if step {
        ((7, 42, 10, 13), (22, 42, 10, 11))
    } else {
        ((9, 42, 10, 13), (21, 42, 10, 13))
    };
    for (x, y, w, h) in [left, right] {
        canvas.rect(x, y, w, h, shades.body);
        canvas.rect(x + w - 3, y, 3, h, shades.shade);
        canvas.rect(x - 1, y + h - 3, w + 2, 3, shades.edge);
    }
    // 몸통과 어깨.
    canvas.polygon(
        &[(5.0, 20.0), (35.0, 20.0), (32.0, 44.0), (8.0, 44.0)],
        shades.body,
    );
    canvas.polygon(
        &[(24.0, 20.0), (35.0, 20.0), (32.0, 44.0), (22.0, 44.0)],
        shades.shade,
    );
    canvas.rect(8, 33, 24, 2, shades.edge);
    canvas.rect(16, 26, 8, 5, shades.light.scaled(0.8));
    // 팔.
    let (arm_back, arm_front) = if step { (24, 20) } else { (22, 22) };
    canvas.rect(1, arm_back, 7, 17, shades.shade);
    canvas.rect(32, arm_front, 7, 17, shades.body);
    canvas.rect(32, arm_front + 15, 7, 2, shades.light);
    canvas.rect(1, arm_back + 15, 7, 2, shades.light);
    // 머리와 뿔.
    canvas.ellipse(20.0, 12.0, 8.5, 8.5, shades.body);
    canvas.polygon(&[(9.0, 8.0), (13.0, 7.0), (7.0, 0.0)], horn);
    canvas.polygon(&[(27.0, 7.0), (31.0, 8.0), (33.0, 0.0)], horn);
    canvas.rect(15, 11, 4, 2, eye());
    canvas.rect(23, 11, 4, 2, eye());
    canvas.rect(16, 17, 9, 2, shades.edge);
    canvas.set(17, 18, horn);
    canvas.set(21, 18, horn);
    canvas.set(23, 18, horn);
    canvas.outline(shades.edge);
    canvas
}

/// 그림 `sheet`의 `row`행 `cell`칸을 그립니다. 캐릭터의 그림이 아니면 없습니다.
pub fn figure(sheet: Sheet, row: usize, cell: u32) -> Option<Canvas> {
    let step = cell == 1;
    match sheet {
        Sheet::Player => Some(match row {
            0 => player_upright(step),
            1 => player_downed(),
            _ => player_dead(),
        }),
        Sheet::Grunt => Some(grunt(step)),
        Sheet::Runner => Some(runner(step)),
        Sheet::Sapper => Some(sapper(step)),
        Sheet::Scarecrow => Some(scarecrow()),
        Sheet::Boss => Some(boss(step)),
        _ => None,
    }
}
