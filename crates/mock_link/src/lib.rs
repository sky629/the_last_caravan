//! 모의 연결입니다. 실제 서버(`GameServer`)와 실제 클라이언트 코어(`Session`)를 소켓 없이 한 프로세스에서 잇고, 메시지를 `Lagged`로 늦춥니다.
//!
//! 시간은 가상입니다. 서버와 접속 방식은 1ms마다 진행하고, 클라이언트의 화면 프레임은 `Frames`가 정한 시각에 돕니다.
//! 첫 프레임의 시각(`Frames::phase_ms`)으로 클라이언트가 입력을 보내는 때와 서버 Tick 사이의 어긋남을 정하므로, 시험은 어긋남마다 같은 조건을 확인할 수 있습니다.
//! 실제 화면처럼 프레임의 시각은 정해진 때에서 조금씩 흔들리고(`Frames::jitter_ms`), 정한 때에 프레임 하나가 길어질 수 있습니다(`Frames::long`).
//! 프레임 하나는 Bevy 클라이언트의 한 프레임과 같은 순서입니다(`net::controls_then_playback`). 도착한 이벤트를 세션에 넘기고,
//! 앞 프레임에 그린 내 위치에서 조준한 조작으로 입력을 보내고, 재생 시각을 앞으로 보내고, 그릴 모습을 만듭니다.
//!
//! 기록하는 것은 첫 클라이언트(나)의 셋입니다. 프레임마다 화면에 그린 내 위치와 그때의 예측(`drawn`), 입력을 보낸 순간의 예측한 위치(`sent`),
//! 받은 스냅샷마다 서버의 내 상태(`received`)입니다. 다른 클라이언트는 방을 함께 쓰기 위해서만 있습니다.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use caravan_client_core::{Controls, JoinRequest, Lag, Lagged, Session};
use caravan_protocol::{
    ClientEvent, ClientMsg, ClientTransport, InputMsg, LoopbackClient, LoopbackConnector,
    PlayerName, RoomCode, ServerLimits, ServerMsg, Snapshot, WireInteraction, WireLife, WirePhase,
    loopback,
};
use caravan_rules::{Seed, Tuning, Vec2};
use caravan_server::{GameServer, PredictableRandom, RoomSeeds};

/// 프레임 하나에 화면에 그린 내 위치입니다.
#[derive(Clone, Copy, Debug)]
pub struct Drawn {
    pub at: f64,
    pub pos: Vec2,
    /// 그 프레임까지 보낸 입력을 모두 계산한 예측한 위치입니다. 모으고 있는 입력은 들어 있지 않습니다.
    pub predicted: Vec2,
}

/// 클라이언트가 입력 하나를 보낸 순간입니다.
#[derive(Clone, Copy, Debug)]
pub struct Sent {
    pub input: InputMsg,
    pub at: f64,
    /// 이 입력까지 모두 계산한 예측한 위치입니다.
    pub predicted: Vec2,
    /// 그때 클라이언트가 받은 가장 최근 스냅샷의 Tick입니다. 이 Tick 뒤에 서버에서 일어난 일은 예측에 들어 있지 않습니다.
    pub known_tick: u64,
}

/// 클라이언트가 받은 스냅샷에 실린 서버의 내 상태입니다.
#[derive(Clone, Copy, Debug)]
pub struct Received {
    pub tick: u64,
    pub at: f64,
    /// 서버가 처리한 마지막 입력의 순서 번호입니다.
    pub ack: u32,
    pub pos: Vec2,
    /// 서버만 아는 일의 종류를 견주는 값입니다. 이 값이 앞의 스냅샷과 다르면 그 Tick에 서버만 아는 일이 있었습니다.
    pub state: State,
}

/// 서버만 아는 일로 바뀌는 상태입니다. 생명 상태와 하는 일의 종류, 세계, 단계의 종류, 길을 막는 포탑과 상자의 수입니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    pub condition: Condition,
    pub expedition: u32,
    pub phase: u8,
    pub towers: usize,
    pub chests: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Condition {
    Free,
    Busy,
    Knocked,
    Downed,
    Dead,
}

/// 입력 하나를 예측과 서버에서 견준 결과입니다.
#[derive(Clone, Copy, Debug)]
pub struct Comparison {
    pub seq: u32,
    pub sent_at: f64,
    /// 서버가 이 입력을 처리한 Tick입니다.
    pub served_tick: u64,
    /// 예측한 위치와 서버의 위치의 거리(타일)입니다.
    pub gap: f32,
    /// 예측의 바탕이 된 스냅샷과 서버가 이 입력을 처리한 Tick 사이에 서버만 아는 일이 있었습니다. 이 입력의 예측은 서버와 다를 수 있습니다.
    pub disturbed: bool,
}

/// 화면 프레임이 도는 때입니다. 프레임은 초당 `fps`번 돌고, 첫 프레임은 서버가 켜진 뒤 `phase_ms`에 돕니다.
/// 프레임마다 시각이 정해진 때에서 앞뒤로 `jitter_ms` 안쪽만큼 흔들립니다. 흔들림은 `Setup::seed`에서 정해지는 의사 난수입니다.
/// `long`의 (시각, 길이)마다, 첫 스냅샷을 받은 뒤 그 시각(초)이 지나서 처음 돈 프레임의 다음 프레임이 그 길이(초)만큼 뒤에 돕니다. 그 뒤의 프레임은 다시 `fps`의 간격입니다.
#[derive(Clone, Debug, PartialEq)]
pub struct Frames {
    pub fps: f64,
    pub phase_ms: f64,
    pub jitter_ms: f64,
    pub long: Vec<(f64, f64)>,
}

impl Frames {
    pub fn new(fps: f64, phase_ms: f64, jitter_ms: f64) -> Frames {
        Frames {
            fps,
            phase_ms,
            jitter_ms,
            long: Vec::new(),
        }
    }
}

/// 서버와 클라이언트를 잇는 조건입니다.
#[derive(Clone, Debug)]
pub struct Setup {
    pub tuning: Tuning,
    pub limits: ServerLimits,
    pub lag: Lag,
    pub frames: Frames,
    /// 메시지의 지연과 프레임 시각의 흔들림을 정하는 씨앗입니다.
    pub seed: u32,
    /// 방에 들어가는 클라이언트의 수입니다. 첫 클라이언트가 나입니다.
    pub players: usize,
}

impl Setup {
    /// 기본 한도의 서버에 나 혼자 들어가는 조건입니다.
    pub fn new(tuning: Tuning, lag: Lag, frames: Frames, seed: u32) -> Setup {
        Setup {
            tuning,
            limits: ServerLimits::default(),
            lag,
            frames,
            seed,
            players: 1,
        }
    }
}

struct Client {
    link: Lagged<LoopbackClient>,
    session: Session,
    you: Option<u32>,
    /// 앞 프레임에 그린 내 위치입니다. 조준의 방향을 정합니다.
    drawn: Option<Vec2>,
}

/// 조작을 정하는 함수입니다. 클라이언트의 순서(0이 나), 내가 첫 스냅샷을 받은 뒤 지난 시간(초), 그 클라이언트의 세션을 받습니다.
pub type Script<'a> = &'a dyn Fn(usize, f64, &Session) -> Controls;

/// 다음 프레임이 도는 때를 정합니다.
struct Clock {
    frame_secs: f64,
    jitter_secs: f64,
    /// 다음 프레임이 흔들리기 전에 정해진 시각입니다.
    planned: f64,
    /// 다음 프레임의 시각입니다.
    next: f64,
    long: VecDeque<(f64, f64)>,
    /// 흔들림을 정하는 의사 난수(xorshift32)의 상태입니다. 0이 되지 않게 시작합니다.
    noise: u32,
}

impl Clock {
    fn new(frames: &Frames, seed: u32) -> Clock {
        let mut clock = Clock {
            frame_secs: 1.0 / frames.fps,
            jitter_secs: frames.jitter_ms / 1000.0,
            planned: frames.phase_ms / 1000.0,
            next: 0.0,
            long: frames.long.iter().copied().collect(),
            noise: seed.wrapping_mul(2_654_435_761).max(1),
        };
        clock.next = clock.shaken(0.0);
        clock
    }

    /// 프레임 하나가 `now`에 돌았고, 내가 첫 스냅샷을 받은 뒤 `elapsed`초가 지났습니다. 다음 프레임의 시각을 정합니다.
    fn after_frame(&mut self, now: f64, elapsed: Option<f64>) {
        let long = self
            .long
            .front()
            .is_some_and(|(at, _)| elapsed.is_some_and(|elapsed| elapsed >= *at));
        let gap = match long.then(|| self.long.pop_front()).flatten() {
            Some((_, secs)) => secs,
            None => self.frame_secs,
        };
        self.planned += gap;
        self.next = self.shaken(now);
    }

    /// 정해진 시각을 흔든 시각입니다. 앞의 프레임(`now`)보다 이르지 않습니다.
    fn shaken(&mut self, now: f64) -> f64 {
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        let unit = f64::from(self.noise) / f64::from(u32::MAX);
        (self.planned + self.jitter_secs * (2.0 * unit - 1.0)).max(now)
    }
}

pub struct Link {
    server: GameServer,
    _connector: LoopbackConnector,
    clients: Vec<Client>,
    start: Instant,
    /// 서버와 접속 방식이 진행한 시각(ms)입니다.
    ms: u64,
    /// 지금 가상 시각(초)입니다.
    now: f64,
    clock: Clock,
    last_frame: f64,
    /// 내가 첫 스냅샷을 받은 시각입니다. 조작의 시간은 여기서 셉니다.
    began: Option<f64>,
    newest_tick: u64,
    pub drawn: Vec<Drawn>,
    pub sent: Vec<Sent>,
    pub received: Vec<Received>,
}

impl Link {
    /// 서버를 `setup.tuning`과 `setup.limits`로 켜고, 클라이언트 `setup.players`명을 `setup.lag`만큼 늦춘 접속으로 같은 방에 들입니다.
    /// 나는 첫 스냅샷을 받을 때까지 진행합니다.
    pub fn join(setup: Setup) -> Link {
        let (transport, mut connector) = loopback();
        let start = Instant::now();
        let server = GameServer::new(
            Box::new(transport),
            setup.tuning,
            setup.limits,
            RoomSeeds::Fixed(Seed(1)),
            Box::new(PredictableRandom::new(1)),
            start,
        )
        .expect("the tuning is valid");
        let clients = (0..setup.players)
            .map(|index| {
                let request = JoinRequest {
                    name: PlayerName::parse(&format!("MOCK{index}")).expect("a valid name"),
                    room: Some(RoomCode::parse("mock").expect("a valid room code")),
                };
                Client {
                    link: Lagged::new(
                        connector.connect(),
                        setup.lag,
                        setup.seed.wrapping_add(index as u32 * 7919),
                    ),
                    session: Session::new(request, "mock".to_string(), None),
                    you: None,
                    drawn: None,
                }
            })
            .collect();
        let mut link = Link {
            server,
            _connector: connector,
            clients,
            start,
            ms: 0,
            now: 0.0,
            clock: Clock::new(&setup.frames, setup.seed),
            last_frame: 0.0,
            began: None,
            newest_tick: 0,
            drawn: Vec::new(),
            sent: Vec::new(),
            received: Vec::new(),
        };
        let idle = |_: usize, _: f64, _: &Session| Controls::default();
        while link.began.is_none() {
            link.advance(&idle);
            assert!(link.now < 10.0, "the client did not get into the room");
        }
        link
    }

    /// 내가 첫 스냅샷을 받은 뒤 지난 시간(초)입니다.
    pub fn elapsed(&self) -> f64 {
        self.now - self.began.unwrap_or(self.now)
    }

    /// 나의 세션입니다.
    pub fn session(&self) -> &Session {
        &self.clients[0].session
    }

    /// 첫 스냅샷을 받은 뒤 `secs`초가 될 때까지 `script`의 조작으로 진행합니다.
    pub fn run_until(&mut self, secs: f64, script: Script) {
        while self.elapsed() < secs {
            self.advance(script);
        }
    }

    /// 다음 일(서버의 1ms나 화면의 프레임) 하나까지 진행합니다.
    fn advance(&mut self, script: Script) {
        let next_ms = (self.ms + 1) as f64 / 1000.0;
        if self.clock.next < next_ms {
            self.now = self.clock.next;
            self.frame(script);
            let elapsed = self.began.map(|began| self.now - began);
            self.clock.after_frame(self.now, elapsed);
        } else {
            self.ms += 1;
            self.now = next_ms;
            for client in &mut self.clients {
                client.link.set_now(self.now);
            }
            self.server
                .pump(self.start + Duration::from_millis(self.ms));
            for client in &mut self.clients {
                client.link.set_now(self.now);
            }
        }
    }

    fn frame(&mut self, script: Script) {
        let dt = self.now - self.last_frame;
        self.last_frame = self.now;
        let elapsed = self.elapsed();
        for index in 0..self.clients.len() {
            self.clients[index].link.set_now(self.now);
            while let Some(event) = self.clients[index].link.poll() {
                if index == 0 {
                    self.note(&event);
                }
                let client = &mut self.clients[index];
                if let ClientEvent::Message(ServerMsg::Welcome(welcome)) = &event {
                    client.you = Some(welcome.you);
                }
                if let Some(reply) = client.session.on_event(event) {
                    client.link.send(&reply);
                }
            }
            let client = &mut self.clients[index];
            let controls = script(index, elapsed, &client.session);
            let sent = client.session.input_due(self.now, &controls, client.drawn);
            client.session.advance(dt);
            let me = client.you.and_then(|you| {
                client
                    .session
                    .frame()
                    .and_then(|frame| frame.player(you).map(|player| player.pos))
            });
            client.drawn = me;
            if index == 0 {
                let predicted = client.session.predicted_position();
                if let (Some(pos), Some(predicted)) = (me, predicted)
                    && self.began.is_some()
                {
                    self.drawn.push(Drawn {
                        at: self.now,
                        pos,
                        predicted,
                    });
                }
                if let (Some(ClientMsg::Input(input)), Some(predicted)) = (&sent, predicted) {
                    self.sent.push(Sent {
                        input: *input,
                        at: self.now,
                        predicted,
                        known_tick: self.newest_tick,
                    });
                }
            }
            if let Some(msg) = sent {
                client.link.send(&msg);
            }
        }
    }

    fn note(&mut self, event: &ClientEvent) {
        let ClientEvent::Message(ServerMsg::Snapshot(snapshot)) = event else {
            return;
        };
        let Some(you) = self.clients[0].you else {
            return;
        };
        let Some(me) = snapshot.players.iter().find(|player| player.id == you) else {
            return;
        };
        self.began.get_or_insert(self.now);
        self.newest_tick = self.newest_tick.max(snapshot.tick);
        self.received.push(Received {
            tick: snapshot.tick,
            at: self.now,
            ack: me.last_input_seq,
            pos: Vec2::new(me.pos.x, me.pos.y),
            state: State::of(snapshot, &me.life),
        });
    }

    /// 서버만 아는 일이 있었던 Tick입니다. 서버가 내 입력을 받지 못해서 직전의 입력을 다시 쓰거나(처리한 번호가 그대로) 입력 둘 이상을 한 Tick에 합친(번호가 둘 이상 뜀) Tick과,
    /// 하는 일이나 생명 상태나 세계나 단계나 길을 막는 것이 바뀐 Tick입니다. 클라이언트가 받은 스냅샷이 이어지는 곳만 봅니다.
    pub fn server_only_ticks(&self) -> Vec<u64> {
        self.received
            .windows(2)
            .filter(|pair| pair[1].tick == pair[0].tick + 1)
            .filter(|pair| pair[1].ack != pair[0].ack + 1 || pair[1].state != pair[0].state)
            .map(|pair| pair[1].tick)
            .collect()
    }

    /// 처리한 번호가 그대로인 Tick(다시 쓴 입력)과 둘 이상 뛴 Tick(합친 입력)의 수입니다.
    pub fn reuses_and_merges(&self) -> (usize, usize) {
        let pairs = self
            .received
            .windows(2)
            .filter(|pair| pair[1].tick == pair[0].tick + 1 && pair[0].ack > 0);
        pairs.fold((0, 0), |(reuses, merges), pair| {
            match pair[1].ack.wrapping_sub(pair[0].ack) {
                0 => (reuses + 1, merges),
                1 => (reuses, merges),
                _ => (reuses, merges + 1),
            }
        })
    }

    /// 서버가 따로 처리한 입력마다 예측과 서버를 견줍니다. 다른 입력과 합쳐져서 처리된 입력은 처리한 Tick의 위치가 그 입력만의 것이 아니므로 뺍니다.
    pub fn comparisons(&self) -> Vec<Comparison> {
        let events = self.server_only_ticks();
        self.sent
            .iter()
            .filter_map(|sent| {
                let seq = sent.input.seq;
                let index = self
                    .received
                    .iter()
                    .position(|received| received.ack >= seq)?;
                let served = &self.received[index];
                let exact =
                    served.ack == seq && index > 0 && self.received[index - 1].ack + 1 == seq;
                exact.then(|| Comparison {
                    seq,
                    sent_at: sent.at,
                    served_tick: served.tick,
                    gap: sent.predicted.distance(served.pos),
                    disturbed: events
                        .iter()
                        .any(|tick| *tick > sent.known_tick && *tick <= served.tick),
                })
            })
            .collect()
    }

    /// `from`초부터 `to`초까지(첫 스냅샷을 받은 뒤의 시간) 프레임마다 화면의 내 위치가 `direction`으로 움직인 속도(초당 타일)입니다.
    /// 프레임에 움직인 거리를 그 프레임의 시간으로 나누므로, 흔들린 프레임 시각 때문에 길거나 짧은 프레임의 걸음은 고르지 않은 것으로 세지 않습니다.
    pub fn frame_speeds(&self, from: f64, to: f64, direction: Vec2) -> Vec<f32> {
        let began = self.began.unwrap_or(0.0);
        let drawn: Vec<&Drawn> = self
            .drawn
            .iter()
            .filter(|drawn| (from..=to).contains(&(drawn.at - began)))
            .collect();
        drawn
            .windows(2)
            .map(|pair| {
                (pair[1].pos - pair[0].pos).dot(direction) / (pair[1].at - pair[0].at) as f32
            })
            .collect()
    }

    /// 첫 스냅샷을 받은 뒤의 시간입니다.
    pub fn since_began(&self, at: f64) -> f64 {
        at - self.began.unwrap_or(0.0)
    }
}

impl State {
    fn of(snapshot: &Snapshot, life: &WireLife) -> State {
        let condition = match life {
            WireLife::Alive {
                interaction: None, ..
            } => Condition::Free,
            WireLife::Alive {
                interaction: Some(WireInteraction::Knocked { .. }),
                ..
            } => Condition::Knocked,
            WireLife::Alive { .. } => Condition::Busy,
            WireLife::Downed { .. } => Condition::Downed,
            WireLife::Dead => Condition::Dead,
        };
        let phase = match snapshot.phase {
            WirePhase::Camp { .. } => 0,
            WirePhase::Day { .. } => 1,
            WirePhase::Night { .. } => 2,
            WirePhase::Dawn { .. } => 3,
            WirePhase::Debrief { .. } => 4,
        };
        State {
            condition,
            expedition: snapshot.expedition,
            phase,
            towers: snapshot.towers.len(),
            chests: snapshot.chests.len(),
        }
    }
}
