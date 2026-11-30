//! 보스의 돌진에 밀려나는 동안의 화면입니다. 밀려남은 서버만 아는 일이므로 클라이언트는 한 방향의 지연만큼 늦게 알고,
//! 그동안 예측은 밀려나지 않은 자리에 있습니다. 알게 된 뒤 화면의 내 위치는 서버의 밀려나는 속도로 이어서 움직이고, 밀려남이 끝나면 곧 서버의 자리에 섭니다.
//!
//! 실제 서버의 보스가 돌진합니다. 밤의 무리는 졸개 하나이고, 나는 졸개를 베어서 무리를 끝내고, 보스가 돌진의 띠를 예고하면 띠 안으로 걸어 들어갑니다.

mod common;

use std::cell::Cell;

use caravan_client_core::{Controls, Lag, Session};
use caravan_mock_link::{Condition, Frames, Link, Setup};
use caravan_protocol::{WireBossAct, WireMonsterKind, WireNightStep, WirePhase};
use caravan_rules::{Finale, MonsterKind, Move, NightPlan, Pack, Tuning, Vec2, Wave};
use common::{GRID, JITTERS_MS, LONG_FRAME_SECS, PHASES_MS, keys_toward, quiet};

/// 밤의 무리가 졸개 하나이고, 무리가 끝나면 곧 보스가 나와서 마차를 향해 돌진만 되풀이하는 원정입니다.
/// 졸개는 한 번 베면 쓰러지고 아무도 해치지 않습니다. 플레이어는 돌진에 몇 번 맞아도 쓰러지지 않습니다.
/// 장애물이 없어서 돌진의 띠는 마차에 닿는 곳까지 이어집니다.
fn boss_night() -> Tuning {
    let mut tuning = quiet();
    tuning.map.obstacles.clear();
    tuning.cycle.day_secs = 0.5;
    tuning.nights.first_wave_delay_secs = 0.05;
    tuning.nights.plans = vec![NightPlan {
        waves: vec![Wave {
            packs: vec![Pack::always(MonsterKind::Grunt, 1)],
        }],
    }];
    // 몬스터가 나타나는 거리는 건설 거리보다 한 타일 넘게 멀어야 합니다(`Tuning::validate`).
    tuning.village.build_range = 0.5;
    tuning.nights.spawn_distance = 8.0;
    tuning.nights.spawn_lanes = 1;
    tuning.monsters.grunt.max_hp = 1;
    tuning.monsters.grunt.attack_damage = 0;
    tuning.player.max_hp = 5000;
    tuning.wagon.max_hp = u32::MAX;
    let Finale::Boss(boss) = &mut tuning.nights.finale else {
        panic!("the default tuning has a boss");
    };
    boss.warning_secs = 0.5;
    boss.rest_secs = 0.5;
    boss.enraged_rest_secs = 0.5;
    boss.script = vec![Move::Charge];
    // 졸개를 벤 자리에서 띠 안의 자리까지 걸어갈 시간입니다.
    boss.charge.windup_secs = 3.0;
    tuning
}

/// 돌진에 맞을 때 하고 있는 일입니다.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Posture {
    /// 띠 안에 서 있습니다.
    Standing,
    /// 밀려나는 쪽(보스에서 마차 쪽)으로 걷고 있습니다.
    WalkingWithThePush,
    /// 밀려나는 쪽의 반대쪽(보스 쪽)으로 걷고 있습니다.
    WalkingAgainstThePush,
}

/// 화면에 그린 내 위치입니다.
fn me(session: &Session) -> Option<Vec2> {
    let you = session.joined()?.welcome.you;
    Some(session.frame()?.player(you)?.pos)
}

/// 가장 최근 스냅샷에서 보스가 예고하고 있는 돌진의 띠(시작, 방향, 진행도)입니다.
fn winding_lane(session: &Session) -> Option<(Vec2, Vec2, f32)> {
    let snapshot = session.newest_snapshot()?;
    let WirePhase::Night {
        step: WireNightStep::Boss(boss),
        ..
    } = &snapshot.phase
    else {
        return None;
    };
    let WireBossAct::Charge { from, to, progress } = boss.act else {
        return None;
    };
    let (from, to) = (from.to_tiles(), to.to_tiles());
    Some((from, (to - from).normalize_or_zero(), progress))
}

/// 가장 최근 스냅샷에 있는 졸개의 위치입니다.
fn grunt(session: &Session) -> Option<Vec2> {
    session
        .newest_snapshot()?
        .monsters
        .iter()
        .find(|monster| monster.status.kind() == WireMonsterKind::Grunt)
        .map(|monster| monster.pos.to_tiles())
}

/// 졸개가 있으면 졸개에게 걸어가서 베고, 보스가 돌진을 예고하면 띠의 가운데 선 위의 정한 자리로 걸어가서 `posture`대로 합니다.
/// 서버가 나를 밀어내는 것을 알게 되면 그 뒤로는 아무것도 누르지 않습니다.
fn script(posture: Posture) -> impl Fn(usize, f64, &Session) -> Controls {
    let pushed = Cell::new(false);
    move |_, _, session| {
        let Some(at) = me(session) else {
            return Controls::default();
        };
        let knocked = session.newest_snapshot().is_some_and(|snapshot| {
            snapshot.players.iter().any(|player| {
                Some(player.id) == session.joined().map(|joined| joined.welcome.you)
                    && matches!(
                        player.life,
                        caravan_protocol::WireLife::Alive {
                            interaction: Some(caravan_protocol::WireInteraction::Knocked { .. }),
                            ..
                        }
                    )
            })
        });
        pushed.set(pushed.get() || knocked);
        if pushed.get() {
            return Controls::default();
        }
        if let Some((from, dir, progress)) = winding_lane(session) {
            // 밀려나는 3타일이 띠 안에 남도록 보스에 가까운 자리에서 맞습니다.
            let spot = from
                + dir
                    * match posture {
                        Posture::Standing => 1.0,
                        Posture::WalkingWithThePush => 0.6,
                        Posture::WalkingAgainstThePush => 2.4,
                    };
            let walking = match posture {
                Posture::Standing => None,
                Posture::WalkingWithThePush => Some(dir),
                Posture::WalkingAgainstThePush => Some(dir * -1.0),
            };
            return match walking {
                Some(way) if progress >= 0.9 => keys_toward(way),
                _ if at.distance(spot) > 0.2 => keys_toward(spot - at),
                _ => Controls::default(),
            };
        }
        if let Some(target) = grunt(session) {
            let close = at.distance(target) < 1.0;
            return Controls {
                aim_at: Some(target),
                attack: close,
                ..if close {
                    Controls::default()
                } else {
                    keys_toward(target - at)
                }
            };
        }
        Controls::default()
    }
}

/// 한 번의 밀려남을 화면에서 잰 결과입니다.
struct Push {
    /// 밀려나기 시작한 스냅샷을 받은 시각과 밀려남이 끝난 스냅샷을 받은 시각(첫 스냅샷을 받은 뒤의 초)입니다.
    seen: f64,
    ended: f64,
    /// 밀려나기 시작한 스냅샷을 받기 직전부터 화면이 서버의 자리에 선 때까지, 프레임마다 화면의 내 위치가 움직인 속도 가운데 가장 큰 값을 밀려나는 속도로 나눈 값입니다.
    /// 긴 프레임(`LONG_FRAME_SECS`보다 긴 프레임)은 세지 않습니다.
    fastest: f32,
    /// 그동안 긴 프레임이 아닌 프레임 하나에 움직인 가장 큰 거리(타일)입니다.
    longest_frame: f32,
    /// 밀려남이 끝난 스냅샷을 받은 뒤 화면의 위치가 예측과 같아져서 더는 바뀌지 않게 된 때까지의 시간(초)입니다.
    caught_up: f64,
    /// 그때 화면의 위치와 서버의 위치의 거리(타일)입니다.
    off_the_server: f32,
}

fn measure(link: &Link, push_speed: f32) -> Option<Push> {
    let first = link
        .received
        .iter()
        .position(|received| received.state.condition == Condition::Knocked)?;
    let seen = link.since_began(link.received[first].at);
    let after = link.received[first..]
        .iter()
        .find(|received| received.state.condition != Condition::Knocked)?;
    let ended = link.since_began(after.at);
    let watched: Vec<_> = link
        .drawn
        .iter()
        .filter(|drawn| (seen - 0.1..ended + 1.0).contains(&link.since_began(drawn.at)))
        .collect();
    let settled_from = watched
        .windows(2)
        .rposition(|pair| pair[1].pos != pair[0].pos || pair[1].pos != pair[1].predicted)
        .map_or(0, |index| index + 1);
    let caught_up = link.since_began(watched[settled_from].at) - ended;
    let (mut fastest, mut longest_frame) = (0.0_f32, 0.0_f32);
    for pair in watched[..=settled_from].windows(2) {
        let secs = pair[1].at - pair[0].at;
        if secs > LONG_FRAME_SECS {
            continue;
        }
        let moved = pair[1].pos.distance(pair[0].pos);
        longest_frame = longest_frame.max(moved);
        fastest = fastest.max(moved / secs as f32 / push_speed);
    }
    let server = link.received.last()?.pos;
    let off_the_server = watched.last()?.pos.distance(server);
    Some(Push {
        seen,
        ended,
        fastest,
        longest_frame,
        caught_up,
        off_the_server,
    })
}

/// 보스의 돌진에 밀려나는 동안 화면의 내 위치는 한 프레임에 서버의 밀려나는 속도의 1.5배보다 빠르게 움직이지 않습니다. 3타일을 한 프레임에 건너뛰지 않고,
/// 밀려나는 속도보다 느리게 끌려가지도 않아서, 밀려남이 끝난 스냅샷을 받고 0.5초 안에 화면의 위치가 예측(그리고 서버)과 같아져서 멈춥니다.
/// 띠 안에 서 있다가 맞을 때, 밀려나는 쪽으로 걷다가 맞을 때, 그 반대쪽으로 걷다가 맞을 때를 왕복 0ms, 150ms, 고르지 않은 150ms에서 봅니다.
#[test]
fn a_push_by_the_boss_charge_is_drawn_at_the_push_speed_and_ends_where_the_server_puts_me() {
    let tuning = boss_night();
    let Finale::Boss(boss) = &tuning.nights.finale else {
        panic!("the night has a boss");
    };
    let push_speed = boss.charge.push_tiles / boss.charge.push_secs;
    let mut failures = Vec::new();
    for posture in [
        Posture::Standing,
        Posture::WalkingWithThePush,
        Posture::WalkingAgainstThePush,
    ] {
        for lag in [Lag::new(0, 0), Lag::new(150, 0), Lag::new(150, 50)] {
            let (mut fastest, mut longest, mut slowest) = (0.0_f32, 0.0_f32, 0.0_f64);
            let mut pushes = 0;
            for fps in [60.0, 144.0] {
                for jitter in JITTERS_MS {
                    for phase in PHASES_MS {
                        let frames = Frames::new(fps, phase, jitter);
                        let mut link = Link::join(Setup::new(tuning.clone(), lag, frames, 1));
                        link.run_until(16.0, &script(posture));
                        let Some(push) = measure(&link, push_speed) else {
                            failures.push(format!(
                                "{posture:?} {lag:?} {fps} fps jitter {jitter} ms phase {phase}: the charge did not push me"
                            ));
                            continue;
                        };
                        pushes += 1;
                        fastest = fastest.max(push.fastest);
                        longest = longest.max(push.longest_frame);
                        slowest = slowest.max(push.caught_up);
                        if push.fastest > 1.5 + 1e-3
                            || push.caught_up > 0.5
                            || push.off_the_server > GRID
                        {
                            failures.push(format!(
                                "{posture:?} {lag:?} {fps} fps jitter {jitter} ms phase {phase}: push seen at {:.2} s and over at {:.2} s; the screen moved up to {:.2} times the push speed ({:.3} tiles in one frame), stood where the prediction is {:.3} s after the end, {:.4} tiles from the server",
                                push.seen, push.ended, push.fastest, push.longest_frame, push.caught_up, push.off_the_server
                            ));
                        }
                    }
                }
            }
            println!(
                "{posture:?} {lag:?}: {pushes} pushes at {push_speed} tiles a second; the shown position moved at most {fastest:.2} times the push speed and {longest:.3} tiles in one frame, and stood where the prediction is at most {slowest:.3} s after the snapshot that ended the push"
            );
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// 밀려나는 동안 프레임 하나가 0.1초에서 0.25초로 길어져도, 긴 프레임이 아닌 프레임에서 화면의 내 위치는 밀려나는 속도의 1.5배보다 빠르게 움직이지 않습니다.
/// 그래서 화면이 다시 고르게 돌기 시작한 뒤에 한 번에 건너뛰는 프레임이 없고, 밀려남이 끝난 스냅샷을 받고 0.5초 안에 화면의 위치가 서버의 자리에 섭니다.
/// 긴 프레임은 밀려나기 시작한 스냅샷을 받는 때(긴 프레임이 없을 때의 시각)의 0.1초 앞에서 0.1초 뒤까지에서 시작합니다.
#[test]
fn a_long_frame_during_a_push_makes_no_ordinary_frame_cross_a_gap_at_once() {
    let tuning = boss_night();
    let Finale::Boss(boss) = &tuning.nights.finale else {
        panic!("the night has a boss");
    };
    let push_speed = boss.charge.push_tiles / boss.charge.push_secs;
    let mut failures = Vec::new();
    for posture in [
        Posture::Standing,
        Posture::WalkingWithThePush,
        Posture::WalkingAgainstThePush,
    ] {
        for lag in [Lag::new(0, 0), Lag::new(150, 0), Lag::new(150, 50)] {
            let (mut fastest, mut longest, mut slowest) = (0.0_f32, 0.0_f32, 0.0_f64);
            let mut pushes = 0;
            for phase in PHASES_MS {
                let even = Frames::new(60.0, phase, JITTERS_MS[1]);
                let mut link = Link::join(Setup::new(tuning.clone(), lag, even.clone(), 1));
                link.run_until(16.0, &script(posture));
                let Some(seen) = measure(&link, push_speed).map(|push| push.seen) else {
                    failures.push(format!("{posture:?} {lag:?} phase {phase}: no push"));
                    continue;
                };
                for offset in [-0.1, -0.05, 0.0, 0.05, 0.1] {
                    for secs in [0.1, 0.15, 0.25] {
                        let frames = Frames {
                            long: vec![(seen + offset, secs)],
                            ..even.clone()
                        };
                        let mut link = Link::join(Setup::new(tuning.clone(), lag, frames, 1));
                        link.run_until(16.0, &script(posture));
                        let Some(push) = measure(&link, push_speed) else {
                            failures.push(format!(
                                "{posture:?} {lag:?} phase {phase}, a {secs} s frame {offset} s from the push: no push"
                            ));
                            continue;
                        };
                        pushes += 1;
                        fastest = fastest.max(push.fastest);
                        longest = longest.max(push.longest_frame);
                        slowest = slowest.max(push.caught_up);
                        if push.fastest > 1.5 + 1e-3
                            || push.caught_up > 0.5
                            || push.off_the_server > GRID
                        {
                            failures.push(format!(
                                "{posture:?} {lag:?} phase {phase}, a {secs} s frame {offset} s from the push: the screen moved up to {:.2} times the push speed ({:.3} tiles in one ordinary frame), stood where the prediction is {:.3} s after the end, {:.4} tiles from the server",
                                push.fastest, push.longest_frame, push.caught_up, push.off_the_server
                            ));
                        }
                    }
                }
            }
            println!(
                "{posture:?} {lag:?} with a long frame near the push: {pushes} pushes; ordinary frames moved at most {fastest:.2} times the push speed and {longest:.3} tiles, and the shown position stood where the prediction is at most {slowest:.3} s after the snapshot that ended the push"
            );
        }
    }
    assert!(
        failures.is_empty(),
        "{} of them: {:#?}",
        failures.len(),
        &failures[..failures.len().min(20)]
    );
}
