//! 그림(스프라이트)이 아닌 도형의 모양(메시)과 색(재질)을 시작할 때 한 번 만들어 두는 곳입니다. 지면, 그림자, HP 막대, 내 캐릭터의 표시가 도형입니다.
//! 몬스터가 수백 마리여도 같은 핸들을 복제해서 쓰므로, 개체를 만들 때마다 메시와 재질을 새로 만들지 않습니다.
//!
//! 이 도형의 색은 불투명하므로 Bevy가 불투명 단계로 그립니다. 이 단계는 같은 메시와 재질의 개체를 한꺼번에 그리고,
//! 앞뒤는 깊이 버퍼(개체의 z)로 가립니다.
//! 개체의 몸통은 그림 파일의 그림이어서 이 곳의 모양과 재질을 쓰지 않고(`art`), 그림에 입히는 색만 `tint_color`가 정합니다.

use bevy::prelude::*;
use caravan_client_core::{ShownEffect, Tint};
use caravan_protocol::WireStructureKind;

use crate::config;

#[derive(Resource)]
pub struct Palette {
    /// 한 변이 1인 정사각형입니다. `Transform`의 크기로 늘려서 씁니다.
    pub square: Handle<Mesh>,
    /// 너비와 높이가 1이고 끝이 아래를 향한 삼각형입니다. 가운데가 원점입니다.
    pub triangle: Handle<Mesh>,

    /// 지면 메시의 꼭짓점 색이 그대로 보이게 하는 흰색 재질입니다.
    pub ground: Handle<ColorMaterial>,
    pub shadow: Handle<ColorMaterial>,
    /// 내 캐릭터 머리 위의 표시입니다.
    pub me_mark: Handle<ColorMaterial>,
    pub bar_back: Handle<ColorMaterial>,
    pub bar_player: Handle<ColorMaterial>,
    pub bar_monster: Handle<ColorMaterial>,
    pub bar_tower: Handle<ColorMaterial>,
    pub bar_site: Handle<ColorMaterial>,
    pub bar_node: Handle<ColorMaterial>,
}

/// 포탑의 색입니다. 범위의 원은 이 색을 옅게 해서 그리고, 임시 그림(`placeholder_art`)의 포탑도 이 색입니다. `match`가 모든 종류를 다룹니다.
pub fn tower_color(kind: WireStructureKind) -> Color {
    match kind {
        WireStructureKind::Watchtower => config::WATCHTOWER,
        WireStructureKind::SlowTower => config::SLOW_TOWER,
        WireStructureKind::StunTower => config::STUN_TOWER,
        WireStructureKind::HasteTower => config::HASTE_TOWER,
        WireStructureKind::SwiftTower => config::SWIFT_TOWER,
    }
}

/// 그림에 입히는 색입니다. 그림의 색을 그대로 쓰는 몬스터는 흰색이고, 흰색은 그림의 색에 곱해도 그림의 색이 그대로입니다.
/// `match`가 모든 색을 다루므로, 입히는 색을 추가하면 여기서 컴파일 오류가 납니다.
pub fn tint_color(tint: Tint) -> Color {
    match tint {
        Tint::None => Color::WHITE,
        Tint::Seat(seat) => config::SEATS[seat.index()],
        Tint::Away(seat) => config::SEATS[seat.index()].with_alpha(config::AWAY_ALPHA),
        Tint::Downed => config::DOWNED,
        Tint::Dead => config::DEAD,
        Tint::Effect(ShownEffect::Stun) => config::EFFECT_STUN,
        Tint::Effect(ShownEffect::Slow) => config::EFFECT_SLOW,
        Tint::Effect(ShownEffect::Bleed) => config::EFFECT_BLEED,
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
        shadow: paint(config::SHADOW),
        me_mark: paint(config::ME_MARK),
        bar_back: paint(config::BAR_BACK),
        bar_player: paint(config::BAR_PLAYER),
        bar_monster: paint(config::BAR_MONSTER),
        bar_tower: paint(config::BAR_TOWER),
        bar_site: paint(config::BAR_SITE),
        bar_node: paint(config::BAR_NODE),

        square: meshes.add(Rectangle::new(1.0, 1.0)),
        triangle: meshes.add(Triangle2d::new(
            Vec2::new(-0.5, 0.5),
            Vec2::new(0.0, -0.5),
            Vec2::new(0.5, 0.5),
        )),
    };
    commands.insert_resource(palette);
}
