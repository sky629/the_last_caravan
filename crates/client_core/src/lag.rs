//! 보내고 받는 메시지를 정한 시간만큼 늦추는 접속 방식입니다. 한 컴퓨터에서 왕복 150ms 같은 지연을 만들어서 예측을 시험하고 직접 해 보는 데 씁니다.
//!
//! 한 방향의 지연은 메시지마다 왕복의 절반을 가운데로 흔들림의 폭 안에서 고르게 흩어집니다. 흔들림은 씨앗에서 정해지는 의사 난수이므로, 같은 씨앗과 같은 순서의 메시지는 같은 지연을 냅니다.
//! WebSocket처럼 순서를 지키므로 늦춘 메시지도 보낸 순서대로 도착하고, 앞선 메시지보다 먼저 도착할 차례인 메시지는 앞선 메시지와 함께 도착합니다.
//! 그래서 흔들림이 Tick 간격보다 크면 서버에 입력이 한 Tick에 하나도 오지 않거나 둘이 옵니다.
//! 이 파일은 시계를 읽지 않습니다. 감싼 쪽이 `set_now`로 지금 시각을 알리므로, 웹에서도 같은 코드가 동작하고 시험은 가상의 시각을 넘깁니다.

use std::collections::VecDeque;

use caravan_protocol::{ClientEvent, ClientMsg, ClientTransport};

/// 왕복 시간의 상한(밀리초)입니다. 실행 옵션의 값(`Lag::parse`)에 적용됩니다.
/// 클라이언트는 확인받지 못한 입력을 1초 분량(`INPUT_WINDOW_SECS`)까지만 보내 두고 그 뒤로는 1초에 하나씩만 보내므로, 왕복이 1초에 가까워지면 예측과 관계없이 캐릭터가 멈칫합니다.
/// 모의 연결에서 걷는 동안 멈춘 프레임이 왕복 900ms에서는 없었고 950ms에서는 열 가운데 하나였습니다. 감싼 쪽이 시각을 프레임마다 알리면 한 방향마다 프레임 하나까지 더 늦으므로, 상한은 그보다 여유를 둔 값입니다.
pub const MAX_ROUND_TRIP_MS: u32 = 800;

/// 늦추는 정도입니다. 한 방향의 지연은 왕복의 절반을 가운데로 흔들림의 폭 안에 있습니다. 기본값은 지연이 없는 것입니다.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lag {
    round_trip_ms: u32,
    jitter_ms: u32,
}

impl Lag {
    /// 왕복 `round_trip_ms`이고 한 방향의 지연이 `jitter_ms`의 폭으로 흔들리는 지연입니다. 흔들림은 왕복보다 클 수 없으므로 왕복으로 줄입니다.
    pub fn new(round_trip_ms: u32, jitter_ms: u32) -> Lag {
        Lag {
            round_trip_ms,
            jitter_ms: jitter_ms.min(round_trip_ms),
        }
    }

    /// 실행 옵션의 값 `RTT`나 `RTT:JITTER`를 해석합니다. 두 값은 밀리초이고 십진수의 숫자뿐이어야 합니다.
    /// 왕복은 `MAX_ROUND_TRIP_MS` 이하, 흔들림은 왕복 이하여야 하고, 어긋난 값은 줄이지 않고 `None`으로 돌려줍니다.
    pub fn parse(text: &str) -> Option<Lag> {
        let (round_trip, jitter) = text.split_once(':').unwrap_or((text, "0"));
        let round_trip_ms = whole_millis(round_trip)?;
        let jitter_ms = whole_millis(jitter)?;
        (round_trip_ms <= MAX_ROUND_TRIP_MS && jitter_ms <= round_trip_ms).then_some(Lag {
            round_trip_ms,
            jitter_ms,
        })
    }

    pub fn round_trip_ms(self) -> u32 {
        self.round_trip_ms
    }

    pub fn jitter_ms(self) -> u32 {
        self.jitter_ms
    }

    /// `unit`(0 이상 1 이하)에 해당하는 한 방향의 지연(초)입니다.
    fn one_way_secs(self, unit: f64) -> f64 {
        f64::from(self.round_trip_ms) / 1000.0 / 2.0
            + f64::from(self.jitter_ms) / 1000.0 * (unit - 0.5)
    }
}

/// 숫자(0~9)만으로 이루어진 밀리초입니다. 부호, 공백, 소수점, 숫자가 아닌 글자는 받지 않습니다.
fn whole_millis(text: &str) -> Option<u32> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// 다른 접속 방식을 감싸서, 보내는 메시지와 받는 이벤트를 `Lag`만큼 늦춥니다.
pub struct Lagged<T: ClientTransport> {
    inner: T,
    lag: Lag,
    /// `set_now`가 알린 지금 시각(초)입니다.
    now: f64,
    /// 감싼 접속 방식에 넘길 메시지와 넘길 시각입니다. 시각이 늘어나는 순서입니다.
    outgoing: VecDeque<(f64, ClientMsg)>,
    /// 감싼 접속 방식에서 받은 이벤트와 내줄 시각입니다. 시각이 늘어나는 순서입니다.
    incoming: VecDeque<(f64, ClientEvent)>,
    /// 흔들림을 정하는 의사 난수(xorshift32)의 상태입니다. 0이면 수열이 0에 머물므로 0이 되지 않게 시작합니다.
    noise: u32,
}

impl<T: ClientTransport> Lagged<T> {
    pub fn new(inner: T, lag: Lag, seed: u32) -> Lagged<T> {
        Lagged {
            inner,
            lag,
            now: 0.0,
            outgoing: VecDeque::new(),
            incoming: VecDeque::new(),
            noise: seed.max(1),
        }
    }

    /// 지금 시각(초)을 알립니다. 넘길 시각이 된 메시지를 감싼 접속 방식에 넘기고, 감싼 접속 방식에 도착한 이벤트를 내줄 시각과 함께 받아 둡니다.
    /// 시각은 줄어들지 않아야 하고, 이벤트가 도착한 시각을 이 호출의 시각으로 보므로 프레임마다 부릅니다.
    pub fn set_now(&mut self, now_secs: f64) {
        self.now = now_secs;
        while self
            .outgoing
            .front()
            .is_some_and(|(due, _)| *due <= now_secs)
        {
            if let Some((_, msg)) = self.outgoing.pop_front() {
                self.inner.send(&msg);
            }
        }
        while let Some(event) = self.inner.poll() {
            let after = self.incoming.back().map(|(due, _)| *due);
            let due = self.due(after);
            self.incoming.push_back((due, event));
        }
    }

    /// 아직 넘기지 않은 메시지를 기다리지 않고 모두 감싼 접속 방식에 넘깁니다. 접속을 버리기 직전에 부르면, 방을 나간다는 메시지처럼 마지막에 보낸 메시지가 버려지지 않습니다.
    pub fn flush(&mut self) {
        for (_, msg) in self.outgoing.drain(..) {
            self.inner.send(&msg);
        }
    }

    /// 지금 보내거나 받은 메시지가 상대에게 닿는 시각입니다. 앞선 메시지(`after`)보다 이르지 않습니다.
    fn due(&mut self, after: Option<f64>) -> f64 {
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        let unit = f64::from(self.noise) / f64::from(u32::MAX);
        let due = self.now + self.lag.one_way_secs(unit);
        after.map_or(due, |after| due.max(after))
    }
}

impl<T: ClientTransport> ClientTransport for Lagged<T> {
    fn poll(&mut self) -> Option<ClientEvent> {
        if self
            .incoming
            .front()
            .is_some_and(|(due, _)| *due <= self.now)
        {
            return self.incoming.pop_front().map(|(_, event)| event);
        }
        None
    }

    fn send(&mut self, msg: &ClientMsg) {
        let after = self.outgoing.back().map(|(due, _)| *due);
        let due = self.due(after);
        self.outgoing.push_back((due, msg.clone()));
        self.set_now(self.now);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use caravan_protocol::{InputMsg, ServerMsg};

    use super::*;

    /// 시험이 정한 이벤트를 내주고, 받은 메시지를 모아 두는 접속 방식입니다.
    #[derive(Clone, Default)]
    struct Wire {
        arriving: Rc<RefCell<VecDeque<ClientEvent>>>,
        sent: Rc<RefCell<Vec<u32>>>,
    }

    impl ClientTransport for Wire {
        fn poll(&mut self) -> Option<ClientEvent> {
            self.arriving.borrow_mut().pop_front()
        }

        fn send(&mut self, msg: &ClientMsg) {
            if let ClientMsg::Input(input) = msg {
                self.sent.borrow_mut().push(input.seq);
            }
        }
    }

    fn input(seq: u32) -> ClientMsg {
        ClientMsg::Input(InputMsg {
            seq,
            ..InputMsg::default()
        })
    }

    /// 1ms마다 시각을 알리면서, `count`개의 입력을 50ms 간격으로 보냅니다. 감싼 접속 방식이 입력마다 받은 시각(ms)을 돌려줍니다.
    fn arrivals(lag: Lag, seed: u32, count: u32) -> Vec<(u32, u32)> {
        let wire = Wire::default();
        let mut lagged = Lagged::new(wire.clone(), lag, seed);
        let mut seen = 0;
        let mut arrived = Vec::new();
        for ms in 0..(count * 50 + 1000) {
            lagged.set_now(f64::from(ms) / 1000.0);
            if ms % 50 == 0 && ms / 50 < count {
                lagged.send(&input(ms / 50 + 1));
            }
            let sent = wire.sent.borrow();
            for seq in &sent[seen..] {
                arrived.push((*seq, ms));
            }
            seen = sent.len();
        }
        arrived
    }

    #[test]
    fn a_steady_lag_delays_every_message_by_half_the_round_trip() {
        let arrived = arrivals(Lag::new(150, 0), 7, 20);

        assert_eq!(arrived.len(), 20);
        for (seq, ms) in arrived {
            let delay = ms - (seq - 1) * 50;
            assert!((75..=76).contains(&delay), "input {seq} took {delay} ms");
        }
    }

    #[test]
    fn an_uneven_lag_keeps_the_order_and_spreads_each_way_over_the_jitter() {
        let arrived = arrivals(Lag::new(150, 50), 7, 200);

        let seqs: Vec<u32> = arrived.iter().map(|(seq, _)| *seq).collect();
        assert_eq!(
            seqs,
            (1..=200).collect::<Vec<_>>(),
            "in the order they were sent"
        );
        let delays: Vec<u32> = arrived
            .iter()
            .map(|(seq, ms)| ms - (seq - 1) * 50)
            .collect();
        assert!(
            delays.iter().all(|delay| (50..=101).contains(delay)),
            "{delays:?}"
        );
        let mean = delays.iter().sum::<u32>() as f64 / delays.len() as f64;
        assert!((70.0..=82.0).contains(&mean), "a mean of {mean} ms");
        // 서버 Tick이 입력을 보내는 때보다 25ms 늦게 돌면, 한 방향 50ms에서 100ms의 지연은 Tick 하나를 사이에 두고 갈립니다.
        let per_tick: Vec<usize> = (0..200)
            .map(|tick| {
                arrived
                    .iter()
                    .filter(|(_, ms)| (ms + 25) / 50 == tick)
                    .count()
            })
            .collect();
        assert!(
            per_tick.contains(&0) && per_tick.contains(&2),
            "{per_tick:?}"
        );
    }

    #[test]
    fn the_same_seed_gives_the_same_delays_and_another_seed_others() {
        let lag = Lag::new(150, 50);
        assert_eq!(arrivals(lag, 7, 50), arrivals(lag, 7, 50));
        assert_ne!(arrivals(lag, 7, 50), arrivals(lag, 8, 50));
    }

    #[test]
    fn a_round_trip_alone_or_with_a_jitter_in_milliseconds_is_read_as_a_lag() {
        assert_eq!(Lag::parse("150"), Some(Lag::new(150, 0)));
        assert_eq!(Lag::parse("150:50"), Some(Lag::new(150, 50)));
        assert_eq!(Lag::parse("0"), Some(Lag::new(0, 0)));
        assert_eq!(Lag::parse("0:0"), Some(Lag::new(0, 0)));
        assert_eq!(Lag::parse("080:040"), Some(Lag::new(80, 40)));
        let longest = MAX_ROUND_TRIP_MS.to_string();
        assert_eq!(
            Lag::parse(&format!("{longest}:{longest}")),
            Some(Lag::new(MAX_ROUND_TRIP_MS, MAX_ROUND_TRIP_MS))
        );
    }

    #[test]
    fn anything_else_is_not_a_lag() {
        let too_long = (MAX_ROUND_TRIP_MS + 1).to_string();
        for bad in [
            "",
            " ",
            ":",
            ":50",
            "150:",
            "150:50:10",
            " 150",
            "150 ",
            "150ms",
            "1.5",
            "-150",
            "+150",
            "1e2",
            "0x96",
            "１５０",
            "abc",
            "150:abc",
            "99999999999",
            "100:101",
            too_long.as_str(),
        ] {
            assert_eq!(Lag::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_lag_that_was_read_delays_like_the_one_made_from_its_numbers() {
        assert_eq!(
            arrivals(Lag::parse("150:50").unwrap(), 7, 50),
            arrivals(Lag::new(150, 50), 7, 50)
        );
    }

    #[test]
    fn flushing_hands_every_message_that_is_still_waiting_to_the_wrapped_transport_at_once() {
        let wire = Wire::default();
        let mut lagged = Lagged::new(wire.clone(), Lag::new(150, 0), 1);
        lagged.set_now(1.0);
        lagged.send(&input(1));
        lagged.send(&input(2));
        assert!(wire.sent.borrow().is_empty(), "both are still on the way");

        lagged.flush();

        assert_eq!(
            *wire.sent.borrow(),
            vec![1, 2],
            "in the order they were sent"
        );
        lagged.set_now(2.0);
        assert_eq!(wire.sent.borrow().len(), 2, "nothing is sent twice");
    }

    #[test]
    fn what_the_server_sends_is_delayed_too_and_comes_out_in_order() {
        let wire = Wire::default();
        let mut lagged = Lagged::new(wire.clone(), Lag::new(100, 0), 1);
        wire.arriving.borrow_mut().push_back(ClientEvent::Connected);
        wire.arriving
            .borrow_mut()
            .push_back(ClientEvent::Message(ServerMsg::SeatTakenOver));

        lagged.set_now(1.0);
        assert!(
            lagged.poll().is_none(),
            "nothing before half the round trip"
        );
        lagged.set_now(1.049);
        assert!(lagged.poll().is_none());
        lagged.set_now(1.05);
        assert!(matches!(lagged.poll(), Some(ClientEvent::Connected)));
        assert!(matches!(
            lagged.poll(),
            Some(ClientEvent::Message(ServerMsg::SeatTakenOver))
        ));
        assert!(lagged.poll().is_none());
    }
}
