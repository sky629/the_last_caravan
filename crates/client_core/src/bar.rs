//! 화면 아래의 조작 바입니다. 원정, 야영지, 결과 화면에서 칸마다 키와 하는 일을 적고,
//! 서버가 지금 받아 주는 조작은 밝게(`Active`), 받아 주지 않는 조작은 어둡게(`Inactive`) 정합니다. 그리는 일은 Bevy 쪽이 합니다.
//!
//! ```text
//!   [든 무기] [다른 칸의 무기]  이동  공격  달리기  교체  상호작용  건설 [E]  버리기  (야영지: 준비)(결과 화면: 확인)
//! ```
//!
//! 칸이 밝은 조건은 서버가 그 키를 처리하는 조건과 같습니다. 밝은 칸의 키를 눌렀는데 아무 일도 없으면 안내가 거짓이 되기 때문입니다.
//! 서버의 판정을 클라이언트가 다시 계산하지 않고, 서버가 스냅샷으로 알려 준 값(생명 상태, 하고 있는 일, 달리기 게이지, 든 무기, F의 안내,
//! 보관함, 포탑의 수)과 입장 안내의 상한(포탑의 수의 상한, 건설 비용)만 읽습니다. 달리기 게이지의 점수는 입장 안내의 이동 수치로 백분율을 구해서 읽습니다.
//!
//! | 칸 | 밝은 조건 | 서버의 근거 |
//! |---|---|---|
//! | 이동 | 야영지나 원정이고, 살아 있고 하고 있는 일이 없거나 쓰러져 있습니다 | 쓰러진 플레이어는 기어가고, 하고 있는 일이 있으면 움직이지 못합니다 |
//! | 공격 | 야영지나 원정이고, 살아 있고 하고 있는 일이 없습니다 | 하고 있는 일이 있으면 공격하지 못합니다 |
//! | 달리기 | 공격과 같고 달리기 게이지로 달릴 수 있습니다(게이지의 백분율이 0이 아닙니다) | 게이지가 달리는 Tick 하나의 비용에 모자라면 달리지 못합니다 |
//! | 교체 | 공격과 같고 다른 칸에도 무기가 있습니다 | 한 칸만 차 있으면 바뀌지 않습니다 |
//! | 상호작용 | 야영지나 원정이고, F가 지금 하고 있거나 시작할 일이 있습니다 | `Sim::prompt`와 하고 있는 일 |
//! | 건설 | 원정이고, 살아 있고 건설하는 중이거나, 하고 있는 일이 없고 보관함이 비용 이상이고 포탑이 상한보다 적습니다 | 비용은 건설을 시작할 때 내고, 이어지는 건설은 비용과 상한을 보지 않습니다 |
//! | 버리기 | 원정이고, 살아 있고 하고 있는 일이 없고 다른 칸에도 무기가 있습니다 | `loot::drops_this_tick` |
//! | 준비 | 야영지입니다 | 준비 키는 야영지에서 켜고 끕니다 |
//! | 야영지로 | 결과 화면이고 내가 아직 확인하지 않았습니다 | 확인은 한 번 켜면 끌 수 없습니다 |
//!
//! 건설할 타일이 비어 있는지와 마차에서 가까운지는 어디를 바라보는지에 따라 달라지므로 칸의 밝기에 넣지 않습니다. 눌렀을 때 거절 이유가 화면에 뜹니다.
//!
//! 이 표와 서버의 일치는 `agreement`의 테스트가 확인합니다. 상황마다 실제 `Sim`을 만들고, 칸마다 그 키를 눌렀을 때 서버가 받아 주는지를 칸의 밝기와 견줍니다.

use caravan_protocol::{
    Welcome, WireInteraction, WireLife, WirePhase, WirePrompt, WireRepairTarget,
};

use crate::interp::{Frame, PlayerView};
use crate::text::{Control, Lang, NamedControl, Phrase};

/// 칸의 수의 상한입니다. 원정은 아홉 칸이고, 야영지(준비)와 결과 화면(확인)은 열 번째 칸이 더 있습니다.
pub const SLOT_COUNT: usize = 10;

/// 칸마다 글자가 차지하는 폭의 상한이고, 단위는 글꼴의 칸(영문자는 한 칸, 한글은 두 칸)입니다. 칸의 순서는 `ControlBar::cells`와 같습니다.
/// 칸에 어느 글자가 들어가도 이 안에 들어가므로, 칸의 폭을 이 값으로 고정하면 글자가 바뀌어도 바가 움직이지 않습니다(테스트가 모든 글자로 확인합니다).
pub const SLOT_CELLS: [usize; SLOT_COUNT] = [10, 10, 4, 10, 6, 4, 15, 18, 6, 9];

/// 조작 바 전체입니다. 칸은 왼쪽에서 오른쪽의 순서입니다.
#[derive(Clone, Debug, PartialEq)]
pub struct ControlBar {
    pub cells: Vec<BarCell>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BarCell {
    /// 키의 이름입니다. 무기 칸은 키가 없습니다.
    pub key: Option<String>,
    /// 키가 하는 일이나 무기의 이름입니다.
    pub label: String,
    pub state: CellState,
}

/// 칸의 밝기입니다. 실제 색은 Bevy 쪽이 정합니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellState {
    /// 서버가 지금 받아 주는 조작입니다.
    Active,
    /// 서버가 지금 받아 주지 않는 조작입니다.
    Inactive,
    /// 든 무기입니다. 다른 칸의 무기와 구분되게 강조합니다.
    Held,
}

/// 방이 어느 단계인지에 따라 서버가 받아 주는 조작이 갈립니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Camp,
    /// 낮, 밤, 새벽입니다.
    Expedition,
    /// 세계가 멈춰 있고 확인 키만 받습니다.
    Debrief,
}

impl Stage {
    fn of(phase: &WirePhase) -> Stage {
        match phase {
            WirePhase::Camp { .. } => Stage::Camp,
            WirePhase::Day { .. } | WirePhase::Night { .. } | WirePhase::Dawn { .. } => {
                Stage::Expedition
            }
            WirePhase::Debrief { .. } => Stage::Debrief,
        }
    }
}

impl ControlBar {
    /// 내 캐릭터 `me`가 지금 `frame`에 있을 때의 조작 바입니다. `welcome`은 입장할 때 서버가 알려 준 포탑의 비용과 상한, 달리기 게이지의 수치입니다.
    pub fn of(me: &PlayerView, frame: &Frame, welcome: &Welcome, lang: Lang) -> ControlBar {
        let world = &welcome.world;
        let stage = Stage::of(&frame.phase);
        let (alive, interaction) = match me.life {
            WireLife::Alive { interaction, .. } => (true, interaction),
            WireLife::Downed { .. } | WireLife::Dead => (false, None),
        };
        let stamina = me.stamina_percent(welcome).unwrap_or(0);
        let free = alive && interaction.is_none();
        let crawling = matches!(me.life, WireLife::Downed { .. });
        let playing = stage != Stage::Debrief;
        let has_spare = me.loadout.spare.is_some();
        let say = |phrase: Phrase| lang.say(&phrase);
        let cell = |control: Control, label: String, active: bool| BarCell {
            key: Some(control.key(lang)),
            label,
            state: if active {
                CellState::Active
            } else {
                CellState::Inactive
            },
        };
        let named = |control: NamedControl, active: bool| {
            cell(control.control(), say(Phrase::ControlName(control)), active)
        };

        let mut cells = vec![
            BarCell {
                key: None,
                label: say(Phrase::WeaponName(me.loadout.held)),
                state: CellState::Held,
            },
            match me.loadout.spare {
                Some(kind) => BarCell {
                    key: None,
                    label: say(Phrase::WeaponName(kind)),
                    state: CellState::Active,
                },
                None => BarCell {
                    key: None,
                    label: say(Phrase::EmptySlot),
                    state: CellState::Inactive,
                },
            },
            named(NamedControl::Move, (free || crawling) && playing),
            named(NamedControl::Attack, free && playing),
            // 달리기 게이지의 백분율은 다음 Tick에 달릴 수 없으면 0이고 달릴 수 있으면 1 이상입니다.
            named(NamedControl::Sprint, free && playing && stamina > 0),
            named(NamedControl::Swap, free && playing && has_spare),
        ];

        let act = acting(me);
        cells.push(cell(
            Control::Act,
            act.map_or_else(
                || say(Phrase::ControlName(NamedControl::Act)),
                |prompt| say(Phrase::Prompt(prompt)),
            ),
            playing && act.is_some(),
        ));

        cells.push(match stage {
            Stage::Expedition => {
                let kind = me.build_kind;
                let cost = world.structure(kind).map(|info| info.build_cost);
                let building = matches!(interaction, Some(WireInteraction::Building { .. }));
                let affordable = cost.is_some_and(|cost| frame.stash >= cost);
                let room_left = frame.towers.len() < world.tower_limit as usize;
                // 비용과 상한은 새 건설을 시작할 때만 서버가 봅니다. 짓는 중인 포탑은 이미 비용을 냈고 포탑의 수에 들어 있으므로, 짓는 동안에는 보지 않습니다.
                let can_start = interaction.is_none() && affordable && room_left;
                cell(
                    Control::Build,
                    say(Phrase::BuildLabel { kind, cost }),
                    alive && (building || can_start),
                )
            }
            Stage::Camp | Stage::Debrief => named(NamedControl::Build, false),
        });

        cells.push(named(
            NamedControl::Drop,
            stage == Stage::Expedition && free && has_spare,
        ));

        match &frame.phase {
            WirePhase::Camp { ready, .. } => cells.push(cell(
                Control::Ready,
                say(Phrase::ReadyLabel {
                    ready: ready.contains(&me.id),
                }),
                true,
            )),
            WirePhase::Debrief { confirmed, .. } => {
                cells.push(named(NamedControl::Confirm, !confirmed.contains(&me.id)));
            }
            WirePhase::Day { .. } | WirePhase::Night { .. } | WirePhase::Dawn { .. } => {}
        }
        ControlBar { cells }
    }
}

/// F가 지금 하고 있거나 시작할 일입니다. 하고 있는 일이 있으면 그 일이고(F를 누르고 있는 동안 계속 밝습니다),
/// 없으면 서버가 정해서 스냅샷에 실은 안내입니다. 건설과 밀려남은 F로 하는 일이 아닙니다.
fn acting(me: &PlayerView) -> Option<WirePrompt> {
    let WireLife::Alive { interaction, .. } = me.life else {
        return None;
    };
    match interaction {
        Some(WireInteraction::Reviving { .. }) => Some(WirePrompt::Revive),
        Some(WireInteraction::Repairing {
            target: WireRepairTarget::Tower { .. },
            ..
        }) => Some(WirePrompt::RepairTower),
        Some(WireInteraction::Repairing {
            target: WireRepairTarget::Wagon,
            ..
        }) => Some(WirePrompt::RepairWagon),
        Some(WireInteraction::Gathering { .. }) => Some(WirePrompt::Gather),
        Some(WireInteraction::Opening { .. }) => Some(WirePrompt::OpenChest),
        Some(WireInteraction::Building { .. } | WireInteraction::Knocked { .. }) => None,
        None => me.prompt,
    }
}

#[cfg(test)]
mod agreement;

#[cfg(test)]
mod tests {
    use caravan_protocol::{
        RoomCode, SeatToken, Welcome, WireBuffs, WireLoadout, WireNightStep, WireOutcome,
        WireStructureKind, WireTile, WireTower, WireTowerState, WireVec2, WireWagon,
        WireWeaponKind,
    };
    use caravan_rules::{Seed, Sim, Team, Tuning, Vec2};

    use super::*;
    use crate::text::display_width;

    const KO: Lang = Lang::Ko;
    const EN: Lang = Lang::En;
    const ME: u32 = 1;

    /// 기본 수치에서 가득 찬 달리기 게이지의 점수입니다.
    const FULL_GAUGE: u32 = 16_000;
    /// 기본 수치에서 달리는 Tick 하나의 비용입니다.
    const ONE_SPRINT_TICK: u32 = 200;

    fn welcome() -> Welcome {
        let mut sim = Sim::new(Tuning::default(), Seed(1));
        let first = sim.add_player().unwrap();
        let room = RoomCode::parse("test").unwrap();
        Welcome::from_sim(&sim, sim.player(first).unwrap(), &room, SeatToken([7; 16]))
    }

    fn cost_of(kind: WireStructureKind) -> u32 {
        welcome().world.structure(kind).unwrap().build_cost
    }

    fn alive(stamina_points: u32, interaction: Option<WireInteraction>) -> WireLife {
        WireLife::Alive {
            hp: 100,
            max_hp: 100,
            carried: 0,
            stamina_points,
            interaction,
            build_refusal: None,
            buffs: WireBuffs::NONE,
        }
    }

    fn two_weapons() -> WireLoadout {
        WireLoadout {
            held: WireWeaponKind::Sword,
            spare: Some(WireWeaponKind::Rifle),
        }
    }

    fn one_weapon() -> WireLoadout {
        WireLoadout {
            held: WireWeaponKind::Sword,
            spare: None,
        }
    }

    fn player(life: WireLife, loadout: WireLoadout, prompt: Option<WirePrompt>) -> PlayerView {
        PlayerView {
            id: ME,
            team: Team::CARAVAN,
            pos: Vec2::new(5.0, 5.0),
            facing: Vec2::new(1.0, 0.0),
            life,
            last_attack: None,
            loadout,
            prompt,
            build_kind: WireStructureKind::Watchtower,
        }
    }

    fn healthy() -> PlayerView {
        player(alive(FULL_GAUGE, None), two_weapons(), None)
    }

    fn frame(phase: WirePhase, stash: u32) -> Frame {
        Frame {
            tick: 1.0,
            expedition: 1,
            phase,
            wagon: WireWagon {
                hp: 500,
                max_hp: 500,
            },
            stash,
            nodes: Vec::new(),
            piles: Vec::new(),
            chests: Vec::new(),
            ground_weapons: Vec::new(),
            towers: Vec::new(),
            players: Vec::new(),
            monsters: Vec::new(),
            projectiles: Vec::new(),
        }
    }

    fn night() -> WirePhase {
        WirePhase::Night {
            day: 1,
            wave_count: 3,
            step: WireNightStep::Fighting { wave: 1 },
        }
    }

    fn camp(ready: &[u32]) -> WirePhase {
        WirePhase::Camp {
            ready: ready.to_vec(),
            starting_in: None,
            struck: vec![],
        }
    }

    fn debrief(confirmed: &[u32]) -> WirePhase {
        WirePhase::Debrief {
            outcome: WireOutcome::Victory,
            secs_left: 30.0,
            confirmed: confirmed.to_vec(),
        }
    }

    fn bar_of(me: &PlayerView, frame: &Frame, lang: Lang) -> ControlBar {
        ControlBar::of(me, frame, &welcome(), lang)
    }

    /// 칸의 목록을 「키 글자 상태」로 적은 것입니다. 무기 칸은 키 대신 `-`를 씁니다.
    fn shown(bar: &ControlBar) -> Vec<String> {
        bar.cells
            .iter()
            .map(|cell| {
                let state = match cell.state {
                    CellState::Active => "on",
                    CellState::Inactive => "off",
                    CellState::Held => "held",
                };
                format!(
                    "{} {} {state}",
                    cell.key.as_deref().unwrap_or("-"),
                    cell.label
                )
            })
            .collect()
    }

    fn states(bar: &ControlBar) -> Vec<CellState> {
        bar.cells.iter().map(|cell| cell.state).collect()
    }

    /// 칸을 키로 찾습니다.
    fn cell<'a>(bar: &'a ControlBar, key: &str) -> &'a BarCell {
        bar.cells
            .iter()
            .find(|cell| cell.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("no cell for {key} in {:?}", shown(bar)))
    }

    #[test]
    fn at_night_with_nothing_to_do_the_keys_are_lit_except_f_and_the_weapons_show_their_names() {
        let frame = frame(night(), 100);
        assert_eq!(
            shown(&bar_of(&healthy(), &frame, KO)),
            [
                "- 검 held",
                "- 소총 on",
                "WASD 이동 on",
                "좌클릭 공격 on",
                "Shift 달리기 on",
                "Q 교체 on",
                "F 상호작용 off",
                "B 감시탑 10 [E] on",
                "G 버리기 on",
            ]
        );
        assert_eq!(
            shown(&bar_of(&healthy(), &frame, EN)),
            [
                "- SWORD held",
                "- RIFLE on",
                "WASD MOVE on",
                "LEFT CLICK ATTACK on",
                "Shift SPRINT on",
                "Q SWAP on",
                "F INTERACT off",
                "B WATCHTOWER 10 [E] on",
                "G DROP on",
            ]
        );
    }

    #[test]
    fn with_one_weapon_swapping_and_dropping_are_dark_and_the_empty_slot_says_so() {
        let me = player(alive(FULL_GAUGE, None), one_weapon(), None);
        let bar = bar_of(&me, &frame(night(), 100), KO);

        assert_eq!(bar.cells[1].label, "빈 칸");
        assert_eq!(bar.cells[1].state, CellState::Inactive);
        assert_eq!(cell(&bar, "Q").state, CellState::Inactive);
        assert_eq!(cell(&bar, "G").state, CellState::Inactive);
        assert_eq!(cell(&bar, "WASD").state, CellState::Active);
        assert_eq!(cell(&bar, "좌클릭").state, CellState::Active);
    }

    #[test]
    fn sprint_is_dark_exactly_when_the_gauge_cannot_pay_one_tick() {
        let tired = player(alive(ONE_SPRINT_TICK - 1, None), two_weapons(), None);
        let bar = bar_of(&tired, &frame(night(), 100), KO);
        assert_eq!(cell(&bar, "Shift").state, CellState::Inactive);
        assert_eq!(cell(&bar, "WASD").state, CellState::Active);

        let rested = player(alive(ONE_SPRINT_TICK, None), two_weapons(), None);
        assert_eq!(
            cell(&bar_of(&rested, &frame(night(), 100), KO), "Shift").state,
            CellState::Active
        );
    }

    #[test]
    fn f_says_what_the_server_prompted_and_is_lit_only_then() {
        let frame = frame(night(), 0);
        let cases = [
            (WirePrompt::Revive, "부활", "REVIVE"),
            (WirePrompt::RepairTower, "포탑 수리", "REPAIR TOWER"),
            (WirePrompt::RepairWagon, "마차 수리", "REPAIR WAGON"),
            (WirePrompt::Gather, "채집", "GATHER"),
            (WirePrompt::OpenChest, "상자 열기", "OPEN CHEST"),
            (
                WirePrompt::TakeWeapon(WireWeaponKind::Crossbow),
                "석궁 줍기",
                "TAKE CROSSBOW",
            ),
        ];
        for (prompt, ko, en) in cases {
            let me = player(alive(FULL_GAUGE, None), two_weapons(), Some(prompt));
            let (korean, english) = (bar_of(&me, &frame, KO), bar_of(&me, &frame, EN));
            assert_eq!(cell(&korean, "F").label, ko);
            assert_eq!(cell(&english, "F").label, en);
            assert_eq!(cell(&korean, "F").state, CellState::Active, "{prompt:?}");
        }

        let nothing = bar_of(&healthy(), &frame, KO);
        assert_eq!(cell(&nothing, "F").label, "상호작용");
        assert_eq!(cell(&nothing, "F").state, CellState::Inactive);
    }

    #[test]
    fn while_f_is_doing_something_f_stays_lit_with_that_thing_and_the_movement_keys_go_dark() {
        let frame = frame(night(), 100);
        let cases = [
            (
                WireInteraction::Reviving {
                    target: 2,
                    progress: 0.5,
                },
                "부활",
            ),
            (
                WireInteraction::Repairing {
                    target: WireRepairTarget::Tower { tower: 1 },
                    stash_short: false,
                },
                "포탑 수리",
            ),
            (
                WireInteraction::Repairing {
                    target: WireRepairTarget::Wagon,
                    stash_short: true,
                },
                "마차 수리",
            ),
            (WireInteraction::Gathering { node: 1 }, "채집"),
            (
                WireInteraction::Opening {
                    chest: 1,
                    progress: 0.3,
                },
                "상자 열기",
            ),
        ];
        for (interaction, label) in cases {
            let me = player(alive(FULL_GAUGE, Some(interaction)), two_weapons(), None);
            let bar = bar_of(&me, &frame, KO);
            assert_eq!(cell(&bar, "F").label, label, "{interaction:?}");
            assert_eq!(cell(&bar, "F").state, CellState::Active, "{interaction:?}");
            for key in ["WASD", "좌클릭", "Shift", "Q", "G", "B"] {
                assert_eq!(
                    cell(&bar, key).state,
                    CellState::Inactive,
                    "{key} while {interaction:?}"
                );
            }
        }
    }

    #[test]
    fn while_building_only_b_is_lit_even_though_the_cost_is_paid_and_this_tower_fills_the_limit() {
        // 서버는 건설을 시작할 때 비용을 내고 짓는 중인 포탑을 목록에 넣으므로, 짓는 동안의 보관함은 비용보다 적고 포탑의 수는 상한에 닿아 있습니다.
        let cost = cost_of(WireStructureKind::Watchtower);
        let mut limited = welcome();
        limited.world.tower_limit = 1;
        let mut paid = frame(night(), cost - 1);
        paid.towers.push(WireTower {
            id: 1,
            tile: WireTile { x: 3, y: 3 },
            kind: WireStructureKind::Watchtower,
            state: WireTowerState::Building { progress: 0.1 },
        });
        let building = player(
            alive(FULL_GAUGE, Some(WireInteraction::Building { tower: 1 })),
            two_weapons(),
            None,
        );

        let bar = ControlBar::of(&building, &paid, &limited, KO);

        assert_eq!(cell(&bar, "B").state, CellState::Active);
        for key in ["WASD", "좌클릭", "Shift", "Q", "F", "G"] {
            assert_eq!(cell(&bar, key).state, CellState::Inactive, "{key}");
        }
    }

    #[test]
    fn while_knocked_nothing_is_lit() {
        let knocked = player(
            alive(
                FULL_GAUGE,
                Some(WireInteraction::Knocked {
                    step: WireVec2::new(0.25, 0.0),
                    ticks_left: 3,
                }),
            ),
            two_weapons(),
            None,
        );
        let bar = bar_of(&knocked, &frame(night(), 100), KO);
        assert!(
            bar.cells[2..]
                .iter()
                .all(|cell| cell.state == CellState::Inactive),
            "{:?}",
            shown(&bar)
        );
    }

    #[test]
    fn b_is_dark_when_the_stash_cannot_pay_and_lit_from_exactly_the_cost() {
        let cost = cost_of(WireStructureKind::Watchtower);
        let poor = bar_of(&healthy(), &frame(night(), cost - 1), KO);
        assert_eq!(cell(&poor, "B").state, CellState::Inactive);
        assert_eq!(cell(&poor, "B").label, format!("감시탑 {cost} [E]"));

        let exact = bar_of(&healthy(), &frame(night(), cost), KO);
        assert_eq!(cell(&exact, "B").state, CellState::Active);
    }

    #[test]
    fn b_names_the_tower_that_e_chose_with_its_own_cost() {
        let mut me = healthy();
        me.build_kind = WireStructureKind::SlowTower;
        let cost = cost_of(WireStructureKind::SlowTower);

        let bar = bar_of(&me, &frame(night(), 1000), KO);

        assert_eq!(cell(&bar, "B").label, format!("감속탑 {cost} [E]"));
    }

    #[test]
    fn b_is_dark_when_the_towers_are_at_the_limit() {
        let mut limited = welcome();
        limited.world.tower_limit = 1;
        let mut with_tower = frame(night(), 1000);
        with_tower.towers.push(WireTower {
            id: 1,
            tile: WireTile { x: 3, y: 3 },
            kind: WireStructureKind::Watchtower,
            state: WireTowerState::Building { progress: 0.5 },
        });

        let at_limit = ControlBar::of(&healthy(), &with_tower, &limited, KO);
        assert_eq!(cell(&at_limit, "B").state, CellState::Inactive);

        limited.world.tower_limit = 2;
        let below = ControlBar::of(&healthy(), &with_tower, &limited, KO);
        assert_eq!(cell(&below, "B").state, CellState::Active);
    }

    #[test]
    fn a_downed_player_crawls_so_only_the_move_key_is_lit_and_the_weapon_cells_stay() {
        let downed = WireLife::Downed {
            bleed_secs_left: 10.0,
            revive_progress: None,
        };
        let me = player(downed, two_weapons(), None);

        let bar = bar_of(&me, &frame(night(), 1000), KO);

        assert_eq!(bar.cells[0].state, CellState::Held);
        assert_eq!(bar.cells[1].state, CellState::Active);
        assert_eq!(cell(&bar, "WASD").state, CellState::Active);
        assert_eq!(cell(&bar, "WASD").label, "이동");
        assert!(
            bar.cells[3..]
                .iter()
                .all(|cell| cell.state == CellState::Inactive),
            "{:?}",
            shown(&bar)
        );
    }

    #[test]
    fn a_dead_player_keeps_the_weapon_cells_and_has_no_key_lit() {
        let me = player(WireLife::Dead, two_weapons(), None);

        let bar = bar_of(&me, &frame(night(), 1000), KO);

        assert_eq!(bar.cells[0].state, CellState::Held);
        assert_eq!(bar.cells[1].state, CellState::Active);
        assert!(
            bar.cells[2..]
                .iter()
                .all(|cell| cell.state == CellState::Inactive),
            "{:?}",
            shown(&bar)
        );
    }

    #[test]
    fn in_the_camp_build_and_drop_are_dark_and_ready_toggles_its_label() {
        let me = player(
            alive(FULL_GAUGE, None),
            two_weapons(),
            Some(WirePrompt::TakeWeapon(WireWeaponKind::Bow)),
        );
        let waiting = bar_of(&me, &frame(camp(&[]), 0), KO);
        assert_eq!(
            shown(&waiting),
            [
                "- 검 held",
                "- 소총 on",
                "WASD 이동 on",
                "좌클릭 공격 on",
                "Shift 달리기 on",
                "Q 교체 on",
                "F 활 줍기 on",
                "B 건설 off",
                "G 버리기 off",
                "R 준비 on",
            ]
        );

        let ready = bar_of(&me, &frame(camp(&[ME, 2]), 0), KO);
        assert_eq!(cell(&ready, "R").label, "준비 취소");
        assert_eq!(cell(&ready, "R").state, CellState::Active);
        let english = bar_of(&me, &frame(camp(&[ME]), 0), EN);
        assert_eq!(cell(&english, "R").label, "CANCEL");
        assert_eq!(
            cell(&bar_of(&me, &frame(camp(&[2]), 0), EN), "R").label,
            "READY",
            "someone else being ready does not cancel mine"
        );
    }

    #[test]
    fn on_the_result_screen_only_enter_is_lit_until_i_have_confirmed() {
        let me = player(
            alive(FULL_GAUGE, None),
            two_weapons(),
            Some(WirePrompt::TakeWeapon(WireWeaponKind::Bow)),
        );
        let before = bar_of(&me, &frame(debrief(&[2]), 50), KO);
        assert_eq!(
            states(&before),
            [
                CellState::Held,
                CellState::Active,
                CellState::Inactive,
                CellState::Inactive,
                CellState::Inactive,
                CellState::Inactive,
                CellState::Inactive,
                CellState::Inactive,
                CellState::Inactive,
                CellState::Active,
            ],
            "{:?}",
            shown(&before)
        );
        assert_eq!(cell(&before, "Enter").label, "야영지로");

        let after = bar_of(&me, &frame(debrief(&[ME]), 50), KO);
        assert_eq!(cell(&after, "Enter").state, CellState::Inactive);
    }

    #[test]
    fn the_drop_key_is_lit_in_the_expedition_for_a_free_player_with_a_second_weapon() {
        // 원정 중에, 살아 있고, 하고 있는 일이 없고, 두 칸에 모두 무기가 있을 때만 버려집니다.
        let on_expedition = [
            night(),
            WirePhase::Day {
                day: 1,
                secs_left: 10.0,
            },
        ];
        for phase in on_expedition {
            let lit = bar_of(&healthy(), &frame(phase, 0), KO);
            assert_eq!(cell(&lit, "G").state, CellState::Active);
        }
        let dawn = WirePhase::Dawn {
            next_day: 2,
            secs_left: 5.0,
        };
        assert_eq!(
            cell(&bar_of(&healthy(), &frame(dawn, 0), KO), "G").state,
            CellState::Active
        );
        assert_eq!(
            cell(&bar_of(&healthy(), &frame(camp(&[]), 0), KO), "G").state,
            CellState::Inactive
        );
        assert_eq!(
            cell(&bar_of(&healthy(), &frame(debrief(&[]), 0), KO), "G").state,
            CellState::Inactive
        );
    }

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

    /// 바가 보일 수 있는 모든 상황의 칸을 모읍니다. 무기의 조합, F의 안내(없음과 모든 종류), 지을 포탑의 종류, 준비와 확인의 두 상태, 두 언어를 모두 넣습니다.
    fn every_bar() -> Vec<ControlBar> {
        let mut prompts = vec![None];
        prompts.extend(
            [
                WirePrompt::Revive,
                WirePrompt::RepairTower,
                WirePrompt::RepairWagon,
                WirePrompt::Gather,
                WirePrompt::OpenChest,
            ]
            .map(Some),
        );
        prompts.extend(WEAPONS.map(|kind| Some(WirePrompt::TakeWeapon(kind))));
        let mut loadouts = Vec::new();
        for held in WEAPONS {
            loadouts.push(WireLoadout { held, spare: None });
            for spare in WEAPONS {
                loadouts.push(WireLoadout {
                    held,
                    spare: Some(spare),
                });
            }
        }
        let phases = [
            night(),
            camp(&[]),
            camp(&[ME]),
            debrief(&[]),
            debrief(&[ME]),
        ];
        let welcome = welcome();
        let mut bars = Vec::new();
        for lang in [KO, EN] {
            for phase in &phases {
                for loadout in &loadouts {
                    for prompt in &prompts {
                        for kind in STRUCTURES {
                            let mut me = player(alive(FULL_GAUGE, None), *loadout, *prompt);
                            me.build_kind = kind;
                            bars.push(ControlBar::of(
                                &me,
                                &frame(phase.clone(), 1000),
                                &welcome,
                                lang,
                            ));
                        }
                    }
                }
            }
        }
        bars
    }

    #[test]
    fn the_slot_widths_are_exactly_the_widest_text_each_slot_ever_holds_in_either_language() {
        let mut widest = [0usize; SLOT_COUNT];
        for bar in every_bar() {
            assert!(bar.cells.len() <= SLOT_COUNT, "{:?}", shown(&bar));
            for (slot, cell) in bar.cells.iter().enumerate() {
                let key = cell.key.as_deref().map_or(0, display_width);
                widest[slot] = widest[slot].max(key).max(display_width(&cell.label));
            }
        }
        assert_eq!(widest, SLOT_CELLS);
    }

    #[test]
    fn a_slot_keeps_its_meaning_in_every_situation_so_its_width_belongs_to_one_kind_of_cell() {
        let kinds = |bar: &ControlBar| -> Vec<Option<String>> {
            bar.cells.iter().map(|cell| cell.key.clone()).collect()
        };
        let expedition = kinds(&bar_of(&healthy(), &frame(night(), 0), EN));
        let in_camp = kinds(&bar_of(&healthy(), &frame(camp(&[]), 0), EN));
        let result = kinds(&bar_of(&healthy(), &frame(debrief(&[]), 0), EN));
        assert_eq!(
            expedition[..9],
            in_camp[..9],
            "the first nine are the same keys"
        );
        assert_eq!(expedition[..9], result[..9]);
        assert_eq!(in_camp[9].as_deref(), Some("R"));
        assert_eq!(result[9].as_deref(), Some("Enter"));
    }
}
