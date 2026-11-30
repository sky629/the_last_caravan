//! 화면의 프레임이 고르지 않을 때의 시험입니다. 실제 화면처럼 프레임의 시각이 조금씩 흔들리고, 가끔 프레임 하나가 길어집니다.
//!
//! 키를 누르고 있는 동안 내 캐릭터는 긴 프레임 뒤에도 곧 다시 고르게 움직이고, 보내는 입력은 프레임 속도와 관계없이 같은 값입니다.

mod common;

use caravan_client_core::{Controls, Lag, Session};
use caravan_mock_link::{Frames, Link, Setup};
use caravan_protocol::{InputMsg, ServerLimits};
use caravan_rules::Tuning;
use common::{
    FRAME_RATES_DOWN_TO_30, GRID, JITTERS_MS, LONG_FRAME_SECS, PHASES_MS, ROUNDING, SEEDS, keys,
    quiet, speeds_east,
};

/// 긴 프레임의 길이(초)입니다. 입력 간격(50ms)보다 조금 긴 것부터 1초까지입니다.
const LONG_FRAMES: [f64; 4] = [0.067, 0.1, 0.25, 1.0];
/// 긴 프레임이 끝난 뒤 이 시간(초)부터 화면의 걸음이 다시 고르게 됩니다.
const SETTLED_AFTER: f64 = 0.2;

/// 첫 스냅샷을 받은 뒤 1초부터 동쪽(화면의 오른쪽 위)을 누르고 있습니다.
fn walk_east(_: usize, t: f64, _: &Session) -> Controls {
    if t < 1.0 {
        Controls::default()
    } else {
        keys(true, false, false, true, false)
    }
}

/// 첫 스냅샷을 받은 뒤 2초에 긴 프레임이 있는 화면입니다.
fn with_long_frame(fps: f64, phase: f64, jitter: f64, secs: f64) -> Frames {
    Frames {
        long: vec![(2.0, secs)],
        ..Frames::new(fps, phase, jitter)
    }
}

/// 긴 프레임이 끝난 시각(첫 스냅샷을 받은 뒤의 초)입니다. 그 프레임의 시간은 `secs`에서 흔들림만큼만 다릅니다.
fn end_of_long_frame(link: &Link, secs: f64) -> f64 {
    link.drawn
        .windows(2)
        .find(|pair| pair[1].at - pair[0].at > secs * 0.9)
        .map(|pair| link.since_began(pair[1].at))
        .expect("the long frame was drawn")
}

/// 동쪽으로 걷는 동안 프레임 하나가 길어져도, 긴 프레임이 끝나고 0.2초 뒤부터는 화면의 내 위치가 뒤로 가지 않고 프레임마다 평균의 0.5배에서 1.5배의 속도로 움직입니다.
/// 평균은 걷는 속도입니다. 끊겨서 두 입력 사이에 멈춰 있다가 한꺼번에 움직이는 화면은 이 조건을 지키지 못합니다.
/// 긴 프레임이 끝난 뒤 처음으로 고른 걸음이 이어지기 시작한 때까지의 시간도 잽니다.
#[test]
fn after_one_long_frame_my_player_walks_evenly_again_at_any_frame_rate() {
    let walk = Tuning::default().player.speed;
    let mut failures = Vec::new();
    for lag in [Lag::new(0, 0), Lag::new(150, 50)] {
        for secs in LONG_FRAMES {
            for fps in FRAME_RATES_DOWN_TO_30 {
                let (mut lowest, mut highest, mut backward) = (f32::MAX, f32::MIN, 0);
                let mut slowest_recovery: f64 = 0.0;
                for phase in PHASES_MS {
                    for seed in SEEDS {
                        let frames = with_long_frame(fps, phase, JITTERS_MS[1], secs);
                        let mut link = Link::join(Setup::new(quiet(), lag, frames, seed));
                        link.run_until(5.5, &walk_east);
                        let end = end_of_long_frame(&link, secs);
                        let all = speeds_east(&link, end, end + 2.2);
                        let speeds: Vec<f32> = all
                            .iter()
                            .filter(|(at, _)| *at > end + SETTLED_AFTER)
                            .map(|(_, speed)| *speed)
                            .collect();
                        let mean = speeds.iter().sum::<f32>() / speeds.len() as f32;
                        let low = speeds.iter().copied().fold(f32::MAX, f32::min) / walk;
                        let high = speeds.iter().copied().fold(f32::MIN, f32::max) / walk;
                        let back = speeds.iter().filter(|speed| **speed <= 0.0).count();
                        lowest = lowest.min(low);
                        highest = highest.max(high);
                        backward += back;
                        let recovery = all
                            .iter()
                            .filter(|(_, speed)| {
                                !(0.5 - ROUNDING..=1.5 + ROUNDING).contains(&(speed / walk))
                            })
                            .map(|(at, _)| at - end)
                            .fold(0.0, f64::max);
                        slowest_recovery = slowest_recovery.max(recovery);
                        if (mean - walk).abs() > walk * 0.1
                            || back > 0
                            || low < 0.5 - ROUNDING
                            || high > 1.5 + ROUNDING
                        {
                            failures.push(format!(
                                "{lag:?} long frame {secs} s at {fps} fps phase {phase} seed {seed}: mean {mean:.3}, {back} backward, {low:.3} to {high:.3} of the walking speed"
                            ));
                        }
                    }
                }
                println!(
                    "{lag:?}, one frame of {secs} s at {fps} fps with frames shaken by {} ms: from {SETTLED_AFTER} s after it, frame speeds {lowest:.3} to {highest:.3} of the walking speed and {backward} backward frames; every frame was even again {:.3} s after it at the latest",
                    JITTERS_MS[1], slowest_recovery
                );
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// 긴 프레임 동안의 움직임입니다.
#[derive(Clone, Copy, Debug)]
enum Stride {
    Walk,
    Sprint,
    /// 달리다가 2초에 Shift를 떼고 걷습니다.
    LetGoOfShift,
}

/// 첫 스냅샷을 받은 뒤 1초부터 3초까지 동쪽으로 움직이고 섭니다.
fn east(stride: Stride) -> impl Fn(usize, f64, &Session) -> Controls {
    move |_, t, _| {
        if !(1.0..3.0).contains(&t) {
            return Controls::default();
        }
        let sprint = match stride {
            Stride::Walk => false,
            Stride::Sprint => true,
            Stride::LetGoOfShift => t < 2.0,
        };
        keys(true, false, false, true, sprint)
    }
}

/// 긴 프레임의 모양(이름, 길이와 수)입니다. 하나만 길거나, 길이가 같은 프레임 여럿이 이어집니다.
const LONG_FRAME_SHAPES: [(&str, f64, usize); 8] = [
    ("0.15 s", 0.15, 1),
    ("0.2 s", 0.2, 1),
    ("0.25 s", 0.25, 1),
    ("0.3 s", 0.3, 1),
    ("0.4 s", 0.4, 1),
    ("0.25 s x 2", 0.25, 2),
    ("0.12 s x 6", 0.12, 6),
    ("0.25 s x 3", 0.25, 3),
];
/// 긴 프레임이 시작되는 때를 2초(Shift를 떼는 때)에서 이만큼(초) 앞으로 당깁니다.
const BEFORE_THE_RELEASE: [f64; 4] = [0.0, 0.01, 0.03, 0.06];

/// 걷거나 달리거나 Shift를 떼는 동안 프레임 하나가 0.15초에서 0.4초로 길어지거나 0.12초와 0.25초의 긴 프레임이 이어져도, 긴 프레임이 아닌 프레임에서 화면의 내 캐릭터는
/// 가장 빠른 속도(달리면서 이동 속도 버프를 받은 속도)의 1.5배보다 빠르게 움직이지 않습니다. 그래서 화면이 다시 고르게 돌기 시작한 뒤에 한 번에 건너뛰는 프레임이 없습니다.
/// 서버가 그동안 다시 쓴 입력의 걸음은 긴 프레임 안에서 옮기거나 따라가고, 멈춘 뒤 1.5초가 지나면 화면의 위치가 서버의 자리에 있습니다.
#[test]
fn after_long_frames_no_ordinary_frame_crosses_a_gap_at_once() {
    let fastest = quiet().motion().fastest_speed();
    let mut failures = Vec::new();
    for stride in [Stride::Walk, Stride::Sprint, Stride::LetGoOfShift] {
        for (shape, secs, count) in LONG_FRAME_SHAPES {
            for lag in [Lag::new(0, 0), Lag::new(150, 0), Lag::new(150, 50)] {
                let (mut runs, mut jumped, mut fastest_seen, mut off) = (0, 0, 0.0_f32, 0.0_f32);
                for fps in FRAME_RATES_DOWN_TO_30 {
                    for phase in PHASES_MS {
                        for before in BEFORE_THE_RELEASE {
                            let frames = Frames {
                                long: vec![(2.0 - before, secs); count],
                                ..Frames::new(fps, phase, JITTERS_MS[1])
                            };
                            let mut link = Link::join(Setup::new(quiet(), lag, frames, 1));
                            link.run_until(4.5, &east(stride));
                            runs += 1;
                            let mut jumps = Vec::new();
                            for pair in link.drawn.windows(2) {
                                let dt = pair[1].at - pair[0].at;
                                if dt > LONG_FRAME_SECS || dt <= 0.0 {
                                    continue;
                                }
                                let moved = pair[1].pos.distance(pair[0].pos);
                                let times = moved / dt as f32 / fastest;
                                fastest_seen = fastest_seen.max(times);
                                if times > 1.5 * (1.0 + ROUNDING) {
                                    jumps.push((link.since_began(pair[1].at), moved));
                                }
                            }
                            let last = link.drawn.last().expect("frames were drawn").pos;
                            let server = link.received.last().expect("snapshots arrived").pos;
                            off = off.max(last.distance(server));
                            if !jumps.is_empty() {
                                jumped += 1;
                            }
                            if !jumps.is_empty() || last.distance(server) > GRID {
                                failures.push(format!(
                                    "{stride:?}, long frames {shape} from {:.2} s, {lag:?}, {fps} fps, phase {phase}: ordinary frames crossed (time, tiles) {jumps:.3?}; the screen ends {:.4} tiles from the server",
                                    2.0 - before,
                                    last.distance(server)
                                ));
                            }
                        }
                    }
                }
                println!(
                    "{stride:?} with long frames {shape} on {lag:?}: {jumped} of {runs} runs crossed a gap at once in an ordinary frame; ordinary frames moved at most {fastest_seen:.2} times the fastest speed; the screen ended at most {off:.4} tiles from the server"
                );
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} of them: {:#?}",
        failures.len(),
        &failures[..failures.len().min(20)]
    );
}

/// 순서 번호를 뺀 입력입니다. 서버는 이 값이 앞의 입력과 다르면 조작으로 봅니다(`MemberInput::accept`).
fn content(input: &InputMsg) -> InputMsg {
    InputMsg { seq: 0, ..*input }
}

/// W를 누르고 있습니다. 지면에서 북동쪽이고, 방향의 두 성분이 1이나 0이 아니므로 누른 시간을 더하는 반올림이 방향의 마지막 비트를 바꿀 수 있습니다.
fn hold_w(_: usize, t: f64, _: &Session) -> Controls {
    if t < 1.0 {
        Controls::default()
    } else {
        keys(true, false, false, false, false)
    }
}

/// 한 방향을 누르고만 있는 동안 보낸 입력은 순서 번호를 빼면 비트까지 같습니다. 프레임 속도, 프레임 시각의 흔들림, 어긋남과 관계없습니다.
/// 누르기 시작한 입력은 그 입력 간격의 일부만 누른 것이므로 빼고, 그다음 입력부터 셉니다. 마차에 막혀 미끄러지거나 서 있어도 입력은 같습니다.
#[test]
fn holding_one_key_sends_the_same_input_bit_for_bit_at_any_frame_rate() {
    let mut failures = Vec::new();
    for fps in FRAME_RATES_DOWN_TO_30 {
        for jitter in JITTERS_MS {
            let (mut held_inputs, mut changed) = (0, 0);
            for phase in PHASES_MS {
                let frames = Frames::new(fps, phase, jitter);
                let mut link = Link::join(Setup::new(quiet(), Lag::new(0, 0), frames, 1));
                link.run_until(4.0, &hold_w);
                let held: Vec<InputMsg> = link
                    .sent
                    .iter()
                    .filter(|sent| link.since_began(sent.at) > 1.1)
                    .map(|sent| content(&sent.input))
                    .collect();
                held_inputs += held.len();
                let differing = held.windows(2).filter(|pair| pair[0] != pair[1]).count();
                changed += differing;
                if held.len() < 50 || differing > 0 {
                    failures.push(format!(
                        "{fps} fps jitter {jitter} ms phase {phase}: {differing} of {} inputs differ from the one before: {:?}",
                        held.len(),
                        held.windows(2).find(|pair| pair[0] != pair[1])
                    ));
                }
            }
            println!(
                "holding a key at {fps} fps with frames shaken by {jitter} ms over {} phases: {changed} of {held_inputs} inputs differ from the one before apart from the sequence number",
                PHASES_MS.len()
            );
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// 야영지에서 W를 누르고만 있는 사람은 프레임 속도와 관계없이 조작하지 않는 사람이므로, 조작이 없는 시간이 지나면 자리를 비운 것으로 보입니다.
/// 서버는 앞의 입력과 내용이 달라진 입력만 조작으로 셉니다. 누른 방향이 입력마다 다른 비트로 실리면 프레임 속도에 따라 판정이 달라집니다.
#[test]
fn holding_a_key_in_the_camp_is_not_an_operation_at_any_frame_rate() {
    let limits = ServerLimits {
        camp_idle: std::time::Duration::from_secs(2),
        ..ServerLimits::default()
    };
    let mut failures = Vec::new();
    for fps in FRAME_RATES_DOWN_TO_30 {
        for jitter in JITTERS_MS {
            for phase in [0.0, 18.75, 37.5] {
                let setup = Setup {
                    limits,
                    ..Setup::new(
                        Tuning::default(),
                        Lag::new(0, 0),
                        Frames::new(fps, phase, jitter),
                        1,
                    )
                };
                let mut link = Link::join(setup);
                link.run_until(6.5, &hold_w);
                let joined = link.session().joined().expect("in the room");
                let here = joined
                    .roster
                    .iter()
                    .find(|member| member.id == joined.welcome.you)
                    .map(|member| member.here);
                if here != Some(false) {
                    failures.push(format!(
                        "{fps} fps jitter {jitter} ms phase {phase}: holding W for 5.5 s with a camp idle time of 2 s leaves me here = {here:?}"
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
