//! 실제 서버와 실제 클라이언트 코어를 지연이 있는 모의 연결로 잇고, 예측이 서버와 같은지와 화면의 내 위치가 고르게 움직이는지 잽니다.
//!
//! 클라이언트가 입력을 보내는 때와 서버 Tick 사이의 어긋남(첫 프레임의 시각)을 Tick 간격 안에서 여러 값으로 바꾸고, 흔들림의 씨앗도 여러 개로 돌립니다.
//! 어긋남 하나에서만 성립하는 조건은 시험을 통과하지 못합니다.

mod common;

use std::cell::Cell;

use caravan_client_core::{Controls, Lag, Session};
use caravan_mock_link::{Comparison, Frames, Link, Setup};
use caravan_rules::{Tuning, Vec2};
use common::{FRAME_RATES, GRID, JITTERS_MS, PHASES_MS, SEEDS, keys, keys_toward, quiet};

/// 시작 자리(32, 29.5)에서 북쪽의 마차에 부딪히고, 북동쪽으로 마차를 따라 미끄러지고, 동쪽으로 달려서 게이지가 다 떨어지고 맵의 동쪽 끝에 닿고,
/// 걷고 대각선으로 달리고 걷는 조작입니다. 키를 바꾸는 시각은 입력의 간격과 맞지 않습니다.
fn course(t: f64) -> Controls {
    match t {
        t if t < 1.0 => Controls::default(),
        t if t < 1.37 => keys(true, false, true, false, false),
        t if t < 2.6 => keys(true, false, false, false, false),
        t if t < 8.3 => keys(true, false, false, true, true),
        t if t < 9.41 => keys(false, true, true, false, false),
        t if t < 10.9 => keys(false, false, true, false, true),
        t if t < 12.5 => keys(false, true, false, false, false),
        _ => Controls::default(),
    }
}

/// 한 번의 실행에서 견준 결과입니다.
struct Tally {
    compared: usize,
    clean: usize,
    worst_clean: f32,
    worst_disturbed: f32,
    reuses: usize,
    merges: usize,
}

fn tally(link: &Link) -> Tally {
    let comparisons: Vec<Comparison> = link.comparisons();
    let (reuses, merges) = link.reuses_and_merges();
    let clean: Vec<&Comparison> = comparisons.iter().filter(|c| !c.disturbed).collect();
    Tally {
        compared: comparisons.len(),
        clean: clean.len(),
        worst_clean: clean.iter().map(|c| c.gap).fold(0.0, f32::max),
        worst_disturbed: comparisons
            .iter()
            .filter(|c| c.disturbed)
            .map(|c| c.gap)
            .fold(0.0, f32::max),
        reuses,
        merges,
    }
}

fn run_course(lag: Lag, frames: Frames, seed: u32) -> Link {
    let mut link = Link::join(Setup::new(quiet(), lag, frames, seed));
    link.run_until(13.0, &|_, t, _| course(t));
    link
}

/// 서버만 아는 일이 없었던 입력마다, 그 입력을 보낸 순간의 예측한 위치가 서버가 그 입력을 처리한 Tick의 위치와 같습니다.
/// 위치는 `f32` 그대로 실리고 클라이언트는 서버와 같은 함수를 부르므로 차이는 0이어야 하고, 조건은 1/128타일입니다.
#[test]
fn the_prediction_is_where_the_server_puts_me_whenever_nothing_only_the_server_knows_happened() {
    let cases = [
        ("rtt 0", Lag::new(0, 0), &SEEDS[..1]),
        ("rtt 150", Lag::new(150, 0), &SEEDS[..1]),
        ("rtt 150 jitter 50", Lag::new(150, 50), &SEEDS[..]),
    ];
    let mut failures = Vec::new();
    for (name, lag, seeds) in cases {
        for fps in FRAME_RATES {
            for jitter in JITTERS_MS {
                let mut worst = (0.0_f32, 0.0_f32);
                let mut fewest_clean = f64::MAX;
                let (mut reuses, mut merges) = (0, 0);
                for phase in PHASES_MS {
                    for &seed in seeds {
                        let link = run_course(lag, Frames::new(fps, phase, jitter), seed);
                        let tally = tally(&link);
                        worst = (
                            worst.0.max(tally.worst_clean),
                            worst.1.max(tally.worst_disturbed),
                        );
                        let share = tally.clean as f64 / tally.compared as f64;
                        fewest_clean = fewest_clean.min(share);
                        reuses += tally.reuses;
                        merges += tally.merges;
                        if tally.compared < 200 || tally.worst_clean > GRID || share < 0.6 {
                            failures.push(format!(
                                "{name} {fps} fps jitter {jitter} ms phase {phase} ms seed {seed}: {} compared, {} clean, worst clean {}",
                                tally.compared, tally.clean, tally.worst_clean
                            ));
                        }
                    }
                }
                println!(
                    "{name} at {fps} fps with frames shaken by {jitter} ms over {} phases and {} seeds: worst gap {:.6} tiles with nothing only the server knows, {:.4} after a server-only tick; at least {:.0}% of the inputs clean; {reuses} reused and {merges} merged ticks",
                    PHASES_MS.len(),
                    seeds.len(),
                    worst.0,
                    worst.1,
                    fewest_clean * 100.0
                );
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// 서버가 입력을 다시 쓰거나 합친 Tick은 예측이 미리 알 수 없는 한 걸음의 차이를 만듭니다. 그 Tick의 스냅샷을 받은 뒤에 보낸 입력부터는 예측이 다시 서버와 같습니다.
/// 스냅샷을 받은 뒤 처음으로 서버와 같다고 확인된 입력까지의 시간은 입력 간격(50ms)과 프레임 하나(흔들림까지)를 넘지 않습니다.
#[test]
fn after_a_reused_or_merged_tick_the_prediction_is_the_server_again_from_the_next_input() {
    let mut events = 0;
    let mut slowest: f64 = 0.0;
    for fps in FRAME_RATES {
        for jitter in JITTERS_MS {
            for phase in PHASES_MS {
                for seed in SEEDS {
                    let link = run_course(Lag::new(150, 50), Frames::new(fps, phase, jitter), seed);
                    let comparisons = link.comparisons();
                    for tick in link.server_only_ticks() {
                        let Some(received) = link.received.iter().find(|r| r.tick == tick) else {
                            continue;
                        };
                        let Some(sent) = link.sent.iter().find(|sent| sent.known_tick >= tick)
                        else {
                            continue;
                        };
                        let Some(comparison) = comparisons
                            .iter()
                            .find(|c| c.seq == sent.input.seq && !c.disturbed)
                        else {
                            continue;
                        };
                        events += 1;
                        assert!(
                            comparison.gap <= GRID,
                            "{fps} fps jitter {jitter} ms phase {phase} seed {seed}: the input after tick {tick} is {} tiles off",
                            comparison.gap
                        );
                        let wait = sent.at - received.at;
                        assert!(
                            wait <= 0.05 + 1.0 / fps + 2.0 * jitter / 1000.0,
                            "{fps} fps jitter {jitter} ms phase {phase} seed {seed}: {wait} s"
                        );
                        slowest = slowest.max(wait);
                    }
                }
            }
        }
    }
    println!(
        "{events} server-only ticks followed by an input that matches the server; the longest wait from receiving the tick to sending that input was {:.1} ms",
        slowest * 1000.0
    );
    assert!(
        events > 100,
        "the uneven link reused or merged inputs: {events}"
    );
}

/// 동쪽(화면의 오른쪽 위)으로 3초 동안 걷거나 달린 뒤의 결과입니다. 걷기 시작한 뒤 0.5초부터 2.5초까지 프레임마다 동쪽으로 움직인 속도를 평균에 대한 비율로 셉니다.
struct Evenness {
    /// 프레임마다 움직인 속도의 평균(초당 타일)입니다.
    mean: f32,
    lowest: f32,
    highest: f32,
    backward: usize,
    frames: usize,
    corrections: usize,
}

fn walk_east(lag: Lag, frames: Frames, seed: u32, sprint: bool) -> Evenness {
    let mut link = Link::join(Setup::new(quiet(), lag, frames, seed));
    let walk = move |_: usize, t: f64, _: &_| {
        if t < 1.0 {
            Controls::default()
        } else {
            keys(true, false, false, true, sprint)
        }
    };
    link.run_until(4.0, &walk);
    let steps = link.frame_speeds(1.5, 3.5, Vec2::new(1.0, 0.0));
    let mean = steps.iter().sum::<f32>() / steps.len() as f32;
    let (reuses, merges) = link.reuses_and_merges();
    Evenness {
        mean,
        lowest: steps.iter().copied().fold(f32::MAX, f32::min) / mean,
        highest: steps.iter().copied().fold(f32::MIN, f32::max) / mean,
        backward: steps.iter().filter(|step| **step <= 0.0).count(),
        frames: steps.len(),
        corrections: reuses + merges,
    }
}

/// 고르지 않은 왕복 150ms에서 한 방향으로 걷는 동안, 화면의 내 위치는 뒤로 가는 프레임이 없고 프레임마다 평균의 0.5배에서 1.5배의 속도로 움직입니다.
/// 서버가 입력을 다시 쓰거나 합쳐서 예측이 한 걸음 고쳐지는 프레임도 들어갑니다. 프레임의 시각이 흔들리는 화면에서도 같습니다.
#[test]
fn walking_one_way_on_an_uneven_150_ms_link_moves_my_player_evenly_on_the_screen() {
    let mut failures = Vec::new();
    for sprint in [false, true] {
        for fps in FRAME_RATES {
            for jitter in JITTERS_MS {
                let (mut lowest, mut highest, mut corrections) = (f32::MAX, f32::MIN, 0);
                for phase in PHASES_MS {
                    for seed in SEEDS {
                        let frames = Frames::new(fps, phase, jitter);
                        let even = walk_east(Lag::new(150, 50), frames, seed, sprint);
                        let tuning = quiet();
                        let speed = tuning.player.speed
                            * if sprint {
                                tuning.sprint.speed_multiplier
                            } else {
                                1.0
                            };
                        // 서버가 입력을 다시 쓰거나 합친 Tick은 걸음 하나를 더하거나 덜므로, 2초(40 Tick)의 평균은 걸음 몇 개만큼 달라질 수 있습니다.
                        // 평균이 걷거나 달리는 속도이므로, 서 있는 캐릭터가 이 시험을 통과하지 못합니다.
                        assert!(
                            (even.mean - speed).abs() < speed * 0.1,
                            "sprint {sprint} {fps} fps jitter {jitter} ms phase {phase} seed {seed}: a mean speed of {} instead of {speed}",
                            even.mean
                        );
                        lowest = lowest.min(even.lowest);
                        highest = highest.max(even.highest);
                        corrections += even.corrections;
                        if even.frames < 2 * fps as usize - 2
                            || even.backward > 0
                            || even.lowest < 0.5
                            || even.highest > 1.5
                        {
                            failures.push(format!(
                                "sprint {sprint} {fps} fps jitter {jitter} ms phase {phase} seed {seed}: {} frames, {} backward, {:.3} to {:.3} of the mean",
                                even.frames, even.backward, even.lowest, even.highest
                            ));
                        }
                    }
                }
                println!(
                    "{} at {fps} fps with frames shaken by {jitter} ms on rtt 150 jitter 50 over {} phases and {} seeds: frame speeds {lowest:.3} to {highest:.3} of the mean, {corrections} reused or merged ticks",
                    if sprint { "sprinting" } else { "walking" },
                    PHASES_MS.len(),
                    SEEDS.len()
                );
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// 서버만 아는 일입니다. 동쪽으로 걷다가 건설 키를 누르면 서버가 건설을 시작해서(하는 일이 생겨서 걷지 못합니다) 앞의 타일에 포탑을 세웁니다.
/// 클라이언트는 한 방향의 지연만큼 늦게 이를 알고, 그동안 더 걸은 만큼을 되돌립니다. 일을 하는 동안과 끝난 뒤에는 예측이 서버와 같고,
/// 건설이 끝난 뒤 포탑 쪽으로 계속 걸으면 서버와 같이 포탑에 막힙니다. 화면이 한 프레임에 크게 움직이는 것은 새 포탑이 화면의 위치를 타일 밖으로 미는 프레임뿐입니다.
#[test]
fn a_build_the_server_starts_stops_the_prediction_and_the_new_tower_blocks_it_as_on_the_server() {
    let walking = keys(true, false, false, true, false);
    let script = move |_: usize, t: f64, _: &_| {
        let mut controls = if t < 1.0 {
            Controls::default()
        } else {
            Controls {
                build: t >= 1.4,
                ..walking
            }
        };
        controls.aim_at = Some(Vec2::new(40.0, 29.5));
        controls
    };
    for lag in [Lag::new(150, 0), Lag::new(150, 50)] {
        for (phase, jitter) in PHASES_MS
            .into_iter()
            .flat_map(|phase| JITTERS_MS.map(|jitter| (phase, jitter)))
        {
            let frames = Frames::new(60.0, phase, jitter);
            let mut link = Link::join(Setup::new(quiet(), lag, frames, 1));
            link.run_until(8.0, &script);
            let busy = |r: &&caravan_mock_link::Received| {
                r.state.condition == caravan_mock_link::Condition::Busy
            };
            let began = link
                .received
                .iter()
                .find(busy)
                .expect("the server started the build");
            let ended = link
                .received
                .iter()
                .find(|r| r.tick > began.tick && !busy(r))
                .expect("the build ended");
            let farthest = link
                .drawn
                .iter()
                .filter(|drawn| drawn.at <= began.at)
                .map(|drawn| drawn.pos.x)
                .fold(f32::MIN, f32::max);
            let overshoot = (farthest - began.pos.x).max(0.0);
            let big_moves: Vec<f32> = link
                .drawn
                .windows(2)
                .map(|pair| pair[1].pos.distance(pair[0].pos))
                .filter(|moved| *moved > 0.11)
                .collect();
            let comparisons = link.comparisons();
            let worst_clean = comparisons
                .iter()
                .filter(|c| !c.disturbed)
                .map(|c| c.gap)
                .fold(0.0, f32::max);
            let during = comparisons
                .iter()
                .filter(|c| {
                    !c.disturbed && c.served_tick > began.tick && c.served_tick < ended.tick
                })
                .count();
            let after = comparisons
                .iter()
                .filter(|c| !c.disturbed && c.served_tick > ended.tick)
                .count();
            let last = link.received.last().expect("snapshots arrived");
            let finally = link.drawn.last().expect("a frame was drawn").pos;
            println!(
                "build at phase {phase} ms, frames shaken by {jitter} ms: the server stopped me at x {:.3} and the screen had reached x {farthest:.3} ({overshoot:.3} tiles more); frames that moved more than 0.11 tiles {big_moves:?}; {during} inputs compared during the work and {after} after it, worst gap {worst_clean:.6}; the screen ends {:.6} from the server at x {:.3}",
                began.pos.x,
                finally.distance(last.pos),
                last.pos.x
            );
            // 걷는 속도 4타일에서 왕복 시간, 입력 간격, Tick 하나와 흔들림만큼 더 걸을 수 있습니다.
            assert!(overshoot < 4.0 * (0.15 + 0.05 + 0.05 + 0.05), "{overshoot}");
            assert!(big_moves.len() <= 1, "{big_moves:?}");
            assert!(big_moves.iter().all(|moved| *moved <= overshoot + GRID));
            assert!(during > 20 && after > 20, "{during} {after}");
            assert!(worst_clean <= GRID, "{worst_clean}");
            assert!(finally.distance(last.pos) <= GRID);
            assert!(
                last.pos.x < 34.7,
                "the tower stopped me at x {}",
                last.pos.x
            );
        }
    }
}

/// 곧 밤이 되고 졸개 하나가 마차에서 `spawn_distance`타일 떨어진 곳에 나타나서 처음 닿은 플레이어를 한 번에 쓰러뜨리는 원정입니다. 졸개는 다시 때리지 않고, 마차는 부서지지 않습니다.
/// 두 플레이어는 `spawns`에서 시작합니다.
fn a_grunt_downs_me(spawns: [Vec2; 2], spawn_distance: f32) -> Tuning {
    let mut tuning = quiet();
    tuning.village.build_range = 0.5;
    tuning.nights.spawn_distance = spawn_distance;
    tuning.nights.spawn_lanes = 1;
    tuning.nights.plans = vec![caravan_rules::NightPlan {
        waves: vec![caravan_rules::Wave {
            packs: vec![caravan_rules::Pack::always(
                caravan_rules::MonsterKind::Grunt,
                1,
            )],
        }],
    }];
    tuning.cycle.day_secs = 0.05;
    tuning.nights.first_wave_delay_secs = 0.05;
    tuning.map.player_spawns = spawns.to_vec();
    tuning.monsters.grunt.attack_damage = 100;
    tuning.monsters.grunt.attack_cooldown_secs = 1_000.0;
    tuning.wagon.max_hp = u32::MAX;
    tuning
}

/// 동료(두 번째 클라이언트)의 조작입니다. 동료가 자리에 있어야 원정이 실패로 끝나지 않으므로 조준을 바꾸며 자리를 지킵니다.
fn keep_the_room(t: f64) -> Controls {
    let x = if ((t * 2.0) as u32).is_multiple_of(2) {
        40.0
    } else {
        36.0
    };
    Controls {
        aim_at: Some(Vec2::new(x, 32.0)),
        ..Controls::default()
    }
}

/// 쓰러진 플레이어는 기어서만 움직입니다. 몬스터가 나를 쓰러뜨린 뒤 방향을 바꾸며 기는 동안에도 예측이 서버와 같습니다.
#[test]
fn a_downed_player_crawls_on_the_path_the_server_takes() {
    let tuning = a_grunt_downs_me([Vec2::new(37.2, 32.0), Vec2::new(38.2, 32.0)], 2.0);
    let script = |index: usize, t: f64, _: &_| {
        let turn = (t * 2.0) as u32;
        if index == 1 {
            return keep_the_room(t);
        }
        match turn % 4 {
            _ if t < 1.5 => Controls::default(),
            0 => keys(true, false, false, false, turn.is_multiple_of(3)),
            1 => keys(false, false, false, true, false),
            2 => keys(false, true, true, false, true),
            _ => keys(false, false, true, false, false),
        }
    };
    for lag in [Lag::new(0, 0), Lag::new(150, 0), Lag::new(150, 50)] {
        for (phase, jitter) in PHASES_MS
            .into_iter()
            .flat_map(|phase| JITTERS_MS.map(|jitter| (phase, jitter)))
        {
            let frames = Frames::new(60.0, phase, jitter);
            let mut link = Link::join(Setup {
                players: 2,
                ..Setup::new(tuning.clone(), lag, frames, 1)
            });
            link.run_until(8.0, &script);
            let downed: Vec<u64> = link
                .received
                .iter()
                .filter(|r| r.state.condition == caravan_mock_link::Condition::Downed)
                .map(|r| r.tick)
                .collect();
            let crawls: Vec<f32> = link
                .comparisons()
                .iter()
                .filter(|c| !c.disturbed && downed.contains(&c.served_tick))
                .map(|c| c.gap)
                .collect();
            let worst = crawls.iter().copied().fold(0.0, f32::max);
            println!(
                "crawling at phase {phase} ms, frames shaken by {jitter} ms: {} snapshots downed, {} inputs compared while downed, worst gap {worst:.6}",
                downed.len(),
                crawls.len()
            );
            assert!(downed.len() > 80, "the monster downed me: {}", downed.len());
            assert!(crawls.len() > 60, "{}", crawls.len());
            assert!(worst <= GRID, "{worst}");
        }
    }
}

/// 졸개를 향해 달리다가 쓰러집니다. 쓰러진 스냅샷을 받은 뒤 `hold`이면 같은 키를 누른 채로 기고, 아니면 키를 뗍니다.
fn sprint_at_the_grunt(hold: bool) -> impl Fn(usize, f64, &Session) -> Controls {
    let toward: Cell<Option<Controls>> = Cell::new(None);
    move |index, t, session| {
        if index == 1 {
            return keep_the_room(t);
        }
        let Some(joined) = session.joined() else {
            return Controls::default();
        };
        let you = joined.welcome.you;
        let downed = session.newest_snapshot().is_some_and(|snapshot| {
            snapshot.players.iter().any(|player| {
                player.id == you && matches!(player.life, caravan_protocol::WireLife::Downed { .. })
            })
        });
        if downed && !hold {
            return Controls::default();
        }
        if toward.get().is_none()
            && let Some(frame) = session.frame()
            && let Some(me) = frame.player(you)
            && let Some(grunt) = frame.monsters.first()
        {
            toward.set(Some(Controls {
                sprint: true,
                ..keys_toward(grunt.pos - me.pos)
            }));
        }
        toward.get().unwrap_or_default()
    }
}

/// 달리다가 쓰러지면 예측은 서버가 쓰러뜨린 자리에서 기는 속도로 다시 계산되고, 화면은 그동안 달려간 만큼 앞서 있습니다.
/// 같은 키를 누른 채로 기어도 키를 떼어도, 쓰러진 스냅샷을 받고 0.5초 안에 화면의 위치가 예측에서 0.1타일 안으로 들어와서 다시 벗어나지 않습니다.
/// 그동안 화면의 내 위치는 가장 빠른 속도보다 빠르게 움직이지 않습니다(한 번에 건너뛰지 않습니다).
#[test]
fn after_being_downed_while_sprinting_the_shown_position_soon_reaches_the_crawling_prediction() {
    let tuning = a_grunt_downs_me([Vec2::new(44.0, 32.0), Vec2::new(45.0, 34.0)], 3.0);
    let fastest = tuning.motion().fastest_speed();
    let mut failures = Vec::new();
    for hold in [true, false] {
        for lag in [Lag::new(0, 0), Lag::new(150, 0), Lag::new(150, 50)] {
            let (mut widest, mut slowest, mut quickest) = (0.0_f32, 0.0_f64, 0.0_f32);
            for fps in [60.0, 144.0] {
                for phase in PHASES_MS {
                    let frames = Frames::new(fps, phase, JITTERS_MS[1]);
                    let mut link = Link::join(Setup {
                        players: 2,
                        ..Setup::new(tuning.clone(), lag, frames, 1)
                    });
                    link.run_until(6.0, &sprint_at_the_grunt(hold));
                    let Some(downed) = link
                        .received
                        .iter()
                        .find(|r| r.state.condition == caravan_mock_link::Condition::Downed)
                    else {
                        failures.push(format!(
                            "hold {hold} {lag:?} {fps} fps phase {phase}: not downed"
                        ));
                        continue;
                    };
                    let after: Vec<_> = link
                        .drawn
                        .iter()
                        .filter(|drawn| drawn.at >= downed.at)
                        .collect();
                    let widest_here = after
                        .iter()
                        .map(|drawn| drawn.pos.distance(drawn.predicted))
                        .fold(0.0, f32::max);
                    let off_until = after
                        .iter()
                        .filter(|drawn| drawn.pos.distance(drawn.predicted) > 0.1)
                        .map(|drawn| drawn.at - downed.at)
                        .fold(0.0, f64::max);
                    let quickest_here = after
                        .windows(2)
                        .map(|pair| {
                            pair[1].pos.distance(pair[0].pos) / (pair[1].at - pair[0].at) as f32
                        })
                        .fold(0.0, f32::max);
                    widest = widest.max(widest_here);
                    slowest = slowest.max(off_until);
                    quickest = quickest.max(quickest_here / fastest);
                    if off_until > 0.5 || quickest_here > fastest * (1.0 + 1e-3) {
                        failures.push(format!(
                            "hold {hold} {lag:?} {fps} fps phase {phase}: the shown position was {widest_here:.2} tiles from the prediction and more than 0.1 tiles off until {off_until:.3} s after the downed snapshot, moving at up to {quickest_here:.2} tiles a second"
                        ));
                    }
                }
            }
            println!(
                "downed while sprinting, keys {} afterwards, {lag:?}: the shown position was up to {widest:.2} tiles from the crawling prediction, within 0.1 tiles of it at most {slowest:.3} s after the downed snapshot, moving at most {quickest:.2} times the fastest speed",
                if hold { "held" } else { "let go" }
            );
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
