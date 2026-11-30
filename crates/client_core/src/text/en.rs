//! 영어의 문구표입니다. 영문 대문자의 짧은 문구이고, 키의 이름 뒤에 그 키가 하는 일이 옵니다. 키의 이름은 대문자가 아니라 글쇠에 적힌 대로 쓰고(`mod.rs`의 상수, 한국어와 같은 글자입니다), 마우스 버튼의 이름(`LEFT CLICK`)만 영어로 씁니다.

use caravan_protocol::{
    NameError, PROTOCOL_VERSION, RejectReason, RoomCodeError, WireCannotBuild, WirePrompt,
    WireStructureKind, WireWeaponKind,
};

use super::{ARROWS, Control, ENTER, ESC, NamedControl, PASTE, Phrase, RecordColumn, TAB, clock};
use crate::goal::Goal;
use crate::hud::InviteKind;
use crate::lag::MAX_ROUND_TRIP_MS;
use crate::launch::{LaunchError, MAX_PROFILE_LEN};
use crate::session::{Problem, WelcomeFault};
use caravan_protocol::Disconnect;

pub(super) fn say(phrase: &Phrase) -> String {
    match phrase {
        Phrase::Connecting { room: Some(room) } => format!("Connecting... (room {room})"),
        Phrase::Connecting { room: None } => "Connecting... (new room)".to_string(),
        Phrase::Joining { room: Some(room) } => format!("Joining room {room}..."),
        Phrase::Joining { room: None } => "Creating a room...".to_string(),
        Phrase::Connected => "Connected".to_string(),
        Phrase::WaitingForSnapshot => "Waiting for the first snapshot...".to_string(),
        Phrase::Problem(problem) => format!("{}: {}", heading(problem), reason(problem)),
        Phrase::Reject(why) => reject(*why),

        Phrase::NameLabel => "NAME".to_string(),
        Phrase::RoomLabel => "ROOM".to_string(),
        Phrase::LanguageLabel => "LANGUAGE".to_string(),
        Phrase::RoomBlankHint => "Leave ROOM blank to start a new room".to_string(),
        Phrase::EnterCreate => format!("{ENTER}  CREATE A NEW ROOM"),
        Phrase::EnterJoin => format!("{ENTER}  JOIN"),
        Phrase::FormKeys => {
            format!("{TAB}  NEXT FIELD      {ARROWS}  LANGUAGE      {PASTE}  PASTE")
        }
        Phrase::NameProblem(err) => name_problem(err),
        Phrase::RoomProblem(err) => room_problem(err),
        Phrase::LaunchProblem(err) => launch_problem(err),
        Phrase::ClipboardUnreadable => "Cannot read the clipboard. Type it instead".to_string(),

        Phrase::Room(room) => format!("ROOM {room}"),
        Phrase::Expedition(number) => format!("EXPEDITION {number}"),
        Phrase::Stash(amount) => format!("STASH  {amount}"),
        Phrase::Carry { carried, capacity } => format!("CARRY  {carried} / {capacity}"),
        Phrase::CarryFull { carried, capacity } => {
            format!("CARRY  {carried} / {capacity}  FULL - TAKE IT TO THE WAGON")
        }
        Phrase::DayOf { day, day_count } => format!("DAY {day} / {day_count}"),
        Phrase::NightOf { day, day_count } => format!("NIGHT {day} / {day_count}"),
        Phrase::Dawn => "DAWN".to_string(),
        Phrase::Camp => "CAMP".to_string(),
        Phrase::NightIn(secs) => format!("NIGHT IN {secs}s"),
        Phrase::WaveIn {
            wave,
            wave_count,
            secs,
        } => format!("WAVE {wave} / {wave_count} IN {secs}s"),
        Phrase::Wave { wave, wave_count } => format!("WAVE {wave} / {wave_count}"),
        Phrase::BossIn(secs) => format!("BOSS IN {secs}s"),
        Phrase::Boss => "BOSS".to_string(),
        Phrase::DayIn {
            day,
            day_count,
            secs,
        } => format!("DAY {day} / {day_count} IN {secs}s"),
        Phrase::EmptySlot => "EMPTY".to_string(),
        Phrase::Haste => "HASTE".to_string(),
        Phrase::Swift => "SWIFT".to_string(),
        Phrase::WeaponName(kind) => weapon_name(*kind).to_string(),

        Phrase::You { hp, max_hp } => format!("YOU  {hp} / {max_hp}"),
        Phrase::YouDowned => "YOU  DOWNED".to_string(),
        Phrase::YouDead => "YOU  DEAD".to_string(),
        Phrase::Stamina => "STAMINA".to_string(),
        Phrase::Wagon { hp, max_hp } => format!("WAGON  {hp} / {max_hp}"),
        Phrase::BossHp { hp, max_hp } => format!("BOSS  {hp} / {max_hp}"),
        Phrase::AllyHp { id, hp, max_hp } => format!("P{id}  {hp} / {max_hp}"),
        Phrase::AllyReviving { id, percent } => format!("P{id}  REVIVING {percent}%"),
        Phrase::AllyDowned { id, secs } => format!("P{id}  DOWNED {secs}s"),
        Phrase::AllyDead { id } => format!("P{id}  DEAD"),
        Phrase::Reviving { target } => format!("REVIVING P{target}"),
        Phrase::RepairingWagon { hp, max_hp } => format!("REPAIRING WAGON  {hp} / {max_hp}"),
        Phrase::RepairingTower { hp, max_hp } => format!("REPAIRING TOWER  {hp} / {max_hp}"),
        Phrase::Gathering { amount, total } => format!("GATHERING  {amount} / {total}"),
        Phrase::BuildingTower => "BUILDING TOWER".to_string(),
        Phrase::OpeningChest => "OPENING CHEST".to_string(),
        Phrase::BeingRevived => "BEING REVIVED".to_string(),

        Phrase::Prompt(prompt) => prompt_name(*prompt),
        Phrase::CannotBuild(why) => format!("CANNOT BUILD: {}", cannot_build(*why)),
        Phrase::CannotRepairStash => "CANNOT REPAIR: NOT ENOUGH IN THE STASH".to_string(),
        Phrase::DownedBeingRevived { secs } => {
            format!("DOWNED  BEING REVIVED  ({secs}s LEFT)")
        }
        Phrase::DownedBleeding { secs } => format!("DOWNED  BLEEDING OUT IN {secs}s"),
        Phrase::BossComing { secs } => format!("THE BOSS IS COMING  {secs}"),

        Phrase::LeftClick => "LEFT CLICK".to_string(),
        Phrase::ControlName(control) => control_name(*control).to_string(),
        Phrase::HelpWhat(control) => help_what(*control).to_string(),
        Phrase::BuildLabel { kind, cost } => match cost {
            Some(cost) => format!("{} {cost} [E]", structure_name(*kind)),
            None => format!("{} [E]", structure_name(*kind)),
        },
        Phrase::ReadyLabel { ready: false } => "READY".to_string(),
        Phrase::ReadyLabel { ready: true } => "CANCEL".to_string(),
        Phrase::Goal(goal) => goal_text(*goal).to_string(),

        Phrase::RoomCopy { room, kind } => format!("ROOM {room}   C  COPY {}", invite(*kind)),
        Phrase::RoomCopied { room, kind } => format!("ROOM {room}   {} COPIED", invite(*kind)),
        Phrase::PlayerNumber(id) => format!("PLAYER {id}"),
        Phrase::YouMark => "(YOU)".to_string(),
        Phrase::Away => "AWAY".to_string(),
        Phrase::Ready => "READY".to_string(),
        Phrase::StartingIn(secs) => format!("STARTING IN {secs}"),

        Phrase::ExpeditionSuccess => "EXPEDITION SUCCESS".to_string(),
        Phrase::ExpeditionFailed => "EXPEDITION FAILED".to_string(),
        Phrase::Summary {
            day,
            day_count,
            elapsed_secs,
            tower_kills,
        } => format!(
            "DAYS {day} / {day_count}    TIME {}    TOWER KILLS {tower_kills}",
            clock(*elapsed_secs)
        ),
        Phrase::RecordHead(column) => match column {
            RecordColumn::Name => "NAME",
            RecordColumn::Kills => "KILLS",
            RecordColumn::Revives => "REVIVES",
            RecordColumn::Downs => "DOWNS",
            RecordColumn::Deposited => "DEPOSITED",
        }
        .to_string(),
        Phrase::WaitingForOthers { done, required } => {
            format!("WAITING FOR THE OTHERS  ({done} / {required})")
        }
        Phrase::BackToCamp { done, required } => {
            format!("{ENTER}  BACK TO CAMP  ({done} / {required})")
        }
        Phrase::BackToCampIn(secs) => format!("BACK TO CAMP IN {secs}s"),

        Phrase::LeaveTitle => "LEAVE THE ROOM?".to_string(),
        Phrase::LeaveKeys => format!("{ENTER}  LEAVE      {ESC}  STAY"),

        Phrase::WagonAt(tiles) => format!("WAGON {tiles}"),
        Phrase::BossAt(tiles) => format!("BOSS {tiles}"),
    }
}

fn control_name(control: NamedControl) -> &'static str {
    match control {
        NamedControl::Move => "MOVE",
        NamedControl::Attack => "ATTACK",
        NamedControl::Sprint => "SPRINT",
        NamedControl::Swap => "SWAP",
        NamedControl::Act => "INTERACT",
        NamedControl::Build => "BUILD",
        NamedControl::Drop => "DROP",
        NamedControl::Confirm => "TO CAMP",
        NamedControl::Help => "CONTROLS",
        NamedControl::Leave => "LEAVE",
    }
}

fn help_what(control: Control) -> &'static str {
    match control {
        Control::Move => "MOVE",
        Control::Attack => "ATTACK, AIMED WITH THE MOUSE",
        Control::Sprint => "SPRINT",
        Control::Swap => "SWAP WEAPONS",
        Control::Act => "REVIVE, REPAIR, GATHER, OPEN A CHEST, TAKE A WEAPON",
        Control::Build => "BUILD A TOWER (HOLD)",
        Control::CycleTower => "CHANGE THE TOWER TO BUILD",
        Control::Drop => "DROP THE HELD WEAPON",
        Control::Ready => "READY OR CANCEL (CAMP)",
        Control::Confirm => "BACK TO CAMP (RESULT SCREEN)",
        Control::Invite => "COPY THE INVITE (CAMP)",
        Control::Language => "CHANGE THE LANGUAGE",
        Control::Help => "OPEN OR CLOSE THIS WINDOW",
        Control::Leave => "LEAVE THE ROOM",
    }
}

fn goal_text(goal: Goal) -> &'static str {
    match goal {
        Goal::Camp => "PRESS R WHEN YOU ARE READY",
        Goal::Day => "GATHER RESOURCES AND BUILD WATCHTOWERS",
        Goal::Night => "PROTECT THE WAGON",
        Goal::Boss => "DEFEAT THE BOSS",
    }
}

fn invite(kind: InviteKind) -> &'static str {
    match kind {
        InviteKind::Link => "LINK",
        InviteKind::Code => "CODE",
    }
}

fn weapon_name(kind: WireWeaponKind) -> &'static str {
    match kind {
        WireWeaponKind::Sword => "SWORD",
        WireWeaponKind::Bow => "BOW",
        WireWeaponKind::Greatsword => "GREATSWORD",
        WireWeaponKind::Spear => "SPEAR",
        WireWeaponKind::Crossbow => "CROSSBOW",
        WireWeaponKind::Rifle => "RIFLE",
    }
}

fn prompt_name(prompt: WirePrompt) -> String {
    match prompt {
        WirePrompt::Revive => "REVIVE".to_string(),
        WirePrompt::RepairTower => "REPAIR TOWER".to_string(),
        WirePrompt::RepairWagon => "REPAIR WAGON".to_string(),
        WirePrompt::Gather => "GATHER".to_string(),
        WirePrompt::OpenChest => "OPEN CHEST".to_string(),
        WirePrompt::TakeWeapon(kind) => format!("TAKE {}", weapon_name(kind)),
    }
}

fn structure_name(kind: WireStructureKind) -> &'static str {
    match kind {
        WireStructureKind::Watchtower => "WATCHTOWER",
        WireStructureKind::SlowTower => "SLOW TOWER",
        WireStructureKind::StunTower => "STUN TOWER",
        WireStructureKind::HasteTower => "HASTE TOWER",
        WireStructureKind::SwiftTower => "SWIFT TOWER",
    }
}

fn cannot_build(why: WireCannotBuild) -> &'static str {
    match why {
        WireCannotBuild::NotEnoughStash => "NOT ENOUGH IN THE STASH",
        WireCannotBuild::TowerLimit => "TOWER LIMIT REACHED",
        WireCannotBuild::OutsideVillage => "TOO FAR FROM THE WAGON",
        WireCannotBuild::TileTaken => "THE TILE IS TAKEN",
        WireCannotBuild::WouldBlockPath => "IT WOULD BLOCK THE WAY TO THE WAGON",
        WireCannotBuild::InCamp => "NOTHING CAN BE BUILT IN THE CAMP",
    }
}

fn reject(why: RejectReason) -> String {
    match why {
        RejectReason::RoomFull { capacity } => format!("Room is full ({capacity} / {capacity})"),
        RejectReason::BadRoomCode => "That room code is not valid".to_string(),
        RejectReason::BadName => "Name must be 1-12 letters, digits, spaces, - or _".to_string(),
        RejectReason::ServerFull => "The server is full. Try again later".to_string(),
        RejectReason::VersionMismatch { server } => format!(
            "Update or reload: the server speaks protocol {server}, this game speaks {PROTOCOL_VERSION}"
        ),
    }
}

fn name_problem(err: &NameError) -> String {
    match err {
        NameError::Empty => "Enter a name".to_string(),
        NameError::TooLong { max } => format!("Name is longer than {max} letters"),
        NameError::BadChar(c) => {
            format!("Name cannot contain '{c}'. Use letters, digits, spaces, - or _")
        }
    }
}

fn room_problem(err: &RoomCodeError) -> String {
    match err {
        RoomCodeError::Empty => "room code is empty".to_string(),
        RoomCodeError::TooLong { max } => format!("room code is longer than {max} characters"),
        RoomCodeError::BadChar(c) => {
            format!("room code contains '{c}'; use a-z, 0-9, - or _")
        }
    }
}

fn launch_problem(err: &LaunchError) -> String {
    match err {
        LaunchError::UnknownArgument(arg) => format!("unknown argument: {arg}"),
        LaunchError::MissingValue(flag) => format!("{flag} needs a value"),
        LaunchError::BadRoomCode(err) => room_problem(err),
        LaunchError::BadServerUrl(url) => {
            format!("server address must start with ws:// or wss://, got {url}")
        }
        LaunchError::BadLag(lag) => format!(
            "lag must be a round trip or round trip:jitter in milliseconds, with a round trip of 0-{MAX_ROUND_TRIP_MS} and a jitter no longer than the round trip (for example 150 or 150:50), got {lag}"
        ),
        LaunchError::BadProfile(profile) => {
            format!("--profile must be 1-{MAX_PROFILE_LEN} letters, digits, - or _, got {profile}")
        }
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
        Problem::Rejected(_) => "Join rejected",
        Problem::Disconnected(_) => "Disconnected",
        Problem::Unreachable { .. } => "Cannot reach the server",
        Problem::Failed { .. } => "Cannot start",
        Problem::TakenOver => "Seat taken over",
    }
}

fn disconnect(why: &Disconnect) -> String {
    match why {
        Disconnect::Closed => "the server closed the connection".to_string(),
        Disconnect::TooLarge { bytes, limit } => {
            format!("the server sent a message of {bytes} bytes, above the limit of {limit}")
        }
        Disconnect::BadMessage { detail } => format!("bad message from the server: {detail}"),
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
            "Could not open {server} ({}). Check the address and that the server is running.",
            disconnect(reason)
        ),
        Problem::Unreachable {
            server,
            reason: None,
        } => format!("Could not open {server}. Check the address and that the server is running."),
        Problem::Failed { fault } => {
            format!(
                "the server sent an unusable welcome: {}",
                welcome_fault(fault)
            )
        }
        Problem::TakenOver => "Another window took over this seat".to_string(),
    }
}
