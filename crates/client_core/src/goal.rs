//! 새 단계가 시작될 때 화면 위쪽에 잠시 보이는 할 일 한 줄입니다. 어느 단계에 무슨 줄이 나오는지와 몇 초 동안 보이는지만 정하고,
//! 글자는 `text` 모듈이 만들고 그리는 일은 Bevy 쪽이 합니다.
//!
//! ```text
//!   야영지 ─ 낮 ─ 새벽 ─ 낮 ─ 새벽 ─ 낮 ─ 밤(무리 ... 보스) ─ 결과 화면 ─ 야영지
//!   줄:  야영지  낮   없음  낮   없음  낮   밤 ... 보스       없음        야영지
//! ```
//!
//! 줄은 단계가 바뀌는 순간에 나타나서 `SHOWN_SECS` 뒤에 사라집니다. 밤은 무리가 바뀌어도 그대로이고, 보스가 나타나면 보스의 줄로 바뀝니다.
//! 새벽과 결과 화면에는 줄이 없으므로, 줄이 보이는 중에 새벽이 되면 곧바로 사라집니다.
//! 방에 들어온 순간의 단계도 새로 시작한 것으로 보므로, 중간에 입장한 사람도 지금 할 일을 읽습니다.

use caravan_protocol::{WireNightStep, WirePhase};

/// 줄이 보이는 시간(초)입니다.
pub const SHOWN_SECS: f64 = 4.0;

/// 할 일 한 줄이 나오는 단계입니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    Camp,
    Day,
    Night,
    /// 보스가 나와 있는 밤입니다.
    Boss,
}

impl Goal {
    /// 이 단계의 줄입니다. 새벽과 결과 화면은 줄이 없습니다.
    pub fn of(phase: &WirePhase) -> Option<Goal> {
        match phase {
            WirePhase::Camp { .. } => Some(Goal::Camp),
            WirePhase::Day { .. } => Some(Goal::Day),
            WirePhase::Night {
                step: WireNightStep::Boss(_),
                ..
            } => Some(Goal::Boss),
            WirePhase::Night { .. } => Some(Goal::Night),
            WirePhase::Dawn { .. } | WirePhase::Debrief { .. } => None,
        }
    }
}

/// 지금 보이는 줄과 남은 시간입니다. 방에 들어간 뒤의 상태(`Joined`)에 있으므로 방을 나가면 함께 사라집니다.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GoalLine {
    /// 마지막으로 본 단계의 줄입니다. 이것이 바뀌는 순간이 새 단계가 시작된 순간입니다.
    last: Option<Goal>,
    /// 지금 보이는 줄과 남은 시간(초)입니다.
    shown: Option<(Goal, f64)>,
}

impl GoalLine {
    /// 프레임마다 부릅니다. `phase`는 서버가 가장 최근에 알려 준 단계이고, `dt_secs`는 지난 프레임부터 흐른 시간입니다.
    /// 단계가 바뀌었으면 새 줄을 처음부터 보이고, 같은 단계이면 남은 시간을 줄입니다. 줄이 없는 단계는 보이던 줄도 지웁니다.
    pub fn advance(&mut self, dt_secs: f64, phase: Option<&WirePhase>) {
        let now = phase.and_then(Goal::of);
        if now != self.last {
            self.last = now;
            self.shown = now.map(|goal| (goal, SHOWN_SECS));
            return;
        }
        if let Some((goal, left)) = self.shown {
            let left = left - dt_secs;
            self.shown = (left > 0.0).then_some((goal, left));
        }
    }

    /// 지금 보이는 줄입니다.
    pub fn shown(&self) -> Option<Goal> {
        self.shown.map(|(goal, _)| goal)
    }
}

#[cfg(test)]
mod tests {
    use caravan_protocol::{WireAim, WireBoss, WireBossAct, WireOutcome};

    use super::*;

    fn camp() -> WirePhase {
        WirePhase::Camp {
            ready: vec![],
            starting_in: None,
            struck: vec![],
        }
    }

    fn day() -> WirePhase {
        WirePhase::Day {
            day: 1,
            secs_left: 60.0,
        }
    }

    fn night(step: WireNightStep) -> WirePhase {
        WirePhase::Night {
            day: 1,
            wave_count: 3,
            step,
        }
    }

    fn fighting() -> WirePhase {
        night(WireNightStep::Fighting { wave: 1 })
    }

    fn dawn() -> WirePhase {
        WirePhase::Dawn {
            next_day: 2,
            secs_left: 10.0,
        }
    }

    fn debrief() -> WirePhase {
        WirePhase::Debrief {
            outcome: WireOutcome::Victory,
            secs_left: 30.0,
            confirmed: vec![],
        }
    }

    fn boss() -> WirePhase {
        night(WireNightStep::Boss(WireBoss {
            max_hp: 1000,
            aim: WireAim::Wagon,
            act: WireBossAct::Walking,
        }))
    }

    #[test]
    fn camp_day_night_and_boss_have_a_line_and_dawn_and_the_result_have_none() {
        assert_eq!(Goal::of(&camp()), Some(Goal::Camp));
        assert_eq!(Goal::of(&day()), Some(Goal::Day));
        assert_eq!(Goal::of(&fighting()), Some(Goal::Night));
        assert_eq!(
            Goal::of(&night(WireNightStep::Waiting {
                next_wave: 2,
                secs_left: 5.0
            })),
            Some(Goal::Night)
        );
        assert_eq!(
            Goal::of(&night(WireNightStep::Warning { secs_left: 3.0 })),
            Some(Goal::Night),
            "the warning is still the night"
        );
        assert_eq!(Goal::of(&boss()), Some(Goal::Boss));
        assert_eq!(Goal::of(&dawn()), None);
        assert_eq!(Goal::of(&debrief()), None);
    }

    #[test]
    fn a_line_shows_for_four_seconds_from_the_moment_the_phase_starts() {
        let mut line = GoalLine::default();
        assert_eq!(line.shown(), None, "nothing before the first snapshot");

        line.advance(0.0, Some(&day()));
        assert_eq!(line.shown(), Some(Goal::Day), "it shows at once");

        line.advance(3.9, Some(&day()));
        assert_eq!(line.shown(), Some(Goal::Day), "3.9 seconds in");

        line.advance(0.2, Some(&day()));
        assert_eq!(line.shown(), None, "4.1 seconds in");

        line.advance(10.0, Some(&day()));
        assert_eq!(
            line.shown(),
            None,
            "it does not come back in the same phase"
        );
    }

    #[test]
    fn each_new_phase_starts_its_own_line() {
        let mut line = GoalLine::default();
        line.advance(0.0, Some(&camp()));
        assert_eq!(line.shown(), Some(Goal::Camp));
        line.advance(5.0, Some(&camp()));
        assert_eq!(line.shown(), None);

        line.advance(0.0, Some(&day()));
        assert_eq!(line.shown(), Some(Goal::Day));
        line.advance(1.0, Some(&day()));
        line.advance(0.0, Some(&fighting()));
        assert_eq!(
            line.shown(),
            Some(Goal::Night),
            "the night replaces the rest of the day line"
        );
        line.advance(5.0, Some(&fighting()));
        assert_eq!(line.shown(), None);

        line.advance(0.0, Some(&boss()));
        assert_eq!(line.shown(), Some(Goal::Boss));
    }

    #[test]
    fn the_waves_of_one_night_do_not_start_the_night_line_again() {
        let mut line = GoalLine::default();
        line.advance(0.0, Some(&fighting()));
        line.advance(5.0, Some(&fighting()));
        assert_eq!(line.shown(), None);

        line.advance(
            0.0,
            Some(&night(WireNightStep::Waiting {
                next_wave: 2,
                secs_left: 5.0,
            })),
        );
        line.advance(0.0, Some(&night(WireNightStep::Fighting { wave: 2 })));
        assert_eq!(line.shown(), None);
    }

    #[test]
    fn there_is_no_line_at_dawn_and_a_line_on_the_next_day_starts_again() {
        let mut line = GoalLine::default();
        line.advance(0.0, Some(&day()));
        line.advance(1.0, Some(&day()));
        assert_eq!(line.shown(), Some(Goal::Day));

        line.advance(0.0, Some(&dawn()));
        assert_eq!(line.shown(), None, "dawn clears a line still showing");
        line.advance(0.0, Some(&dawn()));
        assert_eq!(line.shown(), None);

        line.advance(0.0, Some(&day()));
        assert_eq!(line.shown(), Some(Goal::Day), "the next day is a new start");
    }

    #[test]
    fn the_result_screen_has_no_line_and_the_camp_after_it_has_one() {
        let mut line = GoalLine::default();
        line.advance(0.0, Some(&boss()));
        line.advance(0.0, Some(&debrief()));
        assert_eq!(line.shown(), None);

        line.advance(0.0, Some(&camp()));
        assert_eq!(line.shown(), Some(Goal::Camp));
    }

    #[test]
    fn joining_in_the_middle_of_a_phase_shows_the_line_of_that_phase() {
        let mut line = GoalLine::default();
        line.advance(0.0, None);
        assert_eq!(line.shown(), None, "no snapshot yet");

        line.advance(0.0, Some(&fighting()));
        assert_eq!(line.shown(), Some(Goal::Night));
    }
}
