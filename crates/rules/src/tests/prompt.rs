//! F의 안내를 확인합니다. 안내(`Sim::prompt`)는 서버가 F를 눌렀을 때 실제로 시작하는 일과 같은 종류여야 하므로,
//! 모든 상황에서 안내를 읽은 뒤에 F를 누르고, 서버가 시작한 일(상호작용, 바뀐 무기)이 안내와 같은지 봅니다.
//!
//! 시나리오는 20 x 20 맵이고 마차는 (17, 17)에서 (19, 19)까지입니다. 대부분의 상황은 맵의 가운데 가까운 (5, 5)에서 만듭니다.

use super::support::{Scenario, chest_tuning};
use crate::ids::PlayerId;
use crate::kind::WeaponKind;
use crate::player::{Interaction, Prompt, RepairTarget};
use crate::world::Tile;

/// 마차의 서쪽 곁입니다. 마차의 가장자리까지 0.15타일이라 수리할 수 있는 거리 안입니다.
const BESIDE_THE_WAGON: (f32, f32) = (16.5, 18.5);

/// F를 한 Tick 누르고 서버가 시작한 일의 안내입니다. 상호작용이 시작되었으면 그 일이고, 시작되지 않았고 든 무기가 바뀌었으면 줍기이며, 아무것도 하지 않았으면 `None`입니다.
fn what_f_starts(s: &mut Scenario, id: PlayerId) -> Option<Prompt> {
    let before = s.player(id).loadout;
    s.press_interact_key(id);
    match s.player(id).interaction() {
        Some(Interaction::Reviving { .. }) => Some(Prompt::Revive),
        Some(Interaction::Repairing {
            target: RepairTarget::Tower(_),
            ..
        }) => Some(Prompt::RepairTower),
        Some(Interaction::Repairing {
            target: RepairTarget::Wagon,
            ..
        }) => Some(Prompt::RepairWagon),
        Some(Interaction::Gathering { .. }) => Some(Prompt::Gather),
        Some(Interaction::Opening { .. }) => Some(Prompt::OpenChest),
        Some(Interaction::Building { .. } | Interaction::Knocked { .. }) => {
            panic!("F never starts a build or a knock")
        }
        None if s.player(id).loadout != before => Some(Prompt::TakeWeapon(
            s.player(id)
                .loadout
                .spare()
                .expect("a pickup into the empty slot"),
        )),
        None => None,
    }
}

/// 안내가 `expected`이고, F를 눌렀을 때 서버가 시작한 일도 같은 종류인지 봅니다.
fn assert_prompt_matches_what_f_starts(s: &mut Scenario, id: PlayerId, expected: Option<Prompt>) {
    let prompt = s.sim.prompt(id);
    assert_eq!(prompt, expected, "the prompt before F");
    assert_eq!(what_f_starts(s, id), prompt, "what the server started");
}

fn field_with_a_node() -> Scenario {
    Scenario::with_tuning(|t| t.map.nodes = vec![Tile::new(2, 2)])
}

/// 채집 지점 (2, 2)의 동쪽 곁입니다.
const BESIDE_THE_NODE: (f32, f32) = (3.5, 2.5);

fn hurt_wagon(s: &mut Scenario) {
    let max = s.sim.tuning().wagon.max_hp;
    s.set_wagon_hp(max - 10);
}

fn hurt_tower(s: &mut Scenario) {
    let max = s.sim.tuning().structures.watchtower.max_hp;
    s.set_tower_hp(max - 10);
}

#[test]
fn a_downed_ally_in_reach_is_a_revive() {
    let mut s = Scenario::open_field();
    let a = s.player_at(5.0, 5.0);
    let b = s.player_at(5.5, 5.0);
    s.knock_down(b);

    assert_prompt_matches_what_f_starts(&mut s, a, Some(Prompt::Revive));
}

#[test]
fn a_damaged_tower_in_reach_is_a_tower_repair() {
    let mut s = Scenario::open_field();
    s.tower_at(6, 5);
    hurt_tower(&mut s);
    let a = s.player_at(5.5, 5.5);

    assert_prompt_matches_what_f_starts(&mut s, a, Some(Prompt::RepairTower));
}

#[test]
fn a_damaged_wagon_in_reach_is_a_wagon_repair() {
    let mut s = Scenario::open_field();
    hurt_wagon(&mut s);
    let a = s.player_at(BESIDE_THE_WAGON.0, BESIDE_THE_WAGON.1);

    assert_prompt_matches_what_f_starts(&mut s, a, Some(Prompt::RepairWagon));
}

#[test]
fn a_node_with_resource_left_is_a_gather() {
    let mut s = field_with_a_node();
    let a = s.player_at(BESIDE_THE_NODE.0, BESIDE_THE_NODE.1);

    assert_prompt_matches_what_f_starts(&mut s, a, Some(Prompt::Gather));
}

#[test]
fn a_chest_in_reach_is_an_opening_and_a_weapon_on_the_ground_is_a_take() {
    let mut s = Scenario::with_chest(WeaponKind::Spear, 0);
    let a = s.player_at(2.5, 3.6);
    assert_prompt_matches_what_f_starts(&mut s, a, Some(Prompt::OpenChest));

    let mut s = Scenario::open_field();
    let a = s.player_at(5.0, 5.0);
    s.weapon_at(5.5, 5.0, WeaponKind::Bow);
    assert_prompt_matches_what_f_starts(&mut s, a, Some(Prompt::TakeWeapon(WeaponKind::Bow)));
}

#[test]
fn with_nothing_in_reach_there_is_no_prompt_and_f_starts_nothing() {
    let mut s = Scenario::open_field();
    let a = s.player_at(5.0, 5.0);

    assert_prompt_matches_what_f_starts(&mut s, a, None);
}

/// 한 자리에 닿는 일들입니다. 상자 (2, 2)와 채집 지점 (4, 2)와 포탑 (3, 4) 사이의 (3.5, 3.5)에 서면 모두 닿습니다.
#[derive(Clone, Copy, Default)]
struct Around {
    downed_ally: bool,
    hurt_tower: bool,
    node: bool,
    chest: bool,
    weapon: bool,
}

const AMONG_THEM: (f32, f32) = (3.5, 3.5);

fn crowd(around: Around) -> (Scenario, PlayerId) {
    let mut s = Scenario::with_tuning(|t| {
        chest_tuning(t, WeaponKind::Spear, 0);
        if !around.chest {
            t.loot.chests_per_day = 0;
        }
        if around.node {
            t.map.nodes = vec![Tile::new(4, 2)];
        }
    });
    let a = s.player_at(AMONG_THEM.0, AMONG_THEM.1);
    if around.hurt_tower {
        s.tower_at(3, 4);
        hurt_tower(&mut s);
    }
    if around.weapon {
        s.weapon_at(3.5, 3.9, WeaponKind::Bow);
    }
    if around.downed_ally {
        let ally = s.player_at(3.0, 3.5);
        s.knock_down(ally);
    }
    (s, a)
}

/// 여러 일이 함께 닿을 때 안내는 서버가 고르는 순서(부활, 포탑 수리, 채집, 상자 열기, 줍기)를 따릅니다.
#[test]
fn when_several_things_are_in_reach_the_prompt_is_the_one_the_server_picks() {
    let everything = Around {
        downed_ally: true,
        hurt_tower: true,
        node: true,
        chest: true,
        weapon: true,
    };
    let steps = [
        (everything, Prompt::Revive),
        (
            Around {
                downed_ally: false,
                ..everything
            },
            Prompt::RepairTower,
        ),
        (
            Around {
                downed_ally: false,
                hurt_tower: false,
                ..everything
            },
            Prompt::Gather,
        ),
        (
            Around {
                downed_ally: false,
                hurt_tower: false,
                node: false,
                ..everything
            },
            Prompt::OpenChest,
        ),
        (
            Around {
                weapon: true,
                ..Around::default()
            },
            Prompt::TakeWeapon(WeaponKind::Bow),
        ),
    ];
    for (around, expected) in steps {
        let (mut s, a) = crowd(around);
        assert_prompt_matches_what_f_starts(&mut s, a, Some(expected));
    }
}

#[test]
fn a_tower_repair_comes_before_a_wagon_repair() {
    let mut s = Scenario::open_field();
    s.tower_at(16, 16);
    hurt_tower(&mut s);
    hurt_wagon(&mut s);
    let a = s.player_at(16.5, 17.5);

    assert_prompt_matches_what_f_starts(&mut s, a, Some(Prompt::RepairTower));
}

#[test]
fn what_cannot_be_started_is_not_prompted() {
    // 가득 찬 포탑과 가득 찬 마차는 수리하지 않습니다.
    let mut s = Scenario::open_field();
    s.tower_at(6, 5);
    let a = s.player_at(5.5, 5.5);
    assert_prompt_matches_what_f_starts(&mut s, a, None);

    let mut s = Scenario::open_field();
    let a = s.player_at(BESIDE_THE_WAGON.0, BESIDE_THE_WAGON.1);
    assert_prompt_matches_what_f_starts(&mut s, a, None);

    // 상한까지 든 플레이어는 채집하지 못합니다.
    let mut s = field_with_a_node();
    let a = s.player_at(BESIDE_THE_NODE.0, BESIDE_THE_NODE.1);
    let capacity = s.sim.tuning().resources.carry_capacity;
    s.set_carried(a, capacity);
    assert_prompt_matches_what_f_starts(&mut s, a, None);

    // 자원이 다 떨어진 지점은 채집하지 못합니다.
    let mut s = field_with_a_node();
    let a = s.player_at(BESIDE_THE_NODE.0, BESIDE_THE_NODE.1);
    let node = s.sim.nodes().next().expect("the map has a node").id;
    s.set_node_amount(node, 0);
    assert_prompt_matches_what_f_starts(&mut s, a, None);

    // 거리 밖의 쓰러진 동료는 부활시키지 못합니다.
    let mut s = Scenario::open_field();
    let a = s.player_at(5.0, 5.0);
    let far = s.player_at(15.0, 5.0);
    s.knock_down(far);
    assert_prompt_matches_what_f_starts(&mut s, a, None);
}

#[test]
fn a_downed_ally_someone_else_is_already_reviving_is_not_prompted() {
    let mut s = Scenario::open_field();
    let first = s.player_at(5.0, 5.0);
    let second = s.player_at(5.2, 5.0);
    let downed = s.player_at(5.5, 5.0);
    s.knock_down(downed);
    s.hold_interact(first);
    s.run_ticks(1);
    assert!(matches!(
        s.player(first).interaction(),
        Some(Interaction::Reviving { .. })
    ));

    assert_prompt_matches_what_f_starts(&mut s, second, None);
}

#[test]
fn a_player_who_cannot_act_has_no_prompt() {
    // 쓰러진 플레이어와 사망한 플레이어는 F로 아무것도 시작하지 못합니다.
    let mut s = Scenario::open_field();
    let a = s.player_at(5.0, 5.0);
    let downed = s.player_at(5.5, 5.0);
    let dead = s.player_at(4.5, 5.0);
    s.knock_down(downed);
    s.kill(dead);
    assert_eq!(s.sim.prompt(downed), None);
    assert_eq!(s.sim.prompt(dead), None);
    assert_eq!(s.sim.prompt(a), Some(Prompt::Revive));

    // 이미 하고 있는 일이 있으면 시작할 새 일이 없습니다.
    s.hold_interact(a);
    s.run_ticks(1);
    assert_eq!(s.sim.prompt(a), None, "the progress bar shows instead");
}

#[test]
fn the_prompt_is_derived_so_asking_never_changes_the_game() {
    let mut s = field_with_a_node();
    let a = s.player_at(BESIDE_THE_NODE.0, BESIDE_THE_NODE.1);
    s.run_ticks(3);
    let before = format!("{:?}", s.player(a));

    for _ in 0..5 {
        s.sim.prompt(a);
    }

    assert_eq!(format!("{:?}", s.player(a)), before);
}
