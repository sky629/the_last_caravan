//! 플레이어 한 명의 입력을 도착한 순서대로 줄에 세우고, Tick마다 하나씩 규칙에 넘깁니다.
//!
//! 클라이언트의 입력은 Tick과 맞지 않는 때에 도착하고, 순서가 바뀌거나 빠지거나 멈출 수 있습니다.
//! 이 파일은 그 불규칙한 입력을 Tick마다 하나씩 규칙에 넘기는 규칙적인 흐름으로 바꿉니다.
//! 입력 하나가 Tick 하나에 쓰이므로, 입력이 몰려서 도착해도 한 Tick에 움직이는 거리는 입력 하나의 몫입니다.
//! 메시지의 값은 믿을 수 없으므로, 규칙의 `MoveDir::new`와 `AimDir::new`로 검사하고 고친 뒤에만 규칙에 들어갑니다.

use std::collections::VecDeque;

use caravan_protocol::InputMsg;
use caravan_rules::{AimDir, MoveDir, PlayerInput};

/// 처리를 기다리는 입력을 줄에 이만큼까지 둡니다. 줄이 이보다 길어지면 가장 오래된 입력 둘을 하나로 합쳐서 따라잡습니다.
/// 줄이 길어진 채로 남으면 그 사람의 조작이 서버의 판정과 다른 사람의 화면에서 그만큼 계속 늦기 때문입니다.
/// 2이면 한 Tick 동안 입력이 늦거나 두 개가 함께 도착하는 흔들림을 합치지 않고 받고, 줄 때문에 더해지는 늦음은 한 Tick을 넘지 않습니다.
const QUEUE_CAP: usize = 2;

/// 입력 하나를 꺼내고도 줄에 입력이 남는 Tick이 이만큼 이어지면, 다음 Tick에 줄을 하나로 합쳐서 비웁니다.
/// 입력이 한 번 몰려서 줄에 하나가 남으면, 그 뒤로 입력이 Tick마다 고르게 와도 줄이 비지 않아서 그 사람의 모든 조작이 한 Tick 늦게 처리되는 상태가 끝나지 않기 때문입니다.
/// 대가는 합친 Tick에 그 사람의 캐릭터가 입력 둘을 받고도 입력 하나의 몫만 움직이는 것입니다. 줄이 비면 세는 수가 0으로 돌아가므로, 이 합치기는 아무리 잦아도 이 수보다 한 Tick 많은 간격으로 일어납니다(서버가 초당 20번 계산하고 이 수가 8이면 0.45초에 한 번입니다).
/// 이 수를 작게 잡을수록 늦음은 빨리 풀리지만, 합치는 Tick이 잦아지고 같은 키를 이어서 누른 두 입력이 합쳐져서 한 번으로 세어지는 일이 늘어납니다.
const BACKLOG_TICKS: u32 = 8;

/// 플레이어 한 명의 입력 상태입니다.
pub(crate) struct MemberInput {
    /// 지금까지 받아들인 입력 가운데 가장 큰 순서 번호입니다. 아직 받아들인 입력이 없으면 `None`입니다.
    newest_seq: Option<u32>,
    /// 받아들였지만 아직 규칙에 넘기지 않은 입력입니다. 앞이 가장 오래된 입력이고, `QUEUE_CAP`개를 넘지 않습니다.
    queue: VecDeque<PlayerInput>,
    /// 가장 최근에 받아들인 입력에서 누른 순간(`switch_weapon`, `interact_pressed`, `toggle_ready`, `confirm`, `cycle_tower`, `drop_weapon`)을 지운 것입니다. 줄이 빈 Tick에 다시 사용합니다.
    held: PlayerInput,
    /// 줄이 빈 채로 지나간 Tick의 수입니다.
    silent_ticks: u32,
    /// 입력 하나를 꺼내고도 줄에 입력이 남은 Tick이 끊기지 않고 이어진 수입니다. 줄이 비는 Tick에 0이 됩니다.
    backlog_ticks: u32,
}

impl MemberInput {
    /// 입력을 한 번도 받지 않은 상태입니다. 이때 플레이어는 아무것도 누르지 않은 것으로 움직입니다.
    pub fn new() -> MemberInput {
        MemberInput {
            newest_seq: None,
            queue: VecDeque::with_capacity(QUEUE_CAP + 1),
            held: PlayerInput::default(),
            silent_ticks: 0,
            backlog_ticks: 0,
        }
    }

    /// 입력 메시지 하나를 받습니다. 이미 받아들인 순서 번호보다 크지 않은 입력은 버립니다.
    /// 접속 방식에 따라 입력의 도착 순서가 바뀔 수 있으므로, 늦게 도착한 옛 입력이 새 입력을 덮어쓰면 안 됩니다.
    ///
    /// 받아들인 입력은 줄의 끝에 서고, 줄이 `QUEUE_CAP`개를 넘으면 가장 오래된 둘이 하나로 합쳐집니다(`merge`).
    /// 합친 입력의 순서 번호는 둘 가운데 더 새로운 입력의 번호입니다. 그래서 합친 입력을 처리하면 합쳐진 입력 가운데 가장 새 번호를 처리했다고 알립니다.
    ///
    /// 받아들인 입력이 사람의 조작이면 참을 돌려줍니다. 조작은 앞서 받아들인 입력에서 이동, 조준, 버튼 가운데 무엇이든 바뀐 것입니다.
    /// 클라이언트는 가만히 있어도 Tick마다 입력을 보내므로, 입력이 왔다는 사실만으로는 조작을 알 수 없습니다.
    /// 키를 누르고 있기만 한 입력도 내용이 바뀌지 않으므로 조작이 아닙니다.
    pub fn accept(&mut self, msg: &InputMsg) -> bool {
        if self.newest_seq.is_some_and(|newest| msg.seq <= newest) {
            return false;
        }
        self.newest_seq = Some(msg.seq);
        let input = to_rules(msg);
        let operated = without_seq(input) != without_seq(self.held);
        self.queue.push_back(input);
        if self.queue.len() > QUEUE_CAP {
            self.merge_oldest_two();
        }
        self.held = input.held();
        operated
    }

    /// 줄에 서 있는 입력을 모두 하나로 합칩니다. 자리에 있는 사람이 없어서 멈췄던 방이 다시 움직이는 Tick에 부르고, `for_tick`도 줄에 입력이 남는 Tick이 `BACKLOG_TICKS`만큼 이어졌을 때 부릅니다.
    /// 방이 멈춘 동안에는 `for_tick`이 불리지 않아서 줄이 줄지 않으므로, 줄에는 방을 깨운 입력보다 오래된 입력이 남아 있습니다.
    /// 그 입력이 방을 깨운 입력을 한 Tick 늦추지 않게 합니다.
    pub fn catch_up(&mut self) {
        while self.queue.len() > 1 {
            self.merge_oldest_two();
        }
    }

    /// 줄에서 가장 오래된 둘을 하나로 합쳐서 줄의 앞에 다시 세웁니다. 줄에 입력이 하나뿐이면 합칠 상대가 없으므로 줄은 그대로입니다.
    fn merge_oldest_two(&mut self) {
        let oldest_two = self.queue.len().min(2);
        if let Some(merged) = self.queue.drain(..oldest_two).reduce(merge) {
            self.queue.push_front(merged);
        }
    }

    /// 이번 Tick에 규칙에 넘길 입력을 정합니다.
    ///
    /// - 줄에 입력이 있으면 가장 오래된 하나입니다. 합친 입력은 합쳐진 입력 모두를 대신하지만 입력 하나이므로,
    ///   입력이 몰려 도착해도 한 Tick에 움직이는 거리는 입력 하나의 몫입니다.
    ///   입력을 꺼내고도 줄에 입력이 남은 Tick이 `BACKLOG_TICKS`만큼 이어졌으면, 꺼내기 전에 줄을 하나로 합칩니다. 그러면 그 입력을 꺼낸 뒤에 줄이 빕니다.
    /// - 줄이 비었으면 가장 최근 입력을 다시 씁니다. 키를 누르고 있는 동안 입력이 한두 Tick 늦어도 캐릭터가 멈추지 않습니다.
    ///   다시 쓰는 입력에는 키를 누른 순간(Q, F)이 없으므로, 한 번 누른 키가 Tick마다 되풀이되지 않습니다.
    /// - 그렇게 `stale_ticks`번을 넘겨서 줄이 비어 있으면 아무것도 누르지 않은 입력입니다.
    ///   백그라운드에서 실행이 제한된 브라우저 탭의 캐릭터가 마지막 키를 누른 채로 계속 달리지 않게 합니다.
    pub fn for_tick(&mut self, stale_ticks: u32) -> PlayerInput {
        if self.backlog_ticks >= BACKLOG_TICKS {
            self.catch_up();
        }
        if let Some(input) = self.queue.pop_front() {
            self.silent_ticks = 0;
            self.backlog_ticks = if self.queue.is_empty() {
                0
            } else {
                self.backlog_ticks + 1
            };
            return input;
        }
        self.silent_ticks = self.silent_ticks.saturating_add(1);
        if self.silent_ticks > stale_ticks {
            // 순서 번호는 이어 갑니다. 0으로 돌아가면 클라이언트가 서버가 어디까지 처리했는지 잘못 알게 됩니다.
            PlayerInput {
                seq: self.held.seq,
                ..PlayerInput::default()
            }
        } else {
            self.held
        }
    }
}

/// 순서 번호를 뺀 입력입니다. 두 입력의 내용이 같은지 볼 때 씁니다.
fn without_seq(input: PlayerInput) -> PlayerInput {
    PlayerInput { seq: 0, ..input }
}

/// 메시지의 값을 규칙이 받는 값으로 바꿉니다. 믿을 수 없는 값(NaN, 무한대, 너무 긴 방향)은 여기서 고쳐집니다.
fn to_rules(msg: &InputMsg) -> PlayerInput {
    PlayerInput {
        seq: msg.seq,
        move_dir: MoveDir::new(msg.move_dir.x, msg.move_dir.y),
        aim: AimDir::new(msg.aim.x, msg.aim.y),
        attack: msg.attack,
        interact: msg.interact,
        interact_pressed: msg.interact_pressed,
        build: msg.build,
        sprint: msg.sprint,
        switch_weapon: msg.switch_weapon,
        toggle_ready: msg.toggle_ready,
        confirm: msg.confirm,
        cycle_tower: msg.cycle_tower,
        drop_weapon: msg.drop_weapon,
    }
}

/// 줄에서 이웃한 두 입력을 하나로 합칩니다. 순서 번호, 이동, 조준, `interact`, `build`, `sprint`는 더 새로운 입력을 따릅니다.
/// `interact`와 `build`와 `sprint`는 누르고 있는 동안 이어지는 상태이므로, 합친 사이에 눌렀다 뗐다면 뗀 것으로 봅니다.
/// `attack`, `switch_weapon`, `interact_pressed`, `toggle_ready`, `confirm`, `cycle_tower`, `drop_weapon`은 하나라도 눌렸으면 눌린 것으로 봅니다. Tick보다 짧게 누른 클릭과 키가 사라지지 않게 합니다.
/// 새 입력의 필드를 이름으로 모두 꺼내므로, 입력에 필드를 더하면 여기서 컴파일되지 않고 그 필드를 합치는 방법을 정하게 됩니다.
/// 누른 순간인 조작을 더할 때는 `PlayerInput::held`가 그 값을 지우게 하고, 여기에도 `||`를 한 줄 더합니다.
fn merge(older: PlayerInput, newer: PlayerInput) -> PlayerInput {
    let PlayerInput {
        seq,
        move_dir,
        aim,
        attack,
        interact,
        interact_pressed,
        build,
        sprint,
        switch_weapon,
        toggle_ready,
        confirm,
        cycle_tower,
        drop_weapon,
    } = newer;
    PlayerInput {
        seq,
        move_dir,
        aim,
        interact,
        build,
        sprint,
        attack: older.attack || attack,
        interact_pressed: older.interact_pressed || interact_pressed,
        switch_weapon: older.switch_weapon || switch_weapon,
        toggle_ready: older.toggle_ready || toggle_ready,
        confirm: older.confirm || confirm,
        cycle_tower: older.cycle_tower || cycle_tower,
        drop_weapon: older.drop_weapon || drop_weapon,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(seq: u32, attack: bool, interact: bool) -> InputMsg {
        InputMsg {
            seq,
            attack,
            interact,
            ..InputMsg::default()
        }
    }

    #[test]
    fn an_input_is_an_operation_only_when_it_differs_from_the_one_before() {
        let mut input = MemberInput::new();
        let right = |seq| InputMsg {
            seq,
            move_dir: caravan_protocol::WireVec2::new(1.0, 0.0),
            ..InputMsg::default()
        };

        assert!(!input.accept(&msg(1, false, false)), "nothing is pressed");
        assert!(!input.accept(&msg(2, false, false)), "still nothing");
        assert!(input.accept(&right(3)), "started to move");
        assert!(
            !input.accept(&right(4)),
            "holding the same key is no change"
        );
        assert!(
            input.accept(&InputMsg {
                aim: caravan_protocol::WireVec2::new(0.0, 1.0),
                ..right(5)
            }),
            "the aim changed"
        );
        assert!(
            input.accept(&InputMsg {
                aim: caravan_protocol::WireVec2::new(0.0, 1.0),
                toggle_ready: true,
                ..right(6)
            }),
            "a key press is a change"
        );
        assert!(
            !input.accept(&InputMsg {
                aim: caravan_protocol::WireVec2::new(0.0, 1.0),
                ..right(7)
            }),
            "after the press nothing differs from what is held"
        );
        assert!(
            !input.accept(&msg(3, false, false)),
            "a late old input is dropped"
        );
        assert!(input.accept(&msg(8, true, false)), "the click is a change");
    }

    #[test]
    fn inputs_that_arrive_together_are_used_one_per_tick_in_the_order_they_came() {
        let mut input = MemberInput::new();
        input.accept(&msg(1, false, false));
        input.accept(&msg(2, false, true));

        let first = input.for_tick(10);
        let second = input.for_tick(10);

        assert_eq!((first.seq, first.interact), (1, false));
        assert_eq!((second.seq, second.interact), (2, true));
    }

    #[test]
    fn when_the_queue_overflows_the_oldest_two_inputs_merge_and_a_short_click_still_counts() {
        let mut input = MemberInput::new();
        input.accept(&msg(1, true, true));
        input.accept(&msg(2, false, false));
        input.accept(&msg(3, false, false));

        let merged = input.for_tick(10);
        assert!(
            !merged.interact,
            "F was already released in the newer of the two"
        );
        assert!(merged.attack, "a click shorter than a tick is not lost");
        assert_eq!(merged.seq, 2, "the merged input stands for both");

        assert_eq!(input.for_tick(10).seq, 3, "the newest input is not merged");
    }

    #[test]
    fn a_merged_pair_takes_every_held_state_from_the_newer_input() {
        let held = |seq, on: bool| InputMsg {
            seq,
            move_dir: caravan_protocol::WireVec2::new(if on { 1.0 } else { 0.0 }, 0.0),
            aim: caravan_protocol::WireVec2::new(0.0, if on { 1.0 } else { 0.0 }),
            interact: on,
            build: on,
            sprint: on,
            ..InputMsg::default()
        };

        let mut released = MemberInput::new();
        released.accept(&held(1, true));
        released.accept(&held(2, false));
        released.accept(&held(3, false));
        let merged = released.for_tick(10);
        assert_eq!(merged.move_dir.get(), caravan_rules::Vec2::ZERO);
        assert_eq!(merged.aim.get(), None);
        assert!(!merged.interact && !merged.build && !merged.sprint);

        let mut pressed = MemberInput::new();
        pressed.accept(&held(1, false));
        pressed.accept(&held(2, true));
        pressed.accept(&held(3, false));
        let merged = pressed.for_tick(10);
        assert_eq!(merged.move_dir.get(), caravan_rules::Vec2::new(1.0, 0.0));
        assert_eq!(merged.aim.get(), Some(caravan_rules::Vec2::new(0.0, 1.0)));
        assert!(merged.interact && merged.build && merged.sprint);
    }

    #[test]
    fn a_held_state_goes_on_in_the_ticks_without_a_new_input() {
        let mut input = MemberInput::new();
        input.accept(&InputMsg {
            seq: 1,
            sprint: true,
            build: true,
            ..InputMsg::default()
        });

        assert!(input.for_tick(10).sprint, "the message reaches the rules");
        let reused = input.for_tick(10);
        assert!(
            reused.sprint && reused.build,
            "held on a tick without a message"
        );
    }

    #[test]
    fn the_queue_never_holds_more_than_its_cap_and_a_long_burst_is_used_in_that_many_ticks() {
        let mut input = MemberInput::new();
        for seq in 1..=20 {
            input.accept(&InputMsg {
                seq,
                switch_weapon: seq == 5,
                toggle_ready: seq == 13,
                cycle_tower: seq == 20,
                ..InputMsg::default()
            });
            assert!(input.queue.len() <= QUEUE_CAP, "after input {seq}");
        }

        let first = input.for_tick(10);
        let second = input.for_tick(10);
        let third = input.for_tick(10);

        assert_eq!(first.seq, 19, "the older inputs merged into one");
        assert!(first.switch_weapon && first.toggle_ready && !first.cycle_tower);
        assert_eq!(second.seq, 20);
        assert!(second.cycle_tower && !second.switch_weapon && !second.toggle_ready);
        assert_eq!(third.seq, 20, "the queue is empty, so the last input again");
        assert!(!third.cycle_tower);
    }

    #[test]
    fn catching_up_merges_the_whole_queue_and_keeps_its_presses() {
        let mut input = MemberInput::new();
        input.accept(&q(1));
        input.accept(&msg(2, false, false));
        assert_eq!(input.queue.len(), 2);

        input.catch_up();

        assert_eq!(input.queue.len(), 1);
        let merged = input.for_tick(10);
        assert_eq!(merged.seq, 2);
        assert!(merged.switch_weapon, "the press is not lost");
        assert!(
            !input.for_tick(10).switch_weapon,
            "and it is not pressed again"
        );

        input.catch_up();
        assert_eq!(input.for_tick(10).seq, 2, "an empty queue stays empty");
    }

    #[test]
    fn after_the_stale_limit_the_input_is_neutral_and_keeps_the_sequence_number() {
        let mut input = MemberInput::new();
        input.accept(&InputMsg {
            seq: 7,
            move_dir: caravan_protocol::WireVec2::new(1.0, 0.0),
            attack: true,
            ..InputMsg::default()
        });
        assert_eq!(input.for_tick(2).seq, 7);

        for _ in 0..2 {
            let reused = input.for_tick(2);
            assert!(reused.attack && reused.move_dir.get().x > 0.0);
        }
        let stale = input.for_tick(2);
        assert_eq!(
            stale,
            PlayerInput {
                seq: 7,
                ..PlayerInput::default()
            }
        );

        input.accept(&msg(8, false, true));
        assert!(
            input.for_tick(2).interact,
            "a new input ends the neutral run"
        );
        assert!(input.for_tick(2).interact, "and the count starts over");
    }

    fn q(seq: u32) -> InputMsg {
        InputMsg {
            seq,
            switch_weapon: true,
            ..InputMsg::default()
        }
    }

    #[test]
    fn a_press_of_q_reaches_the_rules_in_exactly_one_tick() {
        let mut input = MemberInput::new();
        input.accept(&InputMsg {
            attack: true,
            ..q(1)
        });

        let first = input.for_tick(10);
        assert!(first.switch_weapon, "the press reaches the rules");

        let second = input.for_tick(10);
        assert!(
            !second.switch_weapon,
            "a tick without a message does not press it again"
        );
        assert!(second.attack, "the held click is still reused");
    }

    #[test]
    fn a_late_or_repeated_message_with_q_does_not_press_it_again() {
        let mut input = MemberInput::new();
        input.accept(&msg(5, false, false));
        input.for_tick(10);

        input.accept(&q(3));
        input.accept(&q(5));

        assert!(
            !input.for_tick(10).switch_weapon,
            "neither is newer than seq 5"
        );
    }

    fn f(seq: u32) -> InputMsg {
        InputMsg {
            seq,
            interact: true,
            interact_pressed: true,
            ..InputMsg::default()
        }
    }

    #[test]
    fn a_press_of_f_reaches_the_rules_in_exactly_one_tick_and_the_hold_goes_on() {
        let mut input = MemberInput::new();
        input.accept(&f(1));

        let first = input.for_tick(10);
        assert!(first.interact_pressed, "the press reaches the rules");
        assert!(first.interact);

        let second = input.for_tick(10);
        assert!(
            !second.interact_pressed,
            "a late tick does not press it again"
        );
        assert!(second.interact, "but F is still held");
    }

    #[test]
    fn a_late_or_repeated_message_with_f_does_not_press_it_again() {
        let mut input = MemberInput::new();
        input.accept(&msg(5, false, false));
        input.for_tick(10);

        input.accept(&f(3));
        input.accept(&f(5));

        assert!(!input.for_tick(10).interact_pressed);
    }

    fn r(seq: u32) -> InputMsg {
        InputMsg {
            seq,
            toggle_ready: true,
            ..InputMsg::default()
        }
    }

    fn enter(seq: u32) -> InputMsg {
        InputMsg {
            seq,
            confirm: true,
            ..InputMsg::default()
        }
    }

    #[test]
    fn a_press_of_r_and_a_press_of_enter_each_reach_the_rules_in_exactly_one_tick_and_only_as_themselves()
     {
        let mut input = MemberInput::new();
        input.accept(&r(1));
        let first = input.for_tick(10);
        assert!(first.toggle_ready && !first.confirm);
        let second = input.for_tick(10);
        assert!(
            !second.toggle_ready,
            "a tick without a message does not press it again"
        );

        input.accept(&enter(2));
        let third = input.for_tick(10);
        assert!(third.confirm && !third.toggle_ready);
        assert!(
            !input.for_tick(10).confirm,
            "a tick without a message does not press it again"
        );
    }

    #[test]
    fn a_late_or_repeated_message_with_r_or_enter_does_not_press_it() {
        let mut input = MemberInput::new();
        input.accept(&msg(5, false, false));
        input.for_tick(10);

        input.accept(&r(3));
        input.accept(&enter(5));

        let tick = input.for_tick(10);
        assert!(!tick.toggle_ready && !tick.confirm);
    }

    fn g(seq: u32) -> InputMsg {
        InputMsg {
            seq,
            drop_weapon: true,
            ..InputMsg::default()
        }
    }

    #[test]
    fn a_press_of_g_reaches_the_rules_in_exactly_one_tick_and_the_held_keys_go_on() {
        let mut input = MemberInput::new();
        input.accept(&InputMsg {
            attack: true,
            ..g(1)
        });

        let first = input.for_tick(10);
        assert!(first.drop_weapon, "the press reaches the rules");

        let second = input.for_tick(10);
        assert!(
            !second.drop_weapon,
            "a tick without a message does not drop the next weapon too"
        );
        assert!(second.attack, "the held click is still reused");
    }

    #[test]
    fn a_late_or_repeated_message_with_g_does_not_press_it() {
        let mut input = MemberInput::new();
        input.accept(&msg(5, false, false));
        input.for_tick(10);

        input.accept(&g(3));
        input.accept(&g(5));

        assert!(
            !input.for_tick(10).drop_weapon,
            "neither is newer than seq 5"
        );
    }

    #[test]
    fn a_press_of_e_reaches_the_rules_in_exactly_one_tick_even_when_another_input_follows_it() {
        let mut input = MemberInput::new();
        input.accept(&InputMsg {
            seq: 1,
            cycle_tower: true,
            ..InputMsg::default()
        });
        input.accept(&msg(2, false, false));

        assert!(
            input.for_tick(10).cycle_tower,
            "the press reaches the rules"
        );
        assert!(
            !input.for_tick(10).cycle_tower,
            "the next input does not press it again"
        );
    }

    #[test]
    fn every_key_pressed_in_the_inputs_that_the_queue_merges_is_pressed_once() {
        type Press = (&'static str, fn(&PlayerInput) -> bool, InputMsg);
        let e = InputMsg {
            seq: 1,
            cycle_tower: true,
            ..InputMsg::default()
        };
        let presses: [Press; 6] = [
            ("Q", |input| input.switch_weapon, q(1)),
            ("F", |input| input.interact_pressed, f(1)),
            ("R", |input| input.toggle_ready, r(1)),
            ("Enter", |input| input.confirm, enter(1)),
            ("E", |input| input.cycle_tower, e),
            ("G", |input| input.drop_weapon, g(1)),
        ];
        for (key, is_pressed, press) in presses {
            let mut input = MemberInput::new();
            input.accept(&press);
            input.accept(&InputMsg { seq: 2, ..press });
            input.accept(&msg(3, false, false));
            input.accept(&msg(4, false, false));

            assert!(is_pressed(&input.for_tick(10)), "{key} reaches the rules");
            assert!(
                !is_pressed(&input.for_tick(10)) && !is_pressed(&input.for_tick(10)),
                "two merged presses of {key} count once"
            );
        }
    }

    /// 입력 둘이 한꺼번에 도착하고, 그 뒤로 입력이 Tick마다 하나씩 와서, 입력을 꺼내고도 줄에 입력이 남은 Tick이 `BACKLOG_TICKS`만큼 이어질 때까지 진행합니다.
    /// 입력은 `message`가 순서 번호마다 만듭니다. 쓴 입력을 Tick 순서대로, 그리고 다음 Tick에 올 입력의 순서 번호를 돌려줍니다.
    fn run_into_the_backlog_limit(
        input: &mut MemberInput,
        message: &dyn Fn(u32) -> InputMsg,
    ) -> (Vec<PlayerInput>, u32) {
        input.accept(&message(1));
        input.accept(&message(2));
        let mut used = vec![input.for_tick(10)];
        let mut seq = 3;
        while used.len() < BACKLOG_TICKS as usize {
            input.accept(&message(seq));
            used.push(input.for_tick(10));
            seq += 1;
        }
        (used, seq)
    }

    #[test]
    fn a_backlog_that_steady_arrivals_do_not_clear_is_merged_away_and_each_input_is_then_used_on_its_own_tick()
     {
        let mut input = MemberInput::new();
        let (used, mut seq) = run_into_the_backlog_limit(&mut input, &|seq| msg(seq, false, false));
        assert_eq!(
            used.iter().map(|used| used.seq).collect::<Vec<_>>(),
            (1..=BACKLOG_TICKS).collect::<Vec<_>>(),
            "each input is used one tick after it arrived"
        );

        input.accept(&msg(seq, false, false));
        assert_eq!(
            input.for_tick(10).seq,
            seq,
            "the backlog is merged away and the input that just arrived is used"
        );
        for _ in 0..3 * BACKLOG_TICKS {
            seq += 1;
            input.accept(&msg(seq, false, false));
            assert_eq!(input.for_tick(10).seq, seq, "on the tick it arrived");
        }
    }

    fn e(seq: u32) -> InputMsg {
        InputMsg {
            seq,
            cycle_tower: true,
            ..InputMsg::default()
        }
    }

    #[test]
    fn the_inputs_merged_to_clear_a_backlog_keep_every_key_pressed_in_them() {
        type Press = (&'static str, fn(&PlayerInput) -> bool, fn(u32) -> InputMsg);
        let presses: [Press; 6] = [
            ("Q", |input| input.switch_weapon, q),
            ("F", |input| input.interact_pressed, f),
            ("R", |input| input.toggle_ready, r),
            ("Enter", |input| input.confirm, enter),
            ("E", |input| input.cycle_tower, e),
            ("G", |input| input.drop_weapon, g),
        ];
        for (key, is_pressed, press) in presses {
            // 합쳐지는 둘은 줄에 남아 있던 입력과 이 Tick에 도착한 입력입니다. 키는 줄에 남아 있던 앞의 입력에서만 누릅니다.
            let pressed_in = BACKLOG_TICKS + 1;
            let message = |seq| {
                if seq == pressed_in {
                    press(seq)
                } else {
                    msg(seq, false, false)
                }
            };
            let mut input = MemberInput::new();
            let (_, seq) = run_into_the_backlog_limit(&mut input, &message);
            input.accept(&message(seq));

            let merged = input.for_tick(10);

            assert_eq!(merged.seq, seq, "the backlog is merged away");
            assert!(is_pressed(&merged), "{key} is not lost in the merge");
            assert!(
                !is_pressed(&input.for_tick(10)),
                "{key} is not pressed again"
            );
        }
    }

    #[test]
    fn nothing_is_merged_while_the_queue_keeps_emptying() {
        let mut one_input_a_tick = MemberInput::new();
        for seq in 1..=4 * BACKLOG_TICKS {
            one_input_a_tick.accept(&q(seq));
            let used = one_input_a_tick.for_tick(10);
            assert_eq!(used.seq, seq, "one input a tick is used as it arrives");
            assert!(used.switch_weapon, "with the key it carries");
        }

        // 입력 둘이 한꺼번에 도착하고 다음 Tick에는 입력이 없는 일이 되풀이되면, 줄에 입력이 남는 Tick은 이어지지 않고 하나씩 끊깁니다.
        let mut two_inputs_every_other_tick = MemberInput::new();
        for pair in 0..4 * BACKLOG_TICKS {
            let first = 2 * pair + 1;
            two_inputs_every_other_tick.accept(&q(first));
            two_inputs_every_other_tick.accept(&q(first + 1));
            let used = [
                two_inputs_every_other_tick.for_tick(10),
                two_inputs_every_other_tick.for_tick(10),
            ];
            assert_eq!(used.map(|used| used.seq), [first, first + 1]);
            assert!(used.iter().all(|used| used.switch_weapon));
        }
    }

    #[test]
    fn a_backlog_that_empties_before_the_limit_is_never_merged_however_often_it_comes_back() {
        // 줄에 입력이 남는 Tick이 한도보다 하나 적게 이어진 뒤에 줄이 비는 일이 되풀이됩니다. 세는 수는 이어진 Tick만 세므로 합치기는 일어나지 않습니다.
        let mut input = MemberInput::new();
        let mut seq = 1;
        for _ in 0..4 * BACKLOG_TICKS {
            input.accept(&msg(seq, false, false));
            input.accept(&msg(seq + 1, false, false));
            assert_eq!(input.for_tick(10).seq, seq, "the first of the burst");
            seq += 2;
            for _ in 0..BACKLOG_TICKS - 2 {
                input.accept(&msg(seq, false, false));
                assert_eq!(input.for_tick(10).seq, seq - 1, "one tick late");
                seq += 1;
            }
            assert_eq!(input.for_tick(10).seq, seq - 1, "the queue empties");
        }
    }
}
