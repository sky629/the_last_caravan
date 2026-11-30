//! 그림(스프라이트)으로 그리는 개체가 어떻게 보일지를 상태에서 정합니다. 그림 파일의 크기와 칸의 수는 Bevy 쪽(`sheets`)이 갖고,
//! 이 파일은 개체의 상태에서 정해지는 것만 가집니다. 서 있는지 걷는지, 어느 쪽을 보는지, 어떤 자세인지, 어떤 색을 입히는지입니다.
//!
//! - 걷는 그림: 개체의 위치가 바뀌는 동안 그림의 칸을 차례로 돌립니다(`Gait`, `walk_cell`).
//! - 방향: 그림은 오른쪽을 보고 그려져 있고, 화면에서 왼쪽을 보면 좌우로 뒤집습니다(`faces_left`).
//! - 색: 플레이어는 흰색 바탕의 그림에 자리의 색을 입히고, 쓰러졌거나 죽었으면 그 상태의 색을 입힙니다(`player_figure`).
//!   몬스터는 그림의 색 그대로이고, 효과에 걸렸으면 그림의 명암만 남긴 그림에 효과의 색을 입힙니다(`monster_tint`, `shaded`).

use caravan_protocol::WireLife;
use caravan_rules::Vec2;

use crate::interp::{MonsterView, ShownEffect};
use crate::iso;
use crate::seat::Seat;

/// 걷는 동안 그림의 칸이 바뀌는 간격(초)입니다.
pub const WALK_CELL_SECS: f64 = 0.18;

/// 위치가 마지막으로 바뀐 뒤 이 시간(초)까지는 걷는 것으로 봅니다. 프레임마다 보간한 위치가 한 번 같은 값이 되어도 서 있는 것으로 깜박이지 않게 합니다.
pub const WALK_HOLD_SECS: f64 = 0.12;

/// 화면에서 이 거리(픽셀)만큼 움직여야 위치가 바뀐 것으로 봅니다. 그림은 픽셀 단위로 놓이므로, 이보다 작은 움직임은 화면에 보이지 않습니다.
pub const WALK_MIN_PX: f32 = 1.0;

/// 바라보는 방향의 화면 가로 성분의 절댓값이 이 값(길이 1인 지면 방향 기준) 이하이면 방향을 바꾸지 않습니다. 정면이나 뒷면을 향할 때 좌우가 번갈아 뒤집히지 않게 합니다.
pub const FACING_DEAD_ZONE: f32 = 0.05;

/// 개체가 걷고 있는지를 위치의 변화로 알아냅니다. 서버는 걷는지를 알려 주지 않으므로, 화면에 그리는 위치가 바뀐 때를 기억합니다.
/// 위치는 마지막으로 바뀐 것으로 센 자리에서 화면으로 `WALK_MIN_PX` 넘게 벗어나야 바뀐 것으로 셉니다. 그래서 벽에 막힌 계산의 반올림이나
/// 픽셀보다 작게 남은 차이를 줄이는 움직임처럼 보이지 않는 움직임으로는 걷는 그림이 돌지 않고, 느리게 걸어도 보이는 만큼 움직이면 걷는 것으로 봅니다.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gait {
    /// 마지막으로 위치가 바뀐 것으로 센 발의 자리입니다.
    moved_from: Option<Vec2>,
    moved_at: Option<f64>,
}

impl Gait {
    /// 지금(`now`초) 개체의 발이 `foot`에 있을 때 걷고 있는지입니다. 처음 부르면 걷지 않는 것으로 봅니다.
    pub fn walking(&mut self, foot: Vec2, now: f64) -> bool {
        match self.moved_from {
            Some(from) if iso::ground_to_screen(foot - from).length() < WALK_MIN_PX => {}
            Some(_) => {
                self.moved_from = Some(foot);
                self.moved_at = Some(now);
            }
            None => self.moved_from = Some(foot),
        }
        self.moved_at.is_some_and(|at| now - at <= WALK_HOLD_SECS)
    }
}

/// `phase`마다 칸이 바뀌는 때를 어긋나게 하는 비율입니다. 황금비에서 1을 뺀 값이어서, 번호가 이어지거나 홀짝이 같은 개체끼리도 어긋남이 고르게 퍼집니다.
const PHASE_SPREAD: f64 = 0.618_033_988_749_895;

/// 걷는 동안 보일 그림의 칸입니다. 서 있으면 첫 칸이고, 걸으면 `WALK_CELL_SECS`마다 다음 칸으로 가서 마지막 칸 다음에 첫 칸으로 돌아옵니다.
/// `phase`는 개체마다 다른 수이고, 이 수에서 정한 만큼 시간을 어긋나게 해서 개체마다 칸이 바뀌는 때가 다릅니다.
/// 그래서 나란히 걷는 개체들이 같은 순간에 한꺼번에 칸을 바꾸지 않습니다. 칸이 하나뿐인 그림은 늘 첫 칸입니다.
pub fn walk_cell(cells: u32, walking: bool, secs: f64, phase: u32) -> u32 {
    if !walking || cells <= 1 {
        return 0;
    }
    let lag = (f64::from(phase) * PHASE_SPREAD).fract() * f64::from(cells);
    let step = (secs / WALK_CELL_SECS + lag).floor() as u64;
    (step % u64::from(cells)) as u32
}

/// 바라보는 방향(길이 1인 지면 방향)이 화면의 왼쪽이면 참입니다. 지면의 `x - y`가 화면의 가로 방향입니다.
/// 정면이나 뒷면에 가까우면 `was_left`(그 전에 그린 방향)를 그대로 돌려줍니다.
pub fn faces_left(facing: Vec2, was_left: bool) -> bool {
    let across = facing.x - facing.y;
    if across < -FACING_DEAD_ZONE {
        true
    } else if across > FACING_DEAD_ZONE {
        false
    } else {
        was_left
    }
}

/// 플레이어 그림의 자세입니다. 그림 파일의 행 하나가 자세 하나입니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Posture {
    Upright,
    Downed,
    Dead,
}

/// 그림에 입히는 색입니다. 그림의 색을 그대로 쓰면 `None`입니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    None,
    /// 산 플레이어의 자리의 색입니다.
    Seat(Seat),
    /// 자리를 비운 플레이어의 자리의 색입니다. 같은 색을 투명하게 입힙니다.
    Away(Seat),
    Downed,
    Dead,
    /// 몬스터가 걸린 효과의 색입니다. 그림의 명암만 남긴 그림에 입힙니다.
    Effect(ShownEffect),
}

/// 플레이어의 자세와 입힐 색입니다. 산 플레이어는 자리의 색이고(`away`이면 투명하게),
/// 쓰러졌거나 죽은 플레이어는 자리를 비웠어도 그 상태의 색이 먼저입니다.
pub fn player_figure(life: &WireLife, seat: Seat, away: bool) -> (Posture, Tint) {
    match life {
        WireLife::Alive { .. } if away => (Posture::Upright, Tint::Away(seat)),
        WireLife::Alive { .. } => (Posture::Upright, Tint::Seat(seat)),
        WireLife::Downed { .. } => (Posture::Downed, Tint::Downed),
        WireLife::Dead => (Posture::Dead, Tint::Dead),
    }
}

/// 몬스터에게 입힐 색입니다. 효과에 걸리지 않았으면 그림의 색 그대로입니다.
pub fn monster_tint(monster: &MonsterView) -> Tint {
    monster.shown_effect().map_or(Tint::None, Tint::Effect)
}

/// 효과에 걸린 몬스터에게 입힐 그림을 만듭니다. `rgba`는 색이 있는 그림의 점(빨강, 초록, 파랑, 투명도의 순서로 점마다 네 바이트)이고,
/// 돌려주는 것은 투명도는 그대로이고 색은 밝기만 남긴 회색의 점입니다. 그림에서 가장 많이 쓰인 색(몸통)이 흰색이 되고, 그보다 어두운 점(테두리)은 그만큼 어두운 회색이 되고,
/// 몸통보다 밝은 점은 흰색이 됩니다. 이 그림에 효과의 색을 곱하면 몸통은 효과의 색이고 테두리는 어두운 효과의 색입니다.
pub fn shaded(rgba: &[u8]) -> Vec<u8> {
    let body = body_brightness(rgba);
    let (pixels, _) = rgba.as_chunks::<4>();
    pixels
        .iter()
        .flat_map(|pixel| {
            let alpha = pixel[3];
            let gray = if alpha == 0 || body <= 0.0 {
                255
            } else {
                (brightness(pixel) / body * 255.0).round().clamp(0.0, 255.0) as u8
            };
            [gray, gray, gray, alpha]
        })
        .collect()
}

/// 점의 밝기입니다. 사람의 눈이 초록을 가장 밝게 보는 비율로 섞습니다.
fn brightness(pixel: &[u8]) -> f32 {
    0.299 * f32::from(pixel[0]) + 0.587 * f32::from(pixel[1]) + 0.114 * f32::from(pixel[2])
}

/// 그림에서 가장 많이 쓰인 색의 밝기입니다. 개수가 같으면 색의 값이 큰 쪽입니다. 불투명한 점이 없으면 0입니다.
fn body_brightness(rgba: &[u8]) -> f32 {
    let mut counts: std::collections::BTreeMap<[u8; 3], usize> = std::collections::BTreeMap::new();
    for pixel in rgba
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[3] >= 128)
    {
        *counts.entry([pixel[0], pixel[1], pixel[2]]).or_default() += 1;
    }
    counts
        .into_iter()
        .max_by_key(|(color, count)| (*count, *color))
        .map_or(0.0, |([r, g, b], _)| brightness(&[r, g, b, 255]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use caravan_protocol::{WireBuffs, WireMonsterEffects, WireMonsterKind};

    fn at(x: f32, y: f32) -> Vec2 {
        Vec2::new(x, y)
    }

    #[test]
    fn a_thing_that_never_moved_is_never_walking() {
        let mut gait = Gait::default();
        for second in 0..5 {
            assert!(!gait.walking(at(3.0, 4.0), f64::from(second)));
        }
    }

    #[test]
    fn a_thing_is_walking_while_its_position_changes_and_for_a_moment_after() {
        let mut gait = Gait::default();
        assert!(
            !gait.walking(at(3.0, 4.0), 0.0),
            "the first look has nothing to compare"
        );
        assert!(gait.walking(at(3.1, 4.0), 0.05), "it moved");
        assert!(
            gait.walking(at(3.1, 4.0), 0.05 + WALK_HOLD_SECS),
            "the position repeats once"
        );
        assert!(
            !gait.walking(at(3.1, 4.0), 0.05 + WALK_HOLD_SECS + 0.01),
            "it stopped for longer than the hold"
        );
        assert!(gait.walking(at(3.2, 4.0), 1.0), "and it walks again");
    }

    /// 벽에 막힌 계산의 반올림처럼 보이지 않게 흔들리는 개체는 서 있고, 느리게 움직이는 개체는 화면에서 1픽셀을 움직일 때마다 걷는 것으로 보입니다.
    #[test]
    fn a_shift_too_small_to_see_is_not_walking_and_a_slow_drift_walks_once_it_shows() {
        let mut gait = Gait::default();
        gait.walking(at(3.0, 4.0), 0.0);
        for frame in 1..120 {
            let wobble = if frame % 2 == 0 { 1e-6 } else { -1e-6 };
            let now = f64::from(frame) / 60.0;
            assert!(
                !gait.walking(at(3.0 + wobble, 4.0 - wobble), now),
                "frame {frame}"
            );
        }
        // 화면의 세로 방향(지면의 북동쪽)으로 초당 0.8타일씩 움직이면 1초에 약 13.6픽셀입니다. 1픽셀을 움직이는 데 0.12초보다 짧게 걸립니다.
        let mut walked = 0;
        for frame in 120..240 {
            let moved =
                0.8 * (f64::from(frame) - 119.0) as f32 / 60.0 * std::f32::consts::FRAC_1_SQRT_2;
            if gait.walking(at(3.0 + moved, 4.0 + moved), f64::from(frame) / 60.0) {
                walked += 1;
            }
        }
        assert!(
            walked > 110,
            "the slow drift walks in {walked} of 120 frames"
        );
    }

    #[test]
    fn a_standing_thing_shows_the_first_cell_and_a_walking_thing_goes_through_all_of_them() {
        assert_eq!(walk_cell(2, false, 0.5, 0), 0);
        let shown: Vec<u32> = (0..6)
            .map(|step| walk_cell(2, true, f64::from(step) * WALK_CELL_SECS + 0.01, 0))
            .collect();
        assert_eq!(shown, [0, 1, 0, 1, 0, 1]);
        let four: Vec<u32> = (0..5)
            .map(|step| walk_cell(4, true, f64::from(step) * WALK_CELL_SECS + 0.01, 0))
            .collect();
        assert_eq!(four, [0, 1, 2, 3, 0]);
    }

    #[test]
    fn a_picture_with_one_cell_never_changes_while_walking() {
        for secs in [0.0, 0.2, 1.0, 17.3] {
            assert_eq!(walk_cell(1, true, secs, 5), 0);
            assert_eq!(walk_cell(0, true, secs, 5), 0);
        }
    }

    /// `phase`인 개체가 4초 동안 0.01초마다 칸을 볼 때, 바로 앞에 본 칸과 달라진 것이 몇 번째로 본 것인지의 목록입니다.
    fn changes_of(cells: u32, phase: u32) -> Vec<usize> {
        let shown: Vec<u32> = (0..400)
            .map(|look| walk_cell(cells, true, f64::from(look) * 0.01, phase))
            .collect();
        (1..shown.len())
            .filter(|look| shown[*look] != shown[look - 1])
            .collect()
    }

    #[test]
    fn two_things_whose_numbers_differ_by_one_or_two_change_their_cell_at_different_moments_when_they_walk_together()
     {
        for (first, second) in [(1, 2), (1, 3), (2, 4), (3, 5), (0, 2)] {
            let first_changes = changes_of(2, first);
            let second_changes = changes_of(2, second);
            assert!(!first_changes.is_empty());
            assert!(
                first_changes
                    .iter()
                    .all(|look| !second_changes.contains(look)),
                "{first} and {second} changed their cell at the same moment"
            );
        }
    }

    #[test]
    fn a_crowd_that_walks_together_never_changes_its_cell_all_at_once_and_is_never_all_on_one_cell()
    {
        const CROWD: u32 = 40;
        let mut changing = [0_u32; 400];
        for phase in 1..=CROWD {
            for look in changes_of(2, phase) {
                changing[look] += 1;
            }
        }
        let most = changing.into_iter().max().unwrap();
        assert!(
            most <= CROWD / 8,
            "{most} of {CROWD} changed their cell at one look"
        );

        for look in 0..400 {
            let secs = f64::from(look) * 0.01;
            let on_the_second = (1..=CROWD)
                .filter(|phase| walk_cell(2, true, secs, *phase) == 1)
                .count();
            assert!(
                (1..CROWD as usize).contains(&on_the_second),
                "{on_the_second} of {CROWD} are on the second cell at {secs}"
            );
        }
    }

    #[test]
    fn a_thing_looks_left_when_it_faces_the_left_of_the_screen_and_right_otherwise() {
        // 지면의 +x는 화면의 오른쪽 위이고 +y는 왼쪽 위입니다.
        assert!(!faces_left(at(1.0, 0.0), true));
        assert!(faces_left(at(0.0, 1.0), false));
        assert!(faces_left(at(-1.0, 0.0), false), "west is down-left");
        assert!(!faces_left(at(0.0, -1.0), true), "south is down-right");
    }

    #[test]
    fn a_thing_facing_straight_up_or_down_the_screen_keeps_the_side_it_had() {
        let diagonal = std::f32::consts::FRAC_1_SQRT_2;
        let straight_down = at(-diagonal, -diagonal);
        let straight_up = at(diagonal, diagonal);
        for facing in [straight_down, straight_up] {
            assert!(faces_left(facing, true));
            assert!(!faces_left(facing, false));
        }
    }

    fn alive() -> WireLife {
        WireLife::Alive {
            hp: 10,
            max_hp: 10,
            carried: 0,
            stamina_points: 16_000,
            interaction: None,
            build_refusal: None,
            buffs: WireBuffs::NONE,
        }
    }

    #[test]
    fn an_alive_player_wears_the_colour_of_the_seat_and_goes_see_through_when_away() {
        let seat = Seat::of(2);
        assert_eq!(
            player_figure(&alive(), seat, false),
            (Posture::Upright, Tint::Seat(seat))
        );
        assert_eq!(
            player_figure(&alive(), seat, true),
            (Posture::Upright, Tint::Away(seat))
        );
    }

    #[test]
    fn a_downed_or_dead_player_lies_down_in_the_colour_of_the_state_even_when_away() {
        let seat = Seat::of(3);
        let downed = WireLife::Downed {
            bleed_secs_left: 20.0,
            revive_progress: None,
        };
        for away in [false, true] {
            assert_eq!(
                player_figure(&downed, seat, away),
                (Posture::Downed, Tint::Downed)
            );
            assert_eq!(
                player_figure(&WireLife::Dead, seat, away),
                (Posture::Dead, Tint::Dead)
            );
        }
    }

    fn monster(effects: WireMonsterEffects) -> MonsterView {
        MonsterView {
            id: 1,
            kind: WireMonsterKind::Grunt,
            effects,
            pos: at(1.0, 1.0),
            facing: at(1.0, 0.0),
            hp: 10,
        }
    }

    #[test]
    fn a_monster_keeps_its_own_colours_until_an_effect_takes_hold_and_the_first_effect_wins() {
        let none = WireMonsterEffects::NONE;
        assert_eq!(monster_tint(&monster(none)), Tint::None);
        let all = WireMonsterEffects {
            stunned: true,
            slowed: true,
            bleeding: true,
        };
        assert_eq!(monster_tint(&monster(all)), Tint::Effect(ShownEffect::Stun));
        let slow_and_bleed = WireMonsterEffects {
            stunned: false,
            slowed: true,
            bleeding: true,
        };
        assert_eq!(
            monster_tint(&monster(slow_and_bleed)),
            Tint::Effect(ShownEffect::Slow)
        );
    }

    fn pixels(colors: &[[u8; 4]]) -> Vec<u8> {
        colors.iter().flatten().copied().collect()
    }

    #[test]
    fn the_body_colour_turns_white_the_outline_a_darker_grey_and_the_empty_stays_empty() {
        let body = [200, 40, 50, 255];
        let outline = [100, 20, 25, 255];
        let nothing = [0, 0, 0, 0];
        let shaded = shaded(&pixels(&[body, body, body, outline, nothing]));
        assert_eq!(&shaded[0..4], &[255, 255, 255, 255], "the body");
        assert_eq!(
            &shaded[12..16],
            &[128, 128, 128, 255],
            "half as bright as the body"
        );
        assert_eq!(shaded[19], 0, "the empty stays empty");
    }

    #[test]
    fn a_point_brighter_than_the_body_is_white_and_the_alpha_of_every_point_is_kept() {
        let body = [100, 100, 100, 255];
        let light = [250, 250, 250, 255];
        let faint = [100, 100, 100, 77];
        let shaded = shaded(&pixels(&[body, body, light, faint]));
        assert_eq!(&shaded[8..12], &[255, 255, 255, 255]);
        assert_eq!(shaded[15], 77);
    }

    #[test]
    fn the_most_used_colour_is_the_body_even_when_a_brighter_colour_is_next_to_it() {
        let body = [60, 60, 60, 255];
        let spot = [240, 240, 240, 255];
        let shaded = shaded(&pixels(&[spot, body, body, body]));
        assert_eq!(&shaded[0..4], &[255, 255, 255, 255]);
        assert_eq!(&shaded[4..8], &[255, 255, 255, 255]);
    }

    #[test]
    fn a_picture_with_no_solid_point_stays_empty_and_a_black_body_does_not_divide_by_zero() {
        assert_eq!(
            shaded(&pixels(&[[0, 0, 0, 0]; 3])),
            pixels(&[[255, 255, 255, 0]; 3])
        );
        let black = shaded(&pixels(&[[0, 0, 0, 255]; 2]));
        assert_eq!(black, pixels(&[[255, 255, 255, 255]; 2]));
    }
}
