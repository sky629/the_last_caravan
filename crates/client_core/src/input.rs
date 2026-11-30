//! 조작을 입력 메시지로 바꾸고, 서버 Tick마다 하나씩 내보냅니다.
//!
//! 키보드와 마우스를 읽는 일은 Bevy 쪽이 하고, 이 파일은 읽은 값을 `InputMsg`로 바꾸는 규칙과 보내는 때를 정합니다.
//! 입력 메시지에는 위치도 피해량도 없고 방향과 버튼뿐입니다. 입력 하나는 입력 간격 하나 동안의 조작이고, 이동 방향은 그 간격 안에서 키를 누른 시간만큼의 길이를 가집니다(`Interval`).

use caravan_protocol::{INPUT_PROBE_SECS, INPUT_WINDOW_SECS, InputMsg, WireVec2};
use caravan_rules::Vec2;

use crate::iso;

/// 프레임마다 읽은 조작 상태입니다. 아무것도 누르지 않은 상태가 기본값이며, 이 값을 보내면 서버에서 중립 입력이 됩니다.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    /// WASD입니다. 화면을 기준으로 누른 방향이며, 지면의 이동 방향으로 바꾸는 일은 `to_input`이 합니다.
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    /// 마우스 커서가 가리키는 지면 위치(타일)입니다. 커서가 창 밖에 있으면 없습니다.
    pub aim_at: Option<Vec2>,
    /// 마우스 왼쪽 버튼입니다.
    pub attack: bool,
    /// F 키입니다. 누르고 있는 동안 부활, 수리, 채집을 진행합니다.
    pub interact: bool,
    /// F 키를 누르기 시작한 프레임에서만 참입니다. 바닥의 무기를 줍는 일은 누른 순간에 한 번만 일어나므로, 키를 누르고 있어도 계속 줍지 않습니다.
    pub interact_pressed: bool,
    /// B 키입니다. 누르고 있는 동안 바라보는 쪽 타일에 고른 종류의 포탑을 짓습니다.
    pub build: bool,
    /// Shift 키(왼쪽과 오른쪽)입니다. 누르고 움직이는 동안 게이지가 남아 있으면 달립니다.
    pub sprint: bool,
    /// Q 키를 누르기 시작한 프레임에서만 참입니다. 누르고 있는 상태가 아니라 누른 순간이고, 키를 누르고 있어도 무기가 계속 바뀌지 않습니다.
    pub switch_weapon: bool,
    /// R 키를 누르기 시작한 프레임에서만 참입니다. 누르고 있는 상태가 아니라 누른 순간이고, 키를 누르고 있어도 준비가 계속 바뀌지 않습니다.
    pub toggle_ready: bool,
    /// Enter 키를 누르기 시작한 프레임에서만 참입니다. 결과 화면에서 확인을 켭니다.
    pub confirm: bool,
    /// E 키를 누르기 시작한 프레임에서만 참입니다. 누르고 있는 상태가 아니라 누른 순간이고, 키를 누르고 있어도 지을 포탑의 종류가 계속 바뀌지 않습니다.
    pub cycle_tower: bool,
    /// G 키를 누르기 시작한 프레임에서만 참입니다. 누르고 있는 상태가 아니라 누른 순간이고, 키를 누르고 있어도 무기를 계속 버리지 않습니다.
    pub drop_weapon: bool,
}

impl Controls {
    /// `me`는 내 캐릭터가 화면에 그려진 지면 위치입니다. 조준 방향은 그 위치에서 커서가 가리키는 위치로 향합니다.
    /// 내 위치를 모르거나 커서가 창 밖이면 조준 방향은 0이고, 서버는 지금 보는 방향을 유지합니다.
    pub fn to_input(&self, seq: u32, me: Option<Vec2>) -> InputMsg {
        let move_dir = self.ground_dir();
        let aim = match (self.aim_at, me) {
            (Some(target), Some(me)) => (target - me).normalize_or_zero(),
            _ => Vec2::ZERO,
        };
        InputMsg {
            seq,
            move_dir: WireVec2::new(move_dir.x, move_dir.y),
            aim: WireVec2::new(aim.x, aim.y),
            attack: self.attack,
            interact: self.interact,
            interact_pressed: self.interact_pressed,
            build: self.build,
            sprint: self.sprint,
            switch_weapon: self.switch_weapon,
            toggle_ready: self.toggle_ready,
            confirm: self.confirm,
            cycle_tower: self.cycle_tower,
            drop_weapon: self.drop_weapon,
        }
    }

    /// 누른 방향 키의 지면 방향입니다. 길이가 0이 아니면 길이 1입니다.
    fn ground_dir(&self) -> Vec2 {
        let screen_dir = Vec2::new(axis(self.right, self.left), axis(self.up, self.down));
        iso::screen_dir_to_ground(screen_dir)
    }
}

fn axis(positive: bool, negative: bool) -> f32 {
    f32::from(positive) - f32::from(negative)
}

/// 누르고 있는 동안 이어지는 버튼(`interact`, `build`, `sprint`)입니다.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Buttons {
    interact: bool,
    build: bool,
    sprint: bool,
}

impl Buttons {
    fn of(input: &InputMsg) -> Buttons {
        Buttons {
            interact: input.interact,
            build: input.build,
            sprint: input.sprint,
        }
    }

    fn held_in(controls: &Controls) -> Buttons {
        Buttons {
            interact: controls.interact,
            build: controls.build,
            sprint: controls.sprint,
        }
    }

    /// 둘 가운데 하나라도 누른 버튼입니다.
    fn or(self, other: Buttons) -> Buttons {
        Buttons {
            interact: self.interact || other.interact,
            build: self.build || other.build,
            sprint: self.sprint || other.sprint,
        }
    }

    fn put_in(self, input: &mut InputMsg) {
        input.interact = self.interact;
        input.build = self.build;
        input.sprint = self.sprint;
    }
}

/// 누르고 있는 동안 이어지는 조작입니다. 이동 방향과 눌러 둔 버튼을 담고, 조준과 누른 순간과 공격은 담지 않습니다.
/// 누른 순간과 공격은 각자의 `*_latched`가 기억합니다.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Hold {
    move_dir: WireVec2,
    buttons: Buttons,
}

impl Hold {
    fn of(input: &InputMsg) -> Hold {
        Hold {
            move_dir: input.move_dir,
            buttons: Buttons::of(input),
        }
    }

    fn put_in(self, input: &mut InputMsg) {
        input.move_dir = self.move_dir;
        self.buttons.put_in(input);
    }
}

/// 입력 하나에 모으는 입력 간격입니다. 서버는 입력 하나를 한 Tick의 이동에 쓰므로, 입력 하나는 입력 간격 하나(`from`부터 보낼 시각까지) 동안의 조작입니다.
/// 프레임마다 그 프레임의 시간 가운데 이 간격에 든 몫만큼 누른 키를 더하고, 보낼 시각을 지난 프레임은 보낼 시각에서 나누어 그 뒤의 몫을 다음 간격에 넣습니다.
/// 그래서 키를 누르고 있는 동안 간격 안의 이동 방향은 간격의 처음에 0에서 시작해서 보낼 시각에 길이 1이 되도록 고르게 자랍니다.
///
/// 프레임이 오래 멈춰서 보낼 시각에서 입력 간격 하나가 넘게 지났으면, 그동안 누른 시간 가운데 이 간격에 든 몫만 보내고 나머지는 버립니다. 다음 간격은 지금 시작합니다.
/// 클라이언트는 밀린 입력을 몰아서 보내지 않고 서버는 입력 하나에 한 Tick만 움직이므로, 넘친 시간을 다음 간격들에 넘기면 키를 누르고 있는 동안 모든 간격이 처음부터 가득 차서
/// 화면의 캐릭터가 두 입력 사이에 멈춰 있다가 입력을 보낼 때마다 한 걸음씩 옮겨집니다. 서버는 그동안 입력이 오지 않은 Tick에 직전의 입력을 `input_stale_ticks`번(기본 수치에서 10 Tick, 0.5초)까지
/// 다시 쓰고 그 뒤로는 아무것도 누르지 않은 입력을 쓰므로(`MemberInput::for_tick`), 버린 시간 가운데 처음 0.5초까지만 걷습니다. 그 걸음은 서버만 아는 일로 예측에 들어옵니다.
///
/// 누른 시간은 `f64`로 더하므로, 간격 내내 한 방향을 누르면 입력 간격으로 나눈 값을 `f32`로 바꾼 이동 방향이 그 방향과 비트까지 같습니다.
/// 그래서 같은 키를 누르고만 있는 동안의 입력은 프레임 속도와 관계없이 순서 번호만 다르고, 서버는 이 입력들을 조작으로 세지 않습니다(`MemberInput::accept`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Interval {
    from: f64,
    /// 누른 지면 방향에 누른 시간(초)을 곱해서 더한 값입니다.
    held_secs: [f64; 2],
    /// 간격 안에서 한 프레임이라도 누르고 있던 버튼입니다. 한 입력에는 버튼마다 값이 하나뿐이므로, 간격 안에서 누른 버튼은 그 입력 전체에 누른 것으로 실립니다.
    /// 그래서 간격의 중간에 버튼을 떼도 이미 그린 그 간격의 이동이 바뀌지 않고, 간격보다 짧게 누른 버튼도 사라지지 않습니다.
    buttons: Buttons,
}

impl Interval {
    fn starting(at: f64) -> Interval {
        Interval {
            from: at,
            held_secs: [0.0; 2],
            buttons: Buttons::default(),
        }
    }

    /// `from`부터 `to`까지 `controls`를 누르고 있었습니다.
    fn hold(&mut self, controls: &Controls, from: f64, to: f64) {
        let secs = to - from;
        if secs <= 0.0 {
            return;
        }
        let dir = controls.ground_dir();
        self.held_secs[0] += f64::from(dir.x) * secs;
        self.held_secs[1] += f64::from(dir.y) * secs;
        self.buttons = self.buttons.or(Buttons::held_in(controls));
    }

    /// 이 간격을 이 프레임의 조작 `controls`로 끝낸 입력입니다. 조준과 누른 순간은 `controls`의 것이고, 이동 방향은 모은 시간이고, 버튼은 간격 안에서 누른 것과 이 프레임에 누른 것입니다.
    /// 화면이 모으고 있는 입력을 그릴 때와 입력을 보낼 때가 이 함수 하나를 쓰므로, 화면이 미리 그린 이동과 서버가 그 입력으로 계산하는 이동이 같습니다.
    fn input(&self, controls: &Controls, seq: u32, me: Option<Vec2>, period_secs: f64) -> InputMsg {
        let mut input = controls.to_input(seq, me);
        input.move_dir = WireVec2::new(
            (self.held_secs[0] / period_secs) as f32,
            (self.held_secs[1] / period_secs) as f32,
        );
        self.buttons
            .or(Buttons::held_in(controls))
            .put_in(&mut input);
        input
    }
}

/// 보내기 전에 모으고 있는 입력입니다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InProgress {
    /// 지금 간격을 끝내면 보낼 입력입니다.
    pub input: InputMsg,
    /// 간격이 시작된 뒤 지난 시간을 입력 간격으로 나눈 값입니다(0 이상 1 이하). 키와 관계없이 서버가 한 Tick에 옮기는 거리를 이 비율만큼 그립니다.
    pub elapsed: f32,
}

/// 입력에 순서 번호를 붙이고, 서버 Tick 간격마다 하나씩 내보냅니다.
/// 서버는 일정 시간 동안 메시지가 없는 접속을 닫으므로, 아무것도 누르지 않아도 중립 입력을 보내서 접속이 살아 있음을 알립니다.
/// 입력 하나는 입력 간격 하나 동안 모은 조작입니다(`Interval`).
///
/// 서버가 처리했다고 알려 온 순서 번호(`confirm`)보다 `INPUT_WINDOW_SECS`초 분량(Tick 수)을 넘게 앞서서 입력을 보내지 않습니다.
/// 네트워크가 멈추면 서버의 확인이 오지 않으므로 입력이 그 분량에서 멈추고, 네트워크가 풀릴 때 한꺼번에 도착하는 입력의 수에 끝이 있습니다.
/// 확인이 밀려서 기다리는 동안에는 누른 시간을 모으지 않고, `INPUT_PROBE_SECS`마다 그때의 조작으로 입력을 하나씩 보냅니다. 자리에 있는 사람이 없어서 멈춘 방은 스냅샷을 보내지 않으므로
/// 확인이 오지 않는데, 이 입력이 접속이 살아 있음을 알리고 멈춘 방을 깨웁니다. 확인이 따라오면 다시 Tick마다 보냅니다.
/// 서버는 앞서 받은 입력과 내용이 달라진 입력만 조작으로 보고 멈춘 방을 깨웁니다(`MemberInput::accept`). 그래서 기다리는 동안 이동 방향이나 눌러 둔 버튼이
/// 마지막으로 보낸 입력과 달라졌다가 입력을 보낼 때는 같아진 조작이 있으면, 달라졌던 값을 기억했다가 그 입력에 싣습니다. 입력을 보내는 때와 수는 바뀌지 않습니다.
#[derive(Clone, Debug, PartialEq)]
pub struct InputSender {
    period_secs: f64,
    /// 확인받지 못한 채로 보낼 수 있는 입력의 수입니다.
    window: u32,
    /// 다음에 보낼 입력의 순서 번호입니다. 서버는 이미 받은 번호보다 크지 않은 입력을 버립니다.
    next_seq: u32,
    /// 서버가 처리했다고 알려 온 가장 큰 순서 번호입니다. 보낸 번호를 넘지 않습니다.
    confirmed_seq: u32,
    /// 다음 입력을 보낼 시각입니다 (앱이 시작된 뒤 지난 초). 모으고 있는 간격이 끝나는 시각입니다.
    next_at: f64,
    /// 다음에 보낼 입력에 모으고 있는 간격입니다. 확인을 기다리는 동안에는 프레임마다 비웁니다.
    interval: Interval,
    /// `poll`이 마지막으로 불린 시각입니다. 이 프레임의 시간을 이 값에서 구합니다.
    polled_at: Option<f64>,
    /// 입력을 마지막으로 보낸 시각입니다. 확인을 기다리는 동안 다음 입력을 보낼 시각을 정합니다.
    last_sent_at: f64,
    /// 마지막으로 보낸 입력의 `Hold`입니다. 아직 보낸 입력이 없으면 서버가 입력을 받기 전에 가정하는 아무것도 누르지 않은 값입니다.
    last_hold: Hold,
    /// 확인을 기다리는 동안 처음으로 `last_hold`와 달라진 `Hold`입니다. 입력에 한 번 실으면 지웁니다.
    changed_hold: Option<Hold>,
    /// 공격 버튼이 눌렸다가 입력을 보내기 전에 떼어졌는지 기억합니다.
    attack_latched: bool,
    /// 무기 전환 키를 누른 프레임이 있었는데 아직 입력에 싣지 않았는지 기억합니다. 입력에 한 번 실으면 지웁니다.
    switch_latched: bool,
    /// F 키를 누른 프레임이 있었는데 아직 입력에 싣지 않았는지 기억합니다. 입력에 한 번 실으면 지웁니다.
    interact_latched: bool,
    /// R 키를 누른 프레임이 있었는데 아직 입력에 싣지 않았는지 기억합니다. 입력에 한 번 실으면 지웁니다.
    ready_latched: bool,
    /// Enter 키를 누른 프레임이 있었는데 아직 입력에 싣지 않았는지 기억합니다. 입력에 한 번 실으면 지웁니다.
    confirm_latched: bool,
    /// E 키를 누른 프레임이 있었는데 아직 입력에 싣지 않았는지 기억합니다. 입력에 한 번 실으면 지웁니다.
    cycle_latched: bool,
    /// G 키를 누른 프레임이 있었는데 아직 입력에 싣지 않았는지 기억합니다. 입력에 한 번 실으면 지웁니다.
    drop_latched: bool,
}

impl InputSender {
    pub fn new(tick_hz: u32) -> InputSender {
        InputSender {
            period_secs: 1.0 / f64::from(tick_hz),
            window: tick_hz * INPUT_WINDOW_SECS,
            next_seq: 1,
            confirmed_seq: 0,
            next_at: 0.0,
            interval: Interval::starting(0.0),
            polled_at: None,
            last_sent_at: f64::NEG_INFINITY,
            last_hold: Hold::default(),
            changed_hold: None,
            attack_latched: false,
            switch_latched: false,
            interact_latched: false,
            ready_latched: false,
            confirm_latched: false,
            cycle_latched: false,
            drop_latched: false,
        }
    }

    /// `poll`이 마지막으로 불린 시각입니다. 아직 불린 적이 없으면 없습니다.
    pub fn polled_at(&self) -> Option<f64> {
        self.polled_at
    }

    /// 서버가 순서 번호 `seq`까지 처리했다고 알렸습니다. 이미 아는 번호보다 작은 번호와 보낸 적 없는 번호는 믿지 않습니다.
    pub fn confirm(&mut self, seq: u32) {
        self.confirmed_seq = self.confirmed_seq.max(seq.min(self.next_seq - 1));
    }

    /// 확인받지 못한 입력이 창을 채워서, 확인이 따라올 때까지 하나씩만 보내는 중입니다.
    fn waiting_for_confirmation(&self) -> bool {
        self.next_seq - 1 - self.confirmed_seq >= self.window
    }

    /// 프레임마다 부릅니다. 보낼 때가 되었으면 입력 메시지를 돌려줍니다.
    ///
    /// 프레임은 입력보다 자주 돌므로, 두 입력 사이에 눌렸다가 떼어진 클릭도 다음 입력에 공격으로 실어서 잃지 않게 합니다.
    /// 무기 전환 키와 F와 R과 Enter와 E와 G를 누른 프레임도 같은 방식으로 기억해서 다음 입력에 한 번만 싣습니다.
    /// 확인을 기다리는 동안에는 이동 방향과 눌러 둔 버튼이 마지막으로 보낸 입력과 달라진 적이 있는지도 기억해서, 달라졌다가 같아진 조작을 다음 입력에 한 번 싣습니다.
    pub fn poll(
        &mut self,
        now_secs: f64,
        controls: &Controls,
        me: Option<Vec2>,
    ) -> Option<InputMsg> {
        self.attack_latched |= controls.attack;
        self.switch_latched |= controls.switch_weapon;
        self.interact_latched |= controls.interact_pressed;
        self.ready_latched |= controls.toggle_ready;
        self.confirm_latched |= controls.confirm;
        self.cycle_latched |= controls.cycle_tower;
        self.drop_latched |= controls.drop_weapon;
        let waiting = self.waiting_for_confirmation();
        let frame_from = self.polled_at.map_or(now_secs, |at| at.min(now_secs));
        self.polled_at = Some(now_secs);
        let due_at = self.next_at;
        if waiting {
            self.interval = Interval::starting(now_secs);
            if self.changed_hold.is_none() {
                let hold = Hold::of(&controls.to_input(self.next_seq, None));
                if hold != self.last_hold {
                    self.changed_hold = Some(hold);
                }
            }
            if now_secs < self.last_sent_at + f64::from(INPUT_PROBE_SECS) {
                return None;
            }
        } else if now_secs < due_at {
            self.interval.hold(controls, frame_from, now_secs);
            return None;
        }
        let latched = Controls {
            attack: self.attack_latched,
            switch_weapon: self.switch_latched,
            interact_pressed: self.interact_latched,
            toggle_ready: self.ready_latched,
            confirm: self.confirm_latched,
            cycle_tower: self.cycle_latched,
            drop_weapon: self.drop_latched,
            ..*controls
        };
        let mut input = if waiting {
            latched.to_input(self.next_seq, me)
        } else {
            self.interval.hold(controls, frame_from, due_at);
            self.interval
                .input(&latched, self.next_seq, me, self.period_secs)
        };
        if let Some(changed) = self.changed_hold.take()
            && Hold::of(&input) == self.last_hold
        {
            changed.put_in(&mut input);
        }
        self.last_hold = Hold::of(&input);
        self.last_sent_at = now_secs;
        self.next_seq += 1;
        self.attack_latched = false;
        self.switch_latched = false;
        self.interact_latched = false;
        self.ready_latched = false;
        self.confirm_latched = false;
        self.cycle_latched = false;
        self.drop_latched = false;
        // 다음 간격은 보낼 시각에서 시작합니다. 프레임이 오래 멈춰서 그 간격도 지났으면 지금 시작하고, 밀린 입력을 몰아서 보내지 않습니다.
        let next_from = if due_at + self.period_secs > now_secs {
            due_at
        } else {
            now_secs
        };
        self.next_at = next_from + self.period_secs;
        self.interval = Interval::starting(next_from);
        if !waiting {
            self.interval
                .hold(controls, frame_from.max(next_from), now_secs);
        }
        Some(input)
    }

    /// 지금 모으고 있는 입력입니다. 다음에 보낼 입력과 같은 함수(`Interval::input`)로 만듭니다. 조준과 버튼은 이 프레임의 조작까지 넣습니다.
    /// 예측이 보낸 입력까지 계산한 상태에 이 입력을 더해서 프레임마다 그릴 내 위치를 정합니다. 확인을 기다리는 동안에는 모으지 않으므로 없습니다.
    pub fn in_progress(&self, controls: &Controls, me: Option<Vec2>) -> Option<InProgress> {
        if self.waiting_for_confirmation() {
            return None;
        }
        let elapsed = self.polled_at.map_or(0.0, |at| {
            ((at - self.interval.from) / self.period_secs).clamp(0.0, 1.0)
        });
        Some(InProgress {
            input: self
                .interval
                .input(controls, self.next_seq, me, self.period_secs),
            elapsed: elapsed as f32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use caravan_protocol::{ServerLimits, max_messages_after_stall};
    use caravan_rules::Tuning;

    fn close(a: WireVec2, x: f32, y: f32) -> bool {
        (a.x - x).abs() < 1e-5 && (a.y - y).abs() < 1e-5
    }

    const HALF: f32 = std::f32::consts::FRAC_1_SQRT_2;

    #[test]
    fn pressing_nothing_gives_a_neutral_input() {
        let input = Controls::default().to_input(7, Some(Vec2::new(5.0, 5.0)));
        assert_eq!(
            input,
            InputMsg {
                seq: 7,
                ..InputMsg::default()
            }
        );
    }

    #[test]
    fn w_moves_up_the_screen_which_is_diagonal_on_the_ground() {
        let controls = Controls {
            up: true,
            ..Controls::default()
        };
        let input = controls.to_input(1, None);
        assert!(close(input.move_dir, HALF, HALF), "{:?}", input.move_dir);
    }

    #[test]
    fn two_keys_give_a_ground_direction_of_length_one() {
        let up_right = Controls {
            up: true,
            right: true,
            ..Controls::default()
        };
        let input = up_right.to_input(1, None);
        assert!(close(input.move_dir, 1.0, 0.0), "{:?}", input.move_dir);
    }

    #[test]
    fn opposite_keys_cancel_out() {
        let controls = Controls {
            up: true,
            down: true,
            left: true,
            right: true,
            ..Controls::default()
        };
        assert_eq!(controls.to_input(1, None).move_dir, WireVec2::ZERO);
    }

    #[test]
    fn buttons_are_passed_through() {
        let controls = Controls {
            attack: true,
            interact: true,
            build: true,
            sprint: true,
            switch_weapon: true,
            interact_pressed: true,
            toggle_ready: true,
            confirm: true,
            cycle_tower: true,
            drop_weapon: true,
            ..Controls::default()
        };
        let input = controls.to_input(1, None);
        assert!(input.attack && input.interact && input.build && input.sprint);
        assert!(input.switch_weapon && input.interact_pressed);
        assert!(input.toggle_ready && input.confirm && input.cycle_tower);
        assert!(input.drop_weapon);
    }

    #[test]
    fn the_aim_points_from_my_character_to_the_cursor() {
        let controls = Controls {
            aim_at: Some(Vec2::new(10.0, 15.0)),
            ..Controls::default()
        };
        let input = controls.to_input(1, Some(Vec2::new(10.0, 10.0)));
        assert!(close(input.aim, 0.0, 1.0), "{:?}", input.aim);
    }

    #[test]
    fn without_a_cursor_or_my_position_the_aim_is_zero() {
        let on_the_map = Some(Vec2::new(10.0, 15.0));
        let no_cursor = Controls::default().to_input(1, Some(Vec2::new(10.0, 10.0)));
        assert_eq!(no_cursor.aim, WireVec2::ZERO);
        let unknown_me = Controls {
            aim_at: on_the_map,
            ..Controls::default()
        }
        .to_input(1, None);
        assert_eq!(unknown_me.aim, WireVec2::ZERO);
    }

    fn seq_of(input: Option<InputMsg>) -> Option<u32> {
        input.map(|input| input.seq)
    }

    #[test]
    fn one_input_is_due_per_server_tick_with_an_increasing_seq() {
        let mut sender = InputSender::new(20);
        let idle = Controls::default();

        assert_eq!(seq_of(sender.poll(1.000, &idle, None)), Some(1));
        assert_eq!(seq_of(sender.poll(1.020, &idle, None)), None);
        assert_eq!(seq_of(sender.poll(1.051, &idle, None)), Some(2));
        assert_eq!(seq_of(sender.poll(1.060, &idle, None)), None);
    }

    #[test]
    fn a_stalled_frame_does_not_cause_a_burst_of_inputs() {
        let mut sender = InputSender::new(20);
        let idle = Controls::default();
        sender.poll(1.0, &idle, None);

        assert_eq!(seq_of(sender.poll(9.000, &idle, None)), Some(2));
        assert_eq!(seq_of(sender.poll(9.010, &idle, None)), None);
        assert_eq!(seq_of(sender.poll(9.051, &idle, None)), Some(3));
    }

    #[test]
    fn a_click_released_between_two_inputs_is_still_sent_once() {
        let mut sender = InputSender::new(20);
        let idle = Controls::default();
        let click = Controls {
            attack: true,
            ..Controls::default()
        };
        sender.poll(1.00, &idle, None);

        assert_eq!(sender.poll(1.01, &click, None), None);
        assert_eq!(sender.poll(1.02, &idle, None), None);
        let sent = sender.poll(1.06, &idle, None).unwrap();
        assert!(sent.attack, "the click that already ended is not lost");
        let next = sender.poll(1.12, &idle, None).unwrap();
        assert!(!next.attack, "and it is sent only once");
    }

    #[test]
    fn a_press_of_q_that_ended_between_two_inputs_is_sent_once() {
        let mut sender = InputSender::new(20);
        let idle = Controls::default();
        let press = Controls {
            switch_weapon: true,
            ..Controls::default()
        };
        sender.poll(1.00, &idle, None);

        assert_eq!(sender.poll(1.01, &press, None), None);
        assert_eq!(sender.poll(1.02, &idle, None), None);
        let sent = sender.poll(1.06, &idle, None).unwrap();
        assert!(
            sent.switch_weapon,
            "the press that already ended is not lost"
        );
        let next = sender.poll(1.12, &idle, None).unwrap();
        assert!(!next.switch_weapon, "and it is sent only once");
    }

    #[test]
    fn a_press_of_e_that_ended_between_two_inputs_is_sent_once_and_does_not_switch_the_weapon() {
        let mut sender = InputSender::new(20);
        let idle = Controls::default();
        let press = Controls {
            cycle_tower: true,
            ..Controls::default()
        };
        sender.poll(1.00, &idle, None);

        assert_eq!(sender.poll(1.01, &press, None), None);
        assert_eq!(sender.poll(1.02, &idle, None), None);
        let sent = sender.poll(1.06, &idle, None).unwrap();
        assert!(sent.cycle_tower, "the press that already ended is not lost");
        assert!(!sent.switch_weapon);
        let next = sender.poll(1.12, &idle, None).unwrap();
        assert!(!next.cycle_tower, "and it is sent only once");
    }

    #[test]
    fn a_press_of_g_that_ended_between_two_inputs_is_sent_once_and_does_not_switch_the_weapon() {
        let mut sender = InputSender::new(20);
        let idle = Controls::default();
        let press = Controls {
            drop_weapon: true,
            ..Controls::default()
        };
        sender.poll(1.00, &idle, None);

        assert_eq!(sender.poll(1.01, &press, None), None);
        assert_eq!(sender.poll(1.02, &idle, None), None);
        let sent = sender.poll(1.06, &idle, None).unwrap();
        assert!(sent.drop_weapon, "the press that already ended is not lost");
        assert!(!sent.switch_weapon && !sent.interact_pressed);
        let next = sender.poll(1.12, &idle, None).unwrap();
        assert!(!next.drop_weapon, "and it is sent only once");
    }

    #[test]
    fn two_presses_of_g_before_one_input_are_sent_as_one() {
        let mut sender = InputSender::new(20);
        let idle = Controls::default();
        let press = Controls {
            drop_weapon: true,
            ..Controls::default()
        };
        sender.poll(1.00, &idle, None);

        sender.poll(1.01, &press, None);
        sender.poll(1.02, &idle, None);
        sender.poll(1.03, &press, None);
        let sent = sender.poll(1.06, &idle, None).unwrap();

        assert!(sent.drop_weapon);
        assert!(!sender.poll(1.12, &idle, None).unwrap().drop_weapon);
    }

    #[test]
    fn two_presses_of_q_before_one_input_are_sent_as_one() {
        let mut sender = InputSender::new(20);
        let idle = Controls::default();
        let press = Controls {
            switch_weapon: true,
            ..Controls::default()
        };
        sender.poll(1.00, &idle, None);

        sender.poll(1.01, &press, None);
        sender.poll(1.02, &idle, None);
        sender.poll(1.03, &press, None);
        let sent = sender.poll(1.06, &idle, None).unwrap();

        assert!(sent.switch_weapon);
        assert!(!sender.poll(1.12, &idle, None).unwrap().switch_weapon);
    }

    #[test]
    fn a_press_of_f_that_ended_between_two_inputs_is_sent_once_while_holding_f_is_not_a_press() {
        let mut sender = InputSender::new(20);
        let idle = Controls::default();
        let press = Controls {
            interact_pressed: true,
            ..Controls::default()
        };
        sender.poll(1.00, &idle, None);

        assert_eq!(sender.poll(1.01, &press, None), None);
        assert_eq!(sender.poll(1.02, &idle, None), None);
        let sent = sender.poll(1.06, &idle, None).unwrap();
        assert!(
            sent.interact_pressed,
            "the press that already ended is not lost"
        );
        let next = sender.poll(1.12, &idle, None).unwrap();
        assert!(!next.interact_pressed, "and it is sent only once");

        let held = Controls {
            interact: true,
            ..Controls::default()
        };
        let still_held = sender.poll(1.18, &held, None).unwrap();
        assert!(still_held.interact && !still_held.interact_pressed);
    }

    #[test]
    fn a_press_of_r_that_ended_between_two_inputs_is_sent_once_and_does_not_confirm() {
        let mut sender = InputSender::new(20);
        let idle = Controls::default();
        let press = Controls {
            toggle_ready: true,
            ..Controls::default()
        };
        sender.poll(1.00, &idle, None);

        assert_eq!(sender.poll(1.01, &press, None), None);
        assert_eq!(sender.poll(1.02, &idle, None), None);
        let sent = sender.poll(1.06, &idle, None).unwrap();
        assert!(
            sent.toggle_ready,
            "the press that already ended is not lost"
        );
        assert!(!sent.confirm);
        let next = sender.poll(1.12, &idle, None).unwrap();
        assert!(!next.toggle_ready, "and it is sent only once");
    }

    #[test]
    fn a_press_of_enter_that_ended_between_two_inputs_is_sent_once_and_does_not_get_ready() {
        let mut sender = InputSender::new(20);
        let idle = Controls::default();
        let press = Controls {
            confirm: true,
            ..Controls::default()
        };
        sender.poll(1.00, &idle, None);

        assert_eq!(sender.poll(1.01, &press, None), None);
        assert_eq!(sender.poll(1.02, &idle, None), None);
        let sent = sender.poll(1.06, &idle, None).unwrap();
        assert!(sent.confirm, "the press that already ended is not lost");
        assert!(!sent.toggle_ready);
        let next = sender.poll(1.12, &idle, None).unwrap();
        assert!(!next.confirm, "and it is sent only once");
    }

    #[test]
    fn two_presses_of_r_before_one_input_are_sent_as_one() {
        let mut sender = InputSender::new(20);
        let idle = Controls::default();
        let press = Controls {
            toggle_ready: true,
            ..Controls::default()
        };
        sender.poll(1.00, &idle, None);

        sender.poll(1.01, &press, None);
        sender.poll(1.02, &idle, None);
        sender.poll(1.03, &press, None);
        let sent = sender.poll(1.06, &idle, None).unwrap();

        assert!(sent.toggle_ready);
        assert!(!sender.poll(1.12, &idle, None).unwrap().toggle_ready);
    }

    const TICK_HZ: u32 = 20;
    const FRAME_SECS: f64 = 1.0 / 60.0;

    /// 확인받지 못한 채로 보낼 수 있는 입력의 수입니다.
    const WINDOW: u32 = TICK_HZ * INPUT_WINDOW_SECS;

    /// 60 fps의 프레임으로 `from`초부터 `to`초 전까지 프레임의 시각마다 `controls_at`이 정한 조작을 읽고, 나간 입력의 시각과 순서 번호를 차례로 돌려줍니다.
    fn frames_by(
        sender: &mut InputSender,
        from: f64,
        to: f64,
        controls_at: impl Fn(f64) -> Controls,
    ) -> Vec<(f64, u32)> {
        let mut sent = Vec::new();
        let mut now = from;
        while now < to {
            if let Some(input) = sender.poll(now, &controls_at(now), None) {
                sent.push((now, input.seq));
            }
            now += FRAME_SECS;
        }
        sent
    }

    /// 60 fps의 프레임으로 `from`초부터 `to`초 전까지 같은 조작을 읽고, 나간 입력의 시각과 순서 번호를 차례로 돌려줍니다.
    fn frames(
        sender: &mut InputSender,
        from: f64,
        to: f64,
        controls: &Controls,
    ) -> Vec<(f64, u32)> {
        frames_by(sender, from, to, |_| *controls)
    }

    #[test]
    fn a_window_of_inputs_goes_out_and_then_the_sender_waits_for_the_server() {
        let mut sender = InputSender::new(TICK_HZ);

        let sent = frames(&mut sender, 0.0, 1.9, &Controls::default());

        let seqs: Vec<u32> = sent.iter().map(|(_, seq)| *seq).collect();
        assert_eq!(seqs, (1..=WINDOW).collect::<Vec<_>>());
    }

    #[test]
    fn while_the_server_does_not_confirm_one_input_goes_out_per_probe_interval() {
        let mut sender = InputSender::new(TICK_HZ);

        let sent = frames(&mut sender, 0.0, 6.5, &Controls::default());

        let probes = &sent[WINDOW as usize..];
        assert_eq!(probes.len(), 5, "one in each second after the window");
        for pair in probes.windows(2) {
            let gap = pair[1].0 - pair[0].0;
            assert!(
                (f64::from(INPUT_PROBE_SECS)..f64::from(INPUT_PROBE_SECS) + 0.03).contains(&gap),
                "the probes are {gap} seconds apart"
            );
        }
        assert_eq!(probes[0].1, WINDOW + 1, "the sequence goes on");
    }

    #[test]
    fn a_confirmation_lets_the_sender_go_on_with_the_controls_of_that_moment_without_a_burst() {
        let mut sender = InputSender::new(TICK_HZ);
        frames(&mut sender, 0.0, 1.9, &Controls::default());
        let right = Controls {
            right: true,
            ..Controls::default()
        };
        assert_eq!(seq_of(sender.poll(1.9, &right, None)), None);

        sender.confirm(WINDOW);
        let resumed = sender.poll(1.9, &right, None).expect("the window is open");

        assert_eq!(resumed.seq, WINDOW + 1);
        assert!(resumed.move_dir.x != 0.0 || resumed.move_dir.y != 0.0);
        assert_eq!(seq_of(sender.poll(1.9, &right, None)), None, "no burst");
        assert_eq!(seq_of(sender.poll(1.951, &right, None)), Some(WINDOW + 2));
    }

    #[test]
    fn a_confirmation_of_half_a_window_lets_half_a_window_go_out() {
        let mut sender = InputSender::new(TICK_HZ);
        frames(&mut sender, 0.0, 1.9, &Controls::default());

        sender.confirm(WINDOW / 2);
        let sent = frames(&mut sender, 1.9, 2.8, &Controls::default());

        assert_eq!(sent.len() as u32, WINDOW / 2);
    }

    #[test]
    fn a_confirmation_that_is_older_or_of_an_input_never_sent_does_not_move_the_window() {
        let mut sender = InputSender::new(TICK_HZ);
        sender.confirm(1000);
        let first = frames(&mut sender, 0.0, 1.9, &Controls::default());
        assert_eq!(first.len() as u32, WINDOW, "the window is still {WINDOW}");

        sender.confirm(10);
        sender.confirm(4);
        let second = frames(&mut sender, 1.9, 2.8, &Controls::default());

        assert_eq!(second.len(), 10, "the older confirmation took nothing back");
    }

    #[test]
    fn a_press_made_while_the_sender_waits_is_sent_once_with_the_next_input() {
        let mut sender = InputSender::new(TICK_HZ);
        frames(&mut sender, 0.0, 1.0, &Controls::default());
        let enter = Controls {
            confirm: true,
            ..Controls::default()
        };

        assert_eq!(seq_of(sender.poll(1.2, &enter, None)), None);
        let probe = sender.poll(1.97, &Controls::default(), None).unwrap();
        assert!(
            probe.confirm,
            "the press that came while waiting is not lost"
        );
        let next = sender.poll(2.99, &Controls::default(), None).unwrap();
        assert!(!next.confirm, "and it is sent only once");
    }

    /// 중립 입력으로 창을 채워서 확인을 기다리는 중인 보내는 쪽입니다. 마지막 입력은 1초가 되기 전에 나갔습니다.
    fn waiting_sender() -> InputSender {
        let mut sender = InputSender::new(TICK_HZ);
        frames(&mut sender, 0.0, 1.0, &Controls::default());
        sender
    }

    /// 서버가 두 입력 가운데 뒤의 것을 조작으로 받아들이는지입니다. 서버는 순서 번호를 뺀 내용이 앞서 받은 입력과 다르면 조작으로 봅니다.
    fn is_an_operation_after(input: &InputMsg, previous: &InputMsg) -> bool {
        InputMsg { seq: 0, ..*input }
            != InputMsg {
                seq: 0,
                ..*previous
            }
    }

    #[test]
    fn a_move_key_pressed_and_released_while_the_sender_waits_is_sent_once_as_an_operation() {
        let mut sender = waiting_sender();
        let neutral = Controls::default().to_input(WINDOW, None);
        let right = Controls {
            right: true,
            ..Controls::default()
        };

        assert_eq!(seq_of(sender.poll(1.2, &right, None)), None);
        assert_eq!(seq_of(sender.poll(1.4, &Controls::default(), None)), None);
        let probe = sender.poll(1.97, &Controls::default(), None).unwrap();

        assert_eq!(probe.seq, WINDOW + 1);
        assert!(
            is_an_operation_after(&probe, &neutral),
            "the key that already went up leaves a change in the input: {probe:?}"
        );
        assert_eq!(probe.move_dir, right.to_input(1, None).move_dir);
        let next = sender.poll(2.99, &Controls::default(), None).unwrap();
        assert_eq!(next.move_dir, WireVec2::ZERO, "and it is sent only once");
    }

    /// 확인을 기다리는 동안 `pressed`를 눌렀다가 뗐을 때, 다음 입력이 그 조작(`is_set`)을 한 번 싣고 조작으로 받아들여지는지 확인합니다.
    fn assert_carried_once(pressed: Controls, is_set: impl Fn(&InputMsg) -> bool) {
        let mut sender = waiting_sender();
        let neutral = Controls::default().to_input(WINDOW, None);

        sender.poll(1.2, &pressed, None);
        sender.poll(1.4, &Controls::default(), None);
        let probe = sender.poll(1.97, &Controls::default(), None).unwrap();

        assert!(is_set(&probe), "{pressed:?} is carried");
        assert!(is_an_operation_after(&probe, &neutral), "{pressed:?}");
        let next = sender.poll(2.99, &Controls::default(), None).unwrap();
        assert!(!is_set(&next), "{pressed:?} is sent only once");
    }

    #[test]
    fn a_held_button_pressed_and_released_while_the_sender_waits_is_sent_once_as_an_operation() {
        assert_carried_once(
            Controls {
                interact: true,
                ..Controls::default()
            },
            |input| input.interact,
        );
        assert_carried_once(
            Controls {
                build: true,
                ..Controls::default()
            },
            |input| input.build,
        );
        assert_carried_once(
            Controls {
                sprint: true,
                ..Controls::default()
            },
            |input| input.sprint,
        );
    }

    #[test]
    fn a_probe_that_already_differs_from_the_last_input_carries_the_controls_of_that_moment() {
        let mut sender = waiting_sender();
        let up = Controls {
            up: true,
            ..Controls::default()
        };
        let right = Controls {
            right: true,
            ..Controls::default()
        };

        sender.poll(1.2, &right, None);
        sender.poll(1.4, &Controls::default(), None);
        let probe = sender.poll(1.97, &up, None).unwrap();

        assert_eq!(
            probe.move_dir,
            up.to_input(1, None).move_dir,
            "the key held now is not replaced by the one that went up"
        );
    }

    #[test]
    fn a_key_held_for_part_of_the_interval_moves_that_part_of_a_step_once() {
        let mut sender = InputSender::new(20);
        let idle = Controls::default();
        let right = Controls {
            right: true,
            ..Controls::default()
        };
        sender.poll(1.00, &idle, None);

        assert_eq!(seq_of(sender.poll(1.01, &right, None)), None);
        assert_eq!(seq_of(sender.poll(1.02, &idle, None)), None);
        let next = sender.poll(1.06, &idle, None).unwrap();
        let full = right.to_input(1, None).move_dir;

        assert!(
            close(next.move_dir, full.x * 0.2, full.y * 0.2),
            "the 10 ms of the key are a fifth of the 50 ms interval: {:?}",
            next.move_dir
        );
        let after = sender.poll(1.12, &idle, None).unwrap();
        assert_eq!(after.move_dir, WireVec2::ZERO, "and are sent only once");
    }

    #[test]
    fn a_key_held_through_every_interval_is_sent_as_a_whole_step_at_any_frame_rate() {
        for fps in [60.0, 144.0, 50.0] {
            let mut sender = InputSender::new(TICK_HZ);
            let right = Controls {
                right: true,
                ..Controls::default()
            };
            let whole = right.to_input(1, None).move_dir;
            sender.poll(1.0, &right, None);
            let mut now = 1.0;
            let mut sent = 0;
            while now < 3.0 {
                now += 1.0 / fps;
                if let Some(input) = sender.poll(now, &right, None) {
                    sender.confirm(input.seq);
                    sent += 1;
                    let length = input.move_dir.x.hypot(input.move_dir.y);
                    assert!(
                        sent == 1 || (length - 1.0).abs() < 1e-5,
                        "{fps} fps at {now}: {:?}",
                        input.move_dir
                    );
                    assert!(
                        (input.move_dir.x * whole.y - input.move_dir.y * whole.x).abs() < 1e-5,
                        "{fps} fps: the step points the way of the key"
                    );
                }
            }
            assert!(sent >= 39, "{fps} fps sent {sent}");
        }
    }

    #[test]
    fn the_steps_sent_add_up_to_the_time_the_key_was_held_when_frames_miss_the_interval() {
        let mut sender = InputSender::new(TICK_HZ);
        let right = Controls {
            right: true,
            ..Controls::default()
        };
        let idle = Controls::default();
        let whole = right.to_input(1, None).move_dir;
        sender.poll(1.0, &idle, None);

        let mut now = 1.0;
        let mut walked = 0.0_f32;
        for frame in 0..300 {
            // 프레임 간격이 입력 간격에 나누어떨어지지 않고, 키는 그 가운데 180프레임 동안만 누릅니다.
            now += 0.0173;
            let controls = if (60..240).contains(&frame) {
                &right
            } else {
                &idle
            };
            if let Some(input) = sender.poll(now, controls, None) {
                sender.confirm(input.seq);
                walked += input.move_dir.x * whole.x + input.move_dir.y * whole.y;
            }
        }

        let held_intervals = 180.0 * 0.0173 / 0.05;
        assert!(
            (walked - held_intervals).abs() < 1e-3,
            "{walked} steps sent for {held_intervals} intervals of key time"
        );
    }

    #[test]
    fn the_input_in_progress_grows_with_the_time_the_key_is_held_and_is_gone_while_waiting() {
        let mut sender = InputSender::new(TICK_HZ);
        let right = Controls {
            right: true,
            ..Controls::default()
        };
        let whole = right.to_input(1, None).move_dir;
        sender.poll(1.0, &right, None);
        sender.poll(1.01, &right, None);
        let early = sender.in_progress(&right, None).unwrap().input.move_dir;
        sender.poll(1.04, &right, None);
        let later = sender.in_progress(&right, None).unwrap().input.move_dir;

        assert!(close(early, whole.x * 0.2, whole.y * 0.2), "{early:?}");
        assert!(close(later, whole.x * 0.8, whole.y * 0.8), "{later:?}");
        assert!(waiting_sender().in_progress(&right, None).is_none());
    }

    #[test]
    fn a_key_that_went_up_while_the_sender_waits_does_not_change_when_the_inputs_go_out() {
        let right = Controls {
            right: true,
            ..Controls::default()
        };
        let tapped = |now: f64| {
            if (1.2..1.4).contains(&now) {
                right
            } else {
                Controls::default()
            }
        };

        let with_tap = frames_by(&mut waiting_sender(), 1.0, 6.5, tapped);
        let without_tap = frames(&mut waiting_sender(), 1.0, 6.5, &Controls::default());

        assert_eq!(with_tap, without_tap);
        assert_eq!(with_tap.len(), 5, "still one in each second");
    }

    #[test]
    fn however_long_the_network_stops_the_inputs_waiting_in_it_stay_below_the_message_limit_of_the_server()
     {
        let limits = ServerLimits::default();
        let tick_hz = Tuning::default().tick_hz;
        let mut sender = InputSender::new(tick_hz);
        // 서버는 이만큼 메시지가 없으면 접속을 닫으므로, 접속이 같은 상태로 풀릴 수 있는 가장 긴 멈춤입니다.
        let stall = limits.idle_timeout.as_secs_f64();

        let waiting = frames(&mut sender, 0.0, stall, &Controls::default()).len() as u32;
        let ten_seconds = frames(
            &mut InputSender::new(tick_hz),
            0.0,
            10.0,
            &Controls::default(),
        );
        // 풀리면 서버가 밀린 입력을 처리해서 확인하고, 클라이언트는 같은 1초 구간 안에 Tick마다 입력을 다시 보냅니다.
        sender.confirm(waiting);
        let after = frames(&mut sender, stall, stall + 1.0, &Controls::default()).len() as u32;

        // 서버는 시작할 때 한도가 이 수 이상인지 확인합니다.
        let most = max_messages_after_stall(tick_hz, limits.idle_timeout);
        assert!(
            waiting + after <= most,
            "{waiting} waiting inputs and {after} more in the same second, over the {most} the server counts on"
        );
        assert!(
            most <= limits.max_messages_per_sec,
            "the default limit of {} per second is below the {most} of the longest stall",
            limits.max_messages_per_sec
        );
        assert!(
            ten_seconds.len() as u32 <= tick_hz * INPUT_WINDOW_SECS + 10 / INPUT_PROBE_SECS,
            "ten seconds of stall leave {} inputs",
            ten_seconds.len()
        );
    }

    #[test]
    fn a_move_key_tapped_while_the_sender_waits_is_carried_by_exactly_one_of_the_inputs_after_it() {
        let mut sender = waiting_sender();
        let right = Controls {
            right: true,
            ..Controls::default()
        };
        assert_eq!(seq_of(sender.poll(1.2, &right, None)), None);

        let mut sent = 0;
        let mut moving = 0;
        let mut now = 1.4;
        while now < 8.0 {
            if let Some(input) = sender.poll(now, &Controls::default(), None) {
                sent += 1;
                if input.move_dir != WireVec2::default() {
                    moving += 1;
                }
            }
            now += FRAME_SECS;
        }

        assert!(sent >= 6, "{sent} inputs went out");
        assert_eq!(moving, 1, "the tap moves the character once");
    }

    #[test]
    fn a_key_held_as_the_window_filled_and_then_released_and_pressed_again_makes_an_operation() {
        let right = Controls {
            right: true,
            ..Controls::default()
        };
        let mut sender = InputSender::new(TICK_HZ);
        let mut last = None;
        let mut now = 0.0;
        while now < 1.0 {
            if let Some(input) = sender.poll(now, &right, None) {
                last = Some(input);
            }
            now += FRAME_SECS;
        }
        let last = last.expect("the window went out");
        assert_eq!(seq_of(sender.poll(1.2, &Controls::default(), None)), None);
        assert_eq!(seq_of(sender.poll(1.4, &right, None)), None);

        let next = sender
            .poll(1.97, &right, None)
            .expect("a second after the last input");

        assert!(is_an_operation_after(&next, &last));
    }

    /// 정해진 간격에서 앞뒤로 2ms 안쪽만큼 흔들리는 프레임의 시간(초)입니다. 실제 화면처럼 같은 수열이 되풀이되지 않습니다.
    fn shaken_frames(fps: f64, count: usize) -> Vec<f64> {
        let mut noise = 2_654_435_761_u32;
        (0..count)
            .map(|_| {
                noise ^= noise << 13;
                noise ^= noise >> 17;
                noise ^= noise << 5;
                let unit = f64::from(noise) / f64::from(u32::MAX);
                1.0 / fps + 0.002 * (2.0 * unit - 1.0)
            })
            .collect()
    }

    /// W를 누르고만 있는 동안 보내는 입력의 이동 방향은 프레임의 시간이 흔들려도 W의 지면 방향과 비트까지 같습니다.
    /// W는 지면에서 북동쪽이어서 두 성분이 1이나 0이 아니므로, 누른 시간을 `f32`로 더하면 마지막 비트가 입력마다 달라집니다.
    #[test]
    fn holding_one_key_sends_its_direction_bit_for_bit_whatever_the_frame_times() {
        let up = Controls {
            up: true,
            ..Controls::default()
        };
        let whole = up.to_input(1, None).move_dir;
        for fps in [60.0, 144.0, 50.0, 30.0] {
            let mut sender = InputSender::new(TICK_HZ);
            let mut now = 1.0;
            sender.poll(now, &up, None);
            let mut sent = Vec::new();
            for dt in shaken_frames(fps, (fps * 3.0) as usize) {
                now += dt;
                if let Some(input) = sender.poll(now, &up, None) {
                    sender.confirm(input.seq);
                    sent.push(input.move_dir);
                }
            }
            assert!(sent.len() > 50, "{fps} fps sent {}", sent.len());
            assert!(
                sent.iter().all(|dir| *dir == whole),
                "{fps} fps: {:?} against {whole:?}",
                sent.iter().find(|dir| **dir != whole)
            );
        }
    }

    /// 키를 누르고 있는 동안 프레임 하나가 길어져도, 그 뒤의 입력 간격은 처음에 비어 있다가 키를 누른 시간만큼 자랍니다.
    /// 긴 프레임에서 입력 간격 하나가 넘게 지난 시간은 버리므로, 다음 간격들이 처음부터 가득 차서 입력을 보낼 때만 걸음이 그려지는 일이 없습니다.
    #[test]
    fn after_a_long_frame_every_interval_starts_empty_and_grows_with_the_time_the_key_is_held() {
        let right = Controls {
            right: true,
            ..Controls::default()
        };
        for long in [0.067, 0.1, 0.25, 1.0] {
            let mut sender = InputSender::new(TICK_HZ);
            let mut now = 1.0;
            sender.poll(now, &right, None);
            for _ in 0..30 {
                now += FRAME_SECS;
                if let Some(input) = sender.poll(now, &right, None) {
                    sender.confirm(input.seq);
                }
            }
            now += long;
            if let Some(input) = sender.poll(now, &right, None) {
                sender.confirm(input.seq);
            }
            for frame in 0..60 {
                now += FRAME_SECS;
                let sent = sender.poll(now, &right, None);
                if let Some(input) = sent {
                    sender.confirm(input.seq);
                    let length = input.move_dir.x.hypot(input.move_dir.y);
                    assert!(
                        (length - 1.0).abs() < 1e-5,
                        "{long} s, frame {frame}: {length}"
                    );
                }
                let progress = sender.in_progress(&right, None).expect("collecting");
                let held = progress.input.move_dir.x.hypot(progress.input.move_dir.y);
                assert!(
                    (held - progress.elapsed).abs() < 1e-5,
                    "{long} s, frame {frame}: the interval holds {held} of a step after {} of it",
                    progress.elapsed
                );
                if sent.is_some() {
                    assert!(
                        progress.elapsed < 0.34,
                        "{long} s, frame {frame}: a new interval starts {} full",
                        progress.elapsed
                    );
                }
            }
        }
    }

    /// 입력 간격의 중간에 Shift를 떼도, 그 간격에 모으고 있는 입력과 그 간격의 입력은 달리는 입력입니다. 다음 간격부터 걷는 입력입니다.
    /// 그래서 화면이 그 간격 동안 달리는 걸음으로 그린 이동을 서버도 달리는 걸음으로 계산합니다.
    #[test]
    fn a_button_let_go_in_the_middle_of_an_interval_is_held_for_that_whole_interval() {
        let sprinting = Controls {
            right: true,
            sprint: true,
            ..Controls::default()
        };
        let walking = Controls {
            right: true,
            ..Controls::default()
        };
        let mut sender = InputSender::new(TICK_HZ);
        sender.poll(1.00, &walking, None);
        sender.poll(1.01, &sprinting, None);
        sender.poll(1.02, &walking, None);

        let progress = sender.in_progress(&walking, None).expect("collecting");
        assert!(progress.input.sprint, "the interval still sprints");
        let sent = sender
            .poll(1.06, &walking, None)
            .expect("the interval is due");
        assert!(sent.sprint, "and so does its input");
        let next = sender
            .poll(1.11, &walking, None)
            .expect("the next one is due");
        assert!(!next.sprint, "the next interval walks");
    }
}
