//! Bevy 시스템 테스트가 함께 쓰는 도구입니다. 화면과 GPU 없이 입장을 마친 화면 흐름을 만들고, PNG 파일의 내용을 만듭니다.

use caravan_client_core::{Flow, Frame, Lang, LaunchOptions, Memory, PlayerView};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

use caravan_protocol::{
    ClientEvent, RoomCode, SeatToken, ServerMsg, Snapshot, Welcome, WireBuffs, WireLife,
    WireLoadout, WireMember, WirePhase, WireRecordRow, WireReport, WireRoster, WireStructureKind,
    WireWagon, WireWeaponKind,
};
use caravan_rules::{Seed, Sim, Team, Tuning, Vec2};

use crate::net::ClientFlow;
use crate::storage::Store;

/// 기억을 메모리에만 남기는 저장소입니다. 이 저장소를 가진 앱은 이 컴퓨터의 설정 폴더를 쓰지 않습니다.
/// 복사본은 같은 기록을 함께 쓰므로, 시험은 앱에 넣은 뒤에도 남긴 글자를 읽을 수 있습니다.
#[derive(Clone, Default)]
pub struct MemoryStore(Rc<RefCell<Vec<String>>>);

impl MemoryStore {
    /// 지금까지 저장한 글자를 저장한 순서대로 돌려줍니다.
    pub fn saves(&self) -> Vec<String> {
        self.0.borrow().clone()
    }
}

impl Store for MemoryStore {
    /// 마지막으로 저장한 글자의 기억입니다. 저장한 적이 없으면 빈 기억입니다.
    fn load(&self) -> Memory {
        self.0
            .borrow()
            .last()
            .map(|text| Memory::parse(text))
            .unwrap_or_default()
    }

    fn save(&mut self, text: &str) {
        self.0.borrow_mut().push(text.to_string());
    }
}

/// 테스트의 플레이어 번호입니다.
pub const YOU: u32 = 1;

/// 기본 수치의 방 `test`에 이름 `KANG`, 플레이어 번호 `YOU`로 입장을 마친 화면 흐름입니다.
pub fn joined_flow() -> ClientFlow {
    joined_flow_with(|_| {})
}

/// `joined_flow`와 같되, 서버의 입장 안내를 `adjust`로 고쳐서 받은 것으로 합니다.
pub fn joined_flow_with(adjust: impl FnOnce(&mut Welcome)) -> ClientFlow {
    let mut sim = Sim::new(Tuning::default(), Seed(1));
    let first = sim.add_player().unwrap();
    let room = RoomCode::parse("test").unwrap();
    let mut welcome =
        Welcome::from_sim(&sim, sim.player(first).unwrap(), &room, SeatToken([7; 16]));
    welcome.you = YOU;
    adjust(&mut welcome);
    let launch = LaunchOptions::from_values(
        Some("test".to_string()),
        Some("KANG".to_string()),
        None,
        false,
        None,
    );
    // 이름과 방 코드가 모두 있으므로 시작 화면 없이 접속을 시작합니다.
    let (mut flow, _) = Flow::new(launch, Memory::default(), None, Lang::En);
    flow.on_event(ClientEvent::Connected);
    flow.on_event(ClientEvent::Message(ServerMsg::Welcome(Box::new(welcome))));
    ClientFlow(flow)
}

/// 점마다 빨강, 초록, 파랑, 투명도 8비트씩의 PNG 파일의 내용입니다.
pub fn png_bytes(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::High);
    let mut writer = encoder.write_header().expect("a PNG header is written");
    writer
        .write_image_data(rgba)
        .expect("the pixels are written");
    writer.finish().expect("the PNG is finished");
    bytes
}

/// 서버가 보낸 명단이 도착한 것으로 합니다. 각 항목은 (플레이어 번호, 이름)이고, 모두 자리에 있습니다.
/// 부를 때마다 더 큰 번호를 붙이므로, 나중에 부른 명단이 앞의 명단을 대신합니다.
pub fn deliver_roster(flow: &mut ClientFlow, members: &[(u32, &str)]) {
    let members: Vec<_> = members
        .iter()
        .map(|(id, name)| (*id, *name, true))
        .collect();
    deliver_presence(flow, &members);
}

/// `deliver_roster`와 같되, 각 항목이 (플레이어 번호, 이름, 자리에 있는지)입니다.
pub fn deliver_presence(flow: &mut ClientFlow, members: &[(u32, &str, bool)]) {
    static REVISION: AtomicU32 = AtomicU32::new(1);
    let members = members
        .iter()
        .map(|(id, name, here)| WireMember {
            id: *id,
            name: name.to_string(),
            here: *here,
        })
        .collect();
    flow.0
        .on_event(ClientEvent::Message(ServerMsg::Roster(WireRoster {
            revision: REVISION.fetch_add(1, Ordering::Relaxed),
            members,
        })));
}

/// 플레이어와 몬스터가 없는 빈 방의 모습입니다. 단계만 정합니다.
pub fn empty_frame(phase: WirePhase) -> Frame {
    Frame {
        tick: 1.0,
        expedition: 1,
        phase,
        wagon: WireWagon {
            hp: 500,
            max_hp: 500,
        },
        stash: 0,
        towers: Vec::new(),
        nodes: Vec::new(),
        piles: Vec::new(),
        chests: Vec::new(),
        ground_weapons: Vec::new(),
        players: Vec::new(),
        monsters: Vec::new(),
        projectiles: Vec::new(),
    }
}

/// 살아 있고 검 하나를 든 플레이어입니다. 위치는 정해진 값입니다.
pub fn alive_player(id: u32) -> PlayerView {
    PlayerView {
        id,
        team: Team::CARAVAN,
        pos: Vec2::new(5.0, 5.0),
        facing: Vec2::new(1.0, 0.0),
        life: WireLife::Alive {
            hp: 100,
            max_hp: 100,
            carried: 0,
            stamina_points: 16_000,
            interaction: None,
            build_refusal: None,
            buffs: WireBuffs::NONE,
        },
        last_attack: None,
        loadout: WireLoadout {
            held: WireWeaponKind::Sword,
            spare: None,
        },
        prompt: None,
        build_kind: WireStructureKind::Watchtower,
    }
}

/// 서버가 보낸 스냅샷이 도착한 것으로 합니다. 단계는 `phase`이고, 부를 때마다 더 큰 Tick을 붙입니다.
pub fn deliver_phase(flow: &mut ClientFlow, phase: WirePhase) {
    static TICK: AtomicU32 = AtomicU32::new(1);
    let sim = Sim::new(Tuning::default(), Seed(1));
    let mut snapshot = Snapshot::from_sim(&sim);
    snapshot.phase = phase;
    snapshot.tick = u64::from(TICK.fetch_add(1, Ordering::Relaxed));
    flow.0
        .on_event(ClientEvent::Message(ServerMsg::Snapshot(Box::new(
            snapshot,
        ))));
}

/// 첫 번째 원정의 결과가 도착한 것으로 합니다. 이름이 `names`인 플레이어마다 한 줄이고, 수는 모두 가장 큰 자릿수입니다.
pub fn deliver_report(flow: &mut ClientFlow, names: &[&str]) {
    let rows = names
        .iter()
        .map(|name| WireRecordRow {
            name: name.to_string(),
            kills: 99999,
            revives: 99,
            downs: 99,
            deposited: 99999,
        })
        .collect();
    flow.0
        .on_event(ClientEvent::Message(ServerMsg::Debrief(WireReport {
            expedition: 1,
            day: 3,
            elapsed_secs: 3599,
            tower_kills: 99999,
            rows,
        })));
}
