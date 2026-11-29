//! 그림 파일(스프라이트 시트)의 규격입니다. 파일마다 어느 개체의 그림인지, 칸의 크기, 기준점(발의 위치), 행과 칸의 수, 색을 입히는 방식을 정합니다.
//! 같은 규격으로 그린 다른 그림 파일로 바꾸고 다시 빌드하면 코드를 고치지 않고 화면의 그림이 바뀝니다. 규격을 README의 표(「그림 파일의 규격」)에 같은 값으로 적습니다.
//!
//! 파일 하나는 PNG 하나이고 칸이 가로세로의 격자로 놓입니다. 세로가 행이고 가로가 칸입니다.
//! - 행은 같은 개체가 가질 수 있는 모습 하나입니다. 플레이어는 서 있는 모습, 쓰러진 모습, 죽은 모습이고, 포탑은 선 모습과 짓는 중인 모습이며, 무기 그림은 무기 종류마다 한 행입니다.
//! - 칸은 한 행 안의 그림 한 장입니다. 걷는 개체는 칸을 차례로 돌립니다(`caravan_client_core::walk_cell`). 칸이 하나인 행은 늘 그 칸입니다.
//! - 행마다 칸의 수가 다를 수 있습니다. 칸이 모자란 행의 오른쪽은 비워 둡니다. 파일의 크기는 칸의 크기에 가장 긴 행의 칸 수와 행의 수를 곱한 것입니다.
//! - 그림은 오른쪽을 보고 그립니다. 왼쪽을 보는 개체는 좌우로 뒤집어서 그립니다.
//! - 기준점은 개체의 발이 지면에 닿는 점입니다. 칸의 왼쪽 위 모서리에서 오른쪽으로 `foot.x`, 아래로 `foot.y` 픽셀 간 모서리의 점이고, 화면에서 개체의 위치에 놓입니다.
//!   그림의 한 픽셀이 세계 좌표의 정수 한 픽셀이므로 기준점도 정수입니다.

use bevy::prelude::*;
use caravan_client_core::{TILE_HEIGHT_PX, TILE_WIDTH_PX};

use crate::config;

/// 색을 입히는 방식입니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colors {
    /// 그림에 그려진 색 그대로 그립니다.
    Baked,
    /// 흰색과 회색으로만 그린 그림이고, 그릴 때 입힐 색을 곱합니다. 흰색 부분이 입힌 색 그대로가 되고 회색 부분은 그만큼 어두운 색이 됩니다.
    Tinted,
    /// 그림에 그려진 색 그대로 그리고, 효과에 걸렸으면 그림에서 명암만 남긴 흰색 계열의 그림(`caravan_client_core::shaded`)에 효과의 색을 곱합니다.
    Shadable,
}

/// 그림 파일 하나의 규격입니다.
#[derive(Debug, PartialEq, Eq)]
pub struct SheetSpec {
    /// `assets/sprites/` 안의 파일 이름입니다.
    pub file: &'static str,
    /// 칸 하나의 크기(픽셀)입니다.
    pub cell: UVec2,
    /// 기준점입니다. 칸의 왼쪽 위 모서리에서 잰 픽셀의 간격입니다.
    pub foot: UVec2,
    /// 행마다 칸의 수입니다.
    pub rows: &'static [u32],
    pub colors: Colors,
}

/// 그림이 없으면 알아내는 규격의 위반입니다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SheetError {
    /// 파일을 PNG로 읽지 못했거나, 한 픽셀이 빨강, 초록, 파랑, 투명도 8비트씩이 아닙니다.
    Unreadable { file: &'static str, why: String },
    /// 파일의 크기가 규격의 크기와 다릅니다.
    WrongSize {
        file: &'static str,
        expected: UVec2,
        found: UVec2,
    },
    /// 색을 입히는 그림(`Colors::Tinted`)에 흰색이나 회색이 아닌 색이 있습니다. 점의 위치입니다.
    NotGrey { file: &'static str, at: UVec2 },
}

impl std::fmt::Display for SheetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SheetError::Unreadable { file, why } => {
                write!(f, "{file}: cannot read the picture ({why})")
            }
            SheetError::WrongSize {
                file,
                expected,
                found,
            } => write!(
                f,
                "{file}: the picture is {}x{} pixels, the sheet spec says {}x{}",
                found.x, found.y, expected.x, expected.y
            ),
            SheetError::NotGrey { file, at } => write!(
                f,
                "{file}: the pixel ({}, {}) is not white or grey, but this sheet is tinted when it is drawn",
                at.x, at.y
            ),
        }
    }
}

impl std::error::Error for SheetError {}

impl SheetSpec {
    /// 칸의 수가 가장 많은 행의 칸 수입니다.
    pub fn columns(&self) -> u32 {
        self.rows.iter().copied().max().unwrap_or(0)
    }

    /// 파일의 크기(픽셀)입니다.
    pub fn size(&self) -> UVec2 {
        UVec2::new(
            self.cell.x * self.columns(),
            self.cell.y * self.rows.len() as u32,
        )
    }

    /// 파일 안에서 `row`행 `cell`칸의 왼쪽 위 모서리입니다.
    pub fn cell_origin(&self, row: usize, cell: u32) -> UVec2 {
        UVec2::new(cell * self.cell.x, row as u32 * self.cell.y)
    }

    /// 읽은 그림이 이 규격과 맞는지 봅니다. `size`는 읽은 그림의 크기이고, `rgba`는 점마다 빨강, 초록, 파랑, 투명도의 순서로 쓴 바이트입니다.
    pub fn check(&self, size: UVec2, rgba: &[u8]) -> Result<(), SheetError> {
        let expected = self.size();
        if size != expected {
            return Err(SheetError::WrongSize {
                file: self.file,
                expected,
                found: size,
            });
        }
        if self.colors == Colors::Tinted {
            let (pixels, _) = rgba.as_chunks::<4>();
            let colored = pixels
                .iter()
                .position(|pixel| pixel[3] != 0 && !(pixel[0] == pixel[1] && pixel[1] == pixel[2]));
            if let Some(index) = colored {
                let x = index as u32 % size.x;
                let y = index as u32 / size.x;
                return Err(SheetError::NotGrey {
                    file: self.file,
                    at: UVec2::new(x, y),
                });
            }
        }
        Ok(())
    }
}

/// 그림 파일마다 하나씩 있는 이름입니다. `match`가 모든 종류를 다루므로, 그림을 추가하면 `spec`과 `art::bytes`에서 컴파일 오류가 납니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    Player,
    Grunt,
    Runner,
    Sapper,
    Scarecrow,
    Boss,
    Wagon,
    Obstacle,
    Watchtower,
    SlowTower,
    StunTower,
    HasteTower,
    SwiftTower,
    Node,
    Chest,
    Rack,
    Weapon,
    Pile,
    Bullet,
}

/// 칸의 크기에서 기준점이 발 위치인 격자의 값입니다. 캐릭터는 몸통의 크기가 칸의 크기이고, 발은 아래쪽 가운데입니다.
const fn standing(body: Vec2) -> (UVec2, UVec2) {
    let cell = UVec2::new(body.x as u32, body.y as u32);
    (cell, UVec2::new(cell.x / 2, cell.y))
}

/// 타일 하나 위에 서 있는 높이 `height`의 상자의 칸입니다. 칸은 바닥 마름모와 상자의 높이를 담고, 기준점은 바닥 마름모의 가운데입니다.
const fn block(height: f32) -> (UVec2, UVec2) {
    let width = TILE_WIDTH_PX as u32;
    let diamond = TILE_HEIGHT_PX as u32;
    let cell = UVec2::new(width, diamond + height as u32);
    (cell, UVec2::new(width / 2, cell.y - diamond / 2))
}

impl SheetSpec {
    const fn new(
        file: &'static str,
        (cell, foot): (UVec2, UVec2),
        rows: &'static [u32],
        colors: Colors,
    ) -> SheetSpec {
        SheetSpec {
            file,
            cell,
            foot,
            rows,
            colors,
        }
    }
}

/// 포탑 그림의 행입니다. 서 있는 모습과 짓는 중인 모습입니다.
pub const TOWER_ROWS: &[u32] = &[1, 1];
pub const TOWER_STANDING_ROW: usize = 0;
pub const TOWER_SITE_ROW: usize = 1;
/// 무기 그림의 행입니다. 무기 종류마다 한 행이고 순서는 `WEAPON_ORDER`입니다.
pub const WEAPON_ROWS: &[u32] = &[1; 6];

// 플레이어: 서 있는 모습(칸 둘, 걷기), 쓰러진 모습, 죽은 모습. 쓰러진 모습과 죽은 모습은 칸의 아래에 낮게 눕습니다.
const PLAYER: SheetSpec = SheetSpec::new(
    "player.png",
    standing(config::PLAYER_BODY),
    &[2, 1, 1],
    Colors::Tinted,
);
const GRUNT: SheetSpec = SheetSpec::new(
    "grunt.png",
    standing(config::MONSTER_BODY),
    &[2],
    Colors::Shadable,
);
const RUNNER: SheetSpec = SheetSpec::new(
    "runner.png",
    standing(config::RUNNER_BODY),
    &[2],
    Colors::Shadable,
);
const SAPPER: SheetSpec = SheetSpec::new(
    "sapper.png",
    standing(config::SAPPER_BODY),
    &[2],
    Colors::Shadable,
);
// 허수아비는 움직이지 않으므로 칸이 하나입니다.
const SCARECROW: SheetSpec = SheetSpec::new(
    "scarecrow.png",
    standing(config::SCARECROW_BODY),
    &[1],
    Colors::Shadable,
);
const BOSS: SheetSpec = SheetSpec::new(
    "boss.png",
    standing(config::BOSS_BODY),
    &[2],
    Colors::Shadable,
);
const WAGON: SheetSpec = SheetSpec::new(
    "wagon.png",
    block(config::WAGON_HEIGHT),
    &[1],
    Colors::Baked,
);
const OBSTACLE: SheetSpec = SheetSpec::new(
    "obstacle.png",
    block(config::OBSTACLE_HEIGHT),
    &[1],
    Colors::Baked,
);
const WATCHTOWER: SheetSpec = SheetSpec::new(
    "tower_watch.png",
    block(config::TOWER_HEIGHT),
    TOWER_ROWS,
    Colors::Baked,
);
const SLOW_TOWER: SheetSpec = SheetSpec::new(
    "tower_slow.png",
    block(config::TOWER_HEIGHT),
    TOWER_ROWS,
    Colors::Baked,
);
const STUN_TOWER: SheetSpec = SheetSpec::new(
    "tower_stun.png",
    block(config::TOWER_HEIGHT),
    TOWER_ROWS,
    Colors::Baked,
);
const HASTE_TOWER: SheetSpec = SheetSpec::new(
    "tower_haste.png",
    block(config::TOWER_HEIGHT),
    TOWER_ROWS,
    Colors::Baked,
);
const SWIFT_TOWER: SheetSpec = SheetSpec::new(
    "tower_swift.png",
    block(config::TOWER_HEIGHT),
    TOWER_ROWS,
    Colors::Baked,
);
// 채집 지점: 자원이 남은 모습, 다 떨어진 모습.
pub const NODE_FULL_ROW: usize = 0;
pub const NODE_EMPTY_ROW: usize = 1;
const NODE: SheetSpec = SheetSpec::new(
    "node.png",
    block(config::NODE_HEIGHT),
    &[1, 1],
    Colors::Baked,
);
const CHEST: SheetSpec = SheetSpec::new(
    "chest.png",
    block(config::CHEST_HEIGHT),
    &[1],
    Colors::Baked,
);
const RACK: SheetSpec = SheetSpec::new(
    "rack.png",
    block(config::RACK_HEIGHT),
    WEAPON_ROWS,
    Colors::Baked,
);
// 바닥에 놓인 무기와 땅에 떨어진 자원과 탄환은 기준점이 그림의 가운데입니다. 탄환은 오른쪽을 향하게 그리고 날아가는 방향으로 돌려서 그립니다.
const WEAPON: SheetSpec = SheetSpec::new(
    "weapon.png",
    (UVec2::new(26, 14), UVec2::new(13, 7)),
    WEAPON_ROWS,
    Colors::Baked,
);
const PILE: SheetSpec = SheetSpec::new(
    "pile.png",
    (UVec2::new(18, 10), UVec2::new(9, 5)),
    &[1],
    Colors::Baked,
);
const BULLET: SheetSpec = SheetSpec::new(
    "bullet.png",
    (UVec2::new(16, 6), UVec2::new(8, 3)),
    &[1],
    Colors::Baked,
);

impl Sheet {
    pub const ALL: [Sheet; 19] = [
        Sheet::Player,
        Sheet::Grunt,
        Sheet::Runner,
        Sheet::Sapper,
        Sheet::Scarecrow,
        Sheet::Boss,
        Sheet::Wagon,
        Sheet::Obstacle,
        Sheet::Watchtower,
        Sheet::SlowTower,
        Sheet::StunTower,
        Sheet::HasteTower,
        Sheet::SwiftTower,
        Sheet::Node,
        Sheet::Chest,
        Sheet::Rack,
        Sheet::Weapon,
        Sheet::Pile,
        Sheet::Bullet,
    ];

    /// `Sheet::ALL`에서 이 그림의 자리입니다.
    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn spec(self) -> &'static SheetSpec {
        match self {
            Sheet::Player => &PLAYER,
            Sheet::Grunt => &GRUNT,
            Sheet::Runner => &RUNNER,
            Sheet::Sapper => &SAPPER,
            Sheet::Scarecrow => &SCARECROW,
            Sheet::Boss => &BOSS,
            Sheet::Wagon => &WAGON,
            Sheet::Obstacle => &OBSTACLE,
            Sheet::Watchtower => &WATCHTOWER,
            Sheet::SlowTower => &SLOW_TOWER,
            Sheet::StunTower => &STUN_TOWER,
            Sheet::HasteTower => &HASTE_TOWER,
            Sheet::SwiftTower => &SWIFT_TOWER,
            Sheet::Node => &NODE,
            Sheet::Chest => &CHEST,
            Sheet::Rack => &RACK,
            Sheet::Weapon => &WEAPON,
            Sheet::Pile => &PILE,
            Sheet::Bullet => &BULLET,
        }
    }

    /// 포탑 종류의 그림입니다. `match`가 모든 종류를 다루므로, 포탑을 추가하면 여기서 컴파일 오류가 납니다.
    pub fn of_tower(kind: caravan_protocol::WireStructureKind) -> Sheet {
        use caravan_protocol::WireStructureKind as Kind;
        match kind {
            Kind::Watchtower => Sheet::Watchtower,
            Kind::SlowTower => Sheet::SlowTower,
            Kind::StunTower => Sheet::StunTower,
            Kind::HasteTower => Sheet::HasteTower,
            Kind::SwiftTower => Sheet::SwiftTower,
        }
    }

    /// 몬스터 종류의 그림입니다. `match`가 모든 종류를 다루므로, 몬스터를 추가하면 여기서 컴파일 오류가 납니다.
    pub fn of_monster(kind: caravan_protocol::WireMonsterKind) -> Sheet {
        use caravan_protocol::WireMonsterKind as Kind;
        match kind {
            Kind::Grunt => Sheet::Grunt,
            Kind::Runner => Sheet::Runner,
            Kind::Sapper => Sheet::Sapper,
            Kind::Scarecrow => Sheet::Scarecrow,
            Kind::Boss => Sheet::Boss,
        }
    }
}

/// 무기 그림(`Sheet::Weapon`과 `Sheet::Rack`)의 행의 순서입니다.
#[cfg(test)]
pub const WEAPON_ORDER: [caravan_protocol::WireWeaponKind; 6] = {
    use caravan_protocol::WireWeaponKind as Kind;
    [
        Kind::Sword,
        Kind::Bow,
        Kind::Greatsword,
        Kind::Spear,
        Kind::Crossbow,
        Kind::Rifle,
    ]
};

/// 무기 종류의 행입니다. `match`가 모든 종류를 다루므로, 무기를 추가하면 여기서 컴파일 오류가 납니다.
pub fn weapon_row(kind: caravan_protocol::WireWeaponKind) -> usize {
    use caravan_protocol::WireWeaponKind as Kind;
    match kind {
        Kind::Sword => 0,
        Kind::Bow => 1,
        Kind::Greatsword => 2,
        Kind::Spear => 3,
        Kind::Crossbow => 4,
        Kind::Rifle => 5,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use caravan_protocol::WireMonsterKind;
    use std::collections::HashSet;

    fn opaque(size: UVec2, pixel: [u8; 4]) -> Vec<u8> {
        (0..size.x * size.y).flat_map(|_| pixel).collect()
    }

    #[test]
    fn the_size_of_a_sheet_is_the_cell_times_the_longest_row_across_and_the_rows_down() {
        assert_eq!(PLAYER.columns(), 2);
        assert_eq!(
            PLAYER.size(),
            UVec2::new(PLAYER.cell.x * 2, PLAYER.cell.y * 3)
        );
        assert_eq!(WEAPON.size(), UVec2::new(26, 14 * 6));
    }

    #[test]
    fn a_cell_lies_at_its_cell_across_and_its_row_down() {
        let origin = PLAYER.cell_origin(2, 1);
        assert_eq!(origin, UVec2::new(PLAYER.cell.x, PLAYER.cell.y * 2));
        assert_eq!(PLAYER.cell_origin(0, 0), UVec2::ZERO);
    }

    #[test]
    fn every_sheet_has_its_own_file_a_foot_inside_its_cell_and_at_least_one_cell_in_every_row() {
        let files: HashSet<_> = Sheet::ALL.iter().map(|sheet| sheet.spec().file).collect();
        assert_eq!(files.len(), Sheet::ALL.len(), "no two sheets share a file");
        for (index, sheet) in Sheet::ALL.into_iter().enumerate() {
            let spec = sheet.spec();
            assert_eq!(sheet.index(), index, "{}", spec.file);
            assert!(spec.file.ends_with(".png"));
            assert!(
                spec.foot.x <= spec.cell.x && spec.foot.y <= spec.cell.y,
                "{}",
                spec.file
            );
            assert!(!spec.rows.is_empty() && spec.rows.iter().all(|cells| *cells >= 1));
        }
    }

    #[test]
    fn the_foot_of_a_standing_figure_is_the_middle_of_the_bottom_edge_and_the_foot_of_a_block_is_the_middle_of_its_floor_diamond()
     {
        assert_eq!(
            PLAYER.foot,
            UVec2::new(PLAYER.cell.x / 2, PLAYER.cell.y),
            "a figure stands on the bottom edge"
        );
        let diamond = TILE_HEIGHT_PX as u32;
        for sheet in [
            Sheet::Wagon,
            Sheet::Obstacle,
            Sheet::Watchtower,
            Sheet::Node,
            Sheet::Chest,
            Sheet::Rack,
        ] {
            let spec = sheet.spec();
            assert_eq!(spec.cell.x, TILE_WIDTH_PX as u32, "{}", spec.file);
            assert_eq!(
                spec.foot,
                UVec2::new(spec.cell.x / 2, spec.cell.y - diamond / 2),
                "{}",
                spec.file
            );
            assert!(
                spec.cell.y > diamond,
                "{} has some height above the floor",
                spec.file
            );
        }
    }

    #[test]
    fn a_picture_of_the_wrong_size_is_refused_with_both_sizes() {
        let wrong = UVec2::new(10, 10);
        let error = PLAYER.check(wrong, &opaque(wrong, [255; 4])).unwrap_err();
        assert_eq!(
            error,
            SheetError::WrongSize {
                file: "player.png",
                expected: PLAYER.size(),
                found: wrong
            }
        );
        let said = error.to_string();
        assert!(said.contains("player.png") && said.contains("10x10"));
        assert!(said.contains(&format!("{}x{}", PLAYER.size().x, PLAYER.size().y)));
    }

    #[test]
    fn a_picture_of_the_right_size_passes_and_a_tinted_sheet_refuses_the_first_coloured_pixel_only()
    {
        let size = PLAYER.size();
        let mut pixels = opaque(size, [200, 200, 200, 255]);
        assert_eq!(PLAYER.check(size, &pixels), Ok(()));

        // 투명한 점은 어떤 색이어도 되고, 흰색과 회색은 되지만 색이 있는 점은 안 됩니다.
        let put = |pixels: &mut Vec<u8>, x: u32, y: u32, color: [u8; 4]| {
            let at = ((y * size.x + x) * 4) as usize;
            pixels[at..at + 4].copy_from_slice(&color);
        };
        put(&mut pixels, 1, 1, [255, 0, 0, 0]);
        put(&mut pixels, 2, 1, [255, 255, 255, 255]);
        assert_eq!(PLAYER.check(size, &pixels), Ok(()));
        put(&mut pixels, 5, 3, [250, 200, 200, 255]);
        put(&mut pixels, 6, 9, [0, 0, 255, 255]);
        assert_eq!(
            PLAYER.check(size, &pixels),
            Err(SheetError::NotGrey {
                file: "player.png",
                at: UVec2::new(5, 3)
            })
        );
    }

    #[test]
    fn a_sheet_that_is_not_tinted_accepts_any_colour() {
        let size = WAGON.size();
        assert_eq!(WAGON.check(size, &opaque(size, [250, 10, 10, 255])), Ok(()));
        let size = GRUNT.size();
        assert_eq!(GRUNT.check(size, &opaque(size, [250, 10, 10, 255])), Ok(()));
    }

    #[test]
    fn the_row_of_a_weapon_is_its_place_in_the_order_the_sheets_are_drawn_in() {
        for (index, kind) in WEAPON_ORDER.into_iter().enumerate() {
            assert_eq!(weapon_row(kind), index);
        }
        assert_eq!(WEAPON_ORDER.len(), WEAPON_ROWS.len());
    }

    #[test]
    fn every_kind_of_tower_has_its_own_sheet() {
        use caravan_protocol::WireStructureKind as Kind;
        let sheets = [
            (Kind::Watchtower, Sheet::Watchtower),
            (Kind::SlowTower, Sheet::SlowTower),
            (Kind::StunTower, Sheet::StunTower),
            (Kind::HasteTower, Sheet::HasteTower),
            (Kind::SwiftTower, Sheet::SwiftTower),
        ];
        for (kind, sheet) in sheets {
            assert_eq!(Sheet::of_tower(kind), sheet);
        }
    }

    #[test]
    fn every_kind_of_monster_has_its_own_sheet() {
        let sheets = [
            (WireMonsterKind::Grunt, Sheet::Grunt),
            (WireMonsterKind::Runner, Sheet::Runner),
            (WireMonsterKind::Sapper, Sheet::Sapper),
            (WireMonsterKind::Scarecrow, Sheet::Scarecrow),
            (WireMonsterKind::Boss, Sheet::Boss),
        ];
        for (kind, sheet) in sheets {
            assert_eq!(Sheet::of_monster(kind), sheet);
        }
    }

    #[test]
    fn the_sheets_a_monster_wears_are_the_ones_whose_colours_the_effects_can_change() {
        for sheet in Sheet::ALL {
            let shadable = sheet.spec().colors == Colors::Shadable;
            let is_monster = [
                Sheet::Grunt,
                Sheet::Runner,
                Sheet::Sapper,
                Sheet::Scarecrow,
                Sheet::Boss,
            ]
            .contains(&sheet);
            assert_eq!(shadable, is_monster, "{}", sheet.spec().file);
        }
        assert_eq!(Sheet::Player.spec().colors, Colors::Tinted);
    }
}
