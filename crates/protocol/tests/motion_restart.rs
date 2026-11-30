//! 스냅샷과 입장 안내만으로 이동을 다시 시작해도 서버와 같은 길을 가는지 확인합니다.
//!
//! 서버가 Tick을 끝낼 때마다 스냅샷을 만들고, 그 스냅샷에서 플레이어의 이동 상태(`WirePlayer::to_motion`)와 타일 지도(`Snapshot::tile_map`)를,
//! 입장 안내에서 이동의 수치(`Welcome::motion_tuning`)를 되살립니다. 스냅샷과 입장 안내는 전송 형식(`encode_server`와 `decode_server`)을 한 번 거친 값입니다.
//! 되살린 값으로 다음 Tick의 입력을 `advance`에 넘긴 결과가
//! 서버가 같은 입력으로 낸 다음 Tick의 이동과 비트까지 같아야 합니다. 입력은 서버가 쓰는 변환(`InputMsg::into_rules`)을 거칩니다.
//! 되살린 이동 상태가 Tick마다 서버의 이동 상태와 같다는 것도 함께 확인합니다.
//!
//! 서버만 아는 일이 일어나는 Tick은 스냅샷에서 다시 시작한 이동이 서버와 다른 길을 갈 수 있습니다. 그 일은 다음과 같습니다.
//! - 쓰러짐과 사망, 하던 일(부활, 수리, 채집, 건설, 상자 열기)의 시작과 끝, 밀려나기 시작함. 이동 상태의 종류가 바뀌므로 `decided_by_the_server`가 가려내서 따로 셉니다.
//! - 한 Tick 안에서 일이 시작되고 끝남. 이동 상태의 종류가 앞뒤로 같아서 가려내지 못합니다.
//! - 건설하는 사람이 다음 포탑을 짓기 시작하면 몸이 밀려납니다(`Busy`에서 `Busy`). 종류가 같아서 가려내지 못합니다.
//! - 같은 Tick에서 이동보다 먼저 타일이 바뀜. 다른 플레이어가 포탑을 짓기 시작하거나, 새 상자가 놓입니다.
//! - 단계가 바뀌는 Tick. 원정이 시작되면 플레이어가 등장 지점으로 돌아가고, 새 낮이 시작되면 게이지가 가득 차며 상자의 타일에 서 있던 플레이어가 밀려납니다.
//! - 결과 화면. 서버가 플레이어를 움직이지 않고 게이지도 채우지 않으므로, 스냅샷에서 `advance`를 부르면 서버와 다른 길을 갑니다. 이 사실은 시험이 따로 고정합니다.
//!
//! 종류가 바뀌는 일이 일어난 뒤의 스냅샷에서 다시 시작하면 같은 길을 가므로, 이어지는 Tick은 모두 견줍니다. 종류가 바뀌지 않는 일은 시험이 고른 상황에서 일어나지 않습니다.

mod common;

use caravan_protocol::{
    InputMsg, RoomCode, SeatToken, ServerMsg, Snapshot, Welcome, WireBossAct, WireBuffs, WireChest,
    WireInteraction, WireLife, WireNightStep, WirePhase, WireStructureKind, WireTile, WireTower,
    WireTowerState, WireVec2, check_snapshot, decode_server, encode_server,
};
use caravan_rules::{
    Condition, Life, MonsterKind, Motion, MotionTuning, NightPlan, Pack, PlayerId, PlayerInput,
    PlayerInputs, Seed, Sim, Start, Tile, Tuning, Vec2, Wave, Work, advance,
};

use common::{assert_restored_is_served, bits};

fn room() -> RoomCode {
    RoomCode::parse("test").expect("a valid room code")
}

/// 규칙이 `Tuning::validate`를 통과하는 수치만 받으므로, 바꾼 수치도 같은 검사를 거칩니다.
fn sim_with(adjust: impl FnOnce(&mut Tuning)) -> Sim {
    let mut tuning = Tuning::default();
    tuning.camp.start = Start::AtOnce;
    adjust(&mut tuning);
    tuning.validate().expect("the adjusted numbers are valid");
    Sim::new(tuning, Seed(1))
}

/// 입력 메시지입니다. 이동과 조준이 같은 방향입니다.
fn walk(seq: u32, x: f32, y: f32, sprint: bool) -> InputMsg {
    InputMsg {
        seq,
        move_dir: WireVec2::new(x, y),
        aim: WireVec2::new(x, y),
        sprint,
        ..InputMsg::default()
    }
}

/// 한 Tick을 견준 결과입니다.
#[derive(Debug, PartialEq)]
enum Verdict {
    /// 되살린 상태에서 계산한 이동이 서버의 이동과 비트까지 같았습니다.
    Same,
    /// 서버만 아는 일이 이 Tick에 일어났습니다. 되살린 상태는 그 일을 알 수 없으므로 견주지 않았습니다.
    ServerDecided,
}

/// 서버가 보낸 메시지를 클라이언트가 받는 모습으로 바꿉니다. 전송 형식으로 인코딩했다가 디코딩합니다.
fn through_the_wire(msg: &ServerMsg) -> ServerMsg {
    decode_server(&encode_server(msg)).expect("a message the server sends decodes")
}

/// 서버가 Tick마다 진행하는 방과, 그 방에 입장한 플레이어가 받은 입장 안내입니다.
struct Room {
    sim: Sim,
    welcome: Welcome,
    tuning: MotionTuning,
}

impl Room {
    /// 입장 안내는 첫 플레이어에게 보낸 것이고, 전송 형식을 거친 값입니다. 고정된 세계의 값만 있으므로 어느 플레이어의 것이든 같습니다.
    fn new(mut sim: Sim, players: usize) -> (Room, Vec<PlayerId>) {
        let ids: Vec<PlayerId> = (0..players)
            .map(|_| sim.add_player().expect("the room has space"))
            .collect();
        let sent = Welcome::from_sim(
            &sim,
            sim.player(ids[0]).expect("the player"),
            &room(),
            SeatToken([7; 16]),
        );
        let ServerMsg::Welcome(welcome) = through_the_wire(&ServerMsg::Welcome(Box::new(sent)))
        else {
            panic!("a welcome stays a welcome on the wire");
        };
        let welcome = *welcome;
        let tuning = welcome.motion_tuning().expect("a valid tuning");
        (
            Room {
                sim,
                welcome,
                tuning,
            },
            ids,
        )
    }

    /// 서버가 지금 방의 모든 접속에 보내는 스냅샷입니다. 전송 형식을 거친 값입니다.
    /// 클라이언트는 `check_snapshot`을 통과한 스냅샷만 쓰므로, 서버가 보내는 스냅샷은 모든 상황에서 이 검사를 통과해야 합니다.
    fn snapshot(&self) -> Snapshot {
        let ServerMsg::Snapshot(snapshot) = through_the_wire(&ServerMsg::Snapshot(Box::new(
            Snapshot::from_sim(&self.sim),
        ))) else {
            panic!("a snapshot stays a snapshot on the wire");
        };
        if let Err(reason) = check_snapshot(&snapshot, &self.welcome.world) {
            panic!(
                "tick {}: the client drops the server's snapshot: {reason}",
                snapshot.tick
            );
        }
        *snapshot
    }

    /// 입력으로 서버를 한 Tick 진행하고, 진행하기 전의 스냅샷에서 되살린 상태로 `watched` 플레이어마다 같은 입력의 한 Tick을 계산해서 서버와 견줍니다.
    /// 견줄 수 없는 일(서버만 아는 일)이 있었는지는 플레이어마다 돌려줍니다.
    fn step(&mut self, inputs: &[(PlayerId, InputMsg)], watched: &[PlayerId]) -> Vec<Verdict> {
        let snapshot = self.snapshot();
        let tiles = snapshot.tile_map(&self.welcome.world);
        let mut restarted: Vec<(PlayerId, Motion, PlayerInput)> = watched
            .iter()
            .map(|id| {
                let wire = snapshot
                    .players
                    .iter()
                    .find(|player| player.id == id.0)
                    .expect("the player is in the snapshot");
                let input = inputs
                    .iter()
                    .find(|(who, _)| who == id)
                    .map_or_else(PlayerInput::default, |(_, msg)| msg.into_rules());
                (*id, wire.to_motion(&self.tuning), input)
            })
            .collect();
        let before: Vec<Motion> = restarted.iter().map(|(_, motion, _)| *motion).collect();
        for ((id, _, _), restored) in restarted.iter().zip(&before) {
            let served = self.sim.player(*id).expect("the player").motion();
            assert_restored_is_served(restored, &served, &format!("tick {}", self.sim.tick()));
        }
        for (_, motion, input) in &mut restarted {
            advance(motion, input, &tiles, &self.tuning);
        }

        let inputs: PlayerInputs = inputs
            .iter()
            .map(|(id, msg)| (*id, msg.into_rules()))
            .collect();
        self.sim.step(&inputs);

        restarted
            .iter()
            .zip(&before)
            .map(|((id, restored, input), before)| {
                let served = self.sim.player(*id).expect("the player").motion();
                if decided_by_the_server(before, &served) {
                    return Verdict::ServerDecided;
                }
                assert_same_walk(restored, &served, input, self.sim.tick());
                Verdict::Same
            })
            .collect()
    }
}

/// 이동 상태의 종류입니다. 살아 있으면 하고 있는 일의 종류로 나눕니다.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Free,
    Busy,
    Knocked,
    Downed,
    Dead,
}

fn kind_of(motion: &Motion) -> Kind {
    match motion.condition {
        Condition::Alive {
            work: Work::Free, ..
        } => Kind::Free,
        Condition::Alive {
            work: Work::Busy, ..
        } => Kind::Busy,
        Condition::Alive {
            work: Work::Knocked { .. },
            ..
        } => Kind::Knocked,
        Condition::Downed => Kind::Downed,
        Condition::Dead => Kind::Dead,
    }
}

/// 이 Tick이 서버만 아는 일 가운데 상태의 종류가 바뀌는 일을 담고 있는지입니다. 상태의 종류가 바뀌었으면 그렇고, 마지막 걸음을 마친 밀려남이 끝나는 것은 `advance`가 아는 일이므로 아닙니다.
/// 종류가 바뀌지 않는 서버만 아는 일(파일의 설명)은 가려내지 못합니다.
fn decided_by_the_server(before: &Motion, after: &Motion) -> bool {
    let knock_ended = matches!(
        before.condition,
        Condition::Alive {
            work: Work::Knocked { ticks_left: 0, .. },
            ..
        }
    ) && kind_of(after) == Kind::Free;
    kind_of(before) != kind_of(after) && !knock_ended
}

/// 되살린 상태에서 계산한 이동이 서버의 이동과 비트까지 같은지 봅니다. 보는 방향은 입력에 조준이 있을 때만 견줍니다. 입력이 정하는 값이기 때문입니다.
/// 이동 속도 버프의 켜짐은 서버가 정하는 값이고 이동이 읽는 값은 Tick 앞의 상태이므로 견주지 않습니다.
fn assert_same_walk(restored: &Motion, served: &Motion, input: &PlayerInput, tick: u64) {
    assert_eq!(
        bits(restored.pos),
        bits(served.pos),
        "tick {tick}: {restored:?} against {served:?}"
    );
    if input.aim.get().is_some() {
        assert_eq!(bits(restored.facing), bits(served.facing), "tick {tick}");
    }
    match (restored.condition, served.condition) {
        (
            Condition::Alive {
                stamina: restored_stamina,
                work: restored_work,
                swift: _,
            },
            Condition::Alive {
                stamina: served_stamina,
                work: served_work,
                swift: _,
            },
        ) => {
            assert_eq!(restored_stamina, served_stamina, "tick {tick}");
            match (restored_work, served_work) {
                (Work::Free, Work::Free) | (Work::Busy, Work::Busy) => {}
                (
                    Work::Knocked {
                        step: restored_step,
                        ticks_left: restored_left,
                    },
                    Work::Knocked {
                        step: served_step,
                        ticks_left: served_left,
                    },
                ) => {
                    assert_eq!(bits(restored_step), bits(served_step), "tick {tick}");
                    assert_eq!(restored_left, served_left, "tick {tick}");
                }
                other => panic!("tick {tick}: work {other:?}"),
            }
        }
        (Condition::Downed, Condition::Downed) | (Condition::Dead, Condition::Dead) => {}
        other => panic!("tick {tick}: condition {other:?}"),
    }
}

/// 결정적인 난수입니다. 시험이 같은 입력의 열을 되풀이해서 만듭니다.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }

    /// -1 이상 1 이하입니다.
    fn signed(&mut self) -> f32 {
        (self.next() % 20_001) as f32 / 10_000.0 - 1.0
    }
}

/// 몬스터가 없는 낮의 방입니다. 걷는 길에 몬스터가 끼어들지 않습니다.
fn quiet_day() -> Sim {
    sim_with(|t| {
        t.guards.per_node = 0;
        t.guards.per_chest = 0;
    })
}

/// 두 플레이어가 맵을 마구 걷고 달리면서 `ticks` Tick 동안 Tick마다 스냅샷에서 다시 시작한 이동이 서버와 비트까지 같은지 확인합니다.
/// 게이지가 가득 찼던 때, 일부만 줄었던 때, 달리지 못할 만큼 모자랐던 때가 있었는지와, 걸음이 벽이나 모서리나 맵의 끝에 막힌 Tick의 수를 돌려줍니다.
fn walk_and_sprint_everywhere(
    room: &mut Room,
    ids: &[PlayerId],
    ticks: u32,
) -> ((bool, bool, bool), u32) {
    let mut random = Lcg(7);
    let mut directions = [(0.0, 0.0); 2];
    let mut sprinting = [false; 2];
    let mut stamina_seen = (false, false, false);
    let mut blocked_ticks = 0;
    for tick in 0..ticks {
        // 방향은 15 Tick마다, 달리기는 40 Tick마다 바뀌고, 길이가 1보다 짧은 방향과 멈춤도 나옵니다.
        let mut inputs = Vec::new();
        for (index, id) in ids.iter().enumerate() {
            if tick % 15 == 0 {
                directions[index] = match random.next() % 6 {
                    0 => (0.0, 0.0),
                    1 => (random.signed() * 0.4, random.signed() * 0.4),
                    _ => (random.signed(), random.signed()),
                };
            }
            if tick % 40 == 0 {
                sprinting[index] = !random.next().is_multiple_of(3);
            }
            let (x, y) = directions[index];
            inputs.push((*id, walk(tick + 1, x, y, sprinting[index])));
        }
        let before: Vec<Vec2> = ids
            .iter()
            .map(|id| room.sim.player(*id).expect("the player").pos)
            .collect();
        let verdicts = room.step(&inputs, ids);
        assert_eq!(verdicts, [Verdict::Same, Verdict::Same], "tick {tick}");

        for (index, id) in ids.iter().enumerate() {
            let player = room.sim.player(*id).expect("the player");
            let Condition::Alive { stamina, .. } = player.motion().condition else {
                panic!("alive");
            };
            let points = stamina.points();
            stamina_seen.0 |= points == 16_000;
            stamina_seen.1 |= points > 0 && points < 16_000;
            stamina_seen.2 |= points < 200;
            let (x, y) = directions[index];
            let wanted = Vec2::new(x, y).length() * 0.2;
            if wanted > 0.1 && player.pos.distance(before[index]) < wanted * 0.9 {
                blocked_ticks += 1;
            }
        }
    }
    (stamina_seen, blocked_ticks)
}

#[test]
fn walking_and_sprinting_everywhere_on_the_map_restarts_from_every_snapshot_with_the_servers_bits()
{
    let (mut room, ids) = Room::new(quiet_day(), 2);
    let (stamina_seen, blocked_ticks) = walk_and_sprint_everywhere(&mut room, &ids, 1_600);
    assert!(
        stamina_seen == (true, true, true),
        "the gauge was full, partly spent and too low to run: {stamina_seen:?}"
    );
    assert!(
        blocked_ticks >= 100,
        "the walk met walls, corners and the edge of the map: {blocked_ticks}"
    );
}

/// 야영지에서도 같은 길을 갑니다. 야영지의 타일 지도에는 채집 지점이 없고, 입장 안내가 싣는 채집 지점은 막지 않아야 합니다.
#[test]
fn walking_and_sprinting_everywhere_in_the_camp_restarts_from_every_snapshot_with_the_servers_bits()
{
    let (mut room, ids) = Room::new(Sim::new(Tuning::default(), Seed(1)), 2);
    assert!(matches!(room.snapshot().phase, WirePhase::Camp { .. }));
    let (stamina_seen, blocked_ticks) = walk_and_sprint_everywhere(&mut room, &ids, 1_200);
    assert!(
        matches!(room.snapshot().phase, WirePhase::Camp { .. }),
        "nobody got ready, so the room stayed in the camp"
    );
    assert!(
        stamina_seen == (true, true, true),
        "the gauge was full, partly spent and too low to run: {stamina_seen:?}"
    );
    assert!(
        blocked_ticks >= 50,
        "the walk met walls, corners and the edge of the map: {blocked_ticks}"
    );
}

/// 결과 화면에서는 서버가 플레이어를 움직이지 않고 게이지도 채우지 않습니다. 그래서 결과 화면의 스냅샷에서 `advance`를 부르면 걷고 게이지가 차서 서버의 다음 Tick과 다른 값이 됩니다.
#[test]
fn in_the_result_screen_the_server_moves_nobody_and_fills_no_gauge_so_a_walk_from_its_snapshot_leaves_the_servers_path()
 {
    // 마차의 체력이 1이어서 첫 몬스터가 마차를 부수면 패배의 결과 화면이 열립니다. 플레이어는 그 전에 달려서 게이지가 일부 줄어 있습니다.
    let (mut room, ids) = Room::new(
        sim_with(|t| {
            t.camp.debrief_secs = 5.0;
            t.wagon.max_hp = 1;
            t.monsters.grunt.aggro_range = 0.1;
            t.village.build_range = 0.5;
            t.nights.spawn_distance = 2.0;
            t.nights.spawn_lanes = 1;
            t.nights.plans = vec![NightPlan {
                waves: vec![Wave {
                    packs: vec![Pack::always(MonsterKind::Grunt, 1)],
                }],
            }];
            t.cycle.day_secs = 0.05;
            t.nights.first_wave_delay_secs = 0.05;
            t.guards.per_node = 0;
            t.guards.per_chest = 0;
        }),
        1,
    );
    let me = ids[0];
    let sprinting_east = walk(1, 1.0, 0.0, true);
    let resting_east = walk(1, 1.0, 0.0, false);
    for _ in 0..100 {
        if matches!(room.snapshot().phase, WirePhase::Debrief { .. }) {
            break;
        }
        room.step(&[(me, sprinting_east)], &[me]);
    }
    assert!(matches!(room.snapshot().phase, WirePhase::Debrief { .. }));

    let gauge = |motion: &Motion| match motion.condition {
        Condition::Alive { stamina, .. } => stamina.points(),
        other => panic!("alive expected, got {other:?}"),
    };
    for _ in 0..20 {
        let snapshot = room.snapshot();
        let tiles = snapshot.tile_map(&room.welcome.world);
        let wire = snapshot.players.iter().find(|p| p.id == me.0).unwrap();
        let mut restarted = wire.to_motion(&room.tuning);
        let served_before = room.sim.player(me).unwrap().motion();
        assert!(gauge(&served_before) < 16_000, "the gauge is partly spent");

        advance(
            &mut restarted,
            &resting_east.into_rules(),
            &tiles,
            &room.tuning,
        );
        room.sim
            .step(&PlayerInputs::from([(me, resting_east.into_rules())]));

        let served_after = room.sim.player(me).unwrap().motion();
        assert_eq!(
            bits(served_after.pos),
            bits(served_before.pos),
            "the server moves nobody in the result screen"
        );
        assert_eq!(
            gauge(&served_after),
            gauge(&served_before),
            "the server fills no gauge in the result screen"
        );
        assert_ne!(
            bits(restarted.pos),
            bits(served_after.pos),
            "a walk from the snapshot moves the player"
        );
        assert!(
            gauge(&restarted) > gauge(&served_after),
            "a walk from the snapshot fills the gauge"
        );
    }
}

/// 플레이어 둘이 마차 곁에서 시작하고, 몬스터가 첫 플레이어를 한 번에 쓰러뜨립니다. 쿨다운이 길어서 몬스터는 다시 공격하지 않습니다.
fn a_monster_downs_the_first_player_beside_the_wagon() -> Sim {
    sim_with(|t| {
        t.max_players = 2;
        t.village.build_range = 0.5;
        t.nights.spawn_distance = 2.0;
        t.nights.spawn_lanes = 1;
        t.nights.plans = vec![NightPlan {
            waves: vec![Wave {
                packs: vec![Pack::always(MonsterKind::Grunt, 1)],
            }],
        }];
        t.cycle.day_secs = 0.05;
        t.nights.first_wave_delay_secs = 0.05;
        t.map.player_spawns = vec![Vec2::new(37.2, 32.0), Vec2::new(38.2, 32.0)];
        t.monsters.grunt.attack_damage = 100;
        t.monsters.grunt.attack_cooldown_secs = 1_000.0;
        t.wagon.max_hp = u32::MAX;
        t.loot.chests_per_day = 0;
        t.guards.per_node = 0;
    })
}

#[test]
fn a_player_who_is_downed_crawls_and_then_dies_on_the_same_path_the_server_takes() {
    let (mut room, ids) = Room::new(a_monster_downs_the_first_player_beside_the_wagon(), 2);
    let downed = ids[0];
    let mut random = Lcg(11);
    let mut direction = (0.0, 0.0);
    let (mut decided, mut crawled, mut dead_for) = (0, 0, 0);
    for tick in 0..900_u32 {
        if tick % 10 == 0 {
            // 몬스터가 첫 플레이어를 쓰러뜨릴 때까지 서 있습니다.
            direction = if tick < 10 {
                (0.0, 0.0)
            } else {
                (random.signed(), random.signed())
            };
        }
        // 이동 속도 버프와 달리기 키는 기는 속도를 바꾸지 못합니다.
        let msg = walk(tick + 1, direction.0, direction.1, tick % 20 < 10);
        let verdicts = room.step(&[(downed, msg)], &[downed]);
        match verdicts[0] {
            Verdict::ServerDecided => decided += 1,
            Verdict::Same => {}
        }
        match room.sim.player(downed).unwrap().life {
            Life::Downed { .. } => crawled += 1,
            Life::Dead => dead_for += 1,
            Life::Alive { .. } => {}
        }
    }
    assert_eq!(
        decided, 2,
        "the server downs the player and, when the bleeding ends, kills the player"
    );
    assert!(crawled >= 500, "the player crawled for long: {crawled}");
    assert!(dead_for >= 100, "the player stayed dead: {dead_for}");
    assert!(matches!(room.sim.player(downed).unwrap().life, Life::Dead));
}

/// 달리기 게이지는 하고 있는 일이 있는 동안 달리기 키를 누르고 있으면 줄지도 차지도 않고, 키를 떼면 찹니다. 플레이어는 하던 일을 하는 동안 움직이지 못합니다.
#[test]
fn a_player_who_gathers_stays_and_the_gauge_waits_or_fills_as_the_server_has_it() {
    // 플레이어가 첫 채집 지점 (54, 41)의 서쪽 곁에서 시작합니다. 동쪽으로 달리면 지점에 막혀서 제자리에서 게이지만 줄어듭니다.
    let (mut room, ids) = Room::new(
        sim_with(|t| {
            t.map.player_spawns = vec![Vec2::new(53.5, 41.5)];
            t.guards.per_node = 0;
            t.guards.per_chest = 0;
        }),
        1,
    );
    let me = ids[0];
    let motion = |room: &Room| room.sim.player(me).unwrap().motion();
    let gauge = |motion: Motion| match motion.condition {
        Condition::Alive { stamina, .. } => stamina.points(),
        other => panic!("alive expected, got {other:?}"),
    };
    let (mut decided, mut waited, mut filled, mut spent_while_free) = (0, 0, 0, 0);
    for tick in 0..260_u32 {
        let sprint = !(100..140).contains(&tick);
        let msg = InputMsg {
            seq: tick + 1,
            move_dir: WireVec2::new(1.0, 0.0),
            aim: WireVec2::new(1.0, 0.0),
            sprint,
            interact: (30..200).contains(&tick),
            ..InputMsg::default()
        };
        let before = motion(&room);
        if room.step(&[(me, msg)], &[me])[0] == Verdict::ServerDecided {
            decided += 1;
            continue;
        }
        let (was, now) = (gauge(before), gauge(motion(&room)));
        match (kind_of(&before), sprint) {
            (Kind::Busy, true) if now == was => waited += 1,
            (Kind::Busy, false) if now > was => filled += 1,
            (Kind::Free, true) if now < was => spent_while_free += 1,
            _ => {}
        }
        if kind_of(&before) == Kind::Busy {
            assert_eq!(motion(&room).pos, before.pos, "tick {tick}: a worker stays");
        }
    }
    assert_eq!(
        decided, 2,
        "the gathering starts and, with a full load, ends"
    );
    assert!(
        waited >= 60,
        "the key was held and the gauge waited: {waited}"
    );
    assert!(
        filled >= 25,
        "the key was up and the gauge filled: {filled}"
    );
    assert!(
        spent_while_free >= 30,
        "the gauge ran down against the node before the gathering and after it: {spent_while_free}"
    );
}

/// 이동 속도 버프를 받으면 걷기와 달리기가 빨라집니다. 버프는 이동 속도 포탑이 서 있는 동안 범위 안에서 걸리고, 범위를 나간 뒤에도 2초 남습니다.
/// 버프가 시작되고 끝나는 Tick도 포함해서 모든 Tick이 서버와 같습니다. 이동은 Tick 앞의 버프로 계산하기 때문입니다.
#[test]
fn a_player_with_the_speed_buff_walks_faster_on_the_path_the_server_takes() {
    let (mut room, ids) = Room::new(
        sim_with(|t| {
            t.wagon.start_stash = 100;
            t.guards.per_node = 0;
            t.guards.per_chest = 0;
        }),
        1,
    );
    let me = ids[0];
    let swift = |room: &Room| match room.sim.player(me).unwrap().motion().condition {
        Condition::Alive { swift, .. } => swift,
        _ => false,
    };
    let (mut decided, mut swift_ticks, mut plain_ticks) = (0, 0, 0);
    let mut random = Lcg(3);
    let mut buff_began = None;
    let mut buff_ended = None;
    for tick in 0..420_u32 {
        let mut msg = InputMsg {
            seq: tick + 1,
            ..InputMsg::default()
        };
        if tick < 4 {
            // 건설 키가 짓는 포탑을 감시탑에서 이동 속도 포탑까지 네 번 넘깁니다.
            msg.cycle_tower = true;
        } else if tick < 70 {
            msg.build = true;
            msg.aim = WireVec2::new(1.0, 0.0);
        } else {
            // 포탑 곁을 6 Tick마다 북쪽과 남쪽으로 오가다가 250 Tick째부터 서쪽으로 멀어집니다. 범위 밖으로 나가는 거리는 3타일입니다.
            let direction = if tick >= 250 {
                (-1.0, random.signed() * 0.3)
            } else if tick / 6 % 2 == 0 {
                (0.0, 1.0)
            } else {
                (0.0, -1.0)
            };
            msg.move_dir = WireVec2::new(direction.0, direction.1);
            msg.aim = msg.move_dir;
            msg.sprint = tick % 12 < 6;
        }
        let was_swift = swift(&room);
        if room.step(&[(me, msg)], &[me])[0] == Verdict::ServerDecided {
            decided += 1;
        }
        let is_swift = swift(&room);
        if was_swift && tick >= 70 {
            swift_ticks += 1;
        } else if tick >= 70 {
            plain_ticks += 1;
        }
        if !was_swift && is_swift {
            buff_began = Some(tick);
        }
        if was_swift && !is_swift {
            buff_ended = Some(tick);
        }
    }
    assert_eq!(decided, 2, "the building starts and ends");
    assert!(buff_began.is_some() && buff_ended.is_some());
    assert!(swift_ticks >= 100, "walked with the buff: {swift_ticks}");
    assert!(plain_ticks >= 40, "walked without it: {plain_ticks}");
}

/// 보스의 돌진에 맞으면 서버는 플레이어를 정해진 걸음으로 밀어냅니다. 맞은 Tick은 서버만 알고, 그 스냅샷에서 다시 시작하면 밀려나는 걸음과 남은 걸음이 서버와 같아서
/// 밀려나는 동안과 밀려남이 끝나고 조작이 다시 듣는 Tick까지 서버와 같은 길을 갑니다.
#[test]
fn a_player_pushed_by_the_boss_is_pushed_along_the_servers_steps_and_walks_on_when_the_push_ends() {
    // 마지막 밤의 무리가 한 마리씩 둘이고 감시탑 하나가 처치합니다. 보스는 마차를 향해 걷다가 내려찍기, 돌진, 내려찍기, 포효의 차례로 행동합니다.
    // 플레이어는 돌진의 띠에 서서 맞고, 쓰러지지 않게 HP를 크게 둡니다.
    let (mut room, ids) = Room::new(
        sim_with(|t| {
            t.cycle.day_secs = 0.1;
            t.nights.plans = vec![NightPlan {
                waves: vec![
                    Wave {
                        packs: vec![Pack::always(MonsterKind::Grunt, 1)],
                    };
                    2
                ],
            }];
            t.nights.first_wave_delay_secs = 0.05;
            t.guards.per_node = 0;
            t.guards.per_chest = 0;
            t.player.max_hp = 5000;
        }),
        1,
    );
    let me = ids[0];
    let building = InputMsg {
        build: true,
        aim: WireVec2::new(1.0, 0.0),
        ..InputMsg::default()
    };
    for _ in 0..60 {
        room.step(&[(me, building)], &[me]);
    }

    let mut inputs: Vec<(PlayerId, InputMsg)> = Vec::new();
    let (mut decided, mut pushed_ticks, mut after_the_push) = (0, 0, 0);
    let mut first_push = None;
    let mut roar_seen = false;
    for tick in 0..4_000_u32 {
        let was_pushed = matches!(
            room.sim.player(me).unwrap().motion().condition,
            Condition::Alive {
                work: Work::Knocked { .. },
                ..
            }
        );
        if room.step(&inputs, &[me])[0] == Verdict::ServerDecided {
            decided += 1;
        }
        let motion = room.sim.player(me).unwrap().motion();
        if let Condition::Alive {
            work: Work::Knocked { step, .. },
            ..
        } = motion.condition
        {
            first_push.get_or_insert(step);
        }
        pushed_ticks += usize::from(was_pushed);
        after_the_push += usize::from(first_push.is_some() && !was_pushed && roar_seen);

        let snapshot = Snapshot::from_sim(&room.sim);
        let WirePhase::Night {
            step: WireNightStep::Boss(boss),
            ..
        } = &snapshot.phase
        else {
            continue;
        };
        let wire = snapshot.players.iter().find(|p| p.id == me.0).unwrap();
        inputs = match boss.act {
            WireBossAct::Charge { from, to, .. } => {
                let (from, to) = (from.to_tiles(), to.to_tiles());
                let middle = (from + to) * 0.5;
                let at = Vec2::new(wire.pos.x, wire.pos.y);
                let toward = (middle - at).normalize_or_zero();
                let arrived = at.distance(middle) < 0.15;
                let (x, y) = if arrived {
                    (0.0, 0.0)
                } else {
                    (toward.x, toward.y)
                };
                vec![(me, walk(tick + 1, x, y, false))]
            }
            WireBossAct::Dash { .. } => vec![],
            WireBossAct::Roar { .. } => {
                roar_seen = true;
                vec![(me, walk(tick + 1, 1.0, 0.0, true))]
            }
            WireBossAct::Walking | WireBossAct::Slam { .. } => inputs,
        };
        if after_the_push >= 30 {
            break;
        }
    }

    let step = first_push.expect("the charge hit the player");
    assert!(
        (step.x * 128.0).fract() != 0.0 || (step.y * 128.0).fract() != 0.0,
        "a step that the 1/128 grid cannot carry: {step:?}"
    );
    assert_eq!(decided, 1, "only the hit is the server's own decision");
    assert!(
        pushed_ticks >= 5,
        "the push went on for ticks: {pushed_ticks}"
    );
    assert!(after_the_push >= 30, "the player walked on after the push");
}

/// 짓는 중인 포탑과 서 있는 포탑은 길을 막습니다. 스냅샷의 포탑 목록에서 만든 타일 지도가 두 모습을 모두 막아야 합니다.
#[test]
fn a_player_who_walks_into_a_tower_site_and_then_the_tower_is_stopped_where_the_server_stops_the_player()
 {
    // 첫 플레이어가 동쪽에 포탑을 짓고(타일 (33, 29)), 둘째 플레이어가 포탑의 동쪽에서 서쪽으로 걸어가 부딪힙니다.
    let (mut room, ids) = Room::new(
        sim_with(|t| {
            t.map.player_spawns = vec![Vec2::new(32.0, 29.5), Vec2::new(36.0, 29.5)];
            t.guards.per_node = 0;
            t.guards.per_chest = 0;
        }),
        2,
    );
    let (builder, walker) = (ids[0], ids[1]);
    let mut random = Lcg(5);
    let mut direction = (-1.0, 0.0);
    let (mut blocked_at_the_site, mut blocked_at_the_tower) = (0, 0);
    let mut standing = false;
    for tick in 0..200_u32 {
        // 포탑이 다 서면 건설 키를 뗍니다. 누르고 있으면 다음 포탑을 짓기 시작합니다.
        let build = InputMsg {
            seq: tick + 1,
            build: !standing,
            aim: WireVec2::new(1.0, 0.0),
            ..InputMsg::default()
        };
        // 포탑이 서는 Tick에 몸이 닿아 있으면 건설이 취소되므로, 서기 전에 물러났다가 다시 부딪힙니다.
        if tick == 50 {
            direction = (1.0, 0.0);
        } else if tick == 70 {
            direction = (-1.0, 0.0);
        } else if tick % 10 == 0 && tick >= 120 {
            direction = (-1.0, random.signed() * 0.5);
        }
        let before = room.sim.player(walker).unwrap().pos;
        let verdicts = room.step(
            &[
                (builder, build),
                (
                    walker,
                    walk(tick + 1, direction.0, direction.1, tick % 24 < 12),
                ),
            ],
            &[walker],
        );
        assert_eq!(verdicts, [Verdict::Same], "tick {tick}");
        let stopped = room.sim.player(walker).unwrap().pos.distance(before) < 0.05;
        standing = Snapshot::from_sim(&room.sim)
            .towers
            .iter()
            .any(|tower| matches!(tower.state, WireTowerState::Standing { .. }));
        if stopped && tick >= 8 {
            if standing {
                blocked_at_the_tower += 1;
            } else {
                blocked_at_the_site += 1;
            }
        }
    }
    assert!(blocked_at_the_site >= 20, "{blocked_at_the_site}");
    assert!(blocked_at_the_tower >= 20, "{blocked_at_the_tower}");
}

/// 열지 않은 상자는 길을 막고, 연 뒤에는 비킵니다. 상자도 스냅샷의 목록에서 타일 지도에 들어갑니다.
#[test]
fn a_player_who_walks_into_a_chest_is_stopped_until_it_is_opened_and_then_walks_through() {
    // 상자의 북쪽 타일에 섭니다. 상자는 (47, 32) 타일이고, 플레이어의 가장자리에서 상자의 가장자리까지 0.25타일입니다.
    let (mut room, ids) = Room::new(
        sim_with(|t| {
            t.map.chest_sites = vec![Tile::new(47, 32)];
            t.loot.chests_per_day = 1;
            t.guards.per_chest = 0;
            t.guards.per_node = 0;
            t.map.player_spawns = vec![Vec2::new(47.5, 33.6)];
        }),
        1,
    );
    let me = ids[0];
    let open_ticks = room.sim.tuning().ticks(room.sim.tuning().loot.open_secs);
    let (mut decided, mut stopped_by_the_chest, mut through) = (0, 0, 0);
    for tick in 0..(open_ticks + 60) {
        let msg = InputMsg {
            seq: tick + 1,
            move_dir: WireVec2::new(0.0, -1.0),
            aim: WireVec2::new(0.0, -1.0),
            sprint: tick % 16 < 8,
            interact: (10..10 + open_ticks + 5).contains(&tick),
            ..InputMsg::default()
        };
        let before = room.sim.player(me).unwrap().pos;
        let chests_before = room.sim.chests().count();
        if room.step(&[(me, msg)], &[me])[0] == Verdict::ServerDecided {
            decided += 1;
        }
        let moved = room.sim.player(me).unwrap().pos.distance(before);
        if chests_before == 1 && moved < 0.01 {
            stopped_by_the_chest += 1;
        }
        if chests_before == 0 && moved > 0.1 {
            through += 1;
        }
    }
    assert_eq!(decided, 2, "the opening starts and ends");
    assert!(stopped_by_the_chest >= open_ticks, "{stopped_by_the_chest}");
    assert!(through >= 10, "{through}");
    assert_eq!(room.sim.chests().count(), 0);
}

/// 스냅샷의 값은 믿을 수 없는 입력입니다. 어떤 서버도 보내지 않는 값(숫자가 아닌 위치, 무한대, 매우 큰 값, 가득 찬 값을 넘는 게이지, 끝없는 밀려남)에서도
/// 되살리기와 이동 계산이 멈추거나 패닉하지 않고 끝납니다.
#[test]
fn a_snapshot_with_values_no_server_sends_neither_panics_nor_stalls_the_walk() {
    let (room, ids) = Room::new(quiet_day(), 1);
    let snapshot = Snapshot::from_sim(&room.sim);
    let tiles = snapshot.tile_map(&room.welcome.world);
    let wire = *snapshot
        .players
        .iter()
        .find(|player| player.id == ids[0].0)
        .unwrap();
    let floats = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::MAX,
        f32::MIN,
        0.5,
    ];
    let inputs = [
        walk(1, 1.0, 1.0, true),
        walk(2, -0.3, 0.9, false),
        InputMsg::default(),
        walk(4, f32::NAN, f32::INFINITY, true),
    ]
    .map(InputMsg::into_rules);
    let lives = |interaction, stamina_points| WireLife::Alive {
        hp: 100,
        max_hp: 100,
        carried: 0,
        stamina_points,
        interaction,
        build_refusal: None,
        buffs: WireBuffs::NONE,
    };
    let mut walked = 0_u64;
    for (x, y) in floats
        .iter()
        .flat_map(|x| floats.iter().map(move |y| (*x, *y)))
    {
        for (step_x, step_y) in floats
            .iter()
            .flat_map(|x| floats.iter().map(move |y| (*x, *y)))
        {
            for points in [0, 1, 16_000, 16_001, u32::MAX] {
                for ticks_left in [0, 1, 6, u32::MAX] {
                    let mut hostile = wire;
                    hostile.pos = WireVec2::new(x, y);
                    let knocked = WireInteraction::Knocked {
                        step: WireVec2::new(step_x, step_y),
                        ticks_left,
                    };
                    for life in [
                        lives(Some(knocked), points),
                        lives(None, points),
                        WireLife::Dead,
                    ] {
                        hostile.life = life;
                        let mut motion = hostile.to_motion(&room.tuning);
                        if let Condition::Alive { stamina, .. } = motion.condition {
                            assert!(stamina.points() <= 16_000, "{points} points");
                        }
                        for input in &inputs {
                            advance(&mut motion, input, &tiles, &room.tuning);
                            walked += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(walked > 100_000, "{walked}");

    // 맵 밖이거나 같은 타일에 겹친 포탑과 상자의 자리도 타일 지도를 만들 때 패닉하지 않습니다.
    let tower = |id, x, y| WireTower {
        id,
        tile: WireTile { x, y },
        kind: WireStructureKind::Watchtower,
        state: WireTowerState::Standing {
            hp: 1,
            last_shot: None,
        },
    };
    let chest = |id, x, y| WireChest {
        id,
        tile: WireTile { x, y },
    };
    let crowded = Snapshot {
        towers: vec![tower(1, 255, 255), tower(2, 0, 0), tower(3, 0, 0)],
        chests: vec![chest(1, 255, 0), chest(2, 0, 255), chest(3, 0, 0)],
        ..snapshot.clone()
    };
    let map = crowded.tile_map(&room.welcome.world);
    assert_ne!(map, tiles);
}
