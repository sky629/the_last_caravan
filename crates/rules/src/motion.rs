//! 플레이어 한 명의 한 Tick 이동입니다. 서버는 Tick마다 플레이어마다 `advance`를 한 번 부릅니다.
//!
//! 이동의 식은 이 파일에만 있습니다. 달리는지 정하기, 달리기 게이지를 줄이거나 채우기, 밀려나는 걸음, 걷기와 기기의 속도, 충돌을 이 순서로 합니다.
//! `advance`는 `Sim`이 아니라 `Motion`과 타일 지도와 수치(`MotionTuning`)만 읽으므로, `Sim` 없이도 서버와 같은 식을 부를 수 있습니다.
//! 서버는 `Player`에서 `Motion`을 꺼내(`Player::motion`) 부르고 결과를 되돌려 씁니다(`Player::apply_motion`).
//!
//! `Motion`은 이동을 정하는 상태 전체입니다. `Player::motion`이 `Player`와 `Life::Alive`와 `Interaction`의 모든 필드를 하나씩 받아서 나누고,
//! 버프는 `PlayerBuffs::moves_faster`가 모든 필드를 받아서 나누므로, 서버의 상태에 필드를 더하고 이동에 반영할지 정하지 않으면 컴파일되지 않습니다.
//!
//! 이동이 읽는 입력은 `PlayerInput`의 `move_dir`, `aim`, `sprint`뿐입니다. 부활, 수리, 채집, 건설, 상자 열기가 시작되고 끝나는 때는 서버의 판정이므로
//! `Work::Busy`로만 나타납니다. 이동 속도 버프가 시작되고 끝나는 때도 서버가 정하고, `Condition::Alive::swift`로만 나타납니다.

use crate::collision::move_circle;
use crate::input::PlayerInput;
use crate::math::{Rect, Vec2};
use crate::stamina::Stamina;
use crate::tuning::{MAX_PLAYER_STEPS_PER_TICK, check_not_negative, check_positive};
use crate::world::TileMap;

/// `MotionTuning`을 이루는 수치입니다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionParts {
    pub tick_hz: u32,
    /// 플레이어 몸의 반지름입니다.
    pub radius: f32,
    /// 걷는 속도(초당 타일)입니다.
    pub walk_speed: f32,
    /// 쓰러진 플레이어가 기는 속도(초당 타일)입니다.
    pub crawl_speed: f32,
    /// 달리는 속도는 걷는 속도에 이 값을 곱한 값입니다.
    pub sprint_multiplier: f32,
    /// 이동 속도 버프는 걷거나 달리는 속도에 이 값을 곱합니다.
    pub swift_multiplier: f32,
    /// 가득 찬 게이지로 달릴 수 있는 Tick 수입니다.
    pub sprint_ticks: u32,
    /// 빈 게이지가 가득 차는 데 걸리는 Tick 수입니다.
    pub refill_ticks: u32,
}

/// 이동 계산이 읽는 수치 전부입니다. `new`가 이동의 전제를 검사하므로, 이 타입의 값으로 걷고 기는 한 Tick의 이동은 걸음의 수에 끝이 있고 벽을 건너뛰지 않습니다.
/// 밀려나는 걸음(`Work::Knocked::step`)은 수치가 아니라 `Motion`이 가지므로 이 검사 밖에 있습니다. `slide`가 걸음의 수를 `MAX_PLAYER_STEPS_PER_TICK`보다 하나 많은 수로 자르므로 어떤 `Motion`이든 이동 계산은 끝나지만,
/// 한 Tick에 반지름의 그 배수보다 한 배 넘게 더 밀려나는 걸음은 반지름보다 긴 걸음으로 나뉘어 벽을 건너뛸 수 있습니다. 서버는 밀려나는 걸음도 `Tuning::validate`로 검사합니다.
/// 서버는 `Tuning::motion`으로 만듭니다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionTuning {
    parts: MotionParts,
}

impl MotionTuning {
    /// 수치가 이동의 전제를 지키는지 검사하고, 어긋난 첫 항목을 설명하는 문장을 돌려줍니다.
    /// 가장 중요한 전제는 「걸음의 수에 끝이 있다」입니다. 플레이어는 한 Tick의 이동이 반지름 이상이면 반지름보다 짧은 같은 길이의 걸음으로 나누어 옮기므로,
    /// 가장 빠른 한 Tick의 거리(달리면서 이동 속도 버프를 받은 경우)는 반지름의 `MAX_PLAYER_STEPS_PER_TICK`배보다 짧아야 합니다. 방향을 곱한 거리는 반올림 때문에 이 한도를 아주 조금 넘을 수 있으므로 `slide`는 한도보다 하나 많은 걸음까지 나누고, 그래서 검사를 통과한 수치에서는 걸음의 수를 자르지 않습니다.
    /// 음수 속도는 목표의 반대쪽으로 걷게 하고, NaN은 아래의 모든 비교를 거짓으로 만들어 검사를 통과하므로 먼저 거절합니다.
    pub fn new(parts: MotionParts) -> Result<MotionTuning, String> {
        let MotionParts {
            tick_hz,
            radius,
            walk_speed,
            crawl_speed,
            sprint_multiplier,
            swift_multiplier,
            sprint_ticks,
            refill_ticks,
        } = parts;
        if tick_hz == 0 {
            return Err("tick_hz must be at least 1".to_string());
        }
        check_not_negative("player speed", walk_speed)?;
        check_not_negative("player crawl_speed", crawl_speed)?;
        check_positive("player radius", radius)?;
        // 몸의 반지름이 0.5보다 작아야 비어 있는 타일의 중심을 따라 걷는 몸이 이웃한 막힌 타일에 걸리지 않습니다.
        if radius >= 0.5 {
            return Err(format!(
                "player radius must be shorter than half a tile, but it is {radius}"
            ));
        }
        if !(sprint_multiplier.is_finite() && sprint_multiplier >= 1.0) {
            return Err(format!(
                "sprint speed_multiplier must be a finite number of at least 1, but it is {sprint_multiplier}"
            ));
        }
        if !(swift_multiplier.is_finite() && swift_multiplier >= 1.0) {
            return Err(format!(
                "effects swift_speed_factor must be a finite number of at least 1, but it is {swift_multiplier}"
            ));
        }
        if sprint_ticks == 0
            || refill_ticks == 0
            || sprint_ticks.checked_mul(refill_ticks).is_none()
        {
            return Err(format!(
                "the sprint gauge ({sprint_ticks} ticks times {refill_ticks} ticks) must be at least one tick each and small enough to count"
            ));
        }
        let tuning = MotionTuning { parts };
        let radii = tuning.tick_distance(tuning.fastest_speed()) / radius;
        if radii >= MAX_PLAYER_STEPS_PER_TICK {
            return Err(format!(
                "player speed must move a player fewer than {MAX_PLAYER_STEPS_PER_TICK} body radii in one tick, but the fastest player moves {radii}"
            ));
        }
        Ok(tuning)
    }

    pub fn parts(&self) -> MotionParts {
        self.parts
    }

    /// 플레이어가 스스로 움직이는 가장 빠른 속도(초당 타일)입니다. 달리면서 이동 속도 버프를 받은 속도와 기는 속도 가운데 큰 값입니다.
    pub fn fastest_speed(&self) -> f32 {
        let parts = self.parts;
        (parts.walk_speed * parts.sprint_multiplier * parts.swift_multiplier).max(parts.crawl_speed)
    }

    /// 속도(초당 타일)로 한 Tick에 움직이는 거리입니다. 걸음의 수를 검사하는 `new`와 걸음을 나누는 `advance`가 이 식 하나를 씁니다.
    /// 한 Tick이 나타내는 시간(초)은 `Tuning::dt`와 같은 식입니다.
    fn tick_distance(&self, speed: f32) -> f32 {
        speed * (1.0 / self.parts.tick_hz as f32)
    }
}

/// 한 플레이어의 이동을 정하는 상태 전체입니다. 위치와 보는 방향은 생명 상태와 관계없이 있고, 나머지는 `Condition`의 상태마다 그 상태에서 의미가 있는 값만 가집니다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// 지면 좌표(타일)입니다.
    pub pos: Vec2,
    /// 마지막으로 조준한 방향입니다.
    pub facing: Vec2,
    pub condition: Condition,
}

/// 이동을 정하는 생명 상태입니다. `Life`와 같은 모양으로 상태마다 가진 값이 다릅니다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Condition {
    /// 걷고 달립니다. 쓰러지면 게이지와 버프가 사라지므로 이 상태만 가집니다.
    Alive {
        stamina: Stamina,
        work: Work,
        /// 이동 속도 버프를 받고 있는지입니다. 버프가 끝나는 때는 `advance`가 알지 못하고 서버가 정합니다.
        swift: bool,
    },
    /// 기어서만 움직입니다.
    Downed,
    /// 움직이지 못합니다.
    Dead,
}

/// 살아 있는 플레이어가 하고 있는 일 가운데 이동을 바꾸는 것입니다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Work {
    /// 하고 있는 일이 없어서 걷고 달립니다.
    Free,
    /// 부활, 수리, 채집, 건설, 상자 열기를 하고 있어서 스스로 움직이지 못합니다.
    Busy,
    /// 공격에 맞아서 Tick마다 `step`씩 밀려나는 중이고, `ticks_left`걸음이 남았습니다. 스스로 움직이지 못합니다.
    Knocked { step: Vec2, ticks_left: u32 },
}

/// 밀려날 걸음이 남았는지입니다. 마지막 걸음을 마친 값(`ticks_left`가 0)은 다음 Tick에 버려지고 그 Tick부터 조작이 듣습니다.
pub(crate) fn knock_pending(ticks_left: u32) -> bool {
    ticks_left > 0
}

/// `motion`을 입력 하나가 나타내는 한 Tick만큼 진행합니다. 순서는 다음과 같습니다.
/// 1. 조준이 있으면 보는 방향을 바꿉니다.
/// 2. 살아 있으면 달리는지 정합니다. 하고 있는 일이 없고, 움직이려 하고, 달리기 키를 누르고 있고, 게이지에 한 Tick을 달릴 만큼이 남아 있어야 달립니다.
///    달리면 게이지가 줄고, 달리기 키를 떼고 있으면 찹니다. 키를 누르고 있지만 달리지 못하는 동안에는 줄지도 차지도 않으므로,
///    빈 게이지에서 키를 누르고 있어도 달리기와 걷기가 번갈아 나오지 않고 걷기만 합니다.
/// 3. 밀려나는 중이면 한 걸음 밀려납니다. 걷는 것과 같은 충돌 규칙을 쓰므로 막힌 타일과 맵의 끝은 지나가지 못하고, 비스듬히 부딪히면 벽을 따라 미끄러집니다.
///    막혀서 나아가지 못해도 남은 걸음은 줄기 때문에, 벽에 등을 댄 플레이어도 같은 시간 동안 조작하지 못합니다. 다른 플레이어와 몬스터의 몸은 걸을 때와 같이 막지 않습니다.
/// 4. 하고 있는 일이 없으면 걷거나 달리고(쓰러졌으면 기고), 한 Tick의 이동이 반지름 이상이면 반지름보다 짧은 같은 길이의 걸음으로 나누어 옮깁니다.
///
/// 입력이 없는 Tick은 `PlayerInput::default()`로 부릅니다. 아무것도 누르지 않은 것이므로 달리기 게이지가 찹니다.
pub fn advance(motion: &mut Motion, input: &PlayerInput, tiles: &TileMap, t: &MotionTuning) {
    let Motion {
        pos,
        facing,
        condition,
    } = motion;
    if let Some(aim) = input.aim.get() {
        *facing = aim;
    }
    let parts = t.parts();
    let direction = input.move_dir.get();
    let mut scratch = Vec::new();
    let speed = match condition {
        Condition::Alive {
            stamina,
            work,
            swift,
        } => {
            // 마지막 걸음을 마친 밀려남은 이 Tick의 처음에 버려집니다. 서버는 `update_interactions`에서 이미 버렸으므로 `move_players`는 이 값을 만나지 않고,
            // Tick이 끝난 뒤의 `Player::motion()`에서 시작하는 계산이 이 값을 만납니다.
            if let Work::Knocked { ticks_left, .. } = work
                && !knock_pending(*ticks_left)
            {
                *work = Work::Free;
            }
            let sprinting = input.sprint
                && direction != Vec2::ZERO
                && matches!(work, Work::Free)
                && stamina.can_spend(t);
            if sprinting {
                stamina.spend(t);
            } else if !input.sprint {
                stamina.refill(t);
            }
            match work {
                Work::Free => {
                    let mut speed = parts.walk_speed;
                    if sprinting {
                        speed *= parts.sprint_multiplier;
                    }
                    if *swift {
                        speed *= parts.swift_multiplier;
                    }
                    speed
                }
                Work::Busy => 0.0,
                Work::Knocked { step, ticks_left } => {
                    *pos = slide_with(*pos, *step, tiles, t, &mut scratch);
                    *ticks_left = ticks_left.saturating_sub(1);
                    0.0
                }
            }
        }
        Condition::Downed => parts.crawl_speed,
        Condition::Dead => 0.0,
    };
    if speed > 0.0 {
        *pos = slide_with(
            *pos,
            direction * t.tick_distance(speed),
            tiles,
            t,
            &mut scratch,
        );
    }
}

/// 원을 `delta`만큼 옮깁니다. `delta`가 반지름 이상이면 반지름보다 짧은 같은 길이의 걸음으로 나누고, 걸음마다 막힌 타일과 맵 경계에 맞추어 보정합니다.
/// 벽에 비스듬히 부딪히면 벽을 따라 미끄러집니다. `advance`가 걷기와 밀려남에 쓰는 이동이고, 이 함수를 따로 부르면 `Motion` 없이 같은 충돌 규칙으로 옮길 수 있습니다.
///
/// 걸음의 수는 `MAX_PLAYER_STEPS_PER_TICK`를 넘지 않으므로 어떤 `delta`로 불러도 정해진 걸음 안에 끝납니다. `delta`가 반지름의 그 배수 이상이면 걸음이 반지름보다 길어져서 얇은 벽을 건너뛸 수 있습니다.
/// 유한하지 않은 `delta`(NaN, 무한대)는 옮길 수 없는 이동이므로 `from`을 그대로 돌려줍니다.
pub fn slide(from: Vec2, delta: Vec2, tiles: &TileMap, t: &MotionTuning) -> Vec2 {
    slide_with(from, delta, tiles, t, &mut Vec::new())
}

/// `slide`입니다. `scratch`는 막힌 타일의 사각형을 담는 작업용 배열이고, 호출하는 쪽이 재사용하면 이동마다 메모리를 새로 할당하지 않습니다.
fn slide_with(
    from: Vec2,
    delta: Vec2,
    tiles: &TileMap,
    t: &MotionTuning,
    scratch: &mut Vec<Rect>,
) -> Vec2 {
    if !delta.is_finite() {
        return from;
    }
    let radius = t.parts().radius;
    let steps = slide_steps(delta.length() / radius);
    let step = delta * (1.0 / steps as f32);
    let mut pos = from;
    for _ in 0..steps {
        pos = move_circle(pos, radius, step, tiles, scratch);
    }
    pos
}

/// 길이가 반지름의 `radii`배인 이동을 나누는 걸음의 수입니다. 걸음이 반지름보다 짧아지도록 `radii`의 정수 부분보다 하나 많게 나누되 `MAX_PLAYER_STEPS_PER_TICK`보다 하나 많은 수를 넘지 않습니다.
/// 수치의 검사는 방향을 곱하기 전의 거리가 그 한도보다 짧은지 보고, 방향을 곱한 거리는 반올림 때문에 한도를 아주 조금 넘을 수 있으므로, 상한을 하나 크게 두어야 검사를 통과한 이동을 자르지 않습니다.
/// `radii`가 `u32`로 셀 수 없이 크거나 무한대여도 넘치지 않습니다.
pub(crate) fn slide_steps(radii: f32) -> u32 {
    if radii < MAX_PLAYER_STEPS_PER_TICK + 1.0 {
        radii as u32 + 1
    } else {
        MAX_PLAYER_STEPS_PER_TICK as u32 + 1
    }
}
