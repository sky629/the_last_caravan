//! 모의 연결의 시험들이 함께 쓰는 수치표와 조작과 조건입니다.

#![allow(dead_code)]

use caravan_client_core::{Controls, screen_dir_to_ground};
use caravan_mock_link::Link;
use caravan_rules::{Start, Tuning, Vec2};

pub const GRID: f32 = 1.0 / 128.0;
pub const FRAME_RATES: [f64; 3] = [60.0, 144.0, 50.0];
/// 프레임이 드물수록 나빠지는 일(긴 프레임 뒤, 멈춘 뒤)을 보는 시험은 30fps의 화면도 봅니다.
pub const FRAME_RATES_DOWN_TO_30: [f64; 4] = [60.0, 144.0, 50.0, 30.0];
/// 프레임마다 잰 속도의 반올림 오차보다 큰 비율입니다. 속도는 30~45타일 근처의 `f32` 위치 둘의 차이이므로, 144fps의 걸음에서 1만분의 2 안쪽만큼 어긋납니다.
pub const ROUNDING: f32 = 1e-3;
/// 첫 프레임의 시각(ms)입니다. 서버 Tick 간격(50ms)을 여덟으로 나눕니다.
pub const PHASES_MS: [f64; 8] = [0.0, 6.25, 12.5, 18.75, 25.0, 31.25, 37.5, 43.75];
pub const SEEDS: [u32; 3] = [1, 2, 3];
/// 프레임의 시각이 정해진 때에서 흔들리는 폭(ms)입니다. 정확한 시각과, 실제 화면처럼 앞뒤로 2ms 안쪽에서 흔들리는 시각입니다.
pub const JITTERS_MS: [f64; 2] = [0.0, 2.0];
/// 이보다 긴 프레임(초)은 긴 프레임입니다. 입력 간격(50ms)이고, 30fps의 프레임(흔들림까지 35ms)보다 길고 시험이 넣는 가장 짧은 긴 프레임(67ms)보다 짧습니다.
pub const LONG_FRAME_SECS: f64 = 0.05;

/// 낮에 시작하는 원정입니다. 몬스터와 상자는 없습니다.
pub fn quiet() -> Tuning {
    let mut tuning = Tuning::default();
    tuning.camp.start = Start::AtOnce;
    tuning.guards.per_node = 0;
    tuning.guards.per_chest = 0;
    tuning.loot.chests_per_day = 0;
    tuning
}

/// 화면의 방향 키입니다. 화면 위는 지면의 북동쪽, 오른쪽은 남동쪽입니다.
pub fn keys(up: bool, down: bool, left: bool, right: bool, sprint: bool) -> Controls {
    Controls {
        up,
        down,
        left,
        right,
        sprint,
        ..Controls::default()
    }
}

/// 여덟 방향의 키 가운데 지면에서 `toward`에 가장 가까운 방향의 키입니다.
pub fn keys_toward(toward: Vec2) -> Controls {
    let mut best = (f32::MIN, Controls::default());
    for (up, down, left, right) in [
        (true, false, false, false),
        (false, true, false, false),
        (false, false, true, false),
        (false, false, false, true),
        (true, false, false, true),
        (true, false, true, false),
        (false, true, false, true),
        (false, true, true, false),
    ] {
        let screen = Vec2::new(
            f32::from(right) - f32::from(left),
            f32::from(up) - f32::from(down),
        );
        let along = screen_dir_to_ground(screen).dot(toward);
        if along > best.0 {
            best = (along, keys(up, down, left, right, false));
        }
    }
    best.1
}

/// 첫 스냅샷을 받은 뒤 `from`초부터 `to`초까지, 프레임마다 그 프레임이 끝난 시각과 화면의 내 위치가 동쪽으로 움직인 속도(초당 타일)입니다.
pub fn speeds_east(link: &Link, from: f64, to: f64) -> Vec<(f64, f32)> {
    let drawn: Vec<_> = link
        .drawn
        .iter()
        .filter(|drawn| (from..=to).contains(&link.since_began(drawn.at)))
        .collect();
    drawn
        .windows(2)
        .map(|pair| {
            let speed = (pair[1].pos.x - pair[0].pos.x) / (pair[1].at - pair[0].at) as f32;
            (link.since_began(pair[1].at), speed)
        })
        .collect()
}
