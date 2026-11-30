//! 스냅샷에서 되살린 이동 상태를 서버의 이동 상태와 견주는 도구입니다.
//!
//! 테스트 파일마다 이 모듈을 따로 컴파일하므로, 한 파일이 쓰지 않는 함수는 사용하지 않는 코드로 경고됩니다.
#![allow(dead_code)]

use caravan_protocol::WireAngle;
use caravan_rules::{Condition, Motion, Vec2, Work};

/// 비트까지 견주려고 실수를 정수로 바꿉니다. `0.0`과 `-0.0`도 다릅니다.
pub fn bits(v: Vec2) -> [u32; 2] {
    [v.x.to_bits(), v.y.to_bits()]
}

/// 되살린 이동 상태가 서버의 `Player::motion()`과 비트까지 같은지 견줍니다. 보는 방향은 256단계로 줄어서 전송되므로 같은 단계인지 견줍니다.
pub fn assert_restored_is_served(restored: &Motion, served: &Motion, context: &str) {
    assert_eq!(bits(restored.pos), bits(served.pos), "{context}");
    assert_eq!(
        WireAngle::from_direction(restored.facing),
        WireAngle::from_direction(served.facing),
        "{context}"
    );
    match (restored.condition, served.condition) {
        (
            Condition::Alive {
                stamina: restored_stamina,
                work: restored_work,
                swift: restored_swift,
            },
            Condition::Alive {
                stamina: served_stamina,
                work: served_work,
                swift: served_swift,
            },
        ) => {
            assert_eq!(restored_stamina, served_stamina, "{context}");
            assert_eq!(restored_swift, served_swift, "{context}");
            match (restored_work, served_work) {
                (Work::Free, Work::Free) | (Work::Busy, Work::Busy) => {}
                (
                    Work::Knocked {
                        step: restored_step,
                        ticks_left: restored_left,
                    },
                    Work::Knocked {
                        step: served_step,
                        ticks_left: served_left,
                    },
                ) => {
                    assert_eq!(bits(restored_step), bits(served_step), "{context}");
                    assert_eq!(restored_left, served_left, "{context}");
                }
                other => panic!("{context}: work {other:?}"),
            }
        }
        (Condition::Downed, Condition::Downed) | (Condition::Dead, Condition::Dead) => {}
        other => panic!("{context}: condition {other:?}"),
    }
}
