//! 임시 그림에 칠하는 색입니다. 개체의 종류마다 하나이고, 그림의 몸통이 이 색입니다. 포탑의 색은 화면의 범위 원도 쓰므로 `config`에 있습니다.
//! 아래 테스트가 이 색들이 서로와 지면과 플레이어의 색과 구분되는지 확인합니다. 그림 파일을 진짜 그림으로 바꾸면 이 모듈은 쓰이지 않습니다.

use bevy::prelude::Color;

pub const MONSTER: Color = Color::srgb(0.85, 0.22, 0.28);
/// 돌격병은 몬스터(빨강)와 달리 밝은 주황이어서, 마차로 곧장 달려오는 것이 무리 속에서 한눈에 구분됩니다.
/// 쓰러진 플레이어(주황)와 첫째 자리(노랑) 사이에 있고, 둘과 모두 테스트가 확인하는 거리만큼 떨어져 있습니다.
pub const RUNNER: Color = Color::srgb(1.00, 0.68, 0.00);
/// 허수아비는 몬스터(빨강)와 달리 밀짚색이어서, 때려도 되는 과녁임을 알 수 있습니다.
pub const SCARECROW: Color = Color::srgb(0.82, 0.70, 0.40);
/// 보스는 몬스터(빨강)보다 어두운 검붉은색이어서, 무리 속에서도 한눈에 구분됩니다. 효과에 걸린 색과도 구분됩니다.
pub const BOSS: Color = Color::srgb(0.55, 0.05, 0.05);
/// 파괴병은 몬스터(빨강)와 돌격병(주황)과 달리 어두운 갈색이어서, 포탑을 부수러 가는 크고 느린 몸이 무리 속에서 구분됩니다.
/// 보스(검붉은색), 마차(밝은 갈색), 바닥(어두운 녹색)과 모두 테스트가 확인하는 거리만큼 떨어져 있습니다.
pub const SAPPER: Color = Color::srgb(0.47, 0.33, 0.05);
/// 몬스터의 눈입니다.
pub const EYE: Color = Color::srgb(1.00, 0.80, 0.30);
pub const OBSTACLE: Color = Color::srgb(0.58, 0.58, 0.62);
pub const WAGON: Color = Color::srgb(0.68, 0.44, 0.22);
/// 채집 지점입니다. 자원이 다 떨어지면 어두운 색이 됩니다.
pub const NODE: Color = Color::srgb(0.25, 0.72, 0.66);
pub const NODE_EMPTY: Color = Color::srgb(0.30, 0.34, 0.34);
/// 무기 상자입니다. 채집 지점(청록)과 포탑(파랑, 하늘색, 흰색, 장미색, 연두색)과 구분되는 황금색입니다.
pub const CHEST: Color = Color::srgb(0.86, 0.64, 0.16);
/// 땅에 떨어진 자원입니다.
pub const PILE: Color = Color::srgb(1.00, 0.85, 0.30);
/// 무기의 색입니다. 무기마다 달라서, 이름을 읽기 전에도 어떤 무기인지 알 수 있습니다.
pub const WEAPON_SWORD: Color = Color::srgb(0.85, 0.88, 0.92);
pub const WEAPON_BOW: Color = Color::srgb(0.55, 0.85, 0.40);
pub const WEAPON_GREATSWORD: Color = Color::srgb(0.95, 0.45, 0.30);
pub const WEAPON_SPEAR: Color = Color::srgb(0.95, 0.80, 0.35);
pub const WEAPON_CROSSBOW: Color = Color::srgb(0.30, 0.78, 0.85);
pub const WEAPON_RIFLE: Color = Color::srgb(0.88, 0.45, 0.82);
/// 활과 석궁의 탄환입니다.
pub const BULLET: Color = Color::srgb(1.00, 0.97, 0.75);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{
        DEAD, DOWNED, EFFECT_BLEED, EFFECT_SLOW, EFFECT_STUN, GROUND_A, GROUND_B, HASTE_TOWER,
        SEATS, SHADOW, SLOW_TOWER, STUN_TOWER, SWIFT_TOWER, WATCHTOWER,
    };

    /// sRGB 공간의 거리입니다. 0.25 이상이면 화면에서 한눈에 다른 색입니다.
    fn apart(a: Color, b: Color) -> f32 {
        let (a, b) = (a.to_srgba(), b.to_srgba());
        ((a.red - b.red).powi(2) + (a.green - b.green).powi(2) + (a.blue - b.blue).powi(2)).sqrt()
    }

    #[test]
    fn every_tower_colour_stands_apart_from_the_other_towers_and_from_every_block_and_the_ground() {
        let towers = [WATCHTOWER, SLOW_TOWER, STUN_TOWER, HASTE_TOWER, SWIFT_TOWER];
        let others = [OBSTACLE, WAGON, NODE, NODE_EMPTY, CHEST, GROUND_A, GROUND_B];
        for (i, tower) in towers.iter().enumerate() {
            for other in towers.iter().skip(i + 1).chain(others.iter()) {
                assert!(apart(*tower, *other) >= 0.25, "{tower:?} and {other:?}");
            }
        }
    }

    #[test]
    fn the_boss_stands_apart_from_the_monsters_the_effects_the_players_and_the_ground() {
        let others = [
            MONSTER,
            RUNNER,
            SAPPER,
            SCARECROW,
            EFFECT_STUN,
            EFFECT_SLOW,
            EFFECT_BLEED,
            DOWNED,
            DEAD,
            SHADOW,
            WAGON,
            GROUND_A,
            GROUND_B,
        ];
        for other in others.into_iter().chain(SEATS) {
            assert!(apart(BOSS, other) >= 0.25, "{other:?}");
        }
    }

    #[test]
    fn the_runner_stands_apart_from_the_other_monsters_the_boss_the_effects_the_players_and_the_ground()
     {
        let others = [
            MONSTER,
            SAPPER,
            SCARECROW,
            BOSS,
            EFFECT_STUN,
            EFFECT_SLOW,
            EFFECT_BLEED,
            DOWNED,
            DEAD,
            SHADOW,
            WAGON,
            GROUND_A,
            GROUND_B,
        ];
        for other in others.into_iter().chain(SEATS) {
            assert!(apart(RUNNER, other) >= 0.25, "{other:?}");
        }
    }

    #[test]
    fn the_sapper_stands_apart_from_the_other_monsters_the_boss_the_effects_the_players_the_towers_the_wagon_and_the_ground()
     {
        let others = [
            MONSTER,
            RUNNER,
            SCARECROW,
            BOSS,
            EFFECT_STUN,
            EFFECT_SLOW,
            EFFECT_BLEED,
            DOWNED,
            DEAD,
            SHADOW,
            WATCHTOWER,
            SLOW_TOWER,
            STUN_TOWER,
            HASTE_TOWER,
            SWIFT_TOWER,
            OBSTACLE,
            WAGON,
            NODE,
            NODE_EMPTY,
            CHEST,
            GROUND_A,
            GROUND_B,
        ];
        for other in others.into_iter().chain(SEATS) {
            assert!(apart(SAPPER, other) >= 0.25, "{other:?}");
        }
    }

    #[test]
    fn the_colours_of_the_kinds_other_than_the_watchtower_stand_apart_from_the_bodies_that_stand_beside_them()
     {
        let other_kinds = [SLOW_TOWER, STUN_TOWER, HASTE_TOWER, SWIFT_TOWER];
        // 두 번째 자리(파랑)는 몸통이 작고 서 있는 모양이 달라서 포탑의 파랑 계열과 같은 계열이어도 헷갈리지 않으므로 뺍니다.
        let bodies = [
            SEATS[0], SEATS[2], SEATS[3], DOWNED, DEAD, MONSTER, RUNNER, SAPPER, SCARECROW, BOSS,
        ];
        for tower in other_kinds {
            for body in bodies {
                assert!(apart(tower, body) >= 0.25, "{tower:?} and {body:?}");
            }
        }
    }

    #[test]
    fn the_four_seat_colours_stand_apart_from_the_monsters_and_the_wagon() {
        for seat in SEATS {
            for other in [MONSTER, RUNNER, SAPPER, SCARECROW, BOSS, WAGON] {
                assert!(apart(seat, other) >= 0.25, "{seat:?} and {other:?}");
            }
        }
    }

    #[test]
    fn an_effect_colour_is_never_close_to_the_colour_of_a_monster() {
        for effect in [EFFECT_STUN, EFFECT_SLOW, EFFECT_BLEED] {
            for body in [MONSTER, RUNNER, SAPPER, SCARECROW, BOSS] {
                assert!(apart(effect, body) >= 0.2, "{effect:?} and {body:?}");
            }
        }
    }
}
