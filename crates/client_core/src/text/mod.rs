//! 화면에 보이는 모든 문구입니다. 무엇을 말할지는 `Phrase`(문구의 종류와 값)이고, 어떤 글자로 말할지는 언어마다의 표(`en`, `ko`)입니다.
//!
//! 두 표는 `Phrase`를 빠짐없이 다루는 `match` 하나씩이고 다른 언어로 넘기는 `_`가 없으므로, 문구를 더하면 두 언어를 모두 쓸 때까지 컴파일되지 않습니다.
//! 서버와 프로토콜은 문구의 종류와 숫자만 보내고 글자를 만들지 않으며, 글자로 바꾸는 일은 이 모듈이 합니다.
//! 사람이 입력한 값(이름, 방 코드, 서버 주소)과 운영체제나 브라우저가 알려 준 오류의 설명, 프로토콜이 영어로 만든 입장 안내의 점검 설명(`WelcomeFault::OverLimit`)은 번역하지 않고 문구 안에 그대로 들어갑니다.

mod en;
mod ko;
mod width;

use caravan_protocol::{
    NameError, RejectReason, RoomCodeError, WireCannotBuild, WirePrompt, WireStructureKind,
    WireWeaponKind,
};

use crate::goal::Goal;
use crate::hud::InviteKind;
use crate::launch::LaunchError;
use crate::session::Problem;

pub use width::{display_width, pad_end, pad_start};

/// 화면에 쓰는 언어입니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lang {
    Ko,
    En,
}

impl Lang {
    /// 저장된 글자(`code`)를 언어로 되돌릴 때 찾는 모든 언어입니다.
    pub const ALL: [Lang; 2] = [Lang::Ko, Lang::En];

    /// 언어 칸과 `L`이 바꾸는 다음 언어입니다. 언어가 둘이므로 지금이 아닌 쪽입니다.
    pub fn other(self) -> Lang {
        match self {
            Lang::Ko => Lang::En,
            Lang::En => Lang::Ko,
        }
    }

    /// 기기에 저장하는 글자입니다. `from_code`가 같은 언어로 되돌립니다.
    pub fn code(self) -> &'static str {
        match self {
            Lang::Ko => "ko",
            Lang::En => "en",
        }
    }

    /// 저장된 글자를 언어로 되돌립니다. 모르는 글자이면 없습니다.
    pub fn from_code(code: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|lang| lang.code() == code)
    }

    /// 운영체제나 브라우저의 언어 태그(`ko`, `ko-KR`, `ko_KR.UTF-8`)에서 처음의 언어를 정합니다. 한국어이면 한국어이고, 그 밖의 모든 태그는 영어입니다.
    pub fn from_locale(tag: &str) -> Lang {
        let language = tag
            .split(['-', '_', '.', '@'])
            .next()
            .unwrap_or_default()
            .trim();
        if language.eq_ignore_ascii_case("ko") {
            Lang::Ko
        } else {
            Lang::En
        }
    }

    /// 그 언어를 그 언어로 부르는 이름입니다. 언어 칸이 어느 언어로 보이든 같은 글자입니다.
    pub fn endonym(self) -> &'static str {
        match self {
            Lang::Ko => "한국어",
            Lang::En => "English",
        }
    }

    /// 문구를 이 언어의 글자로 바꿉니다.
    pub fn say(self, phrase: &Phrase) -> String {
        match self {
            Lang::Ko => ko::say(phrase),
            Lang::En => en::say(phrase),
        }
    }
}

/// 글쇠에 적힌 이름입니다. 두 언어가 같은 글자를 쓰고, 키의 이름이 들어가는 모든 문구가 이 값을 씁니다.
const ENTER: &str = "Enter";
const ESC: &str = "Esc";
const TAB: &str = "Tab";
const ARROWS: &str = "← / →";
const PASTE: &str = "Ctrl+V / Cmd+V";

/// 키가 하는 일입니다. 조작 바의 칸과 조작법 창의 줄이 같은 목록을 씁니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Move,
    Attack,
    Sprint,
    /// 든 무기와 다른 칸의 무기를 바꿉니다.
    Swap,
    /// 부활, 수리, 채집, 상자 열기, 줍기입니다. 그때그때 하는 일은 서버가 정합니다.
    Act,
    Build,
    /// 건설할 포탑의 종류를 바꿉니다.
    CycleTower,
    Drop,
    Ready,
    /// 결과 화면에서 확인하고 야영지로 돌아갑니다.
    Confirm,
    Invite,
    Language,
    Help,
    Leave,
}

impl Control {
    /// 조작법 창에 위에서 아래로 적는 순서의 모든 키입니다.
    pub const ALL: [Control; 14] = [
        Control::Move,
        Control::Attack,
        Control::Sprint,
        Control::Swap,
        Control::Act,
        Control::Build,
        Control::CycleTower,
        Control::Drop,
        Control::Ready,
        Control::Confirm,
        Control::Invite,
        Control::Language,
        Control::Help,
        Control::Leave,
    ];

    /// 키의 이름입니다. 글쇠에 적힌 이름은 언어와 관계없이 같고, 마우스의 버튼만 언어마다 다릅니다.
    pub fn key(self, lang: Lang) -> String {
        match self {
            Control::Move => "WASD".to_string(),
            Control::Attack => lang.say(&Phrase::LeftClick),
            Control::Sprint => "Shift".to_string(),
            Control::Swap => "Q".to_string(),
            Control::Act => "F".to_string(),
            Control::Build => "B".to_string(),
            Control::CycleTower => "E".to_string(),
            Control::Drop => "G".to_string(),
            Control::Ready => "R".to_string(),
            Control::Confirm => ENTER.to_string(),
            Control::Invite => "C".to_string(),
            Control::Language => "L".to_string(),
            Control::Help => "H".to_string(),
            Control::Leave => ESC.to_string(),
        }
    }
}

/// 짧은 이름이 화면에 적히는 키입니다. 조작 바의 칸과 상태 줄의 두 키(`Help`, `Leave`)입니다.
/// `R` 칸은 준비했는지에 따라 달라지는 `Phrase::ReadyLabel`이 말하고, 나머지 키는 조작법 창의 줄에만 있으므로(`Control::ALL`, `Phrase::HelpWhat`) 짧은 이름이 없습니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NamedControl {
    Move,
    Attack,
    Sprint,
    Swap,
    Act,
    Build,
    Drop,
    Confirm,
    Help,
    Leave,
}

impl NamedControl {
    pub const ALL: [NamedControl; 10] = [
        NamedControl::Move,
        NamedControl::Attack,
        NamedControl::Sprint,
        NamedControl::Swap,
        NamedControl::Act,
        NamedControl::Build,
        NamedControl::Drop,
        NamedControl::Confirm,
        NamedControl::Help,
        NamedControl::Leave,
    ];

    /// 이 이름이 적히는 키입니다.
    pub fn control(self) -> Control {
        match self {
            NamedControl::Move => Control::Move,
            NamedControl::Attack => Control::Attack,
            NamedControl::Sprint => Control::Sprint,
            NamedControl::Swap => Control::Swap,
            NamedControl::Act => Control::Act,
            NamedControl::Build => Control::Build,
            NamedControl::Drop => Control::Drop,
            NamedControl::Confirm => Control::Confirm,
            NamedControl::Help => Control::Help,
            NamedControl::Leave => Control::Leave,
        }
    }
}

/// 결과 화면의 표에서 한 칸의 머리글입니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordColumn {
    Name,
    Kills,
    Revives,
    Downs,
    Deposited,
}

/// 화면에 나오는 문구 하나와 그 안의 값입니다. 글자는 `Lang::say`가 만듭니다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phrase {
    // 접속 상태
    /// 접속이 열리기를 기다리는 중입니다. `room`이 없으면 새 방을 만드는 입장입니다.
    Connecting {
        room: Option<String>,
    },
    /// 입장 요청을 보내고 답을 기다리는 중입니다.
    Joining {
        room: Option<String>,
    },
    Connected,
    /// 입장한 뒤 첫 스냅샷을 기다리는 중입니다.
    WaitingForSnapshot,
    /// 끝난 접속의 상태와 이유입니다.
    Problem(Problem),
    /// 입장이 거절된 이유입니다.
    Reject(RejectReason),

    // 시작 화면
    NameLabel,
    RoomLabel,
    LanguageLabel,
    RoomBlankHint,
    EnterCreate,
    EnterJoin,
    FormKeys,
    NameProblem(NameError),
    RoomProblem(RoomCodeError),
    LaunchProblem(LaunchError),
    ClipboardUnreadable,

    // 원정 중의 오른쪽 위
    Room(String),
    Expedition(u32),
    Stash(u32),
    Carry {
        carried: u32,
        capacity: u32,
    },
    /// 들 수 있는 만큼 들었으므로 마차로 가져가라는 안내가 붙습니다.
    CarryFull {
        carried: u32,
        capacity: u32,
    },
    DayOf {
        day: u32,
        day_count: u32,
    },
    NightOf {
        day: u32,
        day_count: u32,
    },
    Dawn,
    Camp,
    /// 낮이 끝나고 밤이 오기까지 남은 시간(초)입니다.
    NightIn(u32),
    WaveIn {
        wave: u32,
        wave_count: u32,
        secs: u32,
    },
    Wave {
        wave: u32,
        wave_count: u32,
    },
    BossIn(u32),
    Boss,
    /// 새벽이 끝나고 다음 낮이 오기까지 남은 시간(초)입니다.
    DayIn {
        day: u32,
        day_count: u32,
        secs: u32,
    },
    /// 공격 속도 버프의 이름입니다.
    Haste,
    /// 이동 속도 버프의 이름입니다.
    Swift,
    WeaponName(WireWeaponKind),
    /// 두 칸의 무기 가운데 비어 있는 칸입니다.
    EmptySlot,

    // 막대
    You {
        hp: u32,
        max_hp: u32,
    },
    YouDowned,
    YouDead,
    Stamina,
    Wagon {
        hp: u32,
        max_hp: u32,
    },
    BossHp {
        hp: u32,
        max_hp: u32,
    },
    AllyHp {
        id: u32,
        hp: u32,
        max_hp: u32,
    },
    AllyReviving {
        id: u32,
        percent: u32,
    },
    AllyDowned {
        id: u32,
        secs: u32,
    },
    AllyDead {
        id: u32,
    },
    Reviving {
        target: u32,
    },
    RepairingWagon {
        hp: u32,
        max_hp: u32,
    },
    RepairingTower {
        hp: u32,
        max_hp: u32,
    },
    Gathering {
        amount: u32,
        total: u32,
    },
    BuildingTower,
    OpeningChest,
    BeingRevived,

    // 아래 가운데
    /// F가 시작하는 일의 이름입니다. 키의 이름은 붙이지 않습니다.
    Prompt(WirePrompt),
    CannotBuild(WireCannotBuild),
    CannotRepairStash,
    DownedBeingRevived {
        secs: u32,
    },
    DownedBleeding {
        secs: u32,
    },
    BossComing {
        secs: u32,
    },

    // 조작 바와 조작법 창과 할 일 한 줄
    /// 마우스의 왼쪽 버튼입니다.
    LeftClick,
    /// 키가 하는 일의 짧은 이름입니다. 조작 바의 칸과 상태 줄에 적습니다.
    ControlName(NamedControl),
    /// 키가 하는 일의 설명입니다. 조작법 창의 줄에 적습니다.
    HelpWhat(Control),
    /// 건설 키가 지을 포탑의 이름과 비용이고, 바꾸는 키가 E라는 것입니다.
    BuildLabel {
        kind: WireStructureKind,
        cost: Option<u32>,
    },
    ReadyLabel {
        ready: bool,
    },
    /// 새 단계가 시작될 때 화면 위쪽에 4초 동안 보이는 할 일 한 줄입니다.
    Goal(Goal),

    // 야영지
    /// `C`로 하게 되는 일입니다.
    RoomCopy {
        room: String,
        kind: InviteKind,
    },
    /// `C`를 눌러서 복사한 직후의 알림입니다.
    RoomCopied {
        room: String,
        kind: InviteKind,
    },
    /// 명단에 아직 이름이 없는 플레이어입니다.
    PlayerNumber(u32),
    YouMark,
    Away,
    Ready,
    StartingIn(u32),

    // 결과 화면
    ExpeditionSuccess,
    ExpeditionFailed,
    Summary {
        day: u32,
        day_count: u32,
        elapsed_secs: u32,
        tower_kills: u32,
    },
    RecordHead(RecordColumn),
    WaitingForOthers {
        done: usize,
        required: usize,
    },
    BackToCamp {
        done: usize,
        required: usize,
    },
    BackToCampIn(u32),

    // 나가기 창
    LeaveTitle,
    LeaveKeys,

    // 화면 가장자리
    WagonAt(u32),
    BossAt(u32),
}

/// `872`초는 `14:32`이고 `307`초는 `05:07`입니다. 한 시간이 넘어도 분으로 셉니다.
fn clock(secs: u32) -> String {
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

#[cfg(test)]
mod tests;
