//! 한국어의 문구표입니다. 게임 화면의 짧은 말투로, 이름표와 숫자는 명사로 쓰고 안내와 거절 이유는 합니다체의 문장으로 씁니다.
//! 키의 이름(`Enter`, `Esc`, `R`)은 글쇠에 적힌 대로 쓰고(`mod.rs`의 상수), 그 키가 하는 일을 한글로 덧붙입니다.

use caravan_protocol::{
    Disconnect, NameError, PROTOCOL_VERSION, RejectReason, RoomCodeError, WireCannotBuild,
    WirePrompt, WireStructureKind, WireWeaponKind,
};

use super::{ARROWS, Control, ENTER, ESC, NamedControl, PASTE, Phrase, RecordColumn, TAB, clock};
use crate::goal::Goal;
use crate::hud::InviteKind;
use crate::lag::MAX_ROUND_TRIP_MS;
use crate::launch::{LaunchError, MAX_PROFILE_LEN};
use crate::session::{Problem, WelcomeFault};

pub(super) fn say(phrase: &Phrase) -> String {
    match phrase {
        Phrase::Connecting { room: Some(room) } => format!("접속하는 중... (방 {room})"),
        Phrase::Connecting { room: None } => "접속하는 중... (새 방)".to_string(),
        Phrase::Joining { room: Some(room) } => format!("방 {room}에 입장하는 중..."),
        Phrase::Joining { room: None } => "방을 만드는 중...".to_string(),
        Phrase::Connected => "접속됨".to_string(),
        Phrase::WaitingForSnapshot => "방의 상태를 기다리는 중...".to_string(),
        Phrase::Problem(problem) => format!("{}: {}", heading(problem), reason(problem)),
        Phrase::Reject(why) => reject(*why),

        Phrase::NameLabel => "이름".to_string(),
        Phrase::RoomLabel => "방".to_string(),
        Phrase::LanguageLabel => "언어".to_string(),
        Phrase::RoomBlankHint => "방 코드를 비우면 새 방을 만듭니다".to_string(),
        Phrase::EnterCreate => format!("{ENTER}  새 방 만들기"),
        Phrase::EnterJoin => format!("{ENTER}  입장"),
        Phrase::FormKeys => {
            format!("{TAB}  다음 칸      {ARROWS}  언어 바꾸기      {PASTE}  붙여넣기")
        }
        Phrase::NameProblem(err) => name_problem(err),
        Phrase::RoomProblem(err) => room_problem(err),
        Phrase::LaunchProblem(err) => launch_problem(err),
        Phrase::ClipboardUnreadable => "클립보드를 읽을 수 없습니다. 직접 입력하십시오".to_string(),

        Phrase::Room(room) => format!("방 {room}"),
        Phrase::Expedition(number) => format!("원정 {number}"),
        Phrase::Stash(amount) => format!("보관함  {amount}"),
        Phrase::Carry { carried, capacity } => format!("소지  {carried} / {capacity}"),
        Phrase::CarryFull { carried, capacity } => {
            format!("소지  {carried} / {capacity}  가득 참. 마차로 가져가십시오")
        }
        Phrase::DayOf { day, day_count } => format!("낮 {day} / {day_count}"),
        Phrase::NightOf { day, day_count } => format!("밤 {day} / {day_count}"),
        Phrase::Dawn => "새벽".to_string(),
        Phrase::Camp => "야영지".to_string(),
        Phrase::NightIn(secs) => format!("밤까지 {secs}초"),
        Phrase::WaveIn {
            wave,
            wave_count,
            secs,
        } => format!("무리 {wave} / {wave_count}  {secs}초 뒤"),
        Phrase::Wave { wave, wave_count } => format!("무리 {wave} / {wave_count}"),
        Phrase::BossIn(secs) => format!("보스까지 {secs}초"),
        Phrase::Boss => "보스".to_string(),
        Phrase::DayIn {
            day,
            day_count,
            secs,
        } => format!("낮 {day} / {day_count}  {secs}초 뒤"),
        Phrase::EmptySlot => "빈 칸".to_string(),
        Phrase::Haste => "공속".to_string(),
        Phrase::Swift => "이속".to_string(),
        Phrase::WeaponName(kind) => weapon_name(*kind).to_string(),

        Phrase::You { hp, max_hp } => format!("나  {hp} / {max_hp}"),
        Phrase::YouDowned => "나  쓰러짐".to_string(),
        Phrase::YouDead => "나  사망".to_string(),
        Phrase::Stamina => "기력".to_string(),
        Phrase::Wagon { hp, max_hp } => format!("마차  {hp} / {max_hp}"),
        Phrase::BossHp { hp, max_hp } => format!("보스  {hp} / {max_hp}"),
        Phrase::AllyHp { id, hp, max_hp } => format!("{id}P  {hp} / {max_hp}"),
        Phrase::AllyReviving { id, percent } => format!("{id}P  부활 중 {percent}%"),
        Phrase::AllyDowned { id, secs } => format!("{id}P  쓰러짐 ({secs}초 남음)"),
        Phrase::AllyDead { id } => format!("{id}P  사망"),
        Phrase::Reviving { target } => format!("{target}P를 부활시키는 중"),
        Phrase::RepairingWagon { hp, max_hp } => format!("마차 수리 중  {hp} / {max_hp}"),
        Phrase::RepairingTower { hp, max_hp } => format!("포탑 수리 중  {hp} / {max_hp}"),
        Phrase::Gathering { amount, total } => format!("채집 중  {amount} / {total}"),
        Phrase::BuildingTower => "포탑 건설 중".to_string(),
        Phrase::OpeningChest => "상자 여는 중".to_string(),
        Phrase::BeingRevived => "부활 받는 중".to_string(),

        Phrase::Prompt(prompt) => prompt_name(*prompt),
        Phrase::CannotBuild(why) => format!("건설 불가: {}", cannot_build(*why)),
        Phrase::CannotRepairStash => "수리 불가: 보관함의 자원이 모자랍니다".to_string(),
        Phrase::DownedBeingRevived { secs } => {
            format!("쓰러짐  부활 받는 중  ({secs}초 남음)")
        }
        Phrase::DownedBleeding { secs } => format!("쓰러짐  {secs}초 뒤 사망"),
        Phrase::BossComing { secs } => format!("보스가 다가옵니다  {secs}"),

        Phrase::LeftClick => "좌클릭".to_string(),
        Phrase::ControlName(control) => control_name(*control).to_string(),
        Phrase::HelpWhat(control) => help_what(*control).to_string(),
        Phrase::BuildLabel { kind, cost } => match cost {
            Some(cost) => format!("{} {cost} [E]", structure_name(*kind)),
            None => format!("{} [E]", structure_name(*kind)),
        },
        Phrase::ReadyLabel { ready: false } => "준비".to_string(),
        Phrase::ReadyLabel { ready: true } => "준비 취소".to_string(),
        Phrase::Goal(goal) => goal_text(*goal).to_string(),

        Phrase::RoomCopy { room, kind } => format!("방 {room}   C  {} 복사", invite(*kind)),
        Phrase::RoomCopied { room, kind } => {
            format!("방 {room}   {}를 복사했습니다", invite(*kind))
        }
        Phrase::PlayerNumber(id) => format!("플레이어 {id}"),
        Phrase::YouMark => "(나)".to_string(),
        Phrase::Away => "자리 비움".to_string(),
        Phrase::Ready => "준비 완료".to_string(),
        Phrase::StartingIn(secs) => format!("{secs}초 뒤 출발"),

        Phrase::ExpeditionSuccess => "원정 성공".to_string(),
        Phrase::ExpeditionFailed => "원정 실패".to_string(),
        Phrase::Summary {
            day,
            day_count,
            elapsed_secs,
            tower_kills,
        } => format!(
            "버틴 날 {day} / {day_count}    시간 {}    포탑 처치 {tower_kills}",
            clock(*elapsed_secs)
        ),
        Phrase::RecordHead(column) => match column {
            RecordColumn::Name => "이름",
            RecordColumn::Kills => "처치",
            RecordColumn::Revives => "부활",
            RecordColumn::Downs => "쓰러짐",
            RecordColumn::Deposited => "맡김",
        }
        .to_string(),
        Phrase::WaitingForOthers { done, required } => {
            format!("다른 사람을 기다리는 중  ({done} / {required})")
        }
        Phrase::BackToCamp { done, required } => {
            format!("{ENTER}  야영지로  ({done} / {required})")
        }
        Phrase::BackToCampIn(secs) => format!("{secs}초 뒤 야영지로 돌아갑니다"),

        Phrase::LeaveTitle => "방을 나가시겠습니까?".to_string(),
        Phrase::LeaveKeys => format!("{ENTER}  나가기      {ESC}  머무르기"),

        Phrase::WagonAt(tiles) => format!("마차 {tiles}"),
        Phrase::BossAt(tiles) => format!("보스 {tiles}"),
    }
}

fn control_name(control: NamedControl) -> &'static str {
    match control {
        NamedControl::Move => "이동",
        NamedControl::Attack => "공격",
        NamedControl::Sprint => "달리기",
        NamedControl::Swap => "교체",
        NamedControl::Act => "상호작용",
        NamedControl::Build => "건설",
        NamedControl::Drop => "버리기",
        NamedControl::Confirm => "야영지로",
        NamedControl::Help => "조작법",
        NamedControl::Leave => "나가기",
    }
}

fn help_what(control: Control) -> &'static str {
    match control {
        Control::Move => "이동",
        Control::Attack => "공격 (마우스로 조준)",
        Control::Sprint => "달리기",
        Control::Swap => "무기 교체",
        Control::Act => "부활, 수리, 채집, 상자 열기, 무기 줍기",
        Control::Build => "포탑 건설 (누르고 있기)",
        Control::CycleTower => "건설할 포탑 바꾸기",
        Control::Drop => "든 무기 버리기",
        Control::Ready => "준비와 준비 취소 (야영지)",
        Control::Confirm => "야영지로 돌아가기 (결과 화면)",
        Control::Invite => "초대 복사 (야영지)",
        Control::Language => "언어 바꾸기",
        Control::Help => "이 창을 열고 닫기",
        Control::Leave => "방 나가기",
    }
}

fn goal_text(goal: Goal) -> &'static str {
    match goal {
        Goal::Camp => "준비가 되면 R을 누르십시오",
        Goal::Day => "자원을 모아 감시탑을 지으십시오",
        Goal::Night => "마차를 지키십시오",
        Goal::Boss => "보스를 쓰러뜨리십시오",
    }
}

/// 「링크」와 「코드」는 모두 받침이 없으므로 뒤에 붙는 조사 `를`이 같습니다.
fn invite(kind: InviteKind) -> &'static str {
    match kind {
        InviteKind::Link => "링크",
        InviteKind::Code => "코드",
    }
}

fn weapon_name(kind: WireWeaponKind) -> &'static str {
    match kind {
        WireWeaponKind::Sword => "검",
        WireWeaponKind::Bow => "활",
        WireWeaponKind::Greatsword => "대검",
        WireWeaponKind::Spear => "창",
        WireWeaponKind::Crossbow => "석궁",
        WireWeaponKind::Rifle => "소총",
    }
}

fn prompt_name(prompt: WirePrompt) -> String {
    match prompt {
        WirePrompt::Revive => "부활".to_string(),
        WirePrompt::RepairTower => "포탑 수리".to_string(),
        WirePrompt::RepairWagon => "마차 수리".to_string(),
        WirePrompt::Gather => "채집".to_string(),
        WirePrompt::OpenChest => "상자 열기".to_string(),
        WirePrompt::TakeWeapon(kind) => format!("{} 줍기", weapon_name(kind)),
    }
}

fn structure_name(kind: WireStructureKind) -> &'static str {
    match kind {
        WireStructureKind::Watchtower => "감시탑",
        WireStructureKind::SlowTower => "감속탑",
        WireStructureKind::StunTower => "기절탑",
        WireStructureKind::HasteTower => "공속탑",
        WireStructureKind::SwiftTower => "이속탑",
    }
}

fn cannot_build(why: WireCannotBuild) -> &'static str {
    match why {
        WireCannotBuild::NotEnoughStash => "보관함의 자원이 모자랍니다",
        WireCannotBuild::TowerLimit => "포탑을 더 지을 수 없습니다",
        WireCannotBuild::OutsideVillage => "마차에서 너무 멉니다",
        WireCannotBuild::TileTaken => "이미 차 있는 칸입니다",
        WireCannotBuild::WouldBlockPath => "마차로 가는 길을 막게 됩니다",
        WireCannotBuild::InCamp => "야영지에서는 지을 수 없습니다",
    }
}

fn reject(why: RejectReason) -> String {
    match why {
        RejectReason::RoomFull { capacity } => {
            format!("방이 가득 찼습니다 ({capacity} / {capacity})")
        }
        RejectReason::BadRoomCode => "올바르지 않은 방 코드입니다".to_string(),
        RejectReason::BadName => {
            "이름은 한글, 영문자, 숫자, 띄어쓰기, -, _로 1~12자여야 합니다".to_string()
        }
        RejectReason::ServerFull => "서버가 가득 찼습니다. 나중에 다시 시도하십시오".to_string(),
        RejectReason::VersionMismatch { server } => format!(
            "게임을 업데이트하거나 새로 고치십시오. 서버의 프로토콜은 {server}이고, 이 게임의 프로토콜은 {PROTOCOL_VERSION}입니다"
        ),
    }
}

fn name_problem(err: &NameError) -> String {
    match err {
        NameError::Empty => "이름을 입력하십시오".to_string(),
        NameError::TooLong { max } => format!("이름은 {max}자 이하여야 합니다"),
        NameError::BadChar(c) => format!(
            "이름에 쓸 수 없는 글자가 있습니다 ('{c}'). 한글, 영문자, 숫자, 띄어쓰기, -, _만 쓸 수 있습니다"
        ),
    }
}

fn room_problem(err: &RoomCodeError) -> String {
    match err {
        RoomCodeError::Empty => "방 코드가 비어 있습니다".to_string(),
        RoomCodeError::TooLong { max } => format!("방 코드는 {max}자 이하여야 합니다"),
        RoomCodeError::BadChar(c) => {
            format!("방 코드에 쓸 수 없는 글자가 있습니다 ('{c}'). a-z, 0-9, -, _만 쓸 수 있습니다")
        }
    }
}

fn launch_problem(err: &LaunchError) -> String {
    match err {
        LaunchError::UnknownArgument(arg) => format!("알 수 없는 인자입니다: {arg}"),
        LaunchError::MissingValue(flag) => format!("{flag}에는 값이 필요합니다"),
        LaunchError::BadRoomCode(err) => room_problem(err),
        LaunchError::BadServerUrl(url) => {
            format!("서버 주소는 ws:// 또는 wss://로 시작해야 합니다 (입력: {url})")
        }
        LaunchError::BadLag(lag) => format!(
            "lag 값은 왕복 시간이거나 왕복 시간:흔들림이어야 하고 단위는 밀리초입니다. 왕복 시간은 0~{MAX_ROUND_TRIP_MS}이고 흔들림은 왕복 시간을 넘을 수 없습니다. 예를 들면 150이나 150:50입니다 (입력: {lag})"
        ),
        LaunchError::BadProfile(profile) => format!(
            "--profile 값은 영문자, 숫자, -, _로 1~{MAX_PROFILE_LEN}자여야 합니다 (입력: {profile})"
        ),
    }
}

fn welcome_fault(fault: &WelcomeFault) -> String {
    match fault {
        WelcomeFault::OverLimit(detail) => detail.clone(),
        WelcomeFault::BadRoomCode(err) => room_problem(err),
    }
}

fn heading(problem: &Problem) -> &'static str {
    match problem {
        Problem::Rejected(_) => "입장이 거절되었습니다",
        Problem::Disconnected(_) => "접속이 끊겼습니다",
        Problem::Unreachable { .. } => "서버에 접속할 수 없습니다",
        Problem::Failed { .. } => "시작할 수 없습니다",
        Problem::TakenOver => "자리를 잃었습니다",
    }
}

fn disconnect(why: &Disconnect) -> String {
    match why {
        Disconnect::Closed => "서버가 접속을 닫았습니다".to_string(),
        Disconnect::TooLarge { bytes, limit } => {
            format!("서버가 보낸 메시지({bytes}바이트)가 한도({limit}바이트)를 넘었습니다")
        }
        Disconnect::BadMessage { detail } => {
            format!("서버가 보낸 메시지를 해석할 수 없습니다 ({detail})")
        }
        Disconnect::Transport(detail) => detail.clone(),
    }
}

fn reason(problem: &Problem) -> String {
    match problem {
        Problem::Rejected(why) => reject(*why),
        Problem::Disconnected(why) => disconnect(why),
        Problem::Unreachable {
            server,
            reason: Some(reason),
        } => format!(
            "{server}에 접속하지 못했습니다 ({}). 주소가 맞는지, 서버가 켜져 있는지 확인하십시오",
            disconnect(reason)
        ),
        Problem::Unreachable {
            server,
            reason: None,
        } => format!(
            "{server}에 접속하지 못했습니다. 주소가 맞는지, 서버가 켜져 있는지 확인하십시오"
        ),
        Problem::Failed { fault } => {
            format!(
                "서버가 보낸 입장 안내를 쓸 수 없습니다: {}",
                welcome_fault(fault)
            )
        }
        Problem::TakenOver => "다른 창이 이 자리를 이어받았습니다".to_string(),
    }
}
