//! 걷거나 달리다가 멈춘 뒤의 화면입니다. 멈추면 화면의 내 위치가 곧 예측과 같아져서 더는 바뀌지 않고, 걷는 그림이 서 있는 그림으로 바뀝니다.

mod common;

use caravan_client_core::{Controls, Gait, Lag, Session};
use caravan_mock_link::{Frames, Link, Setup};
use common::{
    FRAME_RATES_DOWN_TO_30, JITTERS_MS, PHASES_MS, ROUNDING, SEEDS, keys, quiet, speeds_east,
};

/// 걷기 시작해서 멈추기까지의 시간(초)입니다.
const WALK_SECS: f64 = 0.6;
/// 멈춘 뒤 다시 걷기 시작하기까지의 시간(초)입니다.
const STAND_SECS: f64 = 1.4;
/// 예측이 마지막으로 바뀐 뒤 이 시간(초) 안에 화면의 위치가 더는 바뀌지 않고 걷는 그림이 서 있는 그림이 됩니다.
const STANDS_WITHIN: f64 = 0.2;

/// 멈추기 전에 하는 일입니다.
#[derive(Clone, Copy, Debug)]
enum Run {
    /// 걷다가 멈춥니다.
    Walk,
    /// 걷다가 달리고, 달리던 채로 멈춥니다.
    SprintToTheEnd,
    /// 달리다가 Shift를 떼고 걷다가 멈춥니다.
    LetGoOfShift,
}

/// 첫 스냅샷을 받은 뒤 1초부터 2초마다 동쪽으로 0.6초 동안 움직이고 1.4초 동안 서 있습니다.
fn script(run: Run) -> impl Fn(usize, f64, &Session) -> Controls {
    move |_, t, _| {
        if t < 1.0 {
            return Controls::default();
        }
        let into = (t - 1.0) % (WALK_SECS + STAND_SECS);
        if into >= WALK_SECS {
            return Controls::default();
        }
        let sprint = match run {
            Run::Walk => false,
            Run::SprintToTheEnd => into > 0.3,
            Run::LetGoOfShift => into < 0.3,
        };
        keys(true, false, false, true, sprint)
    }
}

/// 한 번 멈춘 뒤의 결과입니다.
struct Stop {
    /// 멈춘 시각(첫 스냅샷을 받은 뒤의 초)입니다.
    at: f64,
    /// 멈춘 뒤 예측이 마지막으로 바뀐 때까지의 시간(초)입니다. 멈춘 뒤에 보낸 입력과 서버만 아는 일의 스냅샷이 예측을 바꿉니다.
    settled: f64,
    /// 예측이 마지막으로 바뀐 뒤 화면의 위치가 마지막으로 바뀐 때까지의 시간(초)입니다. 그 뒤로 바뀌지 않았으면 0입니다.
    last_move: f64,
    /// 예측이 마지막으로 바뀐 뒤 걷는 그림이 마지막으로 보인 때까지의 시간(초)입니다.
    last_walking: f64,
}

/// 멈출 때마다, 다시 걷기 시작하기 전까지 화면의 위치와 걷는 그림이 언제 멈췄는지 셉니다.
/// 걷는 그림은 화면이 쓰는 판정(`Gait::walking`)에 프레임마다 그린 위치를 넣어서 정합니다.
fn stops(link: &Link) -> Vec<Stop> {
    let mut gait = Gait::default();
    let frames: Vec<(f64, bool, caravan_rules::Vec2, caravan_rules::Vec2)> = link
        .drawn
        .iter()
        .map(|drawn| {
            let walking = gait.walking(drawn.pos, drawn.at);
            (
                link.since_began(drawn.at),
                walking,
                drawn.pos,
                drawn.predicted,
            )
        })
        .collect();
    let mut stops = Vec::new();
    let mut at = 1.0 + WALK_SECS;
    while at + STAND_SECS < link.elapsed() {
        let until = at + STAND_SECS;
        let standing: Vec<_> = frames
            .iter()
            .enumerate()
            .filter(|(_, (t, ..))| (at..until).contains(t))
            .collect();
        let changed = |pick: fn(
            &(f64, bool, caravan_rules::Vec2, caravan_rules::Vec2),
        ) -> caravan_rules::Vec2| {
            standing
                .iter()
                .filter(|(index, frame)| *index > 0 && pick(frame) != pick(&frames[index - 1]))
                .map(|(_, frame)| frame.0)
                .fold(at, f64::max)
        };
        let settled = changed(|frame| frame.3);
        let last_move = changed(|frame| frame.2);
        let last_walking = standing
            .iter()
            .filter(|(_, frame)| frame.1)
            .map(|(_, frame)| frame.0)
            .fold(settled, f64::max);
        stops.push(Stop {
            at,
            settled: settled - at,
            last_move: (last_move - settled).max(0.0),
            last_walking: last_walking - settled,
        });
        at = until + WALK_SECS;
    }
    stops
}

fn percentile(values: &mut [f64], share: f64) -> f64 {
    values.sort_by(f64::total_cmp);
    values[((values.len() - 1) as f64 * share).round() as usize]
}

/// 멈추면 예측이 마지막으로 바뀐 뒤 0.2초 안에 화면의 위치가 예측과 같아져서 더는 바뀌지 않고, 걷는 그림이 서 있는 그림으로 바뀝니다.
/// 걷다가 멈출 때, 달리다가 멈출 때, 달리다가 Shift를 떼고 걷다가 멈출 때, 그리고 서버가 입력을 다시 쓰거나 합쳐서 예측이 멈춘 뒤에 고쳐질 때가 모두 들어 있습니다.
/// 화면의 위치가 픽셀보다 작게 남은 차이를 오래 줄이거나, 눈에 보이지 않게 움직이는 동안 걷는 그림이 돌면 이 조건을 지키지 못합니다.
#[test]
fn after_a_stop_the_shown_position_stops_changing_and_the_walking_picture_stands_soon() {
    let mut failures = Vec::new();
    for run in [Run::Walk, Run::SprintToTheEnd, Run::LetGoOfShift] {
        for (lag, seeds) in [
            (Lag::new(0, 0), &SEEDS[..1]),
            (Lag::new(150, 0), &SEEDS[..1]),
            (Lag::new(150, 50), &SEEDS[..]),
        ] {
            let (mut settled, mut moves, mut walks) = (Vec::new(), Vec::new(), Vec::new());
            for fps in FRAME_RATES_DOWN_TO_30 {
                for jitter in JITTERS_MS {
                    for phase in PHASES_MS {
                        for &seed in seeds {
                            let frames = Frames::new(fps, phase, jitter);
                            let mut link = Link::join(Setup::new(quiet(), lag, frames, seed));
                            link.run_until(9.5, &script(run));
                            for stop in stops(&link) {
                                if stop.last_move > STANDS_WITHIN
                                    || stop.last_walking > STANDS_WITHIN
                                {
                                    failures.push(format!(
                                        "{run:?} {lag:?} {fps} fps jitter {jitter} ms phase {phase} seed {seed}, stop at {:.2} s: the prediction settled {:.3} s after it, then the shown position last moved {:.3} s and the walking picture was last shown {:.3} s later",
                                        stop.at, stop.settled, stop.last_move, stop.last_walking
                                    ));
                                }
                                settled.push(stop.settled);
                                moves.push(stop.last_move);
                                walks.push(stop.last_walking);
                            }
                        }
                    }
                }
            }
            println!(
                "{run:?} {lag:?}: {} stops over {} frame rates, 2 frame clocks and {} phases; the prediction settled a median {:.3} s and at most {:.3} s after the stop; from then the shown position last moved a median {:.3} s, 90% {:.3} s, at most {:.3} s later and the walking picture stood a median {:.3} s, at most {:.3} s later",
                moves.len(),
                FRAME_RATES_DOWN_TO_30.len(),
                PHASES_MS.len(),
                percentile(&mut settled, 0.5),
                percentile(&mut settled, 1.0),
                percentile(&mut moves, 0.5),
                percentile(&mut moves, 0.9),
                percentile(&mut moves, 1.0),
                percentile(&mut walks, 0.5),
                percentile(&mut walks, 1.0),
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

/// 달리다가 동쪽 키를 누른 채로 Shift를 떼면, 화면의 내 위치는 그 프레임과 그 뒤에 뒤로 가지 않습니다.
/// 서버만 아는 일이 없었으면 걷는 속도보다 느려지지도 않습니다. 그 입력 간격의 남은 시간은 달리고, 다음 간격부터 걷기 때문입니다.
/// 모으던 입력을 걷는 속도로 다시 계산해서 이미 그린 걸음을 되돌리면, 화면은 뒤로 가지 않더라도 그 차이를 줄이는 동안 걷는 속도보다 느리게 움직입니다.
#[test]
fn letting_go_of_shift_while_walking_never_moves_my_player_backwards_or_slower_than_walking() {
    let walk = quiet().player.speed;
    let mut failures = Vec::new();
    let (mut frames_seen, mut slowest, mut releases_compared) = (0, f32::MAX, 0);
    for (lag, seeds) in [
        (Lag::new(0, 0), &SEEDS[..1]),
        (Lag::new(150, 0), &SEEDS[..1]),
        (Lag::new(150, 50), &SEEDS[..]),
    ] {
        for fps in FRAME_RATES_DOWN_TO_30 {
            for jitter in JITTERS_MS {
                for phase in PHASES_MS {
                    for &seed in seeds {
                        let frames = Frames::new(fps, phase, jitter);
                        let mut link = Link::join(Setup::new(quiet(), lag, frames, seed));
                        link.run_until(9.5, &script(Run::LetGoOfShift));
                        let events = link.server_only_ticks();
                        let mut start = 1.0;
                        while start + WALK_SECS < link.elapsed() {
                            let released = start + 0.3;
                            let walked = speeds_east(&link, start + 0.25, start + WALK_SECS);
                            frames_seen += walked.len();
                            if let Some((at, speed)) = walked.iter().find(|(_, speed)| *speed < 0.0)
                            {
                                failures.push(format!(
                                    "{lag:?} {fps} fps jitter {jitter} ms phase {phase} seed {seed}: at {at:.3} s, after Shift went up at {released:.3} s, the shown position moved west at {speed:.3} tiles a second"
                                ));
                            }
                            // 놓기 전 0.5초부터 놓은 뒤까지 서버만 아는 일의 스냅샷을 받지 않았으면, 화면의 걸음은 예측의 걸음입니다.
                            let quiet_link = !link.received.iter().any(|received| {
                                events.contains(&received.tick)
                                    && (released - 0.5..start + WALK_SECS)
                                        .contains(&link.since_began(received.at))
                            });
                            if quiet_link {
                                releases_compared += 1;
                                let after = walked.iter().filter(|(at, _)| *at > released);
                                if let Some((at, speed)) = after
                                    .clone()
                                    .find(|(_, speed)| *speed < walk * (1.0 - ROUNDING))
                                {
                                    failures.push(format!(
                                        "{lag:?} {fps} fps jitter {jitter} ms phase {phase} seed {seed}: at {at:.3} s, after Shift went up at {released:.3} s, the shown position walked {speed:.3} tiles a second"
                                    ));
                                }
                                slowest = after.map(|(_, speed)| *speed).fold(slowest, f32::min);
                            }
                            start += WALK_SECS + STAND_SECS;
                        }
                    }
                }
            }
        }
    }
    println!(
        "{frames_seen} frames around letting go of Shift while walking; {releases_compared} releases with nothing only the server knows walked at least {slowest:.3} tiles a second against {walk}; {} failures",
        failures.len()
    );
    assert!(releases_compared > 100, "{releases_compared}");
    assert!(failures.is_empty(), "{failures:#?}");
}
