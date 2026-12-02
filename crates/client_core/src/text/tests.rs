use caravan_protocol::{
    Disconnect, NameError, RejectReason, RoomCodeError, WireCannotBuild, WirePrompt,
    WireStructureKind, WireWeaponKind,
};

use super::*;
use crate::goal::Goal;
use crate::session::WelcomeFault;

const WEAPONS: [WireWeaponKind; 6] = [
    WireWeaponKind::Sword,
    WireWeaponKind::Bow,
    WireWeaponKind::Greatsword,
    WireWeaponKind::Spear,
    WireWeaponKind::Crossbow,
    WireWeaponKind::Rifle,
];

const STRUCTURES: [WireStructureKind; 5] = [
    WireStructureKind::Watchtower,
    WireStructureKind::SlowTower,
    WireStructureKind::StunTower,
    WireStructureKind::HasteTower,
    WireStructureKind::SwiftTower,
];

const REFUSALS: [WireCannotBuild; 6] = [
    WireCannotBuild::NotEnoughStash,
    WireCannotBuild::TowerLimit,
    WireCannotBuild::OutsideVillage,
    WireCannotBuild::TileTaken,
    WireCannotBuild::WouldBlockPath,
    WireCannotBuild::InCamp,
];

/// 문구의 종류마다 그 종류의 값을 하나 이상 적은 표입니다. 왼쪽이 종류를 고르는 패턴이고 오른쪽이 그 종류의 값들입니다.
/// 이 표 하나에서 종류를 고르는 `kind_of`와 종류의 이름과 검사할 모든 문구(`every_phrase`)가 만들어집니다.
/// `kind_of`의 `match`에 `_`가 없으므로 `Phrase`에 종류를 더하면 이 표에 한 줄을 더할 때까지 컴파일되지 않고,
/// 더한 줄의 값이 곧 아래의 모든 검사가 읽는 문구가 됩니다. 한 줄에 값이 없거나 다른 종류의 값이 있으면 `every_kind_of_phrase_is_listed_with_values_of_its_own_kind`가 실패합니다.
///
/// 사람이 입력하는 값(방 코드, 서버 주소, 오류의 설명)은 영문자가 없는 값으로 넣어서, 한국어의 결과에 남은 영문자가 문구의 것인지 값의 것인지 구분할 수 있게 합니다.
/// 한 문구 안의 숫자는 서로 다른 값으로 넣어서, 두 값의 자리가 바뀌면 글자가 달라지게 합니다.
macro_rules! phrases {
    ($($kind:pat => $values:expr),+ $(,)?) => {
        /// 표의 줄마다의 이름입니다. 줄의 번호가 종류의 번호입니다.
        const KIND_NAMES: &[&str] = &[$(stringify!($kind)),+];

        /// 문구의 종류가 표의 몇 번째 줄인지입니다.
        fn kind_of(phrase: &Phrase) -> usize {
            match phrase {
                $($kind => KIND_NAMES.iter().position(|name| *name == stringify!($kind)).unwrap_or(usize::MAX)),+
            }
        }

        /// 표의 줄마다 그 줄의 값들입니다.
        fn values_by_kind() -> Vec<Vec<Phrase>> {
            vec![$($values.into_iter().collect()),+]
        }
    };
}

phrases! {
    Phrase::Connecting { .. } => [
        Phrase::Connecting { room: Some("123".to_string()) },
        Phrase::Connecting { room: None },
    ],
    Phrase::Joining { .. } => [
        Phrase::Joining { room: Some("123".to_string()) },
        Phrase::Joining { room: None },
    ],
    Phrase::Connected => [Phrase::Connected],
    Phrase::WaitingForSnapshot => [Phrase::WaitingForSnapshot],
    Phrase::Problem(_) => problems(),
    Phrase::Reject(_) => REJECTIONS.map(Phrase::Reject),
    Phrase::NameLabel => [Phrase::NameLabel],
    Phrase::RoomLabel => [Phrase::RoomLabel],
    Phrase::LanguageLabel => [Phrase::LanguageLabel],
    Phrase::RoomBlankHint => [Phrase::RoomBlankHint],
    Phrase::EnterCreate => [Phrase::EnterCreate],
    Phrase::EnterJoin => [Phrase::EnterJoin],
    Phrase::FormKeys => [Phrase::FormKeys],
    Phrase::NameProblem(_) => [
        NameError::Empty,
        NameError::TooLong { max: 12 },
        NameError::BadChar('!'),
    ]
    .map(Phrase::NameProblem),
    Phrase::RoomProblem(_) => [
        RoomCodeError::Empty,
        RoomCodeError::TooLong { max: 16 },
        RoomCodeError::BadChar('!'),
    ]
    .map(Phrase::RoomProblem),
    Phrase::LaunchProblem(_) => [
        LaunchError::UnknownArgument("--123".to_string()),
        LaunchError::MissingValue("--room"),
        LaunchError::BadRoomCode(RoomCodeError::BadChar('!')),
        LaunchError::BadServerUrl("123".to_string()),
        LaunchError::BadLag("123".to_string()),
        LaunchError::BadProfile("123".to_string()),
    ]
    .map(Phrase::LaunchProblem),
    Phrase::ClipboardUnreadable => [Phrase::ClipboardUnreadable],
    Phrase::Room(_) => [Phrase::Room("123".to_string())],
    Phrase::Expedition(_) => [Phrase::Expedition(2)],
    Phrase::Stash(_) => [Phrase::Stash(7)],
    Phrase::Carry { .. } => [Phrase::Carry { carried: 3, capacity: 10 }],
    Phrase::CarryFull { .. } => [Phrase::CarryFull { carried: 10, capacity: 12 }],
    Phrase::DayOf { .. } => [Phrase::DayOf { day: 1, day_count: 3 }],
    Phrase::NightOf { .. } => [Phrase::NightOf { day: 1, day_count: 3 }],
    Phrase::Dawn => [Phrase::Dawn],
    Phrase::Camp => [Phrase::Camp],
    Phrase::NightIn(_) => [Phrase::NightIn(73)],
    Phrase::WaveIn { .. } => [Phrase::WaveIn { wave: 1, wave_count: 3, secs: 4 }],
    Phrase::Wave { .. } => [Phrase::Wave { wave: 2, wave_count: 3 }],
    Phrase::BossIn(_) => [Phrase::BossIn(5)],
    Phrase::Boss => [Phrase::Boss],
    Phrase::DayIn { .. } => [Phrase::DayIn { day: 2, day_count: 3, secs: 1 }],
    Phrase::Haste => [Phrase::Haste],
    Phrase::Swift => [Phrase::Swift],
    Phrase::WeaponName(_) => WEAPONS.map(Phrase::WeaponName),
    Phrase::EmptySlot => [Phrase::EmptySlot],
    Phrase::You { .. } => [Phrase::You { hp: 72, max_hp: 100 }],
    Phrase::YouDowned => [Phrase::YouDowned],
    Phrase::YouDead => [Phrase::YouDead],
    Phrase::Stamina => [Phrase::Stamina],
    Phrase::Wagon { .. } => [Phrase::Wagon { hp: 400, max_hp: 500 }],
    Phrase::BossHp { .. } => [Phrase::BossHp { hp: 9000, max_hp: 12000 }],
    Phrase::AllyHp { .. } => [Phrase::AllyHp { id: 2, hp: 40, max_hp: 100 }],
    Phrase::AllyReviving { .. } => [Phrase::AllyReviving { id: 2, percent: 40 }],
    Phrase::AllyDowned { .. } => [Phrase::AllyDowned { id: 3, secs: 23 }],
    Phrase::AllyDead { .. } => [Phrase::AllyDead { id: 4 }],
    Phrase::Reviving { .. } => [Phrase::Reviving { target: 2 }],
    Phrase::RepairingWagon { .. } => [Phrase::RepairingWagon { hp: 300, max_hp: 500 }],
    Phrase::RepairingTower { .. } => [Phrase::RepairingTower { hp: 250, max_hp: 300 }],
    Phrase::Gathering { .. } => [Phrase::Gathering { amount: 9, total: 15 }],
    Phrase::BuildingTower => [Phrase::BuildingTower],
    Phrase::OpeningChest => [Phrase::OpeningChest],
    Phrase::BeingRevived => [Phrase::BeingRevived],
    Phrase::Prompt(_) => prompts(),
    Phrase::CannotBuild(_) => REFUSALS.map(Phrase::CannotBuild),
    Phrase::CannotRepairStash => [Phrase::CannotRepairStash],
    Phrase::DownedBeingRevived { .. } => [Phrase::DownedBeingRevived { secs: 23 }],
    Phrase::DownedBleeding { .. } => [Phrase::DownedBleeding { secs: 23 }],
    Phrase::BossComing { .. } => [Phrase::BossComing { secs: 5 }],
    Phrase::LeftClick => [Phrase::LeftClick],
    Phrase::ControlName(_) => NamedControl::ALL.map(Phrase::ControlName),
    Phrase::HelpWhat(_) => Control::ALL.map(Phrase::HelpWhat),
    Phrase::BuildLabel { .. } => STRUCTURES.into_iter().flat_map(|kind| {
        [
            Phrase::BuildLabel { kind, cost: Some(15) },
            Phrase::BuildLabel { kind, cost: None },
        ]
    }),
    Phrase::ReadyLabel { .. } => [
        Phrase::ReadyLabel { ready: false },
        Phrase::ReadyLabel { ready: true },
    ],
    Phrase::Goal(_) => [Goal::Camp, Goal::Day, Goal::Night, Goal::Boss].map(Phrase::Goal),
    Phrase::RoomCopy { .. } => [InviteKind::Link, InviteKind::Code]
        .map(|kind| Phrase::RoomCopy { room: "123".to_string(), kind }),
    Phrase::RoomCopied { .. } => [InviteKind::Link, InviteKind::Code]
        .map(|kind| Phrase::RoomCopied { room: "123".to_string(), kind }),
    Phrase::PlayerNumber(_) => [Phrase::PlayerNumber(3)],
    Phrase::YouMark => [Phrase::YouMark],
    Phrase::Away => [Phrase::Away],
    Phrase::Ready => [Phrase::Ready],
    Phrase::StartingIn(_) => [Phrase::StartingIn(3)],
    Phrase::ExpeditionSuccess => [Phrase::ExpeditionSuccess],
    Phrase::ExpeditionFailed => [Phrase::ExpeditionFailed],
    Phrase::Summary { .. } => [Phrase::Summary {
        day: 2,
        day_count: 3,
        elapsed_secs: 872,
        tower_kills: 41,
    }],
    Phrase::RecordHead(_) => [
        RecordColumn::Name,
        RecordColumn::Kills,
        RecordColumn::Revives,
        RecordColumn::Downs,
        RecordColumn::Deposited,
    ]
    .map(Phrase::RecordHead),
    Phrase::WaitingForOthers { .. } => [Phrase::WaitingForOthers { done: 1, required: 2 }],
    Phrase::BackToCamp { .. } => [Phrase::BackToCamp { done: 1, required: 2 }],
    Phrase::BackToCampIn(_) => [Phrase::BackToCampIn(60)],
    Phrase::LeaveTitle => [Phrase::LeaveTitle],
    Phrase::LeaveKeys => [Phrase::LeaveKeys],
    Phrase::WagonAt(_) => [Phrase::WagonAt(23)],
    Phrase::BossAt(_) => [Phrase::BossAt(17)],
}

const REJECTIONS: [RejectReason; 5] = [
    RejectReason::RoomFull { capacity: 4 },
    RejectReason::BadRoomCode,
    RejectReason::BadName,
    RejectReason::ServerFull,
    RejectReason::VersionMismatch { server: 9 },
];

/// 끝난 접속의 상태와 이유마다 하나씩입니다.
fn problems() -> Vec<Phrase> {
    let mut all: Vec<Phrase> = REJECTIONS
        .into_iter()
        .map(|why| Phrase::Problem(Problem::Rejected(why)))
        .collect();
    for why in [
        Disconnect::Closed,
        Disconnect::TooLarge {
            bytes: 300_000,
            limit: 262_144,
        },
        Disconnect::BadMessage {
            detail: "123".to_string(),
        },
        Disconnect::Transport("123".to_string()),
    ] {
        all.push(Phrase::Problem(Problem::Disconnected(why)));
    }
    for reason in [Some(Disconnect::Transport("123".to_string())), None] {
        all.push(Phrase::Problem(Problem::Unreachable {
            server: "ws://1.2.3.4:5".to_string(),
            reason,
        }));
    }
    for fault in [
        WelcomeFault::OverLimit("123".to_string()),
        WelcomeFault::BadRoomCode(RoomCodeError::BadChar('!')),
    ] {
        all.push(Phrase::Problem(Problem::Failed { fault }));
    }
    all.push(Phrase::Problem(Problem::TakenOver));
    all
}

/// F가 시작하는 일마다 하나씩이고, 줍기는 무기마다 하나씩입니다.
fn prompts() -> Vec<Phrase> {
    let mut all: Vec<Phrase> = [
        WirePrompt::Revive,
        WirePrompt::RepairTower,
        WirePrompt::RepairWagon,
        WirePrompt::Gather,
        WirePrompt::OpenChest,
    ]
    .into_iter()
    .map(Phrase::Prompt)
    .collect();
    all.extend(WEAPONS.map(|kind| Phrase::Prompt(WirePrompt::TakeWeapon(kind))));
    all
}

/// 검사할 모든 문구입니다. 표(`phrases!`)의 모든 줄의 값을 이어 붙인 것입니다.
fn every_phrase() -> Vec<Phrase> {
    values_by_kind().into_iter().flatten().collect()
}

/// 키의 이름이나 실행 인자의 이름이어서 한국어의 문구에도 그대로 쓰는 영문자의 낱말입니다.
const KEYS_AND_FLAGS: [&str; 24] = [
    "Enter", "Esc", "Tab", "Ctrl", "Cmd", "V", "C", "R", "Q", "F", "G", "P", "H", "L", "B", "E",
    "WASD", "Shift", "ws", "wss", "a", "z", "room", "lag",
];

/// 문구에 들어 있는 영문자의 낱말입니다. 키의 이름과 실행 인자의 이름은 뺍니다.
fn english_words(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_ascii_alphabetic())
        .filter(|word| !word.is_empty() && !KEYS_AND_FLAGS.contains(word) && *word != "profile")
        .collect()
}

#[test]
fn every_kind_of_phrase_is_listed_with_values_of_its_own_kind() {
    let by_kind = values_by_kind();
    assert_eq!(by_kind.len(), KIND_NAMES.len());
    for (index, values) in by_kind.iter().enumerate() {
        assert!(
            !values.is_empty(),
            "the line for {} has no value, so the tests below never say it",
            KIND_NAMES[index]
        );
        for value in values {
            assert_eq!(
                kind_of(value),
                index,
                "{value:?} is listed on the line for {}",
                KIND_NAMES[index]
            );
        }
    }
}

/// 글에 든 숫자를 나온 차례대로 돌려줍니다. 이어진 숫자는 하나입니다.
fn numbers(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_ascii_digit())
        .filter(|number| !number.is_empty())
        .collect()
}

#[test]
fn both_languages_say_the_numbers_of_a_phrase_in_the_same_order() {
    for phrase in every_phrase() {
        let (ko, en) = (Lang::Ko.say(&phrase), Lang::En.say(&phrase));
        assert_eq!(numbers(&ko), numbers(&en), "{phrase:?}: {ko} / {en}");
    }
}

#[test]
fn every_phrase_is_said_in_both_languages_and_the_two_are_not_the_same_text() {
    for phrase in every_phrase() {
        let ko = Lang::Ko.say(&phrase);
        let en = Lang::En.say(&phrase);
        assert!(!ko.is_empty() && !en.is_empty(), "{phrase:?}");
        assert_ne!(ko, en, "{phrase:?} reads the same in both languages");
    }
}

#[test]
fn the_korean_text_has_hangul_and_no_english_word_besides_key_names() {
    for phrase in every_phrase() {
        let ko = Lang::Ko.say(&phrase);
        // 「2P  40 / 100」처럼 플레이어 번호와 숫자만 있는 문구는 한글이 없어도 한국어의 표기입니다.
        if !matches!(phrase, Phrase::AllyHp { .. }) {
            assert!(
                ko.chars().any(|c| ('가'..='힣').contains(&c)),
                "{phrase:?} has no hangul: {ko}"
            );
        }
        assert_eq!(
            english_words(&ko),
            Vec::<&str>::new(),
            "{phrase:?} mixes English into Korean: {ko}"
        );
    }
}

/// 글쇠에 적힌 이름입니다. 어느 문구든 이 이름을 글쇠에 적힌 대로 씁니다.
const KEY_NAMES: [&str; 6] = ["Enter", "Esc", "Tab", "Ctrl", "Cmd", "Shift"];

#[test]
fn every_phrase_in_both_languages_spells_a_key_name_the_way_the_keycap_does() {
    for lang in Lang::ALL {
        for phrase in every_phrase() {
            let text = lang.say(&phrase);
            let words = text
                .split(|c: char| !c.is_ascii_alphabetic())
                .filter(|word| !word.is_empty());
            for word in words {
                if let Some(name) = KEY_NAMES
                    .iter()
                    .find(|name| name.eq_ignore_ascii_case(word))
                {
                    assert_eq!(word, *name, "{lang:?} {phrase:?}: {text}");
                }
            }
        }
    }
}

#[test]
fn the_form_keys_name_the_arrow_keys_with_the_same_symbols_in_both_languages() {
    for lang in Lang::ALL {
        let text = lang.say(&Phrase::FormKeys);
        assert!(text.contains("← / →"), "{lang:?}: {text}");
    }
}

#[test]
fn the_english_text_has_no_hangul() {
    for phrase in every_phrase() {
        let en = Lang::En.say(&phrase);
        assert!(
            !en.chars().any(|c| ('가'..='힣').contains(&c)),
            "{phrase:?}: {en}"
        );
    }
}

#[test]
fn the_names_of_what_the_player_holds_and_builds_are_different_for_every_kind_in_both_languages() {
    for lang in Lang::ALL {
        let weapons: std::collections::BTreeSet<String> = WEAPONS
            .into_iter()
            .map(|kind| lang.say(&Phrase::WeaponName(kind)))
            .collect();
        assert_eq!(weapons.len(), WEAPONS.len(), "{lang:?}");
        let structures: std::collections::BTreeSet<String> = STRUCTURES
            .into_iter()
            .map(|kind| lang.say(&Phrase::BuildLabel { kind, cost: None }))
            .collect();
        assert_eq!(structures.len(), STRUCTURES.len(), "{lang:?}");
        let refusals: std::collections::BTreeSet<String> = REFUSALS
            .into_iter()
            .map(|why| lang.say(&Phrase::CannotBuild(why)))
            .collect();
        assert_eq!(refusals.len(), REFUSALS.len(), "{lang:?}");
    }
}

#[test]
fn a_value_a_person_typed_is_not_translated() {
    let room = "k7m2q".to_string();
    assert_eq!(Lang::Ko.say(&Phrase::Room(room.clone())), "방 k7m2q");
    assert_eq!(Lang::En.say(&Phrase::Room(room.clone())), "ROOM k7m2q");
    assert_eq!(
        Lang::Ko.say(&Phrase::Joining { room: Some(room) }),
        "방 k7m2q에 입장하는 중..."
    );
    assert_eq!(
        Lang::Ko.say(&Phrase::Problem(Problem::Disconnected(
            Disconnect::Transport("Connection refused".to_string())
        ))),
        "접속이 끊겼습니다: Connection refused",
        "what the operating system said stays as it was said"
    );
}

#[test]
fn korean_names_for_the_screen_use_the_words_of_the_game() {
    let say = |phrase| Lang::Ko.say(&phrase);
    assert_eq!(
        say(Phrase::DayOf {
            day: 1,
            day_count: 3
        }),
        "낮 1 / 3"
    );
    assert_eq!(say(Phrase::Stash(10)), "보관함  10");
    assert_eq!(
        say(Phrase::Carry {
            carried: 0,
            capacity: 10
        }),
        "소지  0 / 10"
    );
    assert_eq!(
        say(Phrase::Wagon {
            hp: 500,
            max_hp: 500
        }),
        "마차  500 / 500"
    );
    assert_eq!(say(Phrase::ReadyLabel { ready: false }), "준비");
    assert_eq!(say(Phrase::ReadyLabel { ready: true }), "준비 취소");
    assert_eq!(say(Phrase::Ready), "준비 완료");
}

#[test]
fn the_language_of_a_tag_is_korean_only_for_korean() {
    for tag in [
        "ko",
        "ko-KR",
        "ko_KR.UTF-8",
        "KO",
        "ko@euro",
        "ko-Kore-KR",
        " ko ",
    ] {
        assert_eq!(Lang::from_locale(tag), Lang::Ko, "{tag:?}");
    }
    for tag in [
        "en",
        "en-US",
        "ja-JP",
        "zh-Hans-KR",
        "kok",
        "",
        "-",
        "_KR",
        "korean",
    ] {
        assert_eq!(Lang::from_locale(tag), Lang::En, "{tag:?}");
    }
}

#[test]
fn a_language_comes_back_from_its_saved_code_and_the_other_one_is_the_other() {
    for lang in Lang::ALL {
        assert_eq!(Lang::from_code(lang.code()), Some(lang));
        assert_ne!(lang.other(), lang);
        assert_eq!(lang.other().other(), lang);
    }
    assert_eq!(Lang::from_code("fr"), None);
    assert_eq!(Lang::from_code(""), None);
    assert_eq!(Lang::from_code("KO"), None, "the saved code is exact");
}

#[test]
fn the_name_of_a_language_is_the_same_whichever_language_is_shown() {
    assert_eq!(Lang::Ko.endonym(), "한국어");
    assert_eq!(Lang::En.endonym(), "English");
}

#[test]
fn a_hangul_letter_takes_two_cells_and_the_others_one() {
    assert_eq!(display_width("KANG"), 4);
    assert_eq!(display_width("기태"), 4);
    assert_eq!(display_width("기태 7"), 6);
    assert_eq!(display_width(""), 0);
    assert_eq!(display_width("ㄱ"), 2, "a jamo has the width of a syllable");
    assert_eq!(display_width("-_ 9"), 4);
}

#[test]
fn padding_fills_the_cells_that_are_left_and_never_cuts() {
    assert_eq!(pad_end("기태", 6), "기태  ");
    assert_eq!(pad_start("기태", 6), "  기태");
    assert_eq!(pad_end("KANG", 6), "KANG  ");
    assert_eq!(pad_start("7", 3), "  7");
    assert_eq!(pad_end("기태기태", 3), "기태기태");
    assert_eq!(pad_start("기태기태", 3), "기태기태");
}

#[test]
fn every_weapon_has_its_own_name_on_the_screen() {
    let names = |lang: Lang| -> Vec<String> {
        WEAPONS
            .into_iter()
            .map(|kind| lang.say(&Phrase::WeaponName(kind)))
            .collect()
    };
    assert_eq!(
        names(Lang::En),
        ["SWORD", "BOW", "GREATSWORD", "SPEAR", "CROSSBOW", "RIFLE"]
    );
    assert_eq!(names(Lang::Ko), ["검", "활", "대검", "창", "석궁", "소총"]);
}

#[test]
fn every_tower_kind_has_its_own_name_on_the_screen() {
    let names = |lang: Lang| -> Vec<String> {
        STRUCTURES
            .into_iter()
            .map(|kind| {
                lang.say(&Phrase::BuildLabel {
                    kind,
                    cost: Some(15),
                })
            })
            .collect()
    };
    assert_eq!(
        names(Lang::En),
        [
            "WATCHTOWER 15 [E]",
            "SLOW TOWER 15 [E]",
            "STUN TOWER 15 [E]",
            "HASTE TOWER 15 [E]",
            "SWIFT TOWER 15 [E]"
        ]
    );
    assert_eq!(
        names(Lang::Ko),
        [
            "감시탑 15 [E]",
            "감속탑 15 [E]",
            "기절탑 15 [E]",
            "공속탑 15 [E]",
            "이속탑 15 [E]"
        ]
    );
}

#[test]
fn every_reason_a_join_can_be_refused_has_a_line_for_the_start_screen() {
    let say = |lang: Lang, why| lang.say(&Phrase::Reject(why));
    assert_eq!(
        say(Lang::En, RejectReason::RoomFull { capacity: 4 }),
        "Room is full (4 / 4)"
    );
    assert_eq!(
        say(Lang::En, RejectReason::BadRoomCode),
        "That room code is not valid"
    );
    assert!(say(Lang::En, RejectReason::BadName).starts_with("Name must be"));
    assert_eq!(
        say(Lang::En, RejectReason::ServerFull),
        "The server is full. Try again later"
    );
    let old = say(Lang::En, RejectReason::VersionMismatch { server: 9 });
    assert!(
        old.contains("Update or reload") && old.contains('9'),
        "{old}"
    );

    assert_eq!(
        say(Lang::Ko, RejectReason::RoomFull { capacity: 4 }),
        "방이 가득 찼습니다 (4 / 4)"
    );
    assert_eq!(
        say(Lang::Ko, RejectReason::BadRoomCode),
        "올바르지 않은 방 코드입니다"
    );
    assert!(say(Lang::Ko, RejectReason::BadName).contains("한글"));
    let old = say(Lang::Ko, RejectReason::VersionMismatch { server: 9 });
    assert!(old.contains("업데이트") && old.contains('9'), "{old}");
}
