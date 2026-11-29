use caravan_protocol::{
    Disconnect, NameError, RejectReason, RoomCodeError, WireCannotBuild, WireStructureKind,
    WireWeaponKind,
};

use super::*;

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

/// 모든 문구의 종류를 값과 함께 하나 이상 적은 목록입니다. 사람이 입력하는 값(방 코드, 서버 주소, 오류의 설명)은 영문자가 없는 값으로 넣어서,
/// 한국어의 결과에 남은 영문자가 문구의 것인지 값의 것인지 구분할 수 있게 합니다.
/// 한 문구 안의 숫자는 서로 다른 값으로 넣어서, 두 값의 자리가 바뀌면 글자가 달라지게 합니다. 종류가 빠지면 `every_kind_of_phrase_is_in_the_list`가 실패합니다.
fn every_phrase() -> Vec<Phrase> {
    let mut all = vec![
        Phrase::Connecting {
            room: Some("123".to_string()),
        },
        Phrase::Connecting { room: None },
        Phrase::Joining {
            room: Some("123".to_string()),
        },
        Phrase::Joining { room: None },
        Phrase::Connected,
        Phrase::WaitingForSnapshot,
        Phrase::NameLabel,
        Phrase::RoomLabel,
        Phrase::LanguageLabel,
        Phrase::RoomBlankHint,
        Phrase::EnterCreate,
        Phrase::EnterJoin,
        Phrase::FormKeys,
        Phrase::ClipboardUnreadable,
        Phrase::Room("123".to_string()),
        Phrase::Expedition(2),
        Phrase::Stash(7),
        Phrase::Carry {
            carried: 3,
            capacity: 10,
        },
        Phrase::CarryFull {
            carried: 10,
            capacity: 12,
        },
        Phrase::DayOf {
            day: 1,
            day_count: 3,
        },
        Phrase::NightOf {
            day: 1,
            day_count: 3,
        },
        Phrase::Dawn,
        Phrase::Camp,
        Phrase::NightIn(73),
        Phrase::WaveIn {
            wave: 1,
            wave_count: 3,
            secs: 4,
        },
        Phrase::Wave {
            wave: 2,
            wave_count: 3,
        },
        Phrase::BossIn(5),
        Phrase::Boss,
        Phrase::DayIn {
            day: 2,
            day_count: 3,
            secs: 1,
        },
        Phrase::DropWeapon,
        Phrase::Haste,
        Phrase::Swift,
        Phrase::You {
            hp: 72,
            max_hp: 100,
        },
        Phrase::YouDowned,
        Phrase::YouDead,
        Phrase::Stamina,
        Phrase::Wagon {
            hp: 400,
            max_hp: 500,
        },
        Phrase::BossHp {
            hp: 9000,
            max_hp: 12000,
        },
        Phrase::AllyHp {
            id: 2,
            hp: 40,
            max_hp: 100,
        },
        Phrase::AllyReviving { id: 2, percent: 40 },
        Phrase::AllyDowned { id: 3, secs: 23 },
        Phrase::AllyDead { id: 4 },
        Phrase::Reviving { target: 2 },
        Phrase::RepairingWagon {
            hp: 300,
            max_hp: 500,
        },
        Phrase::RepairingTower {
            hp: 250,
            max_hp: 300,
        },
        Phrase::Gathering {
            amount: 9,
            total: 15,
        },
        Phrase::BuildingTower,
        Phrase::OpeningChest,
        Phrase::BeingRevived,
        Phrase::OpenChest,
        Phrase::CannotRepairStash,
        Phrase::DownedBeingRevived { secs: 23 },
        Phrase::DownedBleeding { secs: 23 },
        Phrase::BossComing { secs: 5 },
        Phrase::PlayerNumber(3),
        Phrase::YouMark,
        Phrase::Away,
        Phrase::Ready,
        Phrase::ReadyHint { ready: false },
        Phrase::ReadyHint { ready: true },
        Phrase::StartingIn(3),
        Phrase::ExpeditionSuccess,
        Phrase::ExpeditionFailed,
        Phrase::Summary {
            day: 2,
            day_count: 3,
            elapsed_secs: 872,
            tower_kills: 41,
        },
        Phrase::WaitingForOthers {
            done: 1,
            required: 2,
        },
        Phrase::BackToCamp {
            done: 1,
            required: 2,
        },
        Phrase::BackToCampIn(60),
        Phrase::LeaveTitle,
        Phrase::LeaveKeys,
        Phrase::WagonAt(23),
        Phrase::BossAt(17),
    ];
    for kind in [InviteKind::Link, InviteKind::Code] {
        all.push(Phrase::RoomCopy {
            room: "123".to_string(),
            kind,
        });
        all.push(Phrase::RoomCopied {
            room: "123".to_string(),
            kind,
        });
    }
    for column in [
        RecordColumn::Name,
        RecordColumn::Kills,
        RecordColumn::Revives,
        RecordColumn::Downs,
        RecordColumn::Deposited,
    ] {
        all.push(Phrase::RecordHead(column));
    }
    for kind in WEAPONS {
        all.push(Phrase::WeaponName(kind));
        all.push(Phrase::TakeWeapon(kind));
        all.push(Phrase::Weapons {
            held: kind,
            spare: None,
        });
        all.push(Phrase::Weapons {
            held: kind,
            spare: Some(WireWeaponKind::Sword),
        });
    }
    for kind in STRUCTURES {
        all.push(Phrase::Build {
            kind,
            cost: Some(15),
        });
        all.push(Phrase::Build { kind, cost: None });
    }
    for why in REFUSALS {
        all.push(Phrase::CannotBuild(why));
    }
    for why in [
        RejectReason::RoomFull { capacity: 4 },
        RejectReason::BadRoomCode,
        RejectReason::BadName,
        RejectReason::ServerFull,
        RejectReason::VersionMismatch { server: 9 },
    ] {
        all.push(Phrase::Reject(why));
        all.push(Phrase::Problem(Problem::Rejected(why)));
    }
    for err in [
        NameError::Empty,
        NameError::TooLong { max: 12 },
        NameError::BadChar('!'),
    ] {
        all.push(Phrase::NameProblem(err));
    }
    for err in [
        RoomCodeError::Empty,
        RoomCodeError::TooLong { max: 16 },
        RoomCodeError::BadChar('!'),
    ] {
        all.push(Phrase::RoomProblem(err));
    }
    for err in [
        LaunchError::UnknownArgument("--123".to_string()),
        LaunchError::MissingValue("--room"),
        LaunchError::BadRoomCode(RoomCodeError::BadChar('!')),
        LaunchError::BadServerUrl("123".to_string()),
        LaunchError::BadProfile("123".to_string()),
    ] {
        all.push(Phrase::LaunchProblem(err));
    }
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
    all.push(Phrase::Problem(Problem::Failed {
        detail: "123".to_string(),
    }));
    all.push(Phrase::Problem(Problem::TakenOver));
    all
}

/// 키의 이름이나 실행 인자의 이름이어서 한국어의 문구에도 그대로 쓰는 영문자의 낱말입니다.
const KEYS_AND_FLAGS: [&str; 17] = [
    "Enter", "Esc", "Tab", "Ctrl", "Cmd", "V", "C", "R", "Q", "F", "G", "P", "ws", "wss", "a", "z",
    "room",
];

/// 문구에 들어 있는 영문자의 낱말입니다. 키의 이름과 실행 인자의 이름은 뺍니다.
fn english_words(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_ascii_alphabetic())
        .filter(|word| !word.is_empty() && !KEYS_AND_FLAGS.contains(word) && *word != "profile")
        .collect()
}

/// 문구의 종류마다 하나씩 다른 번호입니다. `match`에 `_`가 없으므로 `Phrase`에 종류를 더하면 여기서 컴파일되지 않고,
/// 번호를 붙이면서 `KINDS_OF_PHRASE`와 `every_phrase`도 고치게 됩니다.
fn kind_of(phrase: &Phrase) -> usize {
    match phrase {
        Phrase::Connecting { .. } => 0,
        Phrase::Joining { .. } => 1,
        Phrase::Connected => 2,
        Phrase::WaitingForSnapshot => 3,
        Phrase::Problem(_) => 4,
        Phrase::Reject(_) => 5,
        Phrase::NameLabel => 6,
        Phrase::RoomLabel => 7,
        Phrase::LanguageLabel => 8,
        Phrase::RoomBlankHint => 9,
        Phrase::EnterCreate => 10,
        Phrase::EnterJoin => 11,
        Phrase::FormKeys => 12,
        Phrase::NameProblem(_) => 13,
        Phrase::RoomProblem(_) => 14,
        Phrase::LaunchProblem(_) => 15,
        Phrase::ClipboardUnreadable => 16,
        Phrase::Room(_) => 17,
        Phrase::Expedition(_) => 18,
        Phrase::Stash(_) => 19,
        Phrase::Carry { .. } => 20,
        Phrase::CarryFull { .. } => 21,
        Phrase::DayOf { .. } => 22,
        Phrase::NightOf { .. } => 23,
        Phrase::Dawn => 24,
        Phrase::Camp => 25,
        Phrase::NightIn(_) => 26,
        Phrase::WaveIn { .. } => 27,
        Phrase::Wave { .. } => 28,
        Phrase::BossIn(_) => 29,
        Phrase::Boss => 30,
        Phrase::DayIn { .. } => 31,
        Phrase::Weapons { .. } => 32,
        Phrase::DropWeapon => 33,
        Phrase::Haste => 34,
        Phrase::Swift => 35,
        Phrase::Build { .. } => 36,
        Phrase::WeaponName(_) => 37,
        Phrase::You { .. } => 38,
        Phrase::YouDowned => 39,
        Phrase::YouDead => 40,
        Phrase::Stamina => 41,
        Phrase::Wagon { .. } => 42,
        Phrase::BossHp { .. } => 43,
        Phrase::AllyHp { .. } => 44,
        Phrase::AllyReviving { .. } => 45,
        Phrase::AllyDowned { .. } => 46,
        Phrase::AllyDead { .. } => 47,
        Phrase::Reviving { .. } => 48,
        Phrase::RepairingWagon { .. } => 49,
        Phrase::RepairingTower { .. } => 50,
        Phrase::Gathering { .. } => 51,
        Phrase::BuildingTower => 52,
        Phrase::OpeningChest => 53,
        Phrase::BeingRevived => 54,
        Phrase::OpenChest => 55,
        Phrase::TakeWeapon(_) => 56,
        Phrase::CannotBuild(_) => 57,
        Phrase::CannotRepairStash => 58,
        Phrase::DownedBeingRevived { .. } => 59,
        Phrase::DownedBleeding { .. } => 60,
        Phrase::BossComing { .. } => 61,
        Phrase::RoomCopy { .. } => 62,
        Phrase::RoomCopied { .. } => 63,
        Phrase::PlayerNumber(_) => 64,
        Phrase::YouMark => 65,
        Phrase::Away => 66,
        Phrase::Ready => 67,
        Phrase::ReadyHint { .. } => 68,
        Phrase::StartingIn(_) => 69,
        Phrase::ExpeditionSuccess => 70,
        Phrase::ExpeditionFailed => 71,
        Phrase::Summary { .. } => 72,
        Phrase::RecordHead(_) => 73,
        Phrase::WaitingForOthers { .. } => 74,
        Phrase::BackToCamp { .. } => 75,
        Phrase::BackToCampIn(_) => 76,
        Phrase::LeaveTitle => 77,
        Phrase::LeaveKeys => 78,
        Phrase::WagonAt(_) => 79,
        Phrase::BossAt(_) => 80,
    }
}

/// `kind_of`가 붙이는 번호의 수입니다.
const KINDS_OF_PHRASE: usize = 81;

#[test]
fn every_kind_of_phrase_is_in_the_list() {
    let listed: std::collections::BTreeSet<usize> = every_phrase().iter().map(kind_of).collect();
    let missing: Vec<usize> = (0..KINDS_OF_PHRASE)
        .filter(|kind| !listed.contains(kind))
        .collect();
    assert_eq!(
        missing,
        Vec::<usize>::new(),
        "these kinds have no phrase in `every_phrase`, so the tests below never say them"
    );
    assert_eq!(listed.len(), KINDS_OF_PHRASE, "a number is used twice");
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
            .map(|kind| lang.say(&Phrase::Build { kind, cost: None }))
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
    assert_eq!(say(Phrase::ReadyHint { ready: false }), "R  준비");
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
            .map(|kind| lang.say(&Phrase::Build { kind, cost: None }))
            .collect()
    };
    assert_eq!(
        names(Lang::En),
        [
            "BUILD  WATCHTOWER",
            "BUILD  SLOW TOWER",
            "BUILD  STUN TOWER",
            "BUILD  HASTE TOWER",
            "BUILD  SWIFT TOWER"
        ]
    );
    assert_eq!(
        names(Lang::Ko),
        [
            "건설  감시탑",
            "건설  감속탑",
            "건설  기절탑",
            "건설  공속탑",
            "건설  이속탑"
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
