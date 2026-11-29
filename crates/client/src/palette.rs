//! 모든 모양(메시)과 색(재질)을 시작할 때 한 번 만들어 두는 곳입니다.
//! 몬스터가 수백 마리여도 같은 핸들을 복제해서 쓰므로, 개체를 만들 때마다 메시와 재질을 새로 만들지 않습니다.
//!
//! 색은 거의 모두 불투명하므로 Bevy가 불투명 단계로 그립니다. 이 단계는 같은 메시와 재질의 개체를 한꺼번에 그리고,
//! 앞뒤는 깊이 버퍼(개체의 z)로 가립니다. 그래서 개체의 수가 늘어도 그리기 호출은 모양과 색의 가짓수만큼입니다.
//! 투명한 것은 자리를 비운 플레이어의 몸통(`seats_away`)뿐이고, 플레이어는 네 명 이하라서 비용이 문제가 되지 않습니다.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use caravan_client_core::{SEAT_COUNT, ShownEffect, TILE_HEIGHT_PX, TILE_WIDTH_PX};
use caravan_protocol::{WireStructureKind, WireWeaponKind};

use crate::config;

#[derive(Resource)]
pub struct Palette {
    /// 반지름 1인 원과 한 변이 1인 정사각형입니다. `Transform`의 크기로 늘려서 씁니다.
    pub circle: Handle<Mesh>,
    pub square: Handle<Mesh>,
    /// 너비와 높이가 1이고 끝이 아래를 향한 삼각형입니다. 가운데가 원점입니다.
    pub triangle: Handle<Mesh>,
    pub obstacle_block: Handle<Mesh>,
    pub wagon_block: Handle<Mesh>,
    pub tower_block: Handle<Mesh>,
    pub site_block: Handle<Mesh>,
    pub node_block: Handle<Mesh>,
    pub chest_block: Handle<Mesh>,
    pub rack_block: Handle<Mesh>,

    /// 지면 메시의 꼭짓점 색이 그대로 보이게 하는 흰색 재질입니다.
    pub ground: Handle<ColorMaterial>,
    pub obstacle: Handle<ColorMaterial>,
    pub wagon: Handle<ColorMaterial>,
    /// 포탑의 재질입니다. 종류마다 색이 다르고, 서 있는 포탑과 짓는 중인 포탑(낮은 상자)이 같은 색을 씁니다.
    pub towers: TowerPaints,
    pub node: Handle<ColorMaterial>,
    pub node_empty: Handle<ColorMaterial>,
    pub chest: Handle<ColorMaterial>,
    pub pile: Handle<ColorMaterial>,
    pub weapons: WeaponPaints,
    pub shadow: Handle<ColorMaterial>,
    /// 산 플레이어의 몸통입니다. 자리마다 색이 하나이고, 칸의 순서는 `Seat::index`입니다.
    pub seats: [Handle<ColorMaterial>; SEAT_COUNT],
    /// 자리를 비운 플레이어의 몸통입니다. 산 플레이어의 색을 투명하게 한 것입니다.
    pub seats_away: [Handle<ColorMaterial>; SEAT_COUNT],
    /// 내 캐릭터 머리 위의 표시입니다.
    pub me_mark: Handle<ColorMaterial>,
    pub downed: Handle<ColorMaterial>,
    pub dead: Handle<ColorMaterial>,
    pub monster: Handle<ColorMaterial>,
    pub runner: Handle<ColorMaterial>,
    pub sapper: Handle<ColorMaterial>,
    pub scarecrow: Handle<ColorMaterial>,
    pub boss: Handle<ColorMaterial>,
    /// 효과에 걸린 몬스터의 몸통입니다. 모든 종류의 몬스터에게 같이 씁니다.
    pub effects: EffectPaints,
    pub nose_player: Handle<ColorMaterial>,
    pub nose_monster: Handle<ColorMaterial>,
    pub bar_back: Handle<ColorMaterial>,
    pub bar_player: Handle<ColorMaterial>,
    pub bar_monster: Handle<ColorMaterial>,
    pub bar_tower: Handle<ColorMaterial>,
    pub bar_site: Handle<ColorMaterial>,
    pub bar_node: Handle<ColorMaterial>,
}

/// 바닥에 놓인 무기의 재질입니다. 무기마다 색이 다릅니다.
pub struct WeaponPaints {
    sword: Handle<ColorMaterial>,
    bow: Handle<ColorMaterial>,
    greatsword: Handle<ColorMaterial>,
    spear: Handle<ColorMaterial>,
    crossbow: Handle<ColorMaterial>,
    rifle: Handle<ColorMaterial>,
}

impl WeaponPaints {
    /// `match`가 모든 무기를 다루므로, 무기를 추가하면 여기서 컴파일 오류가 납니다.
    pub fn of(&self, kind: WireWeaponKind) -> Handle<ColorMaterial> {
        match kind {
            WireWeaponKind::Sword => self.sword.clone(),
            WireWeaponKind::Bow => self.bow.clone(),
            WireWeaponKind::Greatsword => self.greatsword.clone(),
            WireWeaponKind::Spear => self.spear.clone(),
            WireWeaponKind::Crossbow => self.crossbow.clone(),
            WireWeaponKind::Rifle => self.rifle.clone(),
        }
    }
}

/// 포탑의 재질입니다. 종류마다 색이 다릅니다.
pub struct TowerPaints {
    watchtower: Handle<ColorMaterial>,
    slow_tower: Handle<ColorMaterial>,
    stun_tower: Handle<ColorMaterial>,
    haste_tower: Handle<ColorMaterial>,
    swift_tower: Handle<ColorMaterial>,
}

impl TowerPaints {
    /// `match`가 모든 종류를 다루므로, 포탑의 종류를 추가하면 여기서 컴파일 오류가 납니다.
    pub fn of(&self, kind: WireStructureKind) -> &Handle<ColorMaterial> {
        match kind {
            WireStructureKind::Watchtower => &self.watchtower,
            WireStructureKind::SlowTower => &self.slow_tower,
            WireStructureKind::StunTower => &self.stun_tower,
            WireStructureKind::HasteTower => &self.haste_tower,
            WireStructureKind::SwiftTower => &self.swift_tower,
        }
    }
}

/// 포탑의 색입니다. 범위의 원도 이 색을 옅게 해서 그립니다. `match`가 모든 종류를 다룹니다.
pub fn tower_color(kind: WireStructureKind) -> Color {
    match kind {
        WireStructureKind::Watchtower => config::WATCHTOWER,
        WireStructureKind::SlowTower => config::SLOW_TOWER,
        WireStructureKind::StunTower => config::STUN_TOWER,
        WireStructureKind::HasteTower => config::HASTE_TOWER,
        WireStructureKind::SwiftTower => config::SWIFT_TOWER,
    }
}

/// 효과에 걸린 몬스터의 몸통 재질입니다. 효과마다 색이 다릅니다.
pub struct EffectPaints {
    stun: Handle<ColorMaterial>,
    slow: Handle<ColorMaterial>,
    bleed: Handle<ColorMaterial>,
}

impl EffectPaints {
    /// `match`가 모든 효과를 다루므로, 보이는 효과를 추가하면 여기서 컴파일 오류가 납니다.
    pub fn of(&self, effect: ShownEffect) -> &Handle<ColorMaterial> {
        match effect {
            ShownEffect::Stun => &self.stun,
            ShownEffect::Slow => &self.slow,
            ShownEffect::Bleed => &self.bleed,
        }
    }
}

/// 시작할 때 한 번 실행해서 `Palette`를 넣습니다.
pub fn setup_palette(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let mut paint = |color: Color| materials.add(color);
    let palette = Palette {
        ground: paint(Color::WHITE),
        obstacle: paint(config::OBSTACLE),
        wagon: paint(config::WAGON),
        towers: TowerPaints {
            watchtower: paint(tower_color(WireStructureKind::Watchtower)),
            slow_tower: paint(tower_color(WireStructureKind::SlowTower)),
            stun_tower: paint(tower_color(WireStructureKind::StunTower)),
            haste_tower: paint(tower_color(WireStructureKind::HasteTower)),
            swift_tower: paint(tower_color(WireStructureKind::SwiftTower)),
        },
        node: paint(config::NODE),
        node_empty: paint(config::NODE_EMPTY),
        chest: paint(config::CHEST),
        pile: paint(config::PILE),
        weapons: WeaponPaints {
            sword: paint(config::WEAPON_SWORD),
            bow: paint(config::WEAPON_BOW),
            greatsword: paint(config::WEAPON_GREATSWORD),
            spear: paint(config::WEAPON_SPEAR),
            crossbow: paint(config::WEAPON_CROSSBOW),
            rifle: paint(config::WEAPON_RIFLE),
        },
        shadow: paint(config::SHADOW),
        seats: config::SEATS.map(&mut paint),
        seats_away: config::SEATS.map(|color| paint(color.with_alpha(config::AWAY_ALPHA))),
        me_mark: paint(config::ME_MARK),
        downed: paint(config::DOWNED),
        dead: paint(config::DEAD),
        monster: paint(config::MONSTER),
        runner: paint(config::RUNNER),
        sapper: paint(config::SAPPER),
        scarecrow: paint(config::SCARECROW),
        boss: paint(config::BOSS),
        effects: EffectPaints {
            stun: paint(config::EFFECT_STUN),
            slow: paint(config::EFFECT_SLOW),
            bleed: paint(config::EFFECT_BLEED),
        },
        nose_player: paint(config::NOSE_PLAYER),
        nose_monster: paint(config::NOSE_MONSTER),
        bar_back: paint(config::BAR_BACK),
        bar_player: paint(config::BAR_PLAYER),
        bar_monster: paint(config::BAR_MONSTER),
        bar_tower: paint(config::BAR_TOWER),
        bar_site: paint(config::BAR_SITE),
        bar_node: paint(config::BAR_NODE),

        circle: meshes.add(Circle::new(1.0)),
        square: meshes.add(Rectangle::new(1.0, 1.0)),
        triangle: meshes.add(Triangle2d::new(
            Vec2::new(-0.5, 0.5),
            Vec2::new(0.0, -0.5),
            Vec2::new(0.5, 0.5),
        )),
        obstacle_block: meshes.add(block_mesh(config::OBSTACLE_HEIGHT)),
        wagon_block: meshes.add(block_mesh(config::WAGON_HEIGHT)),
        tower_block: meshes.add(block_mesh(config::TOWER_HEIGHT)),
        site_block: meshes.add(block_mesh(config::SITE_HEIGHT)),
        node_block: meshes.add(block_mesh(config::NODE_HEIGHT)),
        chest_block: meshes.add(block_mesh(config::CHEST_HEIGHT)),
        rack_block: meshes.add(block_mesh(config::RACK_HEIGHT)),
    };
    commands.insert_resource(palette);
}

/// 타일 하나 위에 서 있는 높이 `height`의 상자입니다. 원점은 바닥 마름모의 중심입니다.
///
/// 보이는 세 면(윗면, 왼쪽 앞면, 오른쪽 앞면)을 한 메시에 담고, 면마다 꼭짓점 색의 밝기를 달리해서 입체로 보이게 합니다.
/// 재질의 색이 꼭짓점 색에 곱해지므로, 같은 메시로 장애물, 마차, 포탑, 공사터, 채집 지점, 무기 상자, 무기 진열대의 색을 모두 냅니다.
fn block_mesh(height: f32) -> Mesh {
    let half_w = TILE_WIDTH_PX / 2.0;
    let half_h = TILE_HEIGHT_PX / 2.0;
    let left = Vec2::new(-half_w, 0.0);
    let bottom = Vec2::new(0.0, -half_h);
    let right = Vec2::new(half_w, 0.0);
    let top = Vec2::new(0.0, half_h);
    let lift = Vec2::new(0.0, height);
    // 꼭짓점은 반시계 방향이고, 두 번째 값은 면의 밝기입니다.
    let faces = [
        ([left + lift, bottom + lift, right + lift, top + lift], 1.0),
        ([left, bottom, bottom + lift, left + lift], 0.78),
        ([bottom, right, right + lift, bottom + lift], 0.58),
    ];

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for (corners, brightness) in faces {
        let first = positions.len() as u32;
        for corner in corners {
            positions.push([corner.x, corner.y, 0.0]);
            colors.push([brightness, brightness, brightness, 1.0]);
        }
        indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}
