//! 임시 그림의 세계 개체입니다. 장애물, 마차, 포탑, 채집 지점, 무기 상자, 진열대, 바닥의 무기, 떨어진 자원, 탄환입니다.
//! 타일 하나 위에 서는 것(장애물, 마차, 포탑, 채집 지점, 상자, 진열대)은 칸이 48 픽셀 너비의 마름모 바닥을 담고, 기준점이 마름모의 가운데입니다.
//! 세 면(윗면, 왼쪽 앞면, 오른쪽 앞면)의 밝기는 1.0, 0.78, 0.58입니다.

use bevy::prelude::Color;
use caravan_protocol::WireWeaponKind;

use super::canvas::{Canvas, Rgba};
use super::colors;
use crate::config;
use crate::sheets::{NODE_EMPTY_ROW, Sheet, TOWER_SITE_ROW, WEAPON_ORDER};

/// 기준점(바닥 마름모의 가운데)이 (`foot_x`, `foot_y`)에 있고 바닥 마름모의 반폭이 `half_width`, 높이가 `height`인 상자의 위치입니다.
#[derive(Clone, Copy)]
struct Box3 {
    foot_x: f32,
    foot_y: f32,
    half_width: f32,
    height: f32,
}

impl Box3 {
    fn half_depth(self) -> f32 {
        self.half_width / 2.0
    }

    /// 높이 `lift`만큼 위로 올린 상자의 바닥입니다. 포탑의 몸통처럼 상자를 쌓을 때 씁니다.
    fn raised(self, lift: f32) -> Box3 {
        Box3 {
            foot_y: self.foot_y - lift,
            ..self
        }
    }

    fn top_face(self) -> [(f32, f32); 4] {
        let (x, y, w, d) = (
            self.foot_x,
            self.foot_y - self.height,
            self.half_width,
            self.half_depth(),
        );
        [(x, y - d), (x + w, y), (x, y + d), (x - w, y)]
    }

    fn left_face(self) -> [(f32, f32); 4] {
        let (x, y, w, d) = (self.foot_x, self.foot_y, self.half_width, self.half_depth());
        [
            (x - w, y - self.height),
            (x, y - self.height + d),
            (x, y + d),
            (x - w, y),
        ]
    }

    fn right_face(self) -> [(f32, f32); 4] {
        let (x, y, w, d) = (self.foot_x, self.foot_y, self.half_width, self.half_depth());
        [
            (x, y - self.height + d),
            (x + w, y - self.height),
            (x + w, y),
            (x, y + d),
        ]
    }

    /// 왼쪽 앞면의 한 점입니다. `u`는 왼쪽 끝에서 가운데까지(0에서 `half_width`), `v`는 윗변에서 아래로 잰 거리입니다.
    fn left_point(self, u: f32, v: f32) -> (f32, f32) {
        (
            self.foot_x - self.half_width + u,
            self.foot_y - self.height + u / 2.0 + v,
        )
    }

    /// 오른쪽 앞면의 한 점입니다. `u`는 가운데에서 오른쪽 끝까지, `v`는 윗변에서 아래로 잰 거리입니다.
    fn right_point(self, u: f32, v: f32) -> (f32, f32) {
        (
            self.foot_x + u,
            self.foot_y - self.height + self.half_depth() - u / 2.0 + v,
        )
    }
}

/// 상자의 세 면을 칠하고 면 사이와 바깥에 선을 긋습니다.
fn paint_box(canvas: &mut Canvas, shape: Box3, color: Rgba) {
    canvas.polygon(&shape.left_face(), color.scaled(0.78));
    canvas.polygon(&shape.right_face(), color.scaled(0.58));
    canvas.polygon(&shape.top_face(), color);
    // 윗면의 앞쪽 두 변을 밝게 그어서 모서리를 살립니다.
    let [_, right, bottom, left] = shape.top_face();
    let round = |(x, y): (f32, f32)| (x as i32, y as i32 + i32::from(y.fract() > 0.0));
    canvas.line(round(left), round(bottom), color.scaled(1.3));
    canvas.line(round(bottom), round(right), color.scaled(1.15));
}

/// 상자의 한 면 위에 평행사변형의 무늬를 그립니다. `left`이면 왼쪽 앞면이고, `u`와 `v`의 범위는 `left_point`와 `right_point`와 같습니다.
fn paint_face(
    canvas: &mut Canvas,
    shape: Box3,
    left: bool,
    (u0, u1): (f32, f32),
    (v0, v1): (f32, f32),
    color: Rgba,
) {
    let mut u = u0;
    while u < u1 {
        let (x, top) = if left {
            shape.left_point(u + 0.5, 0.0)
        } else {
            shape.right_point(u + 0.5, 0.0)
        };
        let column = x.floor() as i32;
        let from = (top + v0).round() as i32;
        let to = (top + v1).round() as i32;
        for y in from..to {
            canvas.set(column, y, color);
        }
        u += 1.0;
    }
}

fn tile_box(cell_height: u32, height: f32) -> Box3 {
    Box3 {
        foot_x: 24.0,
        foot_y: cell_height as f32 - 12.0,
        half_width: 24.0,
        height,
    }
}

/// 장애물입니다. 이끼 낀 돌담의 한 칸입니다. 48 x 52.
pub fn obstacle() -> Canvas {
    let mut canvas = Canvas::new(48, 52);
    let color = Rgba::of(colors::OBSTACLE);
    let shape = tile_box(52, config::OBSTACLE_HEIGHT);
    paint_box(&mut canvas, shape, color);
    // 돌의 줄눈. 줄마다 세로 줄눈이 어긋납니다.
    let joint = color.scaled(0.55);
    for (row, v) in [7.0_f32, 14.0, 21.0].into_iter().enumerate() {
        paint_face(&mut canvas, shape, true, (0.0, 24.0), (v, v + 1.0), joint);
        paint_face(&mut canvas, shape, false, (0.0, 24.0), (v, v + 1.0), joint);
        for step in 0..3 {
            let u = 5.0 + step as f32 * 8.0 + (row % 2) as f32 * 4.0;
            paint_face(&mut canvas, shape, true, (u, u + 1.0), (v - 7.0, v), joint);
            paint_face(&mut canvas, shape, false, (u, u + 1.0), (v - 7.0, v), joint);
        }
    }
    let moss = Rgba::rgb(96, 128, 70);
    for (u, v) in [
        (3.0, 1.0),
        (4.0, 2.0),
        (16.0, 16.0),
        (17.0, 17.0),
        (10.0, 24.0),
    ] {
        paint_face(&mut canvas, shape, true, (u, u + 2.0), (v, v + 1.0), moss);
    }
    canvas.outline(color.scaled(0.3));
    canvas
}

/// 마차의 한 칸입니다. 널빤지를 댄 짐칸이고 윗면에 짐 자루가 있습니다. 48 x 44.
pub fn wagon() -> Canvas {
    let mut canvas = Canvas::new(48, 44);
    let color = Rgba::of(colors::WAGON);
    let shape = tile_box(44, config::WAGON_HEIGHT);
    paint_box(&mut canvas, shape, color);
    let plank = color.scaled(0.62);
    for u in (3..24).step_by(4) {
        let u = u as f32;
        paint_face(&mut canvas, shape, true, (u, u + 1.0), (3.0, 20.0), plank);
        paint_face(&mut canvas, shape, false, (u, u + 1.0), (3.0, 20.0), plank);
    }
    let iron = Rgba::grey(70);
    paint_face(&mut canvas, shape, true, (0.0, 24.0), (3.0, 5.0), iron);
    paint_face(&mut canvas, shape, false, (0.0, 24.0), (3.0, 5.0), iron);
    paint_face(&mut canvas, shape, true, (0.0, 24.0), (16.0, 17.0), iron);
    paint_face(&mut canvas, shape, false, (0.0, 24.0), (16.0, 17.0), iron);
    // 윗면의 짐 자루.
    let sack = Rgba::rgb(214, 190, 140);
    canvas.ellipse(20.0, 14.0, 6.0, 3.5, sack);
    canvas.ellipse(29.0, 12.0, 5.0, 3.0, sack.scaled(0.85));
    canvas.line((18, 11), (22, 11), sack.scaled(0.6));
    canvas.outline(color.scaled(0.3));
    canvas
}

/// 포탑의 서 있는 모습(`site`가 거짓)과 짓는 중인 모습(`site`가 참)입니다. 48 x 88. `kind`는 포탑의 그림입니다.
pub fn tower(kind: Sheet, color: Color, site: bool) -> Canvas {
    let mut canvas = Canvas::new(48, 88);
    let color = Rgba::of(color);
    let stone = Rgba::rgb(120, 118, 124);
    let ground = tile_box(88, 0.0);
    if site {
        tower_site(&mut canvas, ground, color);
    } else {
        tower_standing(&mut canvas, ground, kind, color, stone);
    }
    canvas.outline(Rgba::grey(28));
    canvas
}

fn tower_standing(canvas: &mut Canvas, ground: Box3, kind: Sheet, color: Rgba, stone: Rgba) {
    let plinth = Box3 {
        half_width: 24.0,
        height: 10.0,
        ..ground
    };
    paint_box(canvas, plinth, stone);
    let shaft = Box3 {
        half_width: 14.0,
        height: 44.0,
        ..ground
    }
    .raised(10.0);
    paint_box(canvas, shaft, color);
    let cap = Box3 {
        half_width: 18.0,
        height: 7.0,
        ..ground
    }
    .raised(54.0);
    paint_box(canvas, cap, stone);
    let top = (cap.foot_x, cap.foot_y - cap.height);
    // 밝은 창과 어두운 틈이 몸통의 두 면에 놓입니다.
    let window = color.scaled(0.35);
    paint_face(canvas, shaft, true, (6.0, 9.0), (12.0, 19.0), window);
    paint_face(canvas, shaft, false, (5.0, 8.0), (12.0, 19.0), window);
    match kind {
        Sheet::Watchtower => {
            // 성가퀴 넷과 깃발.
            for (dx, dy) in [(-12, 0), (12, 0), (0, -6), (0, 6)] {
                let merlon = Box3 {
                    half_width: 3.0,
                    height: 4.0,
                    foot_x: top.0 + dx as f32,
                    foot_y: top.1 + dy as f32 + 2.0,
                };
                paint_box(canvas, merlon, stone.scaled(1.1));
            }
            canvas.line(
                (top.0 as i32, top.1 as i32 - 1),
                (top.0 as i32, 2),
                Rgba::grey(60),
            );
            canvas.polygon(
                &[(top.0 + 0.5, 2.0), (top.0 + 9.0, 4.5), (top.0 + 0.5, 7.0)],
                color.mixed(Rgba::grey(255), 0.3),
            );
        }
        Sheet::SlowTower => {
            // 얼음 결정과 고드름.
            let ice = color.mixed(Rgba::grey(255), 0.25);
            canvas.polygon(
                &[
                    (top.0, 1.0),
                    (top.0 + 6.0, top.1 - 5.0),
                    (top.0, top.1),
                    (top.0 - 6.0, top.1 - 5.0),
                ],
                ice,
            );
            canvas.polygon(
                &[
                    (top.0, 1.0),
                    (top.0 + 6.0, top.1 - 5.0),
                    (top.0, top.1 - 5.0),
                ],
                ice.scaled(0.8),
            );
            canvas.line(
                (top.0 as i32, 3),
                (top.0 as i32, top.1 as i32 - 2),
                Rgba::grey(255),
            );
            for x in [-15, -9, 9, 15] {
                canvas.polygon(
                    &[
                        (top.0 + x as f32 - 1.5, top.1 + 3.0),
                        (top.0 + x as f32 + 1.5, top.1 + 3.0),
                        (top.0 + x as f32, top.1 + 8.0),
                    ],
                    ice,
                );
            }
        }
        Sheet::StunTower => {
            // 번개를 품은 구슬과 몸통의 번개 무늬.
            let spark = Rgba::rgb(255, 232, 90);
            canvas.ellipse(top.0, top.1 - 5.0, 5.0, 5.0, Rgba::rgb(250, 250, 255));
            canvas.ellipse(top.0 - 1.0, top.1 - 6.0, 2.0, 2.0, Rgba::grey(255));
            let bolt = [
                (top.0 as i32 + 1, top.1 as i32 - 9),
                (top.0 as i32 - 2, top.1 as i32 - 5),
                (top.0 as i32 + 2, top.1 as i32 - 5),
                (top.0 as i32 - 1, top.1 as i32 - 1),
            ];
            canvas.line(bolt[0], bolt[1], spark);
            canvas.line(bolt[1], bolt[2], spark);
            canvas.line(bolt[2], bolt[3], spark);
            let (x, y) = shaft.left_point(14.0, 28.0);
            canvas.line((x as i32 - 4, y as i32), (x as i32, y as i32 + 4), spark);
            canvas.line(
                (x as i32, y as i32 + 4),
                (x as i32 + 3, y as i32 - 1),
                spark,
            );
        }
        Sheet::HasteTower => {
            // 불꽃 모양의 뿔 둘과 몸통의 쐐기 무늬.
            let flame = color.mixed(Rgba::rgb(255, 210, 90), 0.5);
            canvas.polygon(
                &[
                    (top.0 - 12.0, top.1 + 2.0),
                    (top.0 - 6.0, top.1 - 2.0),
                    (top.0 - 10.0, 3.0),
                ],
                flame,
            );
            canvas.polygon(
                &[
                    (top.0 + 12.0, top.1 + 2.0),
                    (top.0 + 6.0, top.1 - 2.0),
                    (top.0 + 10.0, 3.0),
                ],
                flame,
            );
            canvas.polygon(
                &[(top.0 - 3.0, top.1), (top.0 + 3.0, top.1), (top.0, 1.0)],
                flame.mixed(Rgba::grey(255), 0.4),
            );
            let band = color.scaled(0.45);
            for v in [24.0, 29.0, 34.0] {
                paint_face(canvas, shaft, true, (2.0, 12.0), (v, v + 2.0), band);
                paint_face(canvas, shaft, false, (2.0, 12.0), (v, v + 2.0), band);
            }
        }
        _ => {
            // 날개 한 쌍과 몸통의 위쪽 화살표 무늬.
            let wing = color.mixed(Rgba::grey(255), 0.45);
            canvas.polygon(
                &[
                    (top.0 - 2.0, top.1),
                    (top.0 - 15.0, top.1 - 7.0),
                    (top.0 - 9.0, top.1 + 1.0),
                ],
                wing,
            );
            canvas.polygon(
                &[
                    (top.0 + 2.0, top.1),
                    (top.0 + 15.0, top.1 - 7.0),
                    (top.0 + 9.0, top.1 + 1.0),
                ],
                wing,
            );
            canvas.polygon(
                &[(top.0 - 3.0, top.1), (top.0 + 3.0, top.1), (top.0, 4.0)],
                color.scaled(0.8),
            );
            let arrow = color.scaled(0.45);
            for v in [26.0, 33.0] {
                let (x, y) = shaft.right_point(7.0, v);
                canvas.polygon(
                    &[(x - 3.0, y + 3.0), (x, y - 1.0), (x + 3.0, y + 3.0)],
                    arrow,
                );
            }
        }
    }
}

/// 짓는 중인 포탑입니다. 나무 발판 위에 종류의 색으로 칠한 낮은 상자가 있고, 진행 막대보다 높이 올라간 깃발이 꽂혀 있습니다.
fn tower_site(canvas: &mut Canvas, ground: Box3, color: Rgba) {
    let wood = Rgba::rgb(150, 108, 62);
    let deck = Box3 {
        half_width: 22.0,
        height: 5.0,
        ..ground
    };
    paint_box(canvas, deck, wood);
    let block = Box3 {
        half_width: 12.0,
        height: 11.0,
        ..ground
    }
    .raised(5.0);
    paint_box(canvas, block, color);
    // 네 모서리의 기둥과 깃발.
    for (x, y) in [(2, 0), (46, 0), (24, 12), (24, -12)] {
        let (x, y) = (x, 76 + y);
        let post_top = y - 16;
        canvas.line((x, y - 2), (x, post_top), wood.scaled(0.7));
    }
    // 진행 막대는 발에서 위로 `SITE_HEIGHT + BAR_GAP`의 높이에서 이 그림의 앞에 그려지므로, 깃발은 그보다 위에 둡니다.
    canvas.line((24, 76 - 12 - 2), (24, 76 - 47), wood.scaled(0.7));
    canvas.polygon(
        &[
            (24.5, 76.0 - 47.0),
            (24.5 + 8.0, 76.0 - 44.0),
            (24.5, 76.0 - 41.0),
        ],
        color,
    );
}

/// 채집 지점입니다. 바위 위에 결정이 솟아 있고, 자원이 다 떨어지면(`empty`) 결정이 부러져서 어두운 색의 그루터기만 남습니다. 48 x 46.
pub fn node(empty: bool) -> Canvas {
    let mut canvas = Canvas::new(48, 46);
    let color = Rgba::of(if empty {
        colors::NODE_EMPTY
    } else {
        colors::NODE
    });
    let rock = Rgba::rgb(104, 100, 98);
    let ground = tile_box(46, 0.0);
    paint_box(
        &mut canvas,
        Box3 {
            half_width: 21.0,
            height: 6.0,
            ..ground
        },
        rock,
    );
    // 바위의 윗면 가운데는 (24, 28)입니다. 결정은 윗면 위에 서서 위로 솟습니다.
    let crystals: [(f32, f32, f32, f32); 3] = [
        (-9.0, 3.0, 15.0, 5.0),
        (5.0, -1.0, 21.0, 6.0),
        (13.0, 4.0, 11.0, 4.0),
    ];
    for (dx, dy, height, half) in crystals {
        let height = if empty { 3.0 } else { height };
        let base = (24.0 + dx, 28.0 + dy);
        let tip_y = base.1 - height - half;
        let body = [
            (base.0 - half, base.1),
            (base.0 - half, base.1 - height),
            (base.0, tip_y),
            (base.0 + half, base.1 - height),
            (base.0 + half, base.1),
        ];
        canvas.polygon(&body, color);
        canvas.polygon(
            &[
                (base.0, tip_y),
                (base.0 + half, base.1 - height),
                (base.0 + half, base.1),
                (base.0, base.1),
            ],
            color.scaled(0.72),
        );
        canvas.line(
            (base.0 as i32 - 1, base.1 as i32 - height as i32),
            (base.0 as i32 - 1, tip_y as i32 + 2),
            color.mixed(Rgba::grey(255), 0.5),
        );
    }
    canvas.outline(color.scaled(0.3).mixed(Rgba::grey(20), 0.5));
    canvas
}

/// 무기 상자입니다. 쇠띠를 두른 황금색 궤짝입니다. 48 x 40.
pub fn chest() -> Canvas {
    let mut canvas = Canvas::new(48, 40);
    let color = Rgba::of(colors::CHEST);
    let shape = Box3 {
        half_width: 16.0,
        height: 13.0,
        foot_x: 24.0,
        foot_y: 28.0,
    };
    paint_box(&mut canvas, shape, color);
    let band = color.scaled(0.45);
    paint_face(&mut canvas, shape, true, (3.0, 5.0), (0.0, 13.0), band);
    paint_face(&mut canvas, shape, true, (11.0, 13.0), (0.0, 13.0), band);
    paint_face(&mut canvas, shape, false, (3.0, 5.0), (0.0, 13.0), band);
    paint_face(&mut canvas, shape, false, (11.0, 13.0), (0.0, 13.0), band);
    paint_face(&mut canvas, shape, true, (0.0, 16.0), (4.0, 5.0), band);
    paint_face(&mut canvas, shape, false, (0.0, 16.0), (4.0, 5.0), band);
    let lock = Rgba::rgb(250, 240, 200);
    paint_face(&mut canvas, shape, true, (14.0, 16.0), (3.0, 7.0), lock);
    paint_face(&mut canvas, shape, false, (0.0, 2.0), (3.0, 7.0), lock);
    canvas.outline(color.scaled(0.28));
    canvas
}

/// 무기의 색입니다.
pub fn weapon_color(kind: WireWeaponKind) -> Color {
    match kind {
        WireWeaponKind::Sword => colors::WEAPON_SWORD,
        WireWeaponKind::Bow => colors::WEAPON_BOW,
        WireWeaponKind::Greatsword => colors::WEAPON_GREATSWORD,
        WireWeaponKind::Spear => colors::WEAPON_SPEAR,
        WireWeaponKind::Crossbow => colors::WEAPON_CROSSBOW,
        WireWeaponKind::Rifle => colors::WEAPON_RIFLE,
    }
}

/// 오른쪽을 향한 무기의 그림입니다. 가로 `length`, 세로 8 픽셀이고 테두리를 포함합니다.
fn weapon_icon(kind: WireWeaponKind, length: u32) -> Canvas {
    let color = Rgba::of(weapon_color(kind));
    // 자루와 손잡이는 나무색에 무기의 색을 섞어서, 무기의 색이 그림 전체에 도는 것을 지킵니다.
    let wood = Rgba::rgb(120, 82, 50).mixed(color, 0.45);
    let mut icon = Canvas::new(length, 8);
    let end = length as i32;
    match kind {
        WireWeaponKind::Sword => {
            icon.rect(1, 3, end - 4, 2, color);
            icon.rect(end - 4, 3, 2, 2, color.scaled(0.8));
            icon.rect(end - 6, 1, 2, 6, wood);
            icon.rect(0, 3, 2, 2, wood);
        }
        WireWeaponKind::Bow => {
            icon.line((5, 0), (2, 3), color);
            icon.line((2, 3), (2, 4), color);
            icon.line((2, 4), (5, 7), color);
            icon.line((5, 0), (5, 7), Rgba::grey(220));
            icon.line((2, 3), (end - 1, 3), wood);
        }
        WireWeaponKind::Greatsword => {
            icon.rect(2, 2, end - 6, 4, color);
            icon.polygon(
                &[
                    (end as f32 - 4.0, 2.0),
                    (end as f32, 4.0),
                    (end as f32 - 4.0, 6.0),
                ],
                color,
            );
            icon.rect(4, 0, 2, 8, wood);
            icon.rect(0, 3, 4, 2, wood);
        }
        WireWeaponKind::Spear => {
            icon.rect(0, 3, end - 6, 2, wood);
            icon.polygon(
                &[
                    (end as f32 - 7.0, 1.0),
                    (end as f32, 4.0),
                    (end as f32 - 7.0, 7.0),
                ],
                color,
            );
        }
        WireWeaponKind::Crossbow => {
            icon.rect(0, 3, end - 4, 2, wood);
            icon.line((end - 6, 0), (end - 6, 7), color);
            icon.line((end - 6, 0), (end - 3, 1), color);
            icon.line((end - 6, 7), (end - 3, 6), color);
            icon.rect(3, 2, 6, 1, color);
        }
        WireWeaponKind::Rifle => {
            icon.rect(0, 2, 5, 4, wood);
            icon.rect(5, 3, end - 5, 2, color);
            icon.rect(end - 6, 2, 1, 1, color);
        }
    }
    icon.outline(Rgba::grey(30));
    icon
}

/// 진열대입니다. 나무 받침대에 무기가 세워져 있고, 무기가 무기의 색입니다. 무기 종류마다 한 행입니다. 48 x 50.
pub fn rack(kind: WireWeaponKind) -> Canvas {
    let mut canvas = Canvas::new(48, 50);
    let wood = Rgba::rgb(104, 72, 44);
    let ground = tile_box(50, 0.0);
    paint_box(
        &mut canvas,
        Box3 {
            half_width: 20.0,
            height: 6.0,
            ..ground
        },
        wood,
    );
    // 뒤판은 무기의 색을 어둡게 한 색이어서, 무기를 알아보기 전에도 무기의 색이 보입니다.
    let board = Rgba::of(weapon_color(kind)).scaled(0.42);
    canvas.rect(14, 8, 20, 22, board);
    canvas.rect(13, 6, 2, 27, wood.scaled(0.9));
    canvas.rect(33, 6, 2, 27, wood.scaled(0.9));
    canvas.rect(13, 6, 22, 2, wood);
    // 위를 향해 세운 무기.
    let upright = rotate_upright(&weapon_icon(kind, 26));
    canvas.paste(&upright, 20, 5);
    canvas.outline(Rgba::grey(30));
    canvas
}

/// 가로로 누운 그림을 왼쪽으로 눕혀서, 오른쪽 끝이 위가 되게 합니다.
fn rotate_upright(icon: &Canvas) -> Canvas {
    let mut upright = Canvas::new(icon.height, icon.width);
    for y in 0..icon.height as i32 {
        for x in 0..icon.width as i32 {
            let color = icon.at(x, y);
            if !color.is_clear() {
                upright.set(y, icon.width as i32 - 1 - x, color);
            }
        }
    }
    upright
}

/// 바닥에 놓인 무기입니다. 무기 종류마다 한 행입니다. 26 x 14.
pub fn ground_weapon(kind: WireWeaponKind) -> Canvas {
    let mut canvas = Canvas::new(26, 14);
    // 무기의 색을 어둡게 한 타원이 바닥에 깔려서, 멀리서도 어떤 무기인지 색으로 알 수 있습니다.
    let plate = Rgba::of(weapon_color(kind));
    canvas.ellipse(13.0, 7.0, 12.0, 5.5, plate.scaled(0.55));
    canvas.paste(&weapon_icon(kind, 22), 2, 3);
    canvas.outline(plate.scaled(0.22));
    canvas
}

/// 땅에 떨어진 자원입니다. 금빛 덩어리 더미입니다. 18 x 10.
pub fn pile() -> Canvas {
    let mut canvas = Canvas::new(18, 10);
    let color = Rgba::of(colors::PILE);
    canvas.ellipse(9.0, 7.0, 8.0, 2.8, Rgba::rgb(20, 28, 18));
    for (x, y, r) in [
        (5.0, 6.0, 2.6),
        (12.0, 6.0, 2.8),
        (8.5, 4.0, 3.0),
        (14.0, 4.0, 1.8),
    ] {
        canvas.ellipse(x, y, r, r, color.scaled(0.8));
        canvas.ellipse(x - 0.5, y - 0.6, r - 0.9, r - 0.9, color);
    }
    canvas.set(8, 2, Rgba::grey(255));
    canvas.set(4, 5, color.mixed(Rgba::grey(255), 0.6));
    canvas.outline(color.scaled(0.3));
    canvas
}

/// 탄환입니다. 오른쪽을 향한 화살입니다. 16 x 6.
pub fn bullet() -> Canvas {
    let mut canvas = Canvas::new(16, 6);
    let color = Rgba::of(colors::BULLET);
    canvas.rect(2, 2, 10, 2, color);
    canvas.polygon(&[(11.0, 1.0), (15.0, 3.0), (11.0, 5.0)], Rgba::grey(255));
    canvas.polygon(&[(1.0, 1.0), (3.0, 3.0), (1.0, 3.0)], color.scaled(0.8));
    canvas.polygon(&[(1.0, 5.0), (3.0, 3.0), (1.0, 3.0)], color.scaled(0.8));
    canvas.outline(Rgba::grey(30));
    canvas
}

/// 그림 `sheet`의 `row`행 `cell`칸을 그립니다. 세계 개체의 그림이 아니면 없습니다.
pub fn object(sheet: Sheet, row: usize, _cell: u32) -> Option<Canvas> {
    use caravan_protocol::WireStructureKind as Tower;
    let tower_kind = |kind: Tower| {
        tower(
            sheet,
            crate::palette::tower_color(kind),
            row == TOWER_SITE_ROW,
        )
    };
    Some(match sheet {
        Sheet::Obstacle => obstacle(),
        Sheet::Wagon => wagon(),
        Sheet::Watchtower => tower_kind(Tower::Watchtower),
        Sheet::SlowTower => tower_kind(Tower::SlowTower),
        Sheet::StunTower => tower_kind(Tower::StunTower),
        Sheet::HasteTower => tower_kind(Tower::HasteTower),
        Sheet::SwiftTower => tower_kind(Tower::SwiftTower),
        Sheet::Node => node(row == NODE_EMPTY_ROW),
        Sheet::Chest => chest(),
        Sheet::Rack => rack(WEAPON_ORDER[row]),
        Sheet::Weapon => ground_weapon(WEAPON_ORDER[row]),
        Sheet::Pile => pile(),
        Sheet::Bullet => bullet(),
        _ => return None,
    })
}
