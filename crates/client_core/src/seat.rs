//! 플레이어가 앉은 자리입니다. 자리마다 색이 하나이고, 같은 플레이어는 모든 화면(캐릭터, HP 막대, 야영지의 준비 목록)에서 같은 색입니다.
//! 이 파일은 어느 자리인지만 정하고, 실제 색은 Bevy 쪽이 정합니다.
//!
//! 자리는 플레이어 번호에서 정하므로, 모든 클라이언트가 같은 플레이어에게 같은 자리를 줍니다.
//! 플레이어 번호는 1부터 차례로 붙고 나간 사람의 번호를 다시 쓰지 않습니다. 그래서 처음 들어온 네 사람은 서로 다른 자리이지만,
//! 누가 나간 뒤에 새로 들어와서 번호가 5 이상이 되면 이미 방에 있는 사람과 같은 자리(같은 색)가 될 수 있습니다.

/// 색이 다른 자리의 수입니다. 방의 기본 정원과 같습니다.
pub const SEAT_COUNT: usize = 4;

/// 플레이어 한 사람의 자리입니다. 값은 `0`에서 `SEAT_COUNT - 1`까지입니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Seat(u8);

impl Seat {
    /// 플레이어 번호의 자리입니다.
    pub fn of(player: u32) -> Seat {
        Seat((player.wrapping_sub(1) % SEAT_COUNT as u32) as u8)
    }

    /// 색의 표에서 이 자리의 칸입니다.
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_four_players_sit_in_four_different_seats_in_the_order_they_came() {
        let seats: Vec<usize> = (1..=4).map(|id| Seat::of(id).index()).collect();
        assert_eq!(seats, [0, 1, 2, 3]);
    }

    #[test]
    fn the_same_player_always_has_the_same_seat() {
        for id in [1, 2, 3, 4, 5, 9, 1000] {
            assert_eq!(Seat::of(id), Seat::of(id), "player {id}");
        }
    }

    #[test]
    fn a_seat_is_always_one_of_the_colours_even_for_a_late_or_a_zero_player_number() {
        for id in [0, 5, 6, 8, 9, 1_000_001, u32::MAX] {
            assert!(Seat::of(id).index() < SEAT_COUNT, "player {id}");
        }
        assert_eq!(Seat::of(5), Seat::of(1), "the numbering wraps after four");
    }
}
