//! 달리기 게이지입니다. 달리면 Tick마다 줄고, 달리기 키를 떼고 있으면 Tick마다 찹니다.
//!
//! 게이지는 정수 점수로 셉니다. 가득 찬 값은 「가득 찬 게이지로 달릴 수 있는 Tick 수 곱하기 빈 게이지가 가득 차는 데 걸리는 Tick 수」이고,
//! 달리는 Tick마다 「채우는 Tick 수」만큼 줄고 쉬는 Tick마다 「달릴 수 있는 Tick 수」만큼 찹니다.
//! 그래서 가득 찬 게이지는 정확히 달릴 수 있는 시간에 비고, 빈 게이지는 정확히 채우는 시간에 차며, 소수의 오차가 쌓이지 않습니다.
//! 기본 수치(4초, 10초, 20 Hz)에서는 가득 찬 값이 80 곱하기 200인 16000이고, 달리면 Tick마다 200이 줄고 쉬면 Tick마다 80이 찹니다.

use crate::motion::MotionTuning;

/// 살아 있는 플레이어의 달리기 게이지입니다. 쓰러졌거나 사망한 플레이어는 게이지가 없으므로 `Life::Alive`만 가집니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamina(u32);

impl Stamina {
    /// 가득 찬 게이지입니다. 플레이어가 입장할 때, 새 원정과 새 날이 시작될 때, 부활한 직후에 이 값이 됩니다.
    pub(crate) fn full(t: &MotionTuning) -> Stamina {
        Stamina(full_points(t))
    }

    /// 게이지의 점수입니다. `from_points`에 같은 점수를 넘기면 같은 게이지가 됩니다.
    pub fn points(self) -> u32 {
        self.0
    }

    /// `points`점의 게이지입니다. 가득 찬 값을 넘는 점수는 가득 찬 값으로 줄입니다. 서버의 게이지는 그 값을 넘지 않으므로, `points`가 서버가 낸 점수이면 같은 게이지입니다.
    pub fn from_points(points: u32, t: &MotionTuning) -> Stamina {
        Stamina(points.min(full_points(t)))
    }

    /// 달리는 Tick 하나의 비용을 낼 수 있는지 봅니다. 비용보다 적게 남은 점수로는 달리지 못하고, 그 점수는 다음에 찰 때까지 남습니다.
    /// 그래서 달리기 키를 짧게 떼었다가 다시 눌러도, 채운 양보다 많이 달리지 못합니다.
    pub(crate) fn can_spend(self, t: &MotionTuning) -> bool {
        self.0 >= refill_ticks(t)
    }

    /// 달리는 Tick 하나만큼 줄입니다. `can_spend`가 참일 때만 부릅니다.
    pub(crate) fn spend(&mut self, t: &MotionTuning) {
        self.0 = self.0.saturating_sub(refill_ticks(t));
    }

    /// 쉬는 Tick 하나만큼 채웁니다. 가득 찬 값을 넘지 않습니다.
    pub(crate) fn refill(&mut self, t: &MotionTuning) {
        self.0 = self.0.saturating_add(sprint_ticks(t)).min(full_points(t));
    }

    /// 가득 찬 값에 대한 백분율입니다. 가득 차면 100이고, 달리는 Tick 하나의 비용을 낼 수 없으면 0입니다.
    /// 비용에 모자란 점수는 백분율이 1이어도 0으로 보이게 하고, 비용을 낼 수 있는 점수는 백분율이 0이어도 1로 보이게 하므로,
    /// 이 값이 0보다 큰 것과 다음 Tick에 달릴 수 있는 것은 같은 뜻입니다. 클라이언트가 이 값 하나로 달리기 칸을 밝히기 때문입니다.
    /// 화면에 보이는 값만 이렇게 보이고, 게이지의 점수는 바뀌지 않습니다.
    pub fn percent(self, t: &MotionTuning) -> u8 {
        if !self.can_spend(t) {
            return 0;
        }
        let percent = u64::from(self.0) * 100 / u64::from(full_points(t));
        percent.clamp(1, 100) as u8
    }
}

/// 가득 찬 게이지로 달릴 수 있는 Tick 수입니다.
fn sprint_ticks(t: &MotionTuning) -> u32 {
    t.parts().sprint_ticks
}

/// 빈 게이지가 가득 차는 데 걸리는 Tick 수입니다.
fn refill_ticks(t: &MotionTuning) -> u32 {
    t.parts().refill_ticks
}

/// 두 Tick 수의 곱이 32비트 정수에 들어가는지는 `MotionTuning::new`가 검사합니다.
fn full_points(t: &MotionTuning) -> u32 {
    sprint_ticks(t) * refill_ticks(t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning::Tuning;

    #[test]
    fn the_points_of_a_gauge_make_the_same_gauge_and_no_gauge_is_fuller_than_full() {
        let t = Tuning::default().motion();
        for points in [0, 1, refill_ticks(&t) - 1, refill_ticks(&t), 12_345, 16_000] {
            let gauge = Stamina::from_points(points, &t);
            assert_eq!(gauge.points(), points);
            assert_eq!(gauge, Stamina(points));
        }
        assert_eq!(Stamina::full(&t).points(), 16_000);
        assert_eq!(Stamina::from_points(16_001, &t), Stamina::full(&t));
        assert_eq!(Stamina::from_points(u32::MAX, &t), Stamina::full(&t));
    }

    #[test]
    fn the_percentage_is_zero_below_one_sprint_tick_and_at_least_one_from_it() {
        let t = Tuning::default().motion();
        let cost = refill_ticks(&t);
        assert_eq!(cost, 200);
        assert_eq!(Stamina(0).percent(&t), 0);
        assert_eq!(
            Stamina(cost - 1).percent(&t),
            0,
            "199 points cannot pay a tick"
        );
        assert_eq!(
            Stamina(cost).percent(&t),
            1,
            "200 points pay exactly one tick"
        );
        assert_eq!(Stamina::full(&t).percent(&t), 100);
    }

    #[test]
    fn a_gauge_that_pays_a_tick_shows_at_least_one_percent_whatever_the_sprint_time() {
        // 가득 찬 값이 클수록 점수 하나가 가리키는 백분율이 작아집니다. 10초를 달릴 수 있으면 한 Tick의 비용(200점)은 가득 찬 값(40000점)의 0.5%입니다.
        let mut tuning = Tuning::default();
        tuning.sprint.sprint_secs = 10.0;
        let t = tuning.motion();
        let cost = refill_ticks(&t);
        assert_eq!(Stamina(cost).percent(&t), 1);
        assert_eq!(Stamina(cost - 1).percent(&t), 0);
    }
}
