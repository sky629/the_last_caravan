//! 조작 바의 밝기가 서버의 판정과 같은지 실제 `Sim`으로 확인합니다.
//!
//! 상황마다 `Sim`을 공개 함수(`add_player`, `step`)만으로 만들고, 그 스냅샷에서 조작 바를 계산합니다. 그리고 칸마다 그 키를 한 Tick 눌러서
//! 서버가 받아 주는지 봅니다. 받아 주는지는 「그 키를 누른 Tick」과 「그 키만 떼고 같은 상황에서 보낸 Tick」의 결과를 견주어서 정합니다.
//! 두 결과가 다르면 그 키가 서버에서 무언가를 한 것입니다. 칸이 밝으면 서버가 받아 주어야 하고, 칸이 어두우면 받아 주지 않아야 합니다.
//!
//! 바에 칸이 없는 키(원정의 `R`, 야영지의 `Enter`)는 어두운 것으로 칩니다. 서버도 그 단계에서는 그 키를 받지 않아야 하기 때문입니다.
//!
//! 한 가지는 일부러 같게 보지 않습니다. 건설할 타일입니다. 서버는 바라보는 방향의 이웃 타일이 비어 있는지와 마차에서 가까운지를 건설을 시작할 때 보지만,
//! 바는 이 조건을 칸의 밝기에 넣지 않고(`B` 칸은 비용과 상한만 봅니다) 눌렀을 때 거절 이유를 화면에 띄웁니다.
//! 그래서 `B` 칸이 밝은데 서버가 타일 때문에 거절한 경우(`TILE_REASONS`)는 어긋남으로 세지 않습니다. 서버가 비용이나 상한 때문에 거절했다면 어긋남입니다.
//!
//! 공격의 쿨다운도 일부러 같게 보지 않습니다. 쿨다운은 스냅샷에 실리지 않아서 바가 알지 못합니다. 쿨다운 중에는 공격 칸이 밝아도 서버가 공격 키를 무시합니다.
//! 그래서 무기를 막 쓴 Tick은 상황으로 쓰지 않고 쿨다운이 끝난 뒤를 씁니다.

use caravan_protocol::{RoomCode, SeatToken, Snapshot, Welcome};
use caravan_rules::{
    AimDir, CannotBuild, Finale, Interaction, Life, Loadout, MonsterKind, Move, MoveDir, NightPlan,
    Pack, Phase, PlayerId, PlayerInput, PlayerInputs, Prompt, RepairTarget, Seed, Sim, Stage,
    Start, Tile, Tuning, Vec2, Wave, WeaponKind,
};

use super::{CellState, ControlBar};
use crate::interp::SnapshotBuffer;
use crate::text::{Control, Lang};

/// 조작 바에서 키가 있는 칸입니다. 무기 칸은 키가 없으므로 넣지 않습니다.
#[derive(Clone, Copy, Debug)]
enum Key {
    Move,
    Attack,
    Sprint,
    Swap,
    Act,
    Build,
    Drop,
    Ready,
    Confirm,
}

const KEYS: [Key; 9] = [
    Key::Move,
    Key::Attack,
    Key::Sprint,
    Key::Swap,
    Key::Act,
    Key::Build,
    Key::Drop,
    Key::Ready,
    Key::Confirm,
];

impl Key {
    fn control(self) -> Control {
        match self {
            Key::Move => Control::Move,
            Key::Attack => Control::Attack,
            Key::Sprint => Control::Sprint,
            Key::Swap => Control::Swap,
            Key::Act => Control::Act,
            Key::Build => Control::Build,
            Key::Drop => Control::Drop,
            Key::Ready => Control::Ready,
            Key::Confirm => Control::Confirm,
        }
    }

    /// `input`에 이 키를 누른 것(`down`이 참)이나 이 키만 뗀 것(`down`이 거짓)을 반영합니다. 그 밖의 키는 `input` 그대로입니다.
    /// 달리기는 움직이면서 누르는 키이므로 뗀 쪽도 걷고, 그래야 두 입력의 차이가 달리기 하나입니다.
    fn set(self, mut input: PlayerInput, down: bool) -> PlayerInput {
        match self {
            Key::Move => input.move_dir = if down { east() } else { MoveDir::default() },
            Key::Attack => input.attack = down,
            Key::Sprint => {
                input.move_dir = east();
                input.sprint = down;
            }
            Key::Swap => input.switch_weapon = down,
            Key::Act => {
                input.interact = down;
                input.interact_pressed = down;
            }
            Key::Build => input.build = down,
            Key::Drop => input.drop_weapon = down,
            Key::Ready => input.toggle_ready = down,
            Key::Confirm => input.confirm = down,
        }
        input.aim = AimDir::new(1.0, 0.0);
        input
    }

    /// 서버가 이 키로 바꾸는 것이 드러나는 값을 글자로 적습니다. 두 상황의 글자가 다르면 키가 서버에서 무언가를 한 것입니다.
    fn effect(self, sim: &Sim, me: PlayerId) -> String {
        let player = sim.player(me).expect("the player is in the room");
        match self {
            Key::Move => format!("{:?}", player.pos),
            Key::Sprint => format!(
                "{:?}",
                matches!(
                    player.life,
                    Life::Alive {
                        sprinting: true,
                        ..
                    }
                )
            ),
            Key::Attack => format!("{:?}", player.last_attack),
            Key::Swap => format!("{:?}", player.loadout),
            Key::Act => format!(
                "{:?} {:?} {:?}",
                player.interaction(),
                player.loadout,
                sim.ground_weapons().collect::<Vec<_>>()
            ),
            Key::Build => format!("{:?} {:?}", sim.stash(), sim.towers().collect::<Vec<_>>()),
            Key::Drop => format!(
                "{:?} {:?}",
                player.loadout,
                sim.ground_weapons().collect::<Vec<_>>()
            ),
            Key::Ready => format!(
                "{:?}",
                matches!(sim.stage(), Stage::Camp(camp) if camp.is_ready(me))
            ),
            Key::Confirm => format!(
                "{:?} {:?}",
                matches!(sim.stage(), Stage::Debrief(_)),
                sim.debrief()
                    .map(|debrief| debrief.confirmed().collect::<Vec<_>>())
            ),
        }
    }
}

/// 모든 상황에서 플레이어가 움직이는 방향입니다. 바라보는 방향과 같은 동쪽입니다.
fn east() -> MoveDir {
    MoveDir::new(1.0, 0.0)
}

/// 건설할 타일 때문에 서버가 거절하는 이유입니다. 바는 이 이유들을 칸의 밝기에 넣지 않습니다.
const TILE_REASONS: [CannotBuild; 3] = [
    CannotBuild::OutsideVillage,
    CannotBuild::TileTaken,
    CannotBuild::WouldBlockPath,
];

/// 상황 하나입니다. `held`는 그 상황을 이어 가는 내 입력이고, 채집하는 중이면 F를 누르고 있는 입력입니다.
/// `others`는 다른 플레이어가 매 Tick 누르고 있는 입력입니다.
struct Scene {
    sim: Sim,
    me: PlayerId,
    held: PlayerInput,
    others: PlayerInputs,
}

type Recipe = fn() -> Scene;

impl Scene {
    fn run(&mut self, input: PlayerInput, ticks: u32) {
        let mut inputs = self.others.clone();
        inputs.insert(self.me, input);
        for _ in 0..ticks {
            self.sim.step(&inputs);
        }
    }

    /// `input`을 `ticks` Tick 누르고, 이후에도 이어서 누르고 있는 입력으로 정합니다.
    fn holding(mut self, input: PlayerInput, ticks: u32) -> Scene {
        self.run(input, ticks);
        self.held = input;
        self
    }

    /// `input`을 한 Tick만 누르고 뗍니다.
    fn tapping(mut self, input: PlayerInput) -> Scene {
        self.run(input, 1);
        self
    }
}

fn room() -> RoomCode {
    RoomCode::parse("test").expect("a valid room code")
}

fn press(set: impl Fn(&mut PlayerInput)) -> PlayerInput {
    let mut input = PlayerInput::default();
    set(&mut input);
    input
}

fn sim_of(tuning: Tuning) -> Sim {
    assert_eq!(tuning.validate(), Ok(()), "the scene's tuning is valid");
    Sim::new(tuning, Seed(1))
}

/// 낮에 시작하는 원정입니다. 낮의 몬스터와 상자는 없고, 플레이어는 마차의 북쪽에서 동쪽을 바라봅니다.
fn expedition_tuning() -> Tuning {
    let mut tuning = Tuning::default();
    tuning.camp.start = Start::AtOnce;
    tuning.guards.per_node = 0;
    tuning.guards.per_chest = 0;
    tuning.loot.chests_per_day = 0;
    tuning
}

fn expedition(adjust: impl FnOnce(&mut Tuning)) -> Scene {
    let mut tuning = expedition_tuning();
    adjust(&mut tuning);
    let mut sim = sim_of(tuning);
    let me = sim.add_player().expect("the room has space");
    Scene {
        sim,
        me,
        held: PlayerInput::default(),
        others: PlayerInputs::new(),
    }
}

fn camp(adjust: impl FnOnce(&mut Tuning)) -> Scene {
    let mut tuning = Tuning::default();
    adjust(&mut tuning);
    let mut sim = sim_of(tuning);
    let me = sim.add_player().expect("the room has space");
    Scene {
        sim,
        me,
        held: PlayerInput::default(),
        others: PlayerInputs::new(),
    }
}

fn two_weapons(tuning: &mut Tuning) {
    tuning.player.start_loadout = Loadout::new(WeaponKind::Sword, Some(WeaponKind::Bow));
}

/// 이 스냅샷에서 내 조작 바를 영어로 계산합니다. 화면이 읽는 100ms 이전의 보간 없이, 서버의 이 Tick의 값을 그대로 읽습니다.
fn bar_of(scene: &Scene) -> ControlBar {
    let snapshot = Snapshot::from_sim(&scene.sim);
    let tick = snapshot.tick as f64;
    let mut buffer = SnapshotBuffer::new(scene.sim.tuning().tick_hz);
    buffer.push(snapshot);
    let frame = buffer.sample_at(tick).expect("a snapshot was pushed");
    let me = frame
        .player(scene.me.0)
        .expect("the player is in the frame");
    let you = scene
        .sim
        .player(scene.me)
        .expect("the player is in the room");
    let world = Welcome::from_sim(&scene.sim, you, &room(), SeatToken([7; 16])).world;
    ControlBar::of(me, &frame, &world, Lang::En)
}

/// 바에서 이 키의 칸이 밝은지 봅니다. 칸이 없으면 어두운 것으로 칩니다.
fn is_lit(bar: &ControlBar, key: Key) -> bool {
    let name = key.control().key(Lang::En);
    bar.cells
        .iter()
        .find(|cell| cell.key.as_deref() == Some(name.as_str()))
        .is_some_and(|cell| cell.state == CellState::Active)
}

/// 서버가 키를 받은 결과입니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    /// 키를 누른 Tick과 이 키만 뗀 Tick의 결과가 다릅니다. 서버가 키로 무언가를 했습니다.
    Accepts,
    /// 두 결과가 같습니다. 서버가 키를 받지 않았습니다.
    Ignores,
    /// 건설 키를 받았지만 건설할 타일 때문에 거절했습니다. 바가 칸의 밝기에 넣지 않는 조건입니다.
    RefusesTheTile,
}

/// 같은 상황에서 이 키를 누른 Tick과 이 키만 뗀 Tick의 결과를 견주어서 서버의 판정을 정합니다.
fn server_verdict(recipe: Recipe, key: Key) -> Verdict {
    let after = |down: bool| {
        let mut scene = recipe();
        let input = key.set(scene.held, down);
        scene.run(input, 1);
        let refused_for_the_tile = scene
            .sim
            .player(scene.me)
            .and_then(|player| player.build_refusal())
            .is_some_and(|refusal| TILE_REASONS.contains(&refusal.why));
        (key.effect(&scene.sim, scene.me), refused_for_the_tile)
    };
    let (pressed, refused_for_the_tile) = after(true);
    let (released, _) = after(false);
    if pressed != released {
        Verdict::Accepts
    } else if refused_for_the_tile {
        Verdict::RefusesTheTile
    } else {
        Verdict::Ignores
    }
}

/// 상황마다 모든 키에서 칸의 밝기와 서버의 판정이 어긋나는 곳을 글로 적어 돌려줍니다. 어긋남이 없으면 비어 있습니다.
fn disagreements(scenes: &[(&str, Recipe)]) -> Vec<String> {
    let mut found = Vec::new();
    for (name, recipe) in scenes {
        let bar = bar_of(&recipe());
        for key in KEYS {
            let lit = is_lit(&bar, key);
            let verdict = server_verdict(*recipe, key);
            let agrees = match verdict {
                Verdict::Accepts => lit,
                Verdict::Ignores => !lit,
                Verdict::RefusesTheTile => lit,
            };
            if !agrees {
                found.push(format!(
                    "{name}: {key:?} is {} on the bar but the server {verdict:?}",
                    if lit { "lit" } else { "dark" },
                ));
            }
        }
    }
    found
}

fn assert_agree(scenes: &[(&str, Recipe)]) {
    let found = disagreements(scenes);
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}

// 야영지

fn camp_with_a_sword() -> Scene {
    camp(|_| {})
}

fn camp_with_two_weapons() -> Scene {
    camp(two_weapons)
}

/// 진열대의 활 곁에 서 있습니다. 든 무기가 검이므로 F로 활을 집을 수 있습니다.
fn camp_beside_the_bow_rack() -> Scene {
    camp(|tuning| {
        let (_, rack) = tuning
            .map
            .camp
            .racks()
            .find(|(kind, _)| *kind == WeaponKind::Bow)
            .expect("the camp has a bow rack");
        tuning.map.player_spawns = vec![rack];
    })
}

/// 진열대의 검 곁에 서 있습니다. 이미 검을 들고 있고, 활의 진열대는 닿지 않는 서쪽에 서 있으므로 집을 것이 없습니다.
fn camp_beside_the_rack_of_the_weapon_i_hold() -> Scene {
    let scene = camp(|tuning| {
        let (_, rack) = tuning
            .map
            .camp
            .racks()
            .find(|(kind, _)| *kind == WeaponKind::Sword)
            .expect("the camp has a sword rack");
        tuning.map.player_spawns = vec![Vec2::new(rack.x - 1.5, rack.y)];
    });
    let reach = scene.sim.tuning().loot.take_reach;
    let radius = scene.sim.tuning().player.radius;
    let me = scene.sim.player(scene.me).expect("I am in the room").pos;
    let gap = |kind| {
        let rack = scene
            .sim
            .racks()
            .find(|rack| rack.kind == kind)
            .expect("the camp has the rack");
        rack.pos.distance(me) - radius
    };
    assert!(
        gap(WeaponKind::Sword) <= reach,
        "the sword rack is in reach"
    );
    assert!(gap(WeaponKind::Bow) > reach, "the bow rack is not");
    assert_eq!(scene.sim.prompt(scene.me), None, "nothing to take");
    scene
}

fn camp_ready() -> Scene {
    camp_with_two_weapons().tapping(press(|input| input.toggle_ready = true))
}

#[test]
fn in_the_camp_the_bar_is_lit_where_the_server_listens() {
    assert_agree(&[
        ("camp, one sword", camp_with_a_sword),
        ("camp, two weapons", camp_with_two_weapons),
        ("camp, beside a rack", camp_beside_the_bow_rack),
        (
            "camp, beside the rack of my own weapon",
            camp_beside_the_rack_of_the_weapon_i_hold,
        ),
        ("camp, ready", camp_ready),
    ]);
}

// 원정의 낮, 밤, 새벽

fn day_with_a_sword() -> Scene {
    expedition(|_| {})
}

fn day_with_two_weapons() -> Scene {
    expedition(two_weapons)
}

/// 낮이 곧 끝나서 밤의 첫 Tick까지 진행한 상황입니다. 무리는 아직 멀리 있습니다.
fn night_with_two_weapons() -> Scene {
    let mut scene = expedition(|tuning| {
        two_weapons(tuning);
        tuning.cycle.day_secs = 0.1;
    });
    for _ in 0..40 {
        if matches!(scene.sim.phase(), Some(Phase::Night { .. })) {
            return scene;
        }
        scene.run(PlayerInput::default(), 1);
    }
    panic!("the night did not begin: {:?}", scene.sim.phase());
}

#[test]
fn in_the_day_and_the_night_the_bar_is_lit_where_the_server_listens() {
    assert_agree(&[
        ("day, one sword", day_with_a_sword),
        ("day, two weapons", day_with_two_weapons),
        ("night, two weapons", night_with_two_weapons),
    ]);
}

/// 밤마다 무리가 하나이고 몬스터가 한 마리입니다. 몬스터를 처치하면 마지막 밤이 아닐 때는 새벽이 됩니다.
fn short_nights(tuning: &mut Tuning, count: usize) {
    let one_monster = NightPlan {
        waves: vec![Wave {
            packs: vec![Pack::always(MonsterKind::Grunt, 1)],
        }],
    };
    tuning.nights.plans = vec![one_monster; count];
}

fn two_short_nights(tuning: &mut Tuning) {
    short_nights(tuning, 2);
}

/// 마차의 동쪽 가장자리에서 2타일 떨어진 곳에 밤이 되자마자 몬스터가 한 마리 나타나는 수치입니다.
/// 건설할 수 있는 거리를 줄여서 몬스터가 나타나는 거리도 줄일 수 있게 합니다.
fn a_monster_right_beside_the_wagon(tuning: &mut Tuning) {
    tuning.village.build_range = 0.5;
    tuning.nights.spawn_distance = 2.0;
    tuning.nights.spawn_lanes = 1;
    tuning.cycle.day_secs = 0.05;
    tuning.nights.first_wave_delay_secs = 0.05;
}

/// 몬스터 한 마리를 쫓아가서 처치하고 새벽이 된 상황입니다. 몬스터의 HP가 1이라서 한 번 베면 쓰러집니다.
fn dawn_after_the_night_was_won() -> Scene {
    let mut scene = expedition(|tuning| {
        two_short_nights(tuning);
        a_monster_right_beside_the_wagon(tuning);
        tuning.monsters.grunt.max_hp = 1;
        tuning.monsters.grunt.aggro_range = 0.1;
    });
    for _ in 0..400 {
        if matches!(scene.sim.phase(), Some(Phase::Dawn { .. })) {
            // 방금 벤 칼이 식을 때까지 기다립니다. 쿨다운 동안에는 공격 키를 눌러도 칼이 나가지 않고, 바는 쿨다운을 알지 못합니다.
            return scene.holding(PlayerInput::default(), 12);
        }
        let here = scene.sim.player(scene.me).expect("I am in the room").pos;
        let toward = scene
            .sim
            .monsters()
            .next()
            .map_or(Vec2::new(1.0, 0.0), |monster| monster.pos - here);
        let chase = press(|input| {
            input.attack = true;
            input.aim = AimDir::new(toward.x, toward.y);
            input.move_dir = MoveDir::new(toward.x, toward.y);
        });
        scene.run(chase, 1);
    }
    panic!("the dawn did not come: {:?}", scene.sim.phase());
}

#[test]
fn at_dawn_the_bar_is_lit_where_the_server_listens() {
    assert_agree(&[("dawn", dawn_after_the_night_was_won)]);
}

// 일하는 중

fn holding_f() -> PlayerInput {
    press(|input| input.interact = true)
}

/// 채집 지점의 동쪽 곁에서 F를 누르고 있습니다. 동쪽으로 걸을 길이 열려 있습니다.
fn gathering() -> Scene {
    expedition(|tuning| {
        two_weapons(tuning);
        tuning.map.player_spawns = vec![Vec2::new(55.5, 41.5)];
    })
    .holding(holding_f(), 3)
}

/// 채집 지점 곁에서 들 수 있는 만큼 다 들었습니다. 더 채집할 수 없으므로 F로 시작할 일이 없습니다.
fn standing_at_a_node_with_a_full_load() -> Scene {
    let mut scene = gathering();
    let tuning = scene.sim.tuning();
    let pulses = tuning.resources.carry_capacity;
    let ticks = pulses * tuning.ticks(tuning.resources.gather_pulse_secs) + 2;
    scene.run(holding_f(), ticks);
    assert_eq!(
        scene.sim.player(scene.me).map(|player| player.carried()),
        Some(pulses),
        "the load is full"
    );
    scene.holding(PlayerInput::default(), 1)
}

/// 새벽에 마차 곁에서 F를 누르고 있습니다. 마차는 밤에 몬스터에게 맞아서 손상되었고, 서버는 마차를 수리하는 중입니다.
fn repairing_the_wagon() -> Scene {
    let scene = dawn_after_the_night_was_won().holding(holding_f(), 3);
    let wagon = scene.sim.wagon();
    assert!(
        wagon.hp < scene.sim.tuning().wagon.max_hp,
        "the wagon is damaged"
    );
    assert!(
        matches!(
            scene
                .sim
                .player(scene.me)
                .and_then(|player| player.interaction()),
            Some(Interaction::Repairing {
                target: RepairTarget::Wagon,
                ..
            })
        ),
        "I am repairing the wagon"
    );
    scene
}

/// 낮에 지은 감시탑을 밤에 파괴병이 때려서 손상되었습니다. 서버가 수리를 안내하자마자 F를 누르고 있고, 서버는 포탑을 수리하는 중입니다.
/// 파괴병은 HP가 매우 커서 처치되지 않고 계속 포탑을 때립니다.
fn repairing_a_tower() -> Scene {
    let mut scene = expedition(|tuning| {
        let sapper = NightPlan {
            waves: vec![Wave {
                packs: vec![Pack::always(MonsterKind::Sapper, 1)],
            }],
        };
        tuning.nights.plans = vec![sapper; 2];
        tuning.wagon.start_stash = 100;
        tuning.cycle.day_secs = 4.0;
        tuning.nights.first_wave_delay_secs = 0.05;
        tuning.monsters.sapper.max_hp = 1_000_000;
    });
    let build_ticks = scene
        .sim
        .tuning()
        .ticks(scene.sim.tuning().structures.watchtower.build_secs);
    scene.run(press(|input| input.build = true), build_ticks + 1);
    assert_eq!(scene.sim.towers().count(), 1, "the tower stands");
    for _ in 0..600 {
        if scene.sim.prompt(scene.me) == Some(Prompt::RepairTower) {
            let scene = scene.holding(holding_f(), 3);
            assert!(
                matches!(
                    scene
                        .sim
                        .player(scene.me)
                        .and_then(|player| player.interaction()),
                    Some(Interaction::Repairing {
                        target: RepairTarget::Tower(_),
                        ..
                    })
                ),
                "I am repairing the tower"
            );
            return scene;
        }
        scene.run(PlayerInput::default(), 1);
    }
    panic!("the tower was not damaged: {:?}", scene.sim.phase());
}

#[test]
fn while_repairing_the_bar_is_lit_where_the_server_listens() {
    assert_agree(&[
        ("repairing the wagon", repairing_the_wagon),
        ("repairing a tower", repairing_a_tower),
    ]);
}

/// 상자의 남쪽 곁에서 F를 누르고 있습니다. 상자는 열리는 중이고 다 열리지 않았습니다.
fn opening_a_chest() -> Scene {
    expedition(|tuning| {
        two_weapons(tuning);
        tuning.map.chest_sites = vec![Tile::new(47, 32)];
        tuning.loot.chests_per_day = 1;
        tuning.map.player_spawns = vec![Vec2::new(47.5, 33.6)];
    })
    .holding(holding_f(), 3)
}

/// 방금 연 상자에서 나온 무기가 발 앞에 놓여 있고, F를 떼고 있습니다.
fn a_weapon_lies_at_my_feet() -> Scene {
    let mut scene = opening_a_chest();
    let open_ticks = scene.sim.tuning().ticks(scene.sim.tuning().loot.open_secs);
    scene.run(holding_f(), open_ticks);
    assert!(scene.sim.ground_weapons().count() > 0, "the chest is open");
    scene.holding(PlayerInput::default(), 1)
}

/// 쓰러진 동료를 부활시키는 몬스터 한 마리가 첫 플레이어를 한 번에 쓰러뜨리고, 쿨다운이 길어서 다시 공격하지 않습니다.
/// 둘째 플레이어는 첫 플레이어의 곁에 서 있습니다.
fn a_pair_where_the_first_player_falls(tuning: &mut Tuning) {
    two_short_nights(tuning);
    a_monster_right_beside_the_wagon(tuning);
    tuning.max_players = 2;
    tuning.map.player_spawns = vec![Vec2::new(37.2, 32.0), Vec2::new(38.2, 32.0)];
    tuning.monsters.grunt.attack_damage = 100;
    tuning.monsters.grunt.attack_cooldown_secs = 100.0;
    tuning.wagon.max_hp = u32::MAX;
    tuning.wagon.recovery.hp_per_pulse = 0;
}

/// 둘째 플레이어가 F를 누르고 있어서 쓰러진 첫 플레이어를 부활시키는 중입니다. 조작 바는 둘째 플레이어의 것입니다.
fn reviving_my_ally() -> Scene {
    let mut scene = expedition(a_pair_where_the_first_player_falls);
    scene.me = scene.sim.add_player().expect("the room has space");
    scene.holding(holding_f(), 8)
}

#[test]
fn while_working_the_bar_is_lit_where_the_server_listens() {
    assert_agree(&[
        ("gathering", gathering),
        (
            "a node in reach with a full load",
            standing_at_a_node_with_a_full_load,
        ),
        ("opening a chest", opening_a_chest),
        ("a weapon at my feet", a_weapon_lies_at_my_feet),
        ("reviving my ally", reviving_my_ally),
    ]);
}

// 건설

fn building() -> Scene {
    expedition(two_weapons).holding(press(|input| input.build = true), 3)
}

/// 보관함에 자원이 넉넉하고 포탑의 상한이 하나입니다. 짓는 중인 이 포탑이 상한을 채웁니다.
fn building_the_last_tower_the_limit_allows() -> Scene {
    expedition(|tuning| {
        two_weapons(tuning);
        tuning.village.tower_limit = 1;
        tuning.wagon.start_stash = 100;
    })
    .holding(press(|input| input.build = true), 3)
}

fn building_with_a_rich_stash() -> Scene {
    expedition(|tuning| {
        two_weapons(tuning);
        tuning.wagon.start_stash = 100;
    })
    .holding(press(|input| input.build = true), 3)
}

fn the_stash_is_one_short_of_a_tower() -> Scene {
    expedition(|tuning| tuning.wagon.start_stash = 9)
}

/// E로 고른 감속 포탑은 비용이 15이어서 보관함의 자원 10으로는 짓지 못합니다.
fn the_selected_tower_costs_more_than_the_stash() -> Scene {
    expedition(|_| {}).tapping(press(|input| input.cycle_tower = true))
}

fn the_stash_pays_exactly_one_tower() -> Scene {
    expedition(|tuning| tuning.wagon.start_stash = 10)
}

/// 상한이 하나이고 그 포탑이 이미 다 지어졌습니다.
fn the_tower_limit_is_reached() -> Scene {
    let mut scene = expedition(|tuning| {
        tuning.village.tower_limit = 1;
        tuning.wagon.start_stash = 100;
    });
    let ticks = scene
        .sim
        .tuning()
        .ticks(scene.sim.tuning().structures.watchtower.build_secs);
    scene.run(press(|input| input.build = true), ticks);
    assert_eq!(scene.sim.towers().count(), 1, "the tower stands");
    scene.holding(PlayerInput::default(), 1)
}

#[test]
fn while_building_the_bar_is_lit_where_the_server_listens() {
    assert_agree(&[
        ("building, the stash is spent", building),
        (
            "building, the limit is reached by this tower",
            building_the_last_tower_the_limit_allows,
        ),
        ("building, a rich stash", building_with_a_rich_stash),
    ]);
}

#[test]
fn b_follows_the_stash_and_the_tower_limit_when_nothing_is_being_built() {
    assert_agree(&[
        ("the stash is one short", the_stash_is_one_short_of_a_tower),
        (
            "the selected tower costs more",
            the_selected_tower_costs_more_than_the_stash,
        ),
        ("the stash pays exactly", the_stash_pays_exactly_one_tower),
        ("the tower limit is reached", the_tower_limit_is_reached),
    ]);
}

// 쓰러짐과 사망

fn downed() -> Scene {
    let mut scene = expedition(a_pair_where_the_first_player_falls);
    scene.sim.add_player().expect("the room has space");
    scene.holding(PlayerInput::default(), 8)
}

/// 둘째 플레이어가 F를 누르고 있어서 쓰러진 첫 플레이어를 부활시키는 중입니다. 조작 바는 쓰러진 첫 플레이어의 것입니다.
fn downed_and_being_revived() -> Scene {
    let mut scene = expedition(a_pair_where_the_first_player_falls);
    let ally = scene.sim.add_player().expect("the room has space");
    scene.others.insert(ally, holding_f());
    scene.holding(PlayerInput::default(), 8)
}

fn dead() -> Scene {
    let mut scene = expedition(|tuning| {
        a_pair_where_the_first_player_falls(tuning);
        tuning.revive.bleed_secs = 0.2;
    });
    scene.sim.add_player().expect("the room has space");
    scene.holding(PlayerInput::default(), 16)
}

#[test]
fn when_downed_or_dead_the_bar_is_lit_where_the_server_listens() {
    let downed_player = downed();
    assert!(
        downed_player
            .sim
            .player(downed_player.me)
            .is_some_and(|player| player.is_downed()),
        "the first player is downed"
    );
    assert_agree(&[
        ("downed", downed),
        ("downed and being revived", downed_and_being_revived),
        ("dead", dead),
    ]);
}

// 결과 화면

fn the_result_screen() -> Scene {
    let mut scene = expedition(|tuning| {
        a_monster_right_beside_the_wagon(tuning);
        two_short_nights(tuning);
        tuning.wagon.max_hp = 1;
        tuning.monsters.grunt.aggro_range = 0.1;
    });
    for _ in 0..200 {
        if scene.sim.debrief().is_some() {
            return scene;
        }
        scene.run(PlayerInput::default(), 1);
    }
    panic!("the expedition did not end: {:?}", scene.sim.stage());
}

fn the_result_screen_after_i_confirmed() -> Scene {
    let mut scene = expedition(|tuning| {
        a_monster_right_beside_the_wagon(tuning);
        two_short_nights(tuning);
        tuning.wagon.max_hp = 1;
        tuning.monsters.grunt.aggro_range = 0.1;
        tuning.max_players = 2;
    });
    scene.sim.add_player().expect("the room has space");
    for _ in 0..200 {
        if scene.sim.debrief().is_some() {
            return scene.tapping(press(|input| input.confirm = true));
        }
        scene.run(PlayerInput::default(), 1);
    }
    panic!("the expedition did not end: {:?}", scene.sim.stage());
}

#[test]
fn on_the_result_screen_the_bar_is_lit_where_the_server_listens() {
    assert_agree(&[
        ("the result screen", the_result_screen),
        (
            "the result screen, confirmed",
            the_result_screen_after_i_confirmed,
        ),
    ]);
}

// 달리기 게이지

/// 달리기 게이지를 비운 뒤에 키를 떼고 `rest_ticks` Tick을 쉰 상황입니다. 쉬는 Tick마다 가득 찬 값의 0.5%(80점)가 찹니다.
fn the_gauge_after_resting(rest_ticks: u32) -> Scene {
    let sprinting = |x: f32| {
        press(|input| {
            input.move_dir = MoveDir::new(x, 0.0);
            input.sprint = true;
        })
    };
    // 가득 찬 게이지로 달릴 수 있는 80 Tick을 동쪽으로 40 Tick, 서쪽으로 40 Tick 나누어서 쓰면 출발한 자리로 돌아옵니다.
    expedition(two_weapons)
        .holding(sprinting(1.0), 40)
        .holding(sprinting(-1.0), 40)
        .holding(PlayerInput::default(), rest_ticks)
}

fn gauge_empty() -> Scene {
    the_gauge_after_resting(0)
}

/// 160점이 찼습니다. 스냅샷은 1%로 보이지만 달리는 Tick 하나의 비용(200점)에 모자랍니다.
fn gauge_at_one_percent_but_short_of_a_sprint_tick() -> Scene {
    the_gauge_after_resting(2)
}

/// 240점이 찼습니다. 1%로 보이고 달리는 Tick 하나를 낼 수 있습니다.
fn gauge_at_one_percent_with_a_sprint_tick() -> Scene {
    the_gauge_after_resting(3)
}

fn gauge_a_few_percent() -> Scene {
    the_gauge_after_resting(10)
}

#[test]
fn with_the_gauge_low_the_bar_is_lit_where_the_server_listens() {
    assert_agree(&[
        ("gauge empty", gauge_empty),
        (
            "gauge 160 points",
            gauge_at_one_percent_but_short_of_a_sprint_tick,
        ),
        ("gauge 240 points", gauge_at_one_percent_with_a_sprint_tick),
        ("gauge a few percent", gauge_a_few_percent),
    ]);
}

// 밀려나는 중

/// 마지막 밤의 무리를 처치하면 보스가 나타나서 마차를 향해 돌진합니다. 보스 곁에 서 있던 플레이어가 돌진에 맞고 밀려나기 시작한 Tick입니다.
fn knocked_by_the_boss() -> Scene {
    let mut scene = expedition(|tuning| {
        short_nights(tuning, 1);
        a_monster_right_beside_the_wagon(tuning);
        tuning.monsters.grunt.max_hp = 1;
        tuning.monsters.grunt.aggro_range = 0.1;
        tuning.player.max_hp = 5000;
        if let Finale::Boss(boss) = &mut tuning.nights.finale {
            boss.warning_secs = 0.1;
            boss.script = vec![Move::Charge];
        }
    });
    for _ in 0..3000 {
        let me = scene.sim.player(scene.me).expect("I am in the room");
        if matches!(me.interaction(), Some(Interaction::Knocked { .. })) {
            return scene;
        }
        let toward = |from: Vec2, to: Vec2| MoveDir::new(to.x - from.x, to.y - from.y);
        let input = match (scene.sim.boss(), scene.sim.monsters().next()) {
            (Some(boss), _) => {
                let boss_at = scene
                    .sim
                    .monsters()
                    .find(|monster| monster.id == boss.id)
                    .map_or(me.pos, |monster| monster.pos);
                let near = me.pos.distance(boss_at) < 0.8;
                press(|input| {
                    input.move_dir = if near {
                        MoveDir::default()
                    } else {
                        toward(me.pos, boss_at)
                    }
                })
            }
            (None, Some(grunt)) => {
                let aim = grunt.pos - me.pos;
                press(|input| {
                    input.attack = true;
                    input.aim = AimDir::new(aim.x, aim.y);
                    input.move_dir = toward(me.pos, grunt.pos);
                })
            }
            (None, None) => PlayerInput::default(),
        };
        scene.run(input, 1);
    }
    panic!("the boss did not push me: {:?}", scene.sim.phase());
}

#[test]
fn while_pushed_by_the_boss_the_bar_is_lit_where_the_server_listens() {
    assert_agree(&[("pushed by the boss", knocked_by_the_boss)]);
}

#[test]
fn b_stays_lit_when_only_the_tile_in_front_refuses() {
    // 마차의 바로 북쪽 타일에서 남쪽을 바라보면 앞 타일이 마차입니다. 비용과 상한은 모두 충분합니다.
    let mut scene = expedition(|tuning| tuning.map.player_spawns = vec![Vec2::new(32.5, 30.5)]);
    assert!(is_lit(&bar_of(&scene), Key::Build));

    let toward_the_wagon = press(|input| {
        input.build = true;
        input.aim = AimDir::new(0.0, 1.0);
    });
    scene.run(toward_the_wagon, 1);

    let refusal = scene
        .sim
        .player(scene.me)
        .and_then(|player| player.build_refusal())
        .expect("the server refused");
    assert_eq!(refusal.why, CannotBuild::TileTaken);
    assert!(TILE_REASONS.contains(&refusal.why));
    assert!(
        is_lit(&bar_of(&scene), Key::Build),
        "the bar does not read the tile"
    );
}
