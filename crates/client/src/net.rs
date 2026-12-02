//! 접속 방식, 저장소, 클립보드를 Bevy와 연결합니다. 무엇을 할지는 `Flow`가 `Command`로 정하고, 이 파일은 실행만 합니다.
//! 프레임마다 접속 방식의 이벤트를 모두 `Flow`에 넘기고, 입력을 서버 Tick마다 하나씩 보내고,
//! 재생 시각을 앞으로 보내서 화면에 그릴 `Frame`을 만듭니다.

use std::collections::VecDeque;

use bevy::clipboard::Clipboard;
use bevy::ecs::schedule::ScheduleConfigs;
use bevy::ecs::system::ScheduleSystem;
use bevy::prelude::*;
use caravan_client_core::{Command, Flow, Frame, Joined, Lag, Lagged, Lang, RoomKey, Session};
use caravan_protocol::{ClientEvent, ClientMsg, ClientTransport, Disconnect, ServerMsg, WirePhase};
use caravan_ws_client::WsClient;

use crate::config;
use crate::input::{HeldControls, enter_pressed};
use crate::storage::Store;

/// 지연의 흔들림을 정하는 씨앗입니다. 값이 정해져 있으므로 같은 지연과 같은 순서의 메시지는 같은 흔들림을 냅니다.
const LAG_SEED: u32 = 1;

/// `Box<dyn ClientTransport>`를 `Lagged`가 감쌀 수 있게 하는 타입입니다. 이 크레이트는 다른 크레이트의 트레이트를 `Box`에 구현할 수 없으므로 타입을 하나 둡니다.
struct Boxed(Box<dyn ClientTransport>);

impl ClientTransport for Boxed {
    fn poll(&mut self) -> Option<ClientEvent> {
        self.0.poll()
    }

    fn send(&mut self, msg: &ClientMsg) {
        self.0.send(msg);
    }
}

/// 접속 방식입니다. 웹의 WebSocket은 다른 스레드로 옮길 수 없으므로 non-send 리소스로 보관합니다.
/// Bevy는 non-send 리소스를 사용하는 시스템을 항상 메인 스레드에서 실행합니다. 접속이 없으면 `transport`가 없습니다.
pub struct Net {
    /// 열린 접속은 언제나 `Lagged`가 감쌉니다. 지연 옵션이 없으면 `lag`가 0이어서 메시지와 이벤트가 늦지 않습니다.
    /// `Lagged`는 시계를 읽지 않으므로, 프레임마다 `pump_network`가 지금 시각을 알립니다.
    transport: Option<Lagged<Boxed>>,
    /// 접속을 열 때 `transport`에 주는 지연입니다. 지연 옵션이 없으면 0입니다.
    lag: Lag,
    debug_net: bool,
    /// 기억하는 것을 남기는 곳입니다. 앱은 기기의 저장소(`storage::Device`)를, 시험은 메모리의 저장소(`testing::MemoryStore`)를 가집니다.
    store: Box<dyn Store>,
}

impl Net {
    /// 새로 열린 접속을 `lag`만큼 늦추도록 감싸서 보관합니다. 이미 있던 접속은 버려집니다.
    fn attach(&mut self, transport: Box<dyn ClientTransport>) {
        self.transport = Some(Lagged::new(Boxed(transport), self.lag, LAG_SEED));
    }
}

#[cfg(test)]
impl Net {
    /// 시험이 만드는 `Net`입니다. 지연은 없습니다. 저장소는 언제나 메모리의 저장소이므로, 시험은 이 컴퓨터의 설정 폴더에 닿지 않습니다.
    pub(crate) fn in_memory(
        transport: Option<Box<dyn ClientTransport>>,
        store: &crate::testing::MemoryStore,
    ) -> Net {
        let mut net = Net {
            transport: None,
            lag: Lag::default(),
            debug_net: false,
            store: Box::new(store.clone()),
        };
        if let Some(transport) = transport {
            net.attach(transport);
        }
        net
    }
}

/// 화면 흐름입니다. `Flow`는 Bevy를 모르는 크레이트의 타입이므로 리소스로 쓰려면 감쌉니다.
#[derive(Resource)]
pub struct ClientFlow(pub Flow);

impl ClientFlow {
    /// 방에 들어갔을 때의 상태입니다. 시작 화면이거나 아직 입장하는 중이면 없습니다.
    pub fn joined(&self) -> Option<&Joined> {
        self.0.session().and_then(Session::joined)
    }
}

/// 이번 프레임에 화면에 그릴 방의 모습입니다. 입장하기 전과 첫 스냅샷을 받기 전에는 없습니다.
#[derive(Resource, Default)]
pub struct CurrentFrame(pub Option<Frame>);

/// 링크나 방 코드를 마지막으로 복사한 시각(초)입니다. 복사한 직후 잠시 동안 야영지의 안내가 복사했다는 알림으로 바뀝니다.
#[derive(Resource, Default)]
pub struct InviteFlash {
    copied_at: Option<f64>,
}

impl InviteFlash {
    pub fn copied(&self, now: f64) -> bool {
        self.copied_at
            .is_some_and(|at| now - at < config::INVITE_FLASH_SECS)
    }
}

/// 앱이 시작할 때 `Flow`가 돌려준 일입니다. 첫 프레임에 실행합니다.
#[derive(Resource)]
pub struct StartupCommands(Vec<Command>);

/// 리소스를 넣습니다. 시스템은 `main.rs`의 프레임 순서에 있습니다. `lag`가 있으면 열리는 접속의 메시지를 그만큼 늦추고, 시작할 때 로그 한 줄로 알립니다.
pub fn install(
    app: &mut App,
    flow: Flow,
    first: Vec<Command>,
    debug_net: bool,
    lag: Option<Lag>,
    store: Box<dyn Store>,
) {
    if let Some(lag) = lag {
        info!(
            "lag on: round trip {} ms, jitter {} ms",
            lag.round_trip_ms(),
            lag.jitter_ms()
        );
    }
    app.insert_resource(ClientFlow(flow))
        .insert_resource(StartupCommands(first))
        .init_resource::<CurrentFrame>()
        .init_resource::<InviteFlash>()
        .insert_non_send(Net {
            transport: None,
            lag: lag.unwrap_or_default(),
            debug_net,
            store,
        });
}

/// `Flow`가 돌려준 일을 순서대로 실행합니다. `Command`를 실행하는 곳은 이 함수 하나입니다.
/// 접속을 열지 못하면 `Flow`에 끊김을 알리고, `Flow`가 돌려준 일도 이어서 실행합니다. 클립보드에 복사했으면 참을 돌려줍니다.
pub fn run_commands(
    commands: Vec<Command>,
    flow: &mut Flow,
    net: &mut Net,
    clipboard: &mut Clipboard,
) -> bool {
    let mut copied = false;
    let mut queue: VecDeque<Command> = commands.into();
    while let Some(command) = queue.pop_front() {
        match command {
            Command::Connect { server } => {
                info!("connecting to {server}");
                match WsClient::connect(&server) {
                    Ok(client) => net.attach(Box::new(client)),
                    Err(reason) => queue.extend(flow.on_event(ClientEvent::Disconnected {
                        reason: Disconnect::Transport(reason),
                    })),
                }
            }
            Command::Send(msg) => {
                if let Some(transport) = &mut net.transport {
                    if net.debug_net {
                        info!("net -> {msg:?}");
                    }
                    transport.send(&msg);
                }
            }
            // 접속을 버리면 닫힙니다. 늦추는 중인 메시지(방을 나간다는 메시지)는 닫기 전에 보냅니다.
            Command::Disconnect => {
                if let Some(mut transport) = net.transport.take() {
                    transport.flush();
                }
            }
            Command::Save(text) => net.store.save(&text),
            Command::Copy(text) => match clipboard.set_text(text) {
                Ok(()) => copied = true,
                Err(err) => warn!("cannot copy to the clipboard: {err}"),
            },
        }
    }
    copied
}

/// 한 프레임의 앞부분입니다. 키를 먼저 읽고 그다음에 네트워크 이벤트를 처리합니다.
/// 키를 누른 순간에 화면에 떠 있던 쪽이 그 키를 받아야 하기 때문입니다. 순서가 반대이면 접속이 끊겨서 시작 화면이 나타난 프레임에,
/// 방에서 누른 키(이동 키 등)가 방금 나타난 시작 화면의 칸에 글자로 들어갑니다.
#[cfg(not(target_arch = "wasm32"))]
pub fn keys_then_network() -> ScheduleConfigs<ScheduleSystem> {
    (crate::start::read_form_keys, pump_network).chain()
}

/// 웹은 이름 칸의 키를 숨은 입력 칸(`web_ime`)에서도 받으므로, 캔버스의 키 다음에 입력 칸의 키를 폼에 줍니다.
#[cfg(target_arch = "wasm32")]
pub fn keys_then_network() -> ScheduleConfigs<ScheduleSystem> {
    (
        crate::start::read_form_keys,
        crate::web_ime::deliver,
        pump_network,
    )
        .chain()
}

/// 첫 프레임에 시작 일을 실행하고, 접속 방식에 도착한 이벤트를 모두 `Flow`에 넘깁니다.
/// 이벤트를 읽기 전에 접속에 지금 시각을 알립니다. 늦추는 중인 메시지가 이 프레임에 나가고, 지연이 지난 이벤트가 도착합니다.
pub fn pump_network(
    time: Res<Time<Real>>,
    mut net: NonSendMut<Net>,
    mut flow: ResMut<ClientFlow>,
    mut clipboard: ResMut<Clipboard>,
    mut startup: ResMut<StartupCommands>,
) {
    let first = std::mem::take(&mut startup.0);
    run_commands(first, &mut flow.0, &mut net, &mut clipboard);
    if let Some(transport) = &mut net.transport {
        transport.set_now(time.elapsed_secs_f64());
    }
    while let Some(event) = net
        .transport
        .as_mut()
        .and_then(|transport| transport.poll())
    {
        if net.debug_net {
            info!("net <- {}", describe(&event));
        }
        let is_snapshot = matches!(event, ClientEvent::Message(ServerMsg::Snapshot(_)));
        let commands = flow.0.on_event(event);
        run_commands(commands, &mut flow.0, &mut net, &mut clipboard);
        // 스냅샷은 초당 20개이므로 상태가 바뀔 수 있는 이벤트만 기록합니다.
        if !is_snapshot && let Some(session) = flow.0.session() {
            info!("{}", Lang::En.say(&session.status()));
        }
    }
}

/// 방 안의 조작을 읽고 입력을 보낸 뒤에, 재생 시각을 앞으로 보내고 그릴 모습을 만듭니다. 그래서 이 프레임에 누른 키가 이 프레임에 그리는 내 캐릭터를 움직이고,
/// 화면의 내 위치가 이 프레임의 시간만큼 움직입니다. 조준에 쓰는 카메라와 내 위치는 앞 프레임에 그린 것이므로, 커서를 둔 사람이 본 화면과 같습니다.
pub fn controls_then_playback() -> ScheduleConfigs<ScheduleSystem> {
    (
        crate::input::read_controls.run_if(crate::start::in_room),
        read_room_keys.run_if(crate::start::playing),
        send_input,
        advance_playback,
    )
        .chain()
}

/// 재생 시각을 프레임 시간만큼 앞으로 보내고, 그릴 모습을 만듭니다.
pub fn advance_playback(
    time: Res<Time<Real>>,
    mut flow: ResMut<ClientFlow>,
    mut frame: ResMut<CurrentFrame>,
) {
    if let Some(session) = flow.0.session_mut() {
        session.advance(time.delta_secs_f64());
    }
    frame.0 = flow.0.session().and_then(Session::frame);
}

/// 방 안의 키입니다. Esc는 나가기 확인 창을 열고 닫고, 창이 떠 있을 때의 Enter는 시작 화면으로 돌아갑니다(입장하는 중의 Esc는 확인 없이 돌아갑니다).
/// 창이 떠 있는 프레임의 Enter는 창의 것이므로 `read_controls`가 읽은 결과 화면의 확인에서 지웁니다(`Flow::on_room_frame`). 이 시스템은 `read_controls`와 `send_input` 사이에 있습니다.
/// 야영지에서 C는 링크나 방 코드를 복사합니다. L은 화면의 언어를 바꾸고 기억하며, H는 조작법 창을 열고 닫습니다. 서버가 쓰지 않는 키이므로 게임은 그대로 진행됩니다.
/// F9는 내 캐릭터의 예측을 끄고 켜는 개발용 키입니다. 예측이 있는 화면과 없는 화면을 견주는 데 쓰고, 켜졌는지는 로그에 한 줄로 남깁니다.
pub fn read_room_keys(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Real>>,
    frame: Res<CurrentFrame>,
    mut net: NonSendMut<Net>,
    mut flow: ResMut<ClientFlow>,
    mut flash: ResMut<InviteFlash>,
    mut clipboard: ResMut<Clipboard>,
    mut controls: ResMut<HeldControls>,
) {
    let commands = flow.0.on_room_frame(room_key(&keys), &mut controls.0);
    run_commands(commands, &mut flow.0, &mut net, &mut clipboard);
    if keys.just_pressed(KeyCode::KeyL) {
        let commands = flow.0.switch_lang();
        run_commands(commands, &mut flow.0, &mut net, &mut clipboard);
    }
    if keys.just_pressed(KeyCode::KeyH) {
        flow.0.toggle_help();
    }
    if keys.just_pressed(KeyCode::F9)
        && let Some(on) = flow.0.session_mut().and_then(Session::toggle_prediction)
    {
        info!(
            "prediction of my character {}",
            if on { "on" } else { "off" }
        );
    }
    if invite_requested(&keys, frame.0.as_ref())
        && let Some(command) = flow.0.copy_invite()
        && run_commands(vec![command], &mut flow.0, &mut net, &mut clipboard)
    {
        flash.copied_at = Some(time.elapsed_secs_f64());
    }
}

/// 이번 프레임에 누르기 시작한 Esc나 Enter입니다. 숫자 패드의 Enter도 Enter입니다. 둘을 함께 눌렀으면 Esc만 읽습니다.
fn room_key(keys: &ButtonInput<KeyCode>) -> Option<RoomKey> {
    if keys.just_pressed(KeyCode::Escape) {
        Some(RoomKey::Escape)
    } else if enter_pressed(keys) {
        Some(RoomKey::Enter)
    } else {
        None
    }
}

/// C를 눌렀고 야영지의 모습이 그려지고 있으면 참입니다. 안내가 야영지에만 보이므로 다른 때의 C는 무시합니다.
fn invite_requested(keys: &ButtonInput<KeyCode>, frame: Option<&Frame>) -> bool {
    keys.just_pressed(KeyCode::KeyC)
        && frame.is_some_and(|frame| matches!(frame.phase, WirePhase::Camp { .. }))
}

/// 입력을 보낼 때가 되었으면 지금의 조작을 서버에 보냅니다.
pub fn send_input(
    mut net: NonSendMut<Net>,
    time: Res<Time<Real>>,
    controls: Res<HeldControls>,
    frame: Res<CurrentFrame>,
    mut flow: ResMut<ClientFlow>,
) {
    let Some(you) = flow.joined().map(|joined| joined.welcome.you) else {
        return;
    };
    let me = frame
        .0
        .as_ref()
        .and_then(|frame| frame.player(you))
        .map(|player| player.pos);
    let Some(session) = flow.0.session_mut() else {
        return;
    };
    let debug_net = net.debug_net;
    if let Some(input) = session.input_due(time.elapsed_secs_f64(), &controls.0, me)
        && let Some(transport) = &mut net.transport
    {
        if debug_net {
            info!("net -> {input:?}");
        }
        transport.send(&input);
    }
}

/// 스냅샷은 몬스터가 수백 마리일 수 있으므로 요약해서 출력합니다.
fn describe(event: &ClientEvent) -> String {
    match event {
        ClientEvent::Message(ServerMsg::Snapshot(snapshot)) => format!(
            "Snapshot {{ tick: {}, players: {}, monsters: {}, projectiles: {} }}",
            snapshot.tick,
            snapshot.players.len(),
            snapshot.monsters.len(),
            snapshot.projectiles.len()
        ),
        other => format!("{other:?}"),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;
    use crate::testing::{MemoryStore, empty_frame};
    use caravan_client_core::{LaunchOptions, Memory};
    use caravan_protocol::{ClientMsg, PROTOCOL_VERSION};

    /// 보낸 메시지를 모아 두는 접속 방식입니다.
    struct Recorder(Rc<RefCell<Vec<ClientMsg>>>);

    impl ClientTransport for Recorder {
        fn poll(&mut self) -> Option<ClientEvent> {
            None
        }

        fn send(&mut self, msg: &ClientMsg) {
            self.0.borrow_mut().push(msg.clone());
        }
    }

    fn start_screen() -> Flow {
        let launch = LaunchOptions::from_values(None, None, None, false, None);
        Flow::new(launch, Memory::default(), None, Lang::En).0
    }

    /// 처음 `poll`할 때 접속이 끊겼다고 알리는 접속 방식입니다.
    struct DropsOnce(bool);

    impl ClientTransport for DropsOnce {
        fn poll(&mut self) -> Option<ClientEvent> {
            if self.0 {
                return None;
            }
            self.0 = true;
            Some(ClientEvent::Disconnected {
                reason: Disconnect::Closed,
            })
        }

        fn send(&mut self, _msg: &ClientMsg) {}
    }

    #[test]
    fn a_key_pressed_in_the_frame_the_start_screen_appears_is_not_typed_into_it() {
        use bevy::input::ButtonState;
        use bevy::input::keyboard::{Key, KeyboardInput};
        use bevy::window::WindowEvent;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_message::<WindowEvent>()
            .insert_resource(crate::testing::joined_flow())
            .insert_resource(StartupCommands(Vec::new()))
            .insert_resource(Clipboard::default())
            .insert_non_send(Net::in_memory(
                Some(Box::new(DropsOnce(false))),
                &MemoryStore::default(),
            ))
            .add_systems(Update, keys_then_network());
        // 방에 있을 때 이동 키를 눌렀고, 같은 프레임에 접속이 끊겼습니다.
        app.world_mut()
            .write_message(WindowEvent::KeyboardInput(KeyboardInput {
                key_code: KeyCode::KeyD,
                logical_key: Key::Character("d".into()),
                state: ButtonState::Pressed,
                text: Some("d".into()),
                repeat: false,
                window: Entity::PLACEHOLDER,
            }));

        app.update();

        let flow = &app.world().resource::<ClientFlow>().0;
        let form = flow
            .form()
            .expect("the connection is gone, so the start screen is back");
        assert_eq!(
            (form.name.text(), form.room.text()),
            ("KANG", "test"),
            "the key was pressed in the room"
        );
    }

    /// 내 플레이어가 실린 스냅샷을 받은 방입니다.
    fn flow_with_my_snapshot() -> ClientFlow {
        use caravan_rules::{PlayerInputs, Seed, Sim, Tuning};

        let mut flow = crate::testing::joined_flow();
        let mut sim = Sim::new(Tuning::default(), Seed(1));
        sim.add_player().expect("the room has space");
        sim.step(&PlayerInputs::new());
        let mut snapshot = caravan_protocol::Snapshot::from_sim(&sim);
        snapshot.players[0].id = crate::testing::YOU;
        flow.0
            .on_event(ClientEvent::Message(ServerMsg::Snapshot(Box::new(
                snapshot,
            ))));
        flow
    }

    fn my_drawn_position(app: &App) -> caravan_rules::Vec2 {
        app.world()
            .resource::<CurrentFrame>()
            .0
            .as_ref()
            .and_then(|frame| frame.player(crate::testing::YOU))
            .expect("my player is drawn")
            .pos
    }

    /// 이 프레임에 누른 이동 키가 이 프레임에 그리는 내 캐릭터를 움직입니다. 그릴 모습을 입력을 보내기 전에 만들면 한 프레임 늦게 움직입니다.
    #[test]
    fn a_move_key_pressed_in_a_frame_moves_my_character_in_the_picture_of_that_frame() {
        use bevy::time::TimeUpdateStrategy;
        use bevy::window::PrimaryWindow;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<CurrentFrame>()
            .init_resource::<InviteFlash>()
            .init_resource::<HeldControls>()
            .insert_resource(flow_with_my_snapshot())
            .insert_resource(Clipboard::default())
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(16),
            ))
            .insert_non_send(Net::in_memory(None, &MemoryStore::default()))
            .add_systems(Update, controls_then_playback());
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.world_mut().spawn(Camera2d);
        app.update();
        app.update();
        let standing = my_drawn_position(&app);

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyD);
        app.update();

        assert!(
            app.world().resource::<HeldControls>().0.right,
            "the key was read"
        );
        assert_ne!(
            my_drawn_position(&app),
            standing,
            "my character moved in the frame the key went down"
        );
    }

    #[test]
    fn what_the_flow_sends_goes_out_on_the_open_connection_and_leaving_closes_it() {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let mut net = Net::in_memory(
            Some(Box::new(Recorder(sent.clone()))),
            &MemoryStore::default(),
        );
        let mut flow = start_screen();
        let mut clipboard = Clipboard::default();
        let join = ClientMsg::Join {
            version: PROTOCOL_VERSION,
            room: None,
            name: "KANG".to_string(),
            token: None,
        };

        run_commands(
            vec![Command::Send(join.clone())],
            &mut flow,
            &mut net,
            &mut clipboard,
        );
        assert_eq!(*sent.borrow(), vec![join]);
        assert!(net.transport.is_some(), "sending keeps the connection");

        run_commands(
            vec![Command::Disconnect],
            &mut flow,
            &mut net,
            &mut clipboard,
        );
        assert!(net.transport.is_none(), "leaving closes the connection");
    }

    #[test]
    fn a_message_with_no_open_connection_is_dropped_without_an_error() {
        let mut net = Net::in_memory(None, &MemoryStore::default());
        let join = ClientMsg::Join {
            version: PROTOCOL_VERSION,
            room: None,
            name: "KANG".to_string(),
            token: None,
        };
        run_commands(
            vec![Command::Send(join)],
            &mut start_screen(),
            &mut net,
            &mut Clipboard::default(),
        );
        assert!(net.transport.is_none());
    }

    /// 보낸 메시지를 모으고, 시험이 넣은 이벤트를 내주는 접속 방식입니다. 복사본은 같은 기록을 함께 씁니다.
    #[derive(Clone, Default)]
    struct Wire {
        sent: Rc<RefCell<Vec<ClientMsg>>>,
        arriving: Rc<RefCell<VecDeque<ClientEvent>>>,
    }

    impl ClientTransport for Wire {
        fn poll(&mut self) -> Option<ClientEvent> {
            self.arriving.borrow_mut().pop_front()
        }

        fn send(&mut self, msg: &ClientMsg) {
            self.sent.borrow_mut().push(msg.clone());
        }
    }

    fn join() -> ClientMsg {
        ClientMsg::Join {
            version: PROTOCOL_VERSION,
            room: None,
            name: "KANG".to_string(),
            token: None,
        }
    }

    /// `lag`로 열린 접속이 `wire`인 `Net`입니다.
    fn net_with(lag: Option<Lag>, wire: &Wire) -> Net {
        let mut app = App::new();
        install(
            &mut app,
            start_screen(),
            Vec::new(),
            false,
            lag,
            Box::new(MemoryStore::default()),
        );
        let mut net = app
            .world_mut()
            .remove_non_send::<Net>()
            .expect("install put a Net");
        net.attach(Box::new(wire.clone()));
        net
    }

    /// 프레임이 시작되어 접속에 지금 시각을 알린 것으로 합니다.
    fn frame_at(net: &mut Net, now: f64) {
        net.transport
            .as_mut()
            .expect("the connection is open")
            .set_now(now);
    }

    #[test]
    fn without_the_lag_option_what_the_flow_sends_goes_out_in_the_same_frame() {
        let wire = Wire::default();
        let mut net = net_with(None, &wire);
        frame_at(&mut net, 5.0);

        run_commands(
            vec![Command::Send(join())],
            &mut start_screen(),
            &mut net,
            &mut Clipboard::default(),
        );

        assert_eq!(*wire.sent.borrow(), vec![join()]);
    }

    #[test]
    fn with_the_lag_option_what_the_flow_sends_goes_out_after_half_the_round_trip() {
        let wire = Wire::default();
        let mut net = net_with(Some(Lag::new(150, 0)), &wire);
        frame_at(&mut net, 5.0);

        run_commands(
            vec![Command::Send(join())],
            &mut start_screen(),
            &mut net,
            &mut Clipboard::default(),
        );
        assert!(wire.sent.borrow().is_empty(), "still on its way");

        frame_at(&mut net, 5.07);
        assert!(wire.sent.borrow().is_empty(), "shorter than 75 ms");
        frame_at(&mut net, 5.08);
        assert_eq!(*wire.sent.borrow(), vec![join()]);
    }

    #[test]
    fn leaving_with_the_lag_option_still_tells_the_server_before_the_connection_closes() {
        let wire = Wire::default();
        let mut net = net_with(Some(Lag::new(150, 0)), &wire);
        frame_at(&mut net, 5.0);

        run_commands(
            vec![Command::Send(ClientMsg::Leave), Command::Disconnect],
            &mut start_screen(),
            &mut net,
            &mut Clipboard::default(),
        );

        assert!(net.transport.is_none(), "leaving closes the connection");
        assert_eq!(*wire.sent.borrow(), vec![ClientMsg::Leave]);
    }

    /// 방에 있는 화면 흐름이 접속이 끊겼다는 이벤트를 받는 프레임을 10ms씩 진행해서, 시작 화면으로 돌아오는 프레임의 번호(1부터)를 돌려줍니다.
    fn frames_until_the_start_screen_is_back(lag: Option<Lag>) -> u32 {
        use bevy::time::TimeUpdateStrategy;

        let wire = Wire::default();
        wire.arriving
            .borrow_mut()
            .push_back(ClientEvent::Disconnected {
                reason: Disconnect::Closed,
            });
        let net = net_with(lag, &wire);
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(crate::testing::joined_flow())
            .insert_resource(StartupCommands(Vec::new()))
            .insert_resource(Clipboard::default())
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(10),
            ))
            .insert_non_send(net)
            .add_systems(Update, pump_network);
        for frame in 1..=100 {
            app.update();
            if app.world().resource::<ClientFlow>().0.form().is_some() {
                return frame;
            }
        }
        panic!("the start screen never came back");
    }

    #[test]
    fn without_the_lag_option_an_event_reaches_the_flow_in_the_frame_it_is_read() {
        assert_eq!(frames_until_the_start_screen_is_back(None), 1);
    }

    #[test]
    fn with_the_lag_option_an_event_reaches_the_flow_after_half_the_round_trip_of_frames() {
        // 첫 프레임의 시각은 0이고 프레임마다 10ms씩 늘어나므로, 75ms는 아홉째 프레임(80ms)에 지납니다.
        assert_eq!(
            frames_until_the_start_screen_is_back(Some(Lag::new(150, 0))),
            9
        );
    }

    #[test]
    fn a_lag_of_zero_milliseconds_delays_nothing() {
        assert_eq!(
            frames_until_the_start_screen_is_back(Some(Lag::new(0, 0))),
            1
        );
    }

    fn camp() -> Frame {
        empty_frame(WirePhase::Camp {
            ready: Vec::new(),
            starting_in: None,
            struck: Vec::new(),
        })
    }

    fn day() -> Frame {
        empty_frame(WirePhase::Day {
            day: 1,
            secs_left: 90.0,
        })
    }

    fn pressed(key: KeyCode) -> ButtonInput<KeyCode> {
        let mut keys = ButtonInput::default();
        keys.press(key);
        keys
    }

    #[test]
    fn c_copies_the_invite_only_in_the_camp() {
        let c = pressed(KeyCode::KeyC);
        assert!(invite_requested(&c, Some(&camp())));
        assert!(!invite_requested(&c, Some(&day())), "not on an expedition");
        assert!(!invite_requested(&c, None), "no room is drawn yet");
        assert!(!invite_requested(&pressed(KeyCode::KeyR), Some(&camp())));

        let mut held = pressed(KeyCode::KeyC);
        held.clear_just_pressed(KeyCode::KeyC);
        assert!(
            !invite_requested(&held, Some(&camp())),
            "holding is not a press"
        );
    }

    #[test]
    fn escape_and_enter_are_the_room_keys_and_escape_comes_first() {
        assert_eq!(room_key(&pressed(KeyCode::Escape)), Some(RoomKey::Escape));
        assert_eq!(room_key(&pressed(KeyCode::Enter)), Some(RoomKey::Enter));
        assert_eq!(
            room_key(&pressed(KeyCode::NumpadEnter)),
            Some(RoomKey::Enter),
            "the numpad Enter is the same Enter, as on the start screen"
        );
        assert_eq!(room_key(&pressed(KeyCode::KeyQ)), None);
        assert_eq!(room_key(&ButtonInput::default()), None);

        let mut both = pressed(KeyCode::Enter);
        both.press(KeyCode::Escape);
        assert_eq!(room_key(&both), Some(RoomKey::Escape));

        let mut held = pressed(KeyCode::Escape);
        held.clear_just_pressed(KeyCode::Escape);
        assert_eq!(room_key(&held), None, "holding is not a press");
    }

    fn room_app(store: &MemoryStore) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<CurrentFrame>()
            .init_resource::<InviteFlash>()
            .init_resource::<HeldControls>()
            .insert_resource(crate::testing::joined_flow())
            .insert_resource(Clipboard::default())
            .insert_non_send(Net::in_memory(None, store))
            .add_systems(Update, read_room_keys);
        app
    }

    /// 키를 한 번 눌렀다 떼고 프레임 하나를 진행합니다.
    fn tap(app: &mut App, key: KeyCode) {
        tap_together(app, &[key]);
    }

    /// 키 여러 개를 한 프레임에 함께 누르고 프레임 하나를 진행합니다.
    fn tap_together(app: &mut App, pressed: &[KeyCode]) {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        for key in pressed {
            keys.release(*key);
        }
        keys.clear();
        for key in pressed {
            keys.press(*key);
        }
        app.update();
    }

    /// 이 프레임에 `read_controls`가 Enter를 읽은 것으로 하고, 그 확인이 프레임을 지나서도 남았는지 봅니다.
    fn confirm_survives(app: &mut App, pressed: &[KeyCode]) -> bool {
        app.world_mut().resource_mut::<HeldControls>().0.confirm = true;
        tap_together(app, pressed);
        app.world().resource::<HeldControls>().0.confirm
    }

    /// 방에 들어가 있고 나가기 확인 창이 떠 있는지 봅니다. 방에 없으면 `None`입니다.
    fn prompt_shown(app: &App) -> Option<bool> {
        let session = app.world().resource::<ClientFlow>().0.session()?;
        session.joined()?;
        let invite = caravan_client_core::Invite {
            kind: caravan_client_core::InviteKind::Code,
            copied: false,
        };
        Some(
            caravan_client_core::Hud::of(session, None, invite, Lang::En)
                .leave
                .is_some(),
        )
    }

    #[test]
    fn escape_asks_in_the_room_and_only_enter_then_leaves_for_the_start_screen() {
        let store = MemoryStore::default();
        let mut app = room_app(&store);
        assert_eq!(prompt_shown(&app), Some(false));

        tap(&mut app, KeyCode::Enter);
        assert_eq!(
            prompt_shown(&app),
            Some(false),
            "Enter alone leaves nothing"
        );

        tap(&mut app, KeyCode::Escape);
        assert_eq!(prompt_shown(&app), Some(true), "one Escape asks");

        tap(&mut app, KeyCode::Escape);
        assert_eq!(prompt_shown(&app), Some(false), "the second Escape stays");

        assert!(store.saves().is_empty(), "asking saves nothing");

        tap(&mut app, KeyCode::Escape);
        tap(&mut app, KeyCode::Enter);
        assert_eq!(prompt_shown(&app), None, "Enter with the prompt leaves");
        let flow = &app.world().resource::<ClientFlow>().0;
        assert!(flow.form().is_some(), "the start screen is back");

        let saves = store.saves();
        assert_eq!(saves.len(), 1, "leaving saves once");
        let kept = Memory::parse(&saves[0]);
        let room = caravan_protocol::RoomCode::parse("test").unwrap();
        assert_eq!(
            kept.name().map(ToString::to_string).as_deref(),
            Some("KANG")
        );
        assert_eq!(
            kept.last_room(caravan_client_core::DEFAULT_SERVER),
            Some(&room),
            "the room is remembered so that the start screen offers it again"
        );
        assert_eq!(
            kept.seat(caravan_client_core::DEFAULT_SERVER, &room),
            None,
            "the seat was given up, so its token is forgotten"
        );
    }

    fn lang_of(app: &App) -> Lang {
        app.world().resource::<ClientFlow>().0.lang()
    }

    #[test]
    fn l_in_the_room_switches_the_language_and_the_choice_is_saved_and_read_back() {
        let store = MemoryStore::default();
        let mut app = room_app(&store);
        assert_eq!(lang_of(&app), Lang::En);
        assert_eq!(store.load().lang(), None, "nothing chosen yet");

        tap(&mut app, KeyCode::KeyL);

        assert_eq!(lang_of(&app), Lang::Ko);
        assert_eq!(store.saves().len(), 1, "one save for the choice");
        assert_eq!(store.load().lang(), Some(Lang::Ko));
        assert_eq!(prompt_shown(&app), Some(false), "the room goes on");
        assert!(
            app.world().resource::<ClientFlow>().joined().is_some(),
            "still in the room"
        );

        tap(&mut app, KeyCode::KeyL);
        assert_eq!(lang_of(&app), Lang::En);
        assert_eq!(store.load().lang(), Some(Lang::En), "the last choice wins");

        let (restarted, _) = Flow::new(
            LaunchOptions::from_values(None, None, None, false, None),
            store.load(),
            None,
            Lang::Ko,
        );
        assert_eq!(
            restarted.lang(),
            Lang::En,
            "a saved choice comes before the language of the device"
        );
    }

    /// 방에 들어가 있고 조작법 창이 떠 있는지 봅니다. 방에 없으면 `None`입니다.
    fn help_shown(app: &App) -> Option<bool> {
        let session = app.world().resource::<ClientFlow>().0.session()?;
        session.joined()?;
        let invite = caravan_client_core::Invite {
            kind: caravan_client_core::InviteKind::Code,
            copied: false,
        };
        Some(
            caravan_client_core::Hud::of(session, None, invite, Lang::En)
                .help
                .is_some(),
        )
    }

    #[test]
    fn h_in_the_room_opens_and_closes_the_help_window_and_changes_nothing_else() {
        let store = MemoryStore::default();
        let mut app = room_app(&store);
        assert_eq!(help_shown(&app), Some(false));

        tap(&mut app, KeyCode::KeyH);
        assert_eq!(help_shown(&app), Some(true));
        assert_eq!(lang_of(&app), Lang::En, "H is not the language key");
        assert_eq!(store.saves().len(), 0, "opening the window saves nothing");
        assert!(
            app.world().resource::<ClientFlow>().joined().is_some(),
            "still in the room"
        );

        tap(&mut app, KeyCode::KeyH);
        assert_eq!(help_shown(&app), Some(false));
    }

    /// 내 캐릭터의 예측을 끄거나 켜고, 켜졌으면 참을 돌려줍니다.
    fn toggle_prediction(app: &mut App) -> Option<bool> {
        app.world_mut()
            .resource_mut::<ClientFlow>()
            .0
            .session_mut()
            .and_then(Session::toggle_prediction)
    }

    #[test]
    fn f9_in_the_room_turns_the_prediction_of_my_character_off_and_on_and_changes_nothing_else() {
        let store = MemoryStore::default();
        let mut app = room_app(&store);

        tap(&mut app, KeyCode::F9);
        assert_eq!(toggle_prediction(&mut app), Some(true), "F9 turned it off");
        tap(&mut app, KeyCode::F9);
        tap(&mut app, KeyCode::F9);
        assert_eq!(
            toggle_prediction(&mut app),
            Some(false),
            "the second F9 turned it on again"
        );

        assert_eq!(lang_of(&app), Lang::En);
        assert_eq!(help_shown(&app), Some(false));
        assert!(store.saves().is_empty(), "the choice is not remembered");
    }

    #[test]
    fn h_does_nothing_while_the_leave_prompt_asks_and_works_again_after_it_closes() {
        let store = MemoryStore::default();
        let mut app = room_app(&store);

        tap(&mut app, KeyCode::Escape);
        assert_eq!(prompt_shown(&app), Some(true));
        tap(&mut app, KeyCode::KeyH);
        assert_eq!(
            help_shown(&app),
            Some(false),
            "the two windows never show together"
        );

        tap(&mut app, KeyCode::Escape);
        tap(&mut app, KeyCode::KeyH);
        assert_eq!(help_shown(&app), Some(true));
    }

    #[test]
    fn a_language_chosen_in_the_room_survives_leaving_it_with_the_name_and_the_room() {
        let store = MemoryStore::default();
        let mut app = room_app(&store);
        tap(&mut app, KeyCode::KeyL);
        tap(&mut app, KeyCode::Escape);
        tap(&mut app, KeyCode::Enter);

        let kept = store.load();
        assert_eq!(kept.lang(), Some(Lang::Ko));
        assert_eq!(
            kept.name().map(ToString::to_string).as_deref(),
            Some("KANG")
        );
    }

    #[test]
    fn other_keys_do_not_switch_the_language() {
        let store = MemoryStore::default();
        let mut app = room_app(&store);
        for key in [
            KeyCode::KeyK,
            KeyCode::KeyH,
            KeyCode::Tab,
            KeyCode::ArrowRight,
        ] {
            tap(&mut app, key);
        }
        assert_eq!(lang_of(&app), Lang::En);
        assert!(store.saves().is_empty());
    }

    #[test]
    fn the_numpad_enter_leaves_through_the_prompt_like_the_enter_key() {
        let store = MemoryStore::default();
        let mut app = room_app(&store);

        tap(&mut app, KeyCode::NumpadEnter);
        assert_eq!(
            prompt_shown(&app),
            Some(false),
            "the numpad Enter alone leaves nothing"
        );

        tap(&mut app, KeyCode::Escape);
        tap(&mut app, KeyCode::NumpadEnter);

        assert_eq!(
            prompt_shown(&app),
            None,
            "the numpad Enter with the prompt leaves"
        );
        assert_eq!(store.saves().len(), 1);
    }

    #[test]
    fn an_enter_in_a_frame_where_the_prompt_is_up_is_not_a_confirmation_of_the_result() {
        let mut app = room_app(&MemoryStore::default());
        assert!(
            confirm_survives(&mut app, &[KeyCode::Enter]),
            "no prompt, so Enter confirms the result"
        );

        tap(&mut app, KeyCode::Escape);
        assert_eq!(prompt_shown(&app), Some(true));
        assert!(
            !confirm_survives(&mut app, &[KeyCode::Escape, KeyCode::Enter]),
            "Escape closes the prompt that was up when Enter was pressed"
        );
        assert_eq!(prompt_shown(&app), Some(false), "Escape won");

        assert!(
            !confirm_survives(&mut app, &[KeyCode::Escape, KeyCode::Enter]),
            "Escape opens the prompt in the frame of Enter"
        );
        assert_eq!(prompt_shown(&app), Some(true));
    }

    #[test]
    fn the_copied_notice_lasts_a_short_time_and_never_shows_before_a_copy() {
        let mut flash = InviteFlash::default();
        assert!(!flash.copied(100.0));

        flash.copied_at = Some(100.0);
        assert!(flash.copied(100.0));
        assert!(flash.copied(100.0 + config::INVITE_FLASH_SECS - 0.1));
        assert!(!flash.copied(100.0 + config::INVITE_FLASH_SECS + 0.1));
    }
}
