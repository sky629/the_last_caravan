//! 한 플레이어의 이동 계산(`motion::advance`)을 확인합니다. 서버가 한 Tick을 진행하기 전의 `Player::motion()`에서 같은 입력으로 `advance`를 부른 값이
//! 서버가 그 Tick을 진행한 뒤의 `Player::motion()`과 비트까지 같아야 합니다. 이 성질이 있으면 `Sim` 없이 `Motion`과 타일 지도와 수치만으로 서버의 이동을 이어서 계산할 수 있습니다.
//!
//! 서버만 아는 일(밀려나기 시작함, 하던 일이 시작되거나 끝남, 버프가 시작되거나 끝남, 새로 막힌 타일)이 일어나는 Tick은 견주지 않습니다.
//! 그런 일은 다음 Tick의 `Player::motion()`에 나타나므로, 그 값에서 다시 시작해서 견줍니다.

use super::charge::{charge_field, winding_toward};
use super::support::{Scenario, chest_tuning};
use crate::ids::PlayerId;
use crate::input::{AimDir, MoveDir, PlayerInput, PlayerInputs};
use crate::kind::WeaponKind;
use crate::math::{Rect, Vec2};
use crate::motion::{
    Condition, Motion, MotionParts, MotionTuning, Work, advance, slide, slide_steps,
};
use crate::player::Interaction;
use crate::tuning::{Buff, Tuning};
use crate::world::{Tile, TileMap};

/// `f32`의 `Debug` 출력은 값마다 다르고 `-0.0`과 `0.0`도 구별합니다. 두 값이 비트까지 같은지 견주는 데 씁니다.
fn exact(motion: &Motion) -> String {
    format!("{motion:?}")
}

/// 서버가 입력으로 한 Tick을 진행했을 때의 `Player::motion()`과, 진행하기 전의 `Player::motion()`에서 `advance`를 한 번 부른 값이 비트까지 같은지 확인합니다.
/// `input`이 `None`이면 서버의 입력 목록에 그 플레이어가 없는 Tick입니다. 이 Tick에서 `advance`가 아무것도 누르지 않은 입력으로 계산한 값과 같아야 합니다.
/// 서버가 진행한 뒤의 `Player::motion()`을 돌려줍니다.
fn walks_like_the_server(s: &mut Scenario, id: PlayerId, input: Option<PlayerInput>) -> Motion {
    let motion_tuning = s.sim.tuning().motion();
    let mut replayed = s.player(id).motion();
    advance(
        &mut replayed,
        &input.unwrap_or_default(),
        s.sim.tiles(),
        &motion_tuning,
    );
    let inputs = input.map_or_else(PlayerInputs::new, |input| PlayerInputs::from([(id, input)]));
    s.sim.step(&inputs);
    let server = s.player(id).motion();
    assert_eq!(exact(&replayed), exact(&server), "input {input:?}");
    server
}

fn walking(x: f32, y: f32) -> PlayerInput {
    PlayerInput {
        move_dir: MoveDir::new(x, y),
        aim: AimDir::new(x, y),
        ..PlayerInput::default()
    }
}

fn sprinting(x: f32, y: f32) -> PlayerInput {
    PlayerInput {
        sprint: true,
        ..walking(x, y)
    }
}

fn position(s: &Scenario, id: PlayerId) -> Vec2 {
    s.player(id).pos
}

/// 입력을 `ticks` Tick 누릅니다. 매 Tick 서버와 견주고, 마지막 Tick에 이동한 거리를 돌려줍니다.
fn hold_and_compare(s: &mut Scenario, id: PlayerId, input: PlayerInput, ticks: u32) -> f32 {
    let mut last_step = 0.0;
    for _ in 0..ticks {
        let before = position(s, id);
        walks_like_the_server(s, id, Some(input));
        last_step = position(s, id).distance(before);
    }
    last_step
}

/// 결정적인 난수입니다. 시험이 같은 입력의 열을 되풀이해서 만듭니다.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }

    /// -1 이상 1 이하입니다.
    fn signed(&mut self) -> f32 {
        (self.next() % 20_001) as f32 / 10_000.0 - 1.0
    }
}

#[test]
fn walking_straight_diagonally_and_with_a_short_direction_is_the_servers_walk() {
    let mut s = Scenario::open_field();
    let id = s.player_at(10.0, 10.0);

    let east = hold_and_compare(&mut s, id, walking(1.0, 0.0), 10);
    assert!(
        (east - 0.2).abs() < 1e-5,
        "one walking step is 0.2 tiles: {east}"
    );
    let diagonal = hold_and_compare(&mut s, id, walking(1.0, 1.0), 10);
    assert!(
        (diagonal - 0.2).abs() < 1e-5,
        "a diagonal is no faster: {diagonal}"
    );
    let short = hold_and_compare(&mut s, id, walking(0.3, 0.4), 10);
    assert!(
        (short - 0.1).abs() < 1e-5,
        "half of the direction, half the step: {short}"
    );
    let stopped_at = position(&s, id);
    hold_and_compare(&mut s, id, PlayerInput::default(), 5);
    assert_eq!(position(&s, id), stopped_at, "no direction, no step");
}

#[test]
fn the_facing_follows_the_aim_and_stays_when_there_is_none() {
    let mut s = Scenario::open_field();
    let id = s.player_at(10.0, 10.0);

    let aimed = walks_like_the_server(&mut s, id, Some(walking(0.0, 1.0)));
    assert_eq!(aimed.facing, Vec2::new(0.0, 1.0));
    let kept = walks_like_the_server(
        &mut s,
        id,
        Some(PlayerInput {
            move_dir: MoveDir::new(1.0, 0.0),
            ..PlayerInput::default()
        }),
    );
    assert_eq!(kept.facing, Vec2::new(0.0, 1.0), "no aim keeps the facing");
}

#[test]
fn the_edge_of_the_map_stops_the_walk_where_the_server_stops_it() {
    let mut s = Scenario::open_field();
    let id = s.player_at(18.0, 2.0);

    hold_and_compare(&mut s, id, sprinting(1.0, -1.0), 30);
    let radius = s.sim.tuning().player.radius;
    let at = position(&s, id);
    assert_eq!(at.x, 20.0 - radius, "the east edge");
    assert_eq!(at.y, radius, "the south edge");
    hold_and_compare(&mut s, id, walking(-1.0, 0.0), 5);
    hold_and_compare(&mut s, id, sprinting(1.0, 0.0), 5);
}

#[test]
fn sprinting_spends_the_gauge_and_resting_refills_it_as_the_server_does() {
    let mut s = Scenario::with_tuning(|t| t.map.width = 60.0);
    let id = s.player_at(1.0, 5.0);

    let first = hold_and_compare(&mut s, id, sprinting(1.0, 0.0), 1);
    assert!(
        (first - 0.32).abs() < 1e-5,
        "a sprint step is 0.32 tiles: {first}"
    );
    let gauge = s.sim.tuning().ticks(s.sim.tuning().sprint.sprint_secs);
    let last = hold_and_compare(&mut s, id, sprinting(1.0, 0.0), gauge - 1);
    assert!((last - 0.32).abs() < 1e-5, "the last sprint step: {last}");
    let empty = hold_and_compare(&mut s, id, sprinting(1.0, 0.0), 1);
    assert!((empty - 0.2).abs() < 1e-5, "an empty gauge walks: {empty}");
    // 키를 누른 채 서 있으면 게이지가 줄지도 차지도 않고, 키를 떼면 Tick마다 80점이 찹니다.
    hold_and_compare(&mut s, id, sprinting(0.0, 0.0), 10);
    hold_and_compare(&mut s, id, walking(1.0, 0.0), 2);
    // 160점은 한 Tick을 달리는 비용(200점)에 모자라서 걷고, 키를 누르고 있는 동안에는 차지 않습니다.
    let short = hold_and_compare(&mut s, id, sprinting(1.0, 0.0), 1);
    assert!((short - 0.2).abs() < 1e-5, "not enough points yet: {short}");
    // 키를 한 Tick 떼면 240점이 되어 한 Tick을 달릴 수 있습니다.
    hold_and_compare(&mut s, id, walking(1.0, 0.0), 1);
    let rested = hold_and_compare(&mut s, id, sprinting(1.0, 0.0), 1);
    assert!(
        (rested - 0.32).abs() < 1e-5,
        "one sprint tick is paid again: {rested}"
    );
    // 서버의 입력 목록에 없는 Tick은 아무것도 누르지 않은 것입니다.
    for _ in 0..40 {
        walks_like_the_server(&mut s, id, None);
    }
    hold_and_compare(&mut s, id, sprinting(-1.0, 0.0), 50);
}

#[test]
fn a_crawling_player_moves_at_the_crawl_speed_without_the_sprint_or_the_buff() {
    let mut s = Scenario::open_field();
    let id = s.player_at(10.0, 10.0);
    // 모두 쓰러지면 원정이 끝나고 세계가 멈추므로, 살아 있는 플레이어를 하나 둡니다.
    s.player_at(2.0, 2.0);
    s.knock_down(id);
    s.grant(id, Buff::Swift { secs: 100.0 });
    assert_eq!(s.player(id).motion().condition, Condition::Downed);

    let step = hold_and_compare(&mut s, id, sprinting(1.0, 1.0), 30);
    let crawl = s.sim.tuning().player.crawl_speed * s.sim.tuning().dt();
    assert!((step - crawl).abs() < 1e-5, "{step} against {crawl}");
}

#[test]
fn a_dead_player_turns_but_does_not_move() {
    let mut s = Scenario::open_field();
    let id = s.player_at(10.0, 10.0);
    s.player_at(2.0, 2.0);
    s.kill(id);

    let turned = walks_like_the_server(&mut s, id, Some(sprinting(0.0, -1.0)));
    assert_eq!(turned.facing, Vec2::new(0.0, -1.0));
    assert_eq!(turned.pos, Vec2::new(10.0, 10.0));
    assert_eq!(turned.condition, Condition::Dead);
}

#[test]
fn the_speed_buff_multiplies_walking_and_sprinting() {
    let mut s = Scenario::with_tuning(|t| t.map.width = 60.0);
    let id = s.player_at(1.0, 5.0);
    s.grant(id, Buff::Swift { secs: 100.0 });
    let Condition::Alive { swift, .. } = s.player(id).motion().condition else {
        panic!("the player is alive");
    };
    assert!(swift, "the buff is on the motion");

    let walk = hold_and_compare(&mut s, id, walking(1.0, 0.0), 5);
    assert!((walk - 0.2 * 1.3).abs() < 1e-4, "{walk}");
    let run = hold_and_compare(&mut s, id, sprinting(1.0, 0.0), 5);
    assert!((run - 0.32 * 1.3).abs() < 1e-4, "{run}");
    hold_and_compare(&mut s, id, sprinting(0.6, 0.8), 100);
}

#[test]
fn a_player_who_works_stays_and_the_gauge_neither_spends_nor_fills_while_the_sprint_key_is_held() {
    let mut s = Scenario::with_tuning(|t| t.map.nodes = vec![Tile::new(2, 2)]);
    let id = s.player_at(3.5, 2.5);
    let t = s.sim.tuning().clone();
    let working = PlayerInput {
        interact: true,
        ..sprinting(1.0, 0.0)
    };
    // 채집이 시작되는 Tick은 서버만 압니다. 시작된 뒤부터 견줍니다.
    s.sim.step(&PlayerInputs::from([(id, working)]));
    s.sim.step(&PlayerInputs::from([(id, working)]));
    assert!(matches!(
        s.player(id).interaction(),
        Some(Interaction::Gathering { .. })
    ));
    let Condition::Alive { work, .. } = s.player(id).motion().condition else {
        panic!("the player is alive");
    };
    assert_eq!(work, Work::Busy);

    let at = position(&s, id);
    hold_and_compare(&mut s, id, working, 30);
    assert_eq!(position(&s, id), at, "a gatherer stays where it works");
    assert_eq!(
        s.player(id).stamina_percent(&t),
        100,
        "a busy player does not sprint, so the full gauge is not spent"
    );
    s.drain_stamina(id);
    hold_and_compare(&mut s, id, working, 30);
    assert_eq!(
        s.player(id).stamina_percent(&t),
        0,
        "the key is held, the gauge waits"
    );
    let resting = PlayerInput {
        sprint: false,
        ..working
    };
    hold_and_compare(&mut s, id, resting, 30);
    assert_eq!(position(&s, id), at);
    assert!(
        s.player(id).stamina_percent(&t) > 0,
        "the key is up, the gauge fills"
    );
}

/// 서버가 밀려나기 시작한 Tick의 `Player::motion()`에서 시작해서 같은 입력으로 계산하면 서버가 이어서 걷는 길과 같습니다. 밀려남이 끝나고 조작이 다시 듣는 Tick까지 견줍니다.
/// 밀려나기 전의 상태에서 이어 계산한 값은 서버와 크게 다릅니다. 밀려남은 서버만 아는 일이기 때문입니다.
#[test]
fn a_knock_replays_from_the_tick_it_began_and_not_from_before_it() {
    let mut s = charge_field(|_| {});
    let id = winding_toward(&mut s, (3.0, 10.0), (7.0, 10.0));
    let motion_tuning = s.sim.tuning().motion();
    let east = walking(1.0, 0.0);
    let mut before_the_hit = s.player(id).motion();
    let mut from_the_hit = None;
    for _ in 0..400 {
        s.sim.step(&PlayerInputs::new());
        let player = s.player(id);
        if matches!(player.interaction(), Some(Interaction::Knocked { .. })) {
            from_the_hit = Some(player.motion());
            break;
        }
        before_the_hit = player.motion();
    }
    let mut replayed = from_the_hit.expect("the charge hits the player");
    assert!(matches!(
        replayed.condition,
        Condition::Alive {
            work: Work::Knocked { .. },
            ..
        }
    ));
    let mut missed = before_the_hit;

    let mut released = false;
    for _ in 0..12 {
        advance(&mut replayed, &east, s.sim.tiles(), &motion_tuning);
        advance(&mut missed, &east, s.sim.tiles(), &motion_tuning);
        s.sim.step(&PlayerInputs::from([(id, east)]));
        assert_eq!(exact(&replayed), exact(&s.player(id).motion()));
        released |= matches!(
            replayed.condition,
            Condition::Alive {
                work: Work::Free,
                ..
            }
        );
    }
    assert!(released, "the knock ended inside the replay");
    assert!(
        missed.pos.distance(replayed.pos) > 1.5,
        "a replay that did not know of the knock is {:?}, but the server is {:?}",
        missed.pos,
        replayed.pos
    );
}

/// 마지막 걸음을 마친 밀려남(`ticks_left`가 0)은 다음 Tick의 처음에 버려지고, 그 Tick에 조작이 듣습니다.
#[test]
fn a_knock_with_no_steps_left_ends_at_the_start_of_the_next_tick() {
    let s = Scenario::open_field();
    let motion_tuning = s.sim.tuning().motion();
    let mut motion = Motion {
        pos: Vec2::new(10.0, 10.0),
        facing: Vec2::new(1.0, 0.0),
        condition: Condition::Alive {
            stamina: crate::stamina::Stamina::full(&motion_tuning),
            work: Work::Knocked {
                step: Vec2::new(0.5, 0.0),
                ticks_left: 0,
            },
            swift: false,
        },
    };

    advance(
        &mut motion,
        &walking(0.0, 1.0),
        s.sim.tiles(),
        &motion_tuning,
    );

    assert!(
        (motion.pos.y - 10.2).abs() < 1e-5,
        "the player walked: {motion:?}"
    );
    assert_eq!(
        motion.pos.x, 10.0,
        "the last knock step was not taken again"
    );
    let Condition::Alive { work, .. } = motion.condition else {
        panic!("alive");
    };
    assert_eq!(work, Work::Free);
}

/// 막힌 타일의 모서리 둘레를 돌면서 무작위로 흔들리게 걷고 달립니다. 벽과 모서리에 걸려 막힌 곳이 없는 지도에서 걸었을 때와 다른 자리로 가는 Tick이 많아야 이 시험이 벽을 확인한 것입니다.
#[test]
fn walls_and_corners_slide_the_player_as_the_server_does() {
    let mut s = Scenario::with_tuning(|t| {
        t.map.obstacles = vec![
            Rect::new(12.0, 6.0, 16.0, 10.0),
            Rect::new(3.0, 14.0, 4.0, 18.0),
        ];
    });
    let t = s.sim.tuning().clone();
    let open = TileMap::observed(
        (t.map.width as u16, t.map.height as u16),
        &[],
        t.map.wagon,
        &[],
        &[],
        &[],
    );
    let motion_tuning = t.motion();
    let id = s.player_at(11.2, 8.0);
    let corners = [
        Vec2::new(11.6, 5.6),
        Vec2::new(16.4, 5.6),
        Vec2::new(16.4, 10.4),
        Vec2::new(11.6, 10.4),
    ];
    let mut rng = Lcg(7);
    let mut slid = 0;
    for tick in 0..800 {
        let target = corners[tick / 25 % corners.len()];
        let toward = target - position(&s, id);
        let input = PlayerInput {
            sprint: rng.next().is_multiple_of(2),
            ..walking(toward.x + rng.signed() * 3.0, toward.y + rng.signed() * 3.0)
        };
        let mut unobstructed = s.player(id).motion();
        advance(&mut unobstructed, &input, &open, &motion_tuning);
        let server = walks_like_the_server(&mut s, id, Some(input));
        if exact(&server) != exact(&unobstructed) {
            slid += 1;
        }
    }
    assert!(
        slid >= 100,
        "the walls changed the walk in only {slid} of 800 ticks"
    );
}

/// 걸음이 반지름을 넘는 Tick은 같은 길이의 걸음으로 나뉩니다. 얇은 벽도 건너뛰지 않습니다.
#[test]
fn a_move_longer_than_the_radius_does_not_skip_a_thin_wall() {
    let s = Scenario::with_tuning(|t| t.map.obstacles = vec![Rect::new(12.0, 1.0, 13.0, 20.0)]);
    let t = s.sim.tuning().motion();
    let radius = t.parts().radius;

    let stopped = slide(
        Vec2::new(10.0, 10.0),
        Vec2::new(5.0, 0.0),
        s.sim.tiles(),
        &t,
    );
    assert!((stopped.x - (12.0 - radius)).abs() < 1e-5, "{stopped:?}");
    let around = slide(
        Vec2::new(11.0, 10.0),
        Vec2::new(2.0, 3.0),
        s.sim.tiles(),
        &t,
    );
    assert!(
        around.x <= 12.0 - radius + 1e-5,
        "the wall holds: {around:?}"
    );
    assert!(
        around.y > 10.0,
        "and the player slides along it: {around:?}"
    );
}

#[test]
fn the_map_built_from_what_is_in_the_snapshots_is_the_servers_map() {
    let mut s = Scenario::with_tuning(|t| {
        chest_tuning(t, WeaponKind::Sword, 0);
        t.map.nodes = vec![Tile::new(6, 6)];
        t.map.obstacles = vec![Rect::new(8.0, 8.0, 10.0, 9.0)];
    });
    s.tower_at(12, 4);
    s.tower_at(13, 4);
    let t = s.sim.tuning();
    let nodes: Vec<_> = s.sim.nodes().map(|node| (node.id, node.tile)).collect();
    let towers: Vec<_> = s.sim.towers().map(|tower| (tower.id, tower.tile)).collect();
    let chests: Vec<_> = s.sim.chests().map(|chest| (chest.id, chest.tile)).collect();
    assert!(!nodes.is_empty() && towers.len() == 2 && !chests.is_empty());

    let observed = TileMap::observed(
        (t.map.width as u16, t.map.height as u16),
        &t.map.obstacles,
        t.map.wagon,
        &nodes,
        &towers,
        &chests,
    );

    assert_eq!(&observed, s.sim.tiles());
}

fn default_parts() -> MotionParts {
    Tuning::default().motion().parts()
}

#[test]
fn the_motion_tuning_of_the_default_tuning_is_valid_and_carries_its_numbers() {
    let t = Tuning::default();
    let parts = default_parts();
    assert_eq!(MotionTuning::new(parts), Ok(t.motion()));
    assert_eq!(parts.tick_hz, t.tick_hz);
    assert_eq!(parts.radius, t.player.radius);
    assert_eq!(parts.walk_speed, t.player.speed);
    assert_eq!(parts.crawl_speed, t.player.crawl_speed);
    assert_eq!(parts.sprint_multiplier, t.sprint.speed_multiplier);
    assert_eq!(parts.swift_multiplier, t.effects.swift_speed_factor);
    assert_eq!(parts.sprint_ticks, t.ticks(t.sprint.sprint_secs));
    assert_eq!(parts.refill_ticks, t.ticks(t.sprint.refill_secs));
}

#[test]
fn a_motion_tuning_that_breaks_the_premises_of_the_walk_is_refused() {
    let parts = default_parts();
    let cases: [(&str, MotionParts); 15] = [
        (
            "tick_hz",
            MotionParts {
                tick_hz: 0,
                ..parts
            },
        ),
        (
            "player speed",
            MotionParts {
                walk_speed: -1.0,
                ..parts
            },
        ),
        (
            "player speed",
            MotionParts {
                walk_speed: f32::NAN,
                ..parts
            },
        ),
        (
            "player crawl_speed",
            MotionParts {
                crawl_speed: f32::INFINITY,
                ..parts
            },
        ),
        (
            "player radius",
            MotionParts {
                radius: 0.0,
                ..parts
            },
        ),
        (
            "player radius",
            MotionParts {
                radius: 0.5,
                ..parts
            },
        ),
        (
            "sprint speed_multiplier",
            MotionParts {
                sprint_multiplier: 0.9,
                ..parts
            },
        ),
        (
            "sprint speed_multiplier",
            MotionParts {
                sprint_multiplier: f32::INFINITY,
                ..parts
            },
        ),
        (
            "effects swift_speed_factor",
            MotionParts {
                swift_multiplier: f32::NAN,
                ..parts
            },
        ),
        (
            "effects swift_speed_factor",
            MotionParts {
                swift_multiplier: 0.9,
                ..parts
            },
        ),
        (
            "sprint gauge",
            MotionParts {
                sprint_ticks: 0,
                ..parts
            },
        ),
        (
            "sprint gauge",
            MotionParts {
                refill_ticks: 0,
                ..parts
            },
        ),
        (
            "sprint gauge",
            MotionParts {
                sprint_ticks: u32::MAX,
                refill_ticks: 2,
                ..parts
            },
        ),
        (
            "fewer than",
            MotionParts {
                walk_speed: 1000.0,
                ..parts
            },
        ),
        (
            "fewer than",
            MotionParts {
                crawl_speed: 1000.0,
                ..parts
            },
        ),
    ];
    for (named, bad) in cases {
        let why = MotionTuning::new(bad).expect_err(&format!("{bad:?}"));
        assert!(why.contains(named), "{named} in {why}");
    }
}

/// 걸음의 수를 검사하는 식과 걸음을 나누는 식은 한 Tick의 거리를 같은 식으로 재야 합니다. 시간으로 나누는 식과 Tick의 길이를 곱하는 식은 마지막 비트가 다른 속도가 있으므로,
/// 두 식이 갈리는 속도에서 `new`의 판정이 이동 계산이 재는 거리를 따라가는지 봅니다.
#[test]
fn the_limit_on_the_steps_is_measured_the_way_the_movement_measures_a_tick() {
    let base = default_parts();
    let mut split = 0;
    for tick_hz in [20_u32, 24, 30, 60, 120] {
        let parts = MotionParts {
            tick_hz,
            sprint_multiplier: 1.0,
            swift_multiplier: 1.0,
            ..base
        };
        let dt = 1.0 / tick_hz as f32;
        let mut speed = (64.0 * parts.radius / dt) * 0.999;
        while speed < (64.0 * parts.radius / dt) * 1.001 {
            let moved = speed * dt / parts.radius;
            let divided = speed / tick_hz as f32 / parts.radius;
            if (moved >= 64.0) != (divided >= 64.0) {
                split += 1;
                let refused = MotionTuning::new(MotionParts {
                    walk_speed: speed,
                    ..parts
                })
                .is_err();
                assert_eq!(
                    refused,
                    moved >= 64.0,
                    "{speed} tiles a second at {tick_hz} Hz"
                );
            }
            speed = speed.next_up();
        }
    }
    assert!(split > 0, "no speed told the two expressions apart");
}

#[test]
fn the_steps_of_a_slide_are_one_more_than_the_radii_and_never_more_than_the_cap() {
    // 상한 안에서는 반지름으로 나눈 거리의 정수 부분보다 하나 많습니다.
    let mut radii = 0.0_f32;
    while radii < 65.0 {
        assert_eq!(slide_steps(radii), radii as u32 + 1, "{radii} radii");
        radii = f32::from_bits(radii.to_bits() + 4099).max(radii + 1e-3);
    }
    let below_the_cap = 65.0_f32.next_down();
    assert_eq!(slide_steps(below_the_cap), 65);

    // 상한 이상은 길이가 얼마이든 같은 걸음의 수입니다. 정수로 셀 수 없는 값도 넘치지 않습니다.
    for radii in [
        65.0,
        65.0_f32.next_up(),
        66.0,
        4e6,
        1e12,
        f32::MAX,
        f32::INFINITY,
    ] {
        assert_eq!(slide_steps(radii), 65, "{radii} radii");
    }
}

/// 한 번에 옮기는 길이를 몸의 반지름으로 나눈 값이 상한을 넘는 이동은 정해진 걸음의 수 안에 끝나고, 맵 안의 한 점에서 멈춥니다.
#[test]
fn a_slide_of_any_length_ends_at_a_point_inside_the_map() {
    let s = Scenario::open_field();
    let t = s.sim.tuning().motion();
    let from = Vec2::new(10.0, 10.0);
    let long = [
        Vec2::new(4e6, 0.0),
        Vec2::new(1e12, 0.0),
        Vec2::new(-1e12, 1e12),
        Vec2::new(0.0, f32::MIN),
        Vec2::new(f32::MAX, f32::MAX),
        Vec2::new(f32::MIN, f32::MAX),
    ];
    for delta in long {
        let end = slide(from, delta, s.sim.tiles(), &t);
        assert!(end.is_finite(), "{delta:?} ends at {end:?}");
        assert!(s.sim.tiles().bounds().contains(end), "{delta:?}: {end:?}");
    }

    // 동쪽으로 긴 이동은 제자리에 남지 않고 맵의 동쪽 끝에 닿아서 멈춥니다.
    let end = slide(from, Vec2::new(4e6, 0.0), s.sim.tiles(), &t);
    let east = s.sim.tiles().bounds().max.x - s.sim.tuning().player.radius;
    assert!((end.x - east).abs() < 1e-3, "{end:?} stops at x = {east}");
    assert!((end.y - from.y).abs() < 1e-3, "{end:?}");
}

#[test]
fn a_slide_that_is_not_a_number_or_has_no_end_does_not_move() {
    let s = Scenario::open_field();
    let t = s.sim.tuning().motion();
    let from = Vec2::new(10.0, 10.0);
    for delta in [
        Vec2::new(f32::NAN, 0.0),
        Vec2::new(0.0, f32::NAN),
        Vec2::new(f32::INFINITY, 0.0),
        Vec2::new(0.0, f32::NEG_INFINITY),
        Vec2::new(f32::NAN, f32::INFINITY),
    ] {
        assert_eq!(slide(from, delta, s.sim.tiles(), &t), from, "{delta:?}");
    }
}

/// 밀려나는 걸음은 `Motion`이 가지므로 수치의 검사 밖에 있습니다. 어떤 값이든 한 Tick은 끝나고, 남은 걸음은 한 걸음 줄어듭니다.
#[test]
fn a_knocked_step_of_any_size_still_ends_the_tick() {
    let mut s = Scenario::open_field();
    let id = s.player_at(10.0, 10.0);
    let t = s.sim.tuning().motion();
    for step in [
        Vec2::new(1e12, 0.0),
        Vec2::new(f32::MAX, f32::MIN),
        Vec2::new(f32::NAN, 1.0),
        Vec2::new(f32::NEG_INFINITY, 0.0),
    ] {
        let mut motion = s.player(id).motion();
        let Condition::Alive { work, .. } = &mut motion.condition else {
            panic!("alive");
        };
        *work = Work::Knocked {
            step,
            ticks_left: 3,
        };
        advance(&mut motion, &PlayerInput::default(), s.sim.tiles(), &t);
        assert!(motion.pos.is_finite(), "{step:?}: {:?}", motion.pos);
        assert!(s.sim.tiles().bounds().contains(motion.pos), "{step:?}");
        let Condition::Alive { work, .. } = motion.condition else {
            panic!("alive");
        };
        assert!(
            matches!(work, Work::Knocked { ticks_left: 2, .. }),
            "{step:?}: {work:?}"
        );
    }
}

/// 검사를 통과하는 가장 빠른 수치에서는 어느 방향으로 움직여도 걸음의 수가 잘리지 않습니다.
/// 방향을 곱한 한 Tick의 거리는 반올림 때문에 검사의 한도를 아주 조금 넘을 수 있고, 그때에도 반지름보다 짧은 걸음으로 나눈 결과와 비트까지 같아야 합니다.
#[test]
fn the_fastest_accepted_crawl_is_split_into_steps_shorter_than_the_radius_in_every_direction() {
    let s = Scenario::open_field();
    let base = default_parts();
    let mut crawl_speed = 64.0 * base.radius * base.tick_hz as f32;
    let parts = loop {
        let parts = MotionParts {
            crawl_speed,
            ..base
        };
        if MotionTuning::new(parts).is_ok() {
            break parts;
        }
        crawl_speed = crawl_speed.next_down();
    };
    let t = MotionTuning::new(parts).expect("accepted");
    let tiles = s.sim.tiles();
    let from = Vec2::new(10.0, 10.0);
    let mut over_the_limit = 0;
    for i in 0..4000 {
        let angle = i as f32 * (std::f32::consts::TAU / 4000.0);
        let input = PlayerInput {
            move_dir: MoveDir::new(angle.cos(), angle.sin()),
            ..PlayerInput::default()
        };
        let mut motion = Motion {
            pos: from,
            facing: AimDir::default().get().unwrap_or(Vec2::new(1.0, 0.0)),
            condition: Condition::Downed,
        };
        advance(&mut motion, &input, tiles, &t);

        let delta = input.move_dir.get() * (parts.crawl_speed * (1.0 / parts.tick_hz as f32));
        let steps = (delta.length() / parts.radius) as u32 + 1;
        if steps > 64 {
            over_the_limit += 1;
        }
        let step = delta * (1.0 / steps as f32);
        let mut expected = from;
        let mut scratch = Vec::new();
        for _ in 0..steps {
            expected =
                crate::collision::move_circle(expected, parts.radius, step, tiles, &mut scratch);
        }
        assert_eq!(
            format!("{:?}", motion.pos),
            format!("{expected:?}"),
            "direction {:?}",
            input.move_dir.get()
        );
    }
    assert!(over_the_limit > 0, "no direction went over the limit");
}
