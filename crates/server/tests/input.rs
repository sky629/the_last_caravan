//! 클라이언트가 보낸 입력이 서버를 거쳐 모든 접속의 스냅샷에서 플레이어의 움직임으로 나타나는 과정을 공개 API(`GameServer`)로만 확인합니다.
//!
//! 기대하는 값은 기본 수치에서 구합니다. 플레이어의 속도는 초당 4타일이고 서버는 초당 20번 계산하므로, 한 Tick에 0.2타일 움직입니다.
//! 플레이어는 (32, 29.5)와 (32, 34.5)에서 시작하고, 낮이 90초이므로 이 테스트의 몇 Tick 동안 몬스터는 없습니다.

mod common;

use caravan_protocol::{
    ClientMsg, ClientTransport, InputMsg, ServerLimits, Snapshot, WireLife, WirePhase,
    WireStructureKind, WireVec2, WireWeaponKind,
};
use caravan_rules::{Loadout, Tile, Tuning, Vec2, WeaponKind as RulesWeapon};
use common::{
    Rig, assert_near, hear, input_with, last_snapshot, player, position, press_ready, rig,
    rig_in_expedition, rig_with, rig_with_limits,
};

/// 한 Tick에 움직이는 거리(타일)입니다.
const STEP: f32 = 0.2;
/// 첫 플레이어가 시작하는 위치입니다.
const START_X: f32 = 32.0;
const START_Y: f32 = 29.5;
#[test]
fn one_members_input_moves_that_player_in_the_other_members_snapshot() {
    let mut rig = rig();
    let (mut a, a_id) = rig.join_ok("test");
    let (mut b, b_id) = rig.join_ok("test");

    a.send(&input_with(1, (1.0, 0.0), false));
    rig.run_ticks(1);

    let seen_by_b = last_snapshot(&mut b);
    assert_near(position(&seen_by_b, a_id).x, START_X + STEP, "A moved east");
    assert_near(
        position(&seen_by_b, a_id).y,
        START_Y,
        "A did not move north",
    );
    assert_near(position(&seen_by_b, b_id).x, START_X, "B stayed");
    assert_near(position(&seen_by_b, b_id).y, 34.5, "B stayed");
    assert_eq!(
        player(&seen_by_b, a_id).last_input_seq,
        1,
        "the snapshot says which input was applied"
    );
    assert_eq!(player(&seen_by_b, b_id).last_input_seq, 0);

    let seen_by_a = last_snapshot(&mut a);
    assert_eq!(seen_by_a, seen_by_b, "both members see the same state");
}

#[test]
fn a_held_input_keeps_moving_the_player_on_ticks_without_a_new_message() {
    let mut rig = rig();
    let (mut a, a_id) = rig.join_ok("test");
    a.send(&input_with(1, (1.0, 0.0), false));
    rig.run_ticks(5);
    assert_near(
        position(&last_snapshot(&mut a), a_id).x,
        START_X + 5.0 * STEP,
        "five ticks of one input",
    );
}

#[test]
fn holding_sprint_makes_a_player_run_1_6_times_as_far_and_spends_stamina_in_every_snapshot() {
    let mut rig = rig();
    let (mut a, a_id) = rig.join_ok("test");
    let (mut b, _) = rig.join_ok("test");
    let sprint = ClientMsg::Input(InputMsg {
        seq: 1,
        move_dir: WireVec2::new(1.0, 0.0),
        sprint: true,
        ..InputMsg::default()
    });

    a.send(&sprint);
    rig.run_ticks(5);

    let seen_by_b = last_snapshot(&mut b);
    assert_near(
        position(&seen_by_b, a_id).x,
        START_X + 5.0 * STEP * 1.6,
        "five ticks at the sprint speed",
    );
    let WireLife::Alive { stamina_points, .. } = player(&seen_by_b, a_id).life else {
        panic!("alive");
    };
    // 가득 찬 게이지(16,000점)로 80 Tick을 달리므로, 달리는 Tick마다 200점이 줄어서 5 Tick을 달리면 15,000점이 남습니다.
    assert_eq!(stamina_points, 15_000);
    assert_eq!(last_snapshot(&mut a), seen_by_b, "both members see it");
}

#[test]
fn an_input_that_is_not_newer_than_the_last_accepted_one_is_dropped() {
    let mut rig = rig();
    let (mut a, a_id) = rig.join_ok("test");
    a.send(&input_with(5, (1.0, 0.0), false));
    rig.run_ticks(1);

    // 늦게 도착한 옛 입력과 같은 번호로 다시 온 입력입니다. 둘 다 북쪽으로 가라는 입력입니다.
    a.send(&input_with(3, (0.0, 1.0), false));
    a.send(&input_with(5, (0.0, 1.0), false));
    rig.run_ticks(1);

    let snapshot = last_snapshot(&mut a);
    assert_near(
        position(&snapshot, a_id).x,
        START_X + 2.0 * STEP,
        "still walking east",
    );
    assert_near(position(&snapshot, a_id).y, START_Y, "never went north");
    assert_eq!(player(&snapshot, a_id).last_input_seq, 5);

    a.send(&input_with(6, (0.0, 1.0), false));
    rig.run_ticks(1);
    let snapshot = last_snapshot(&mut a);
    assert_near(
        position(&snapshot, a_id).y,
        START_Y + STEP,
        "a newer input is accepted",
    );
}

#[test]
fn inputs_that_arrive_together_are_processed_one_per_tick_in_the_order_they_came() {
    let mut rig = rig();
    let (mut a, a_id) = rig.join_ok("test");

    a.send(&input_with(1, (1.0, 0.0), false));
    a.send(&input_with(2, (0.0, 1.0), false));
    rig.run_ticks(1);
    let snapshot = last_snapshot(&mut a);
    assert_near(
        position(&snapshot, a_id).x,
        START_X + STEP,
        "the first input walked east",
    );
    assert_near(
        position(&snapshot, a_id).y,
        START_Y,
        "the second is waiting",
    );
    assert_eq!(player(&snapshot, a_id).last_input_seq, 1);

    rig.run_ticks(1);
    let snapshot = last_snapshot(&mut a);
    assert_near(position(&snapshot, a_id).x, START_X + STEP, "no more east");
    assert_near(
        position(&snapshot, a_id).y,
        START_Y + STEP,
        "the second input walked north",
    );
    assert_eq!(player(&snapshot, a_id).last_input_seq, 2);
}

#[test]
fn a_player_walks_as_many_steps_as_inputs_even_when_they_arrive_in_one_tick() {
    let mut rig = rig();
    let (mut a, a_id) = rig.join_ok("test");

    a.send(&input_with(1, (1.0, 0.0), false));
    a.send(&input_with(2, (1.0, 0.0), false));
    rig.run_ticks(1);
    a.send(&input_with(3, (0.0, 0.0), false));
    rig.run_ticks(6);

    let snapshot = last_snapshot(&mut a);
    assert_near(
        position(&snapshot, a_id).x,
        START_X + 2.0 * STEP,
        "two steps east for two inputs east, not one step for the tick they came in",
    );
    assert_eq!(player(&snapshot, a_id).last_input_seq, 3);
}

#[test]
fn after_a_burst_the_one_tick_delay_ends_within_two_seconds_and_inputs_are_then_used_on_the_tick_they_arrive()
 {
    let mut rig = rig();
    let (mut a, a_id) = rig.join_ok("test");

    a.send(&input_with(1, (1.0, 0.0), false));
    a.send(&input_with(2, (1.0, 0.0), false));
    rig.run_ticks(1);
    assert_eq!(
        player(&last_snapshot(&mut a), a_id).last_input_seq,
        1,
        "the second input of the burst waits"
    );

    // 그 뒤로 입력이 Tick마다 하나씩 고르게 와도 줄이 비지 않으므로, 줄을 합쳐서 비우지 않으면 모든 입력이 한 Tick씩 늦게 처리됩니다.
    let mut delays = Vec::new();
    for seq in 3..3 + rig.ticks(2.0) {
        a.send(&input_with(seq, (1.0, 0.0), false));
        rig.run_ticks(1);
        delays.push(seq - player(&last_snapshot(&mut a), a_id).last_input_seq);
    }

    let caught_up = delays
        .iter()
        .position(|&delay| delay == 0)
        .expect("the delay ended within two seconds");
    assert!(
        delays[..caught_up].iter().all(|&delay| delay == 1),
        "until then every input was one tick late"
    );
    assert!(
        delays[caught_up..].iter().all(|&delay| delay == 0),
        "and the delay did not come back"
    );
}

#[test]
fn a_room_that_woke_up_uses_the_input_that_woke_it_on_that_tick_and_then_one_input_a_tick() {
    let mut rig = rig();
    let (mut a, a_id) = rig.join_ok("test");
    // 야영지에서 혼자 조작하지 않은 채로 60초가 지나면 그 사람은 자리를 비운 것이 되고 방이 멈춥니다. 방이 멈춘 동안에도 클라이언트는 입력을 Tick마다 보냅니다.
    let ticks = rig.ticks(62.0);
    let seq = rig.run_ticks_talking(&mut [&mut a], 1, ticks);
    hear(&mut a);
    let ticks = rig.ticks(5.0);
    let seq = rig.run_ticks_talking(&mut [&mut a], seq, ticks);
    assert!(
        hear(&mut a).snapshots.is_empty(),
        "nobody is here, so the room stands still"
    );

    // 멈춘 동안 쌓인 입력이 줄에 남아 있어도, 방을 깨운 입력은 깨어난 Tick에 바로 쓰입니다.
    a.send(&input_with(seq, (1.0, 0.0), false));
    rig.run_ticks(1);
    assert_eq!(
        player(&last_snapshot(&mut a), a_id).last_input_seq,
        seq,
        "the input that woke the room is used on that tick"
    );

    // 한 번 깨어난 방은 멈추기 전처럼 입력을 Tick마다 하나씩 쓰므로, 한 Tick에 도착한 두 입력은 두 Tick에 나뉘어 쓰입니다.
    a.send(&input_with(seq + 1, (1.0, 0.0), false));
    a.send(&input_with(seq + 2, (1.0, 0.0), false));
    rig.run_ticks(1);
    assert_eq!(player(&last_snapshot(&mut a), a_id).last_input_seq, seq + 1);
    rig.run_ticks(1);
    assert_eq!(player(&last_snapshot(&mut a), a_id).last_input_seq, seq + 2);
}

#[test]
fn a_short_click_in_the_inputs_the_queue_merges_still_swings_and_the_axes_come_from_the_newest() {
    let mut rig = rig();
    let (mut a, a_id) = rig.join_ok("test");

    // 줄에는 둘까지 서므로, 셋이 한꺼번에 오면 가장 오래된 둘이 합쳐집니다. 클릭이 합쳐진 입력 안에서 떼어져도 휘두르고, 이동 방향은 더 새로운 입력을 따릅니다.
    a.send(&input_with(1, (1.0, 0.0), true));
    a.send(&input_with(2, (0.0, 1.0), false));
    a.send(&input_with(3, (0.0, 1.0), false));
    rig.run_ticks(1);
    let snapshot = last_snapshot(&mut a);
    let swing = player(&snapshot, a_id)
        .last_attack
        .map(|attack| attack.tick);
    assert_eq!(swing, Some(snapshot.tick), "the click swung the weapon");
    assert_near(
        position(&snapshot, a_id).x,
        START_X,
        "axes come from the newest input",
    );
    assert_near(
        position(&snapshot, a_id).y,
        START_Y + STEP,
        "axes come from the newest input",
    );
    assert_eq!(player(&snapshot, a_id).last_input_seq, 2);

    // 뗀 상태가 이어지므로, 쿨다운(0.5초)이 끝난 뒤에도 다시 휘두르지 않습니다.
    rig.run_ticks(15);
    assert_eq!(
        player(&last_snapshot(&mut a), a_id)
            .last_attack
            .map(|attack| attack.tick),
        swing,
        "the click is not repeated on the ticks that follow"
    );
}

#[test]
fn a_player_who_never_clicked_has_not_swung() {
    let mut rig = rig();
    let (mut a, a_id) = rig.join_ok("test");
    a.send(&input_with(1, (1.0, 0.0), false));
    rig.run_ticks(1);
    assert_eq!(
        player(&last_snapshot(&mut a), a_id)
            .last_attack
            .map(|attack| attack.tick),
        None
    );
}

#[test]
fn after_the_stale_limit_without_input_the_player_stands_still_until_a_new_input() {
    let limits = ServerLimits {
        input_stale_ticks: 4,
        ..ServerLimits::default()
    };
    let mut rig = rig_with_limits(Tuning::default(), limits);
    let (mut a, a_id) = rig.join_ok("test");

    a.send(&input_with(1, (1.0, 0.0), false));
    // 입력을 처리한 Tick 하나와, 새 입력 없이 마지막 입력을 다시 쓴 Tick 네 개입니다.
    rig.run_ticks(5);
    assert_near(
        position(&last_snapshot(&mut a), a_id).x,
        START_X + 5.0 * STEP,
        "the last input is reused for 4 ticks",
    );

    rig.run_ticks(10);
    let snapshot = last_snapshot(&mut a);
    assert_near(
        position(&snapshot, a_id).x,
        START_X + 5.0 * STEP,
        "stopped after the stale limit",
    );
    assert_eq!(
        player(&snapshot, a_id).last_input_seq,
        1,
        "a neutral step keeps the sequence number"
    );

    a.send(&input_with(2, (1.0, 0.0), false));
    rig.run_ticks(1);
    assert_near(
        position(&last_snapshot(&mut a), a_id).x,
        START_X + 6.0 * STEP,
        "a new input moves the player again",
    );
}

#[test]
fn a_member_who_has_not_sent_input_does_not_hold_back_the_others() {
    let mut rig = rig();
    let (mut a, a_id) = rig.join_ok("test");
    let (mut b, b_id) = rig.join_ok("test");
    a.send(&input_with(1, (1.0, 0.0), false));
    rig.run_ticks(3);

    let snapshot = last_snapshot(&mut b);
    assert_near(position(&snapshot, a_id).x, START_X + 3.0 * STEP, "A moved");
    assert_near(
        position(&snapshot, b_id).x,
        START_X,
        "B, who sent nothing, stood",
    );
    assert_eq!(player(&snapshot, b_id).last_input_seq, 0);
}

#[test]
fn a_move_longer_than_one_or_not_a_number_cannot_beat_the_speed_limit() {
    let mut rig = rig();
    let (mut fast, fast_id) = rig.join_ok("test");
    let (mut broken, broken_id) = rig.join_ok("test");

    fast.send(&input_with(1, (500.0, 0.0), false));
    broken.send(&ClientMsg::Input(InputMsg {
        seq: 1,
        move_dir: WireVec2::new(f32::NAN, f32::INFINITY),
        aim: WireVec2::new(f32::NAN, f32::NAN),
        attack: false,
        interact: false,
        interact_pressed: false,
        build: false,
        sprint: false,
        switch_weapon: false,
        toggle_ready: false,
        confirm: false,
        cycle_tower: false,
        drop_weapon: false,
    }));
    rig.run_ticks(3);

    let snapshot = last_snapshot(&mut fast);
    assert_near(
        position(&snapshot, fast_id).x,
        START_X + 3.0 * STEP,
        "a long vector is cut to length 1",
    );
    assert_near(
        position(&snapshot, broken_id).x,
        START_X,
        "NaN means standing still",
    );
    assert_near(
        position(&snapshot, broken_id).y,
        34.5,
        "NaN means standing still",
    );
}

/// 검과 활을 두 칸에 가지고 시작하는 수치입니다. Q가 서버까지 한 번만 전달되는지 보려면 바꿀 무기가 있어야 합니다.
fn armed() -> Tuning {
    let mut tuning = Tuning::default();
    tuning.player.start_loadout = Loadout::new(RulesWeapon::Sword, Some(RulesWeapon::Bow));
    tuning
}

fn press_q(seq: u32) -> ClientMsg {
    ClientMsg::Input(InputMsg {
        seq,
        switch_weapon: true,
        ..InputMsg::default()
    })
}

#[test]
fn one_press_of_q_switches_the_weapon_once_and_the_ticks_without_a_message_do_not_switch_it_again()
{
    let mut rig = rig_with(armed());
    let (mut a, a_id) = rig.join_ok("test");
    let (mut b, _) = rig.join_ok("test");
    a.send(&input_with(1, (0.0, 0.0), false));
    rig.run_ticks(1);
    assert_eq!(
        player(&last_snapshot(&mut b), a_id).loadout.held,
        WireWeaponKind::Sword
    );

    a.send(&press_q(2));
    rig.run_ticks(1);
    assert_eq!(
        player(&last_snapshot(&mut b), a_id).loadout.held,
        WireWeaponKind::Bow
    );

    // 입력이 없는 Tick은 마지막 입력을 다시 쓰지만, 누른 순간은 다시 쓰지 않습니다.
    rig.run_ticks(5);
    assert_eq!(
        player(&last_snapshot(&mut b), a_id).loadout.held,
        WireWeaponKind::Bow,
        "the held input did not press Q again"
    );
}

fn press_g(seq: u32) -> ClientMsg {
    ClientMsg::Input(InputMsg {
        seq,
        drop_weapon: true,
        ..InputMsg::default()
    })
}

#[test]
fn a_press_of_g_reaches_the_rules_and_drops_the_held_weapon_on_an_expedition_but_not_in_the_camp() {
    let mut rig = rig_with(armed());
    let (mut in_camp, camper) = rig.join_ok("camp");
    in_camp.send(&press_g(1));
    rig.run_ticks(1);
    let loadout = player(&last_snapshot(&mut in_camp), camper).loadout;
    assert_eq!(
        (loadout.held, loadout.spare),
        (WireWeaponKind::Sword, Some(WireWeaponKind::Bow)),
        "nothing is dropped in the camp"
    );

    let mut rig = rig_in_expedition(armed());
    let (mut on_expedition, fighter) = rig.join_ok("test");
    rig.run_ticks(1);
    on_expedition.send(&press_g(1));
    rig.run_ticks(1);
    let snapshot = last_snapshot(&mut on_expedition);
    let loadout = player(&snapshot, fighter).loadout;
    assert_eq!(
        (loadout.held, loadout.spare),
        (WireWeaponKind::Bow, None),
        "the sword was dropped, and the sword every joining player is given does not lie on the ground"
    );
    assert!(snapshot.ground_weapons.is_empty());
}

/// 상자 하나가 마차에서 먼 자리(35, 20)에 놓이고 그 안에는 창이 들어 있으며, 상자를 지키는 몬스터는 없는 수치입니다.
/// 검과 활을 두 칸에 가지고 시작하므로 둘은 시작 무기이고, 상자에서 나온 창만 바닥에 놓일 수 있습니다.
fn armed_with_a_spear_chest() -> Tuning {
    let mut tuning = armed();
    tuning.map.chest_sites = vec![Tile::new(35, 20)];
    tuning.loot.chests_per_day = 1;
    tuning.guards.per_chest = 0;
    let weapons = &mut tuning.weapons;
    for row in [
        &mut weapons.sword,
        &mut weapons.bow,
        &mut weapons.greatsword,
        &mut weapons.crossbow,
        &mut weapons.rifle,
    ] {
        row.chest_weight = 0;
    }
    weapons.spear.chest_weight = 1;
    tuning
}

#[test]
fn a_weapon_dropped_with_g_that_is_not_a_starting_weapon_lies_in_the_snapshot_where_the_player_stood()
 {
    let mut rig = rig_in_expedition(armed_with_a_spear_chest());
    let (mut a, a_id) = rig.join_ok("test");
    let mut seq = 0;
    // 서버는 입력이 잠시 끊기면 눌린 키를 놓은 것으로 보므로, 클라이언트처럼 Tick마다 입력을 하나씩 보냅니다.
    let mut hold = |rig: &mut Rig, move_dir: (f32, f32), interact: bool, ticks: u32| {
        for _ in 0..ticks {
            seq += 1;
            a.send(&ClientMsg::Input(InputMsg {
                seq,
                move_dir: WireVec2::new(move_dir.0, move_dir.1),
                interact,
                ..InputMsg::default()
            }));
            rig.run_ticks(1);
        }
        last_snapshot(&mut a)
    };

    // 상자 곁까지 동쪽으로 18 Tick, 북쪽으로 37 Tick 걷습니다. 걸음은 Tick마다 0.2타일이므로 (35.6, 22.1)에 섭니다.
    hold(&mut rig, (1.0, 0.0), false, 18);
    hold(&mut rig, (0.0, -1.0), false, 37);
    let snapshot = hold(&mut rig, (0.0, 0.0), true, 35);
    let [on_the_ground] = &snapshot.ground_weapons[..] else {
        panic!(
            "the opened chest left one weapon: {:?}",
            snapshot.ground_weapons
        );
    };
    assert_eq!(on_the_ground.kind, WireWeaponKind::Spear);
    assert_near(
        on_the_ground.pos.to_tiles().y,
        20.5,
        "where the chest stood",
    );

    seq += 1;
    a.send(&ClientMsg::Input(InputMsg {
        seq,
        interact: true,
        interact_pressed: true,
        ..InputMsg::default()
    }));
    rig.run_ticks(1);
    let snapshot = last_snapshot(&mut a);
    let loadout = player(&snapshot, a_id).loadout;
    assert_eq!(
        (loadout.held, loadout.spare),
        (WireWeaponKind::Spear, Some(WireWeaponKind::Bow)),
        "F took the spear and the sword every joining player is given vanished"
    );
    assert!(snapshot.ground_weapons.is_empty());

    seq += 1;
    a.send(&press_g(seq));
    rig.run_ticks(1);

    let snapshot = last_snapshot(&mut a);
    let loadout = player(&snapshot, a_id).loadout;
    assert_eq!(
        (loadout.held, loadout.spare),
        (WireWeaponKind::Bow, None),
        "the spear was dropped and the bow is held"
    );
    let [dropped] = &snapshot.ground_weapons[..] else {
        panic!(
            "the spear lies on the ground: {:?}",
            snapshot.ground_weapons
        );
    };
    assert_eq!(dropped.kind, WireWeaponKind::Spear);
    let stood = position(&snapshot, a_id);
    assert_near(
        dropped.pos.to_tiles().x,
        stood.x,
        "dropped where the player stood",
    );
    assert_near(
        dropped.pos.to_tiles().y,
        stood.y,
        "dropped where the player stood",
    );
}

#[test]
fn a_late_or_repeated_input_with_q_does_not_switch_the_weapon() {
    let mut rig = rig_with(armed());
    let (mut a, a_id) = rig.join_ok("test");
    a.send(&input_with(5, (0.0, 0.0), false));
    rig.run_ticks(1);

    a.send(&press_q(3));
    a.send(&press_q(5));
    rig.run_ticks(1);

    assert_eq!(
        player(&last_snapshot(&mut a), a_id).loadout.held,
        WireWeaponKind::Sword
    );
}

/// 종류는 원정 중에만 바뀌므로, 이 시험들은 야영지를 거치지 않고 원정으로 시작하는 서버를 씁니다.
fn press_e(seq: u32) -> ClientMsg {
    ClientMsg::Input(InputMsg {
        seq,
        cycle_tower: true,
        ..InputMsg::default()
    })
}

#[test]
fn one_press_of_e_chooses_the_next_tower_kind_once_and_the_ticks_without_a_message_do_not_choose_again()
 {
    let mut rig = rig_in_expedition(Tuning::default());
    let (mut a, a_id) = rig.join_ok("test");
    let (mut b, _) = rig.join_ok("test");
    a.send(&input_with(1, (0.0, 0.0), false));
    rig.run_ticks(1);
    assert_eq!(
        player(&last_snapshot(&mut b), a_id).build_kind,
        WireStructureKind::Watchtower
    );

    a.send(&press_e(2));
    rig.run_ticks(1);
    assert_eq!(
        player(&last_snapshot(&mut b), a_id).build_kind,
        WireStructureKind::SlowTower
    );

    // 입력이 없는 Tick은 마지막 입력을 다시 쓰지만, 누른 순간은 다시 쓰지 않습니다.
    rig.run_ticks(5);
    assert_eq!(
        player(&last_snapshot(&mut b), a_id).build_kind,
        WireStructureKind::SlowTower,
        "the held input did not press E again"
    );
}

#[test]
fn a_late_or_repeated_input_with_e_does_not_choose_the_next_tower_kind() {
    let mut rig = rig_in_expedition(Tuning::default());
    let (mut a, a_id) = rig.join_ok("test");
    a.send(&input_with(5, (0.0, 0.0), false));
    rig.run_ticks(1);

    a.send(&press_e(3));
    a.send(&press_e(5));
    rig.run_ticks(1);

    assert_eq!(
        player(&last_snapshot(&mut a), a_id).build_kind,
        WireStructureKind::Watchtower
    );
}

/// 마차가 곧바로 부서져서 결과 화면이 빨리 열리는 수치입니다. 낮이 거의 없고 마차의 HP가 1입니다.
fn quick_defeat() -> Tuning {
    let mut tuning = Tuning::default();
    tuning.cycle.day_secs = 0.05;
    tuning.wagon.max_hp = 1;
    tuning
}

fn press_enter(seq: u32) -> ClientMsg {
    ClientMsg::Input(InputMsg {
        seq,
        confirm: true,
        ..InputMsg::default()
    })
}

fn ready_ids(snapshot: &Snapshot) -> Vec<u32> {
    match &snapshot.phase {
        WirePhase::Camp { ready, .. } => ready.clone(),
        other => panic!("the room is not in the camp: {other:?}"),
    }
}

fn confirmed_ids(snapshot: &Snapshot) -> Vec<u32> {
    match &snapshot.phase {
        WirePhase::Debrief { confirmed, .. } => confirmed.clone(),
        other => panic!("the room is not showing the result: {other:?}"),
    }
}

#[test]
fn one_press_of_r_makes_the_player_ready_once_and_the_ticks_without_a_message_do_not_press_it_again()
 {
    let mut rig = rig();
    let (mut a, a_id) = rig.join_ok("test");
    let (mut b, _) = rig.join_ok("test");

    a.send(&press_ready(1));
    rig.run_ticks(1);
    assert_eq!(ready_ids(&last_snapshot(&mut b)), vec![a_id]);

    // 입력이 없는 Tick은 마지막 입력을 다시 쓰지만, 누른 순간은 다시 쓰지 않습니다.
    rig.run_ticks(5);
    assert_eq!(
        ready_ids(&last_snapshot(&mut b)),
        vec![a_id],
        "the held input did not press R again"
    );
}

#[test]
fn the_enter_key_confirms_the_result_once_and_the_ticks_without_a_message_do_not_press_it_again() {
    let mut rig = rig_with(quick_defeat());
    let (mut a, a_id) = rig.join_ok("test");
    let (mut b, _) = rig.join_ok("test");
    a.send(&press_ready(1));
    b.send(&press_ready(1));
    // 입력 하나가 Tick 하나에 쓰이므로, 준비 키를 Tick마다 보내는 입력과 같은 Tick에 보내면 이후의 입력이 줄이 합쳐질 때까지 한 Tick씩 늦게 처리됩니다.
    rig.run_ticks(1);
    let mut result = None;
    let mut seq = 2;
    for _ in 0..120 {
        seq = rig.run_ticks_talking(&mut [&mut a, &mut b], seq, 20);
        let snapshot = last_snapshot(&mut a);
        if matches!(snapshot.phase, WirePhase::Debrief { .. }) {
            result = Some(snapshot);
            break;
        }
    }
    let snapshot = result.expect("the expedition ended within two minutes");
    assert_eq!(confirmed_ids(&snapshot), Vec::<u32>::new());

    a.send(&press_enter(seq));
    rig.run_ticks(1);
    assert_eq!(confirmed_ids(&last_snapshot(&mut b)), vec![a_id]);

    rig.run_ticks(5);
    assert_eq!(
        confirmed_ids(&last_snapshot(&mut b)),
        vec![a_id],
        "the result is still open because B has not confirmed"
    );
}

/// 첫 플레이어가 서 있는 (32, 29.5)에서 손이 닿는 진열대가 활의 것(32, 28.5) 하나뿐인 야영지입니다. 진열대는 3타일씩 떨어져 서고, 검의 진열대는 (29, 28.5)입니다.
fn bow_rack_beside_the_first_player() -> Tuning {
    let mut tuning = Tuning::default();
    tuning.map.camp.first_rack = Vec2::new(29.0, 28.5);
    tuning.map.camp.rack_step = Vec2::new(3.0, 0.0);
    tuning
}

#[test]
fn a_burst_of_twenty_inputs_is_used_in_two_ticks_and_keeps_the_presses_in_it() {
    let mut rig = rig_with(bow_rack_beside_the_first_player());
    let (mut a, a_id) = rig.join_ok("test");
    let (mut b, _) = rig.join_ok("test");

    // 네트워크가 멈췄다가 풀려서 입력 스무 개가 한꺼번에 도착합니다. Q와 R과 F는 서로 다른 입력에서 누르고, 모두 뒤의 입력들에서 뗍니다.
    for seq in 1..=20 {
        a.send(&ClientMsg::Input(InputMsg {
            seq,
            move_dir: WireVec2::new(1.0, 0.0),
            switch_weapon: seq == 5,
            toggle_ready: seq == 9,
            interact: seq == 13,
            interact_pressed: seq == 13,
            ..InputMsg::default()
        }));
    }
    rig.run_ticks(1);

    let snapshot = last_snapshot(&mut b);
    assert_eq!(
        player(&snapshot, a_id).last_input_seq,
        19,
        "the oldest nineteen were merged into this tick's input"
    );
    assert_near(
        position(&snapshot, a_id).x,
        START_X + STEP,
        "one step for the merged input",
    );
    let loadout = player(&snapshot, a_id).loadout;
    assert_eq!(
        (loadout.held, loadout.spare),
        (WireWeaponKind::Bow, Some(WireWeaponKind::Sword)),
        "F took the bow from the rack and Q switched to it"
    );
    assert_eq!(ready_ids(&snapshot), vec![a_id], "R made the player ready");

    rig.run_ticks(1);
    let snapshot = last_snapshot(&mut b);
    assert_eq!(player(&snapshot, a_id).last_input_seq, 20);
    assert_near(
        position(&snapshot, a_id).x,
        START_X + 2.0 * STEP,
        "the twentieth input is the second step",
    );

    // 줄이 비었으므로 다음 입력은 오는 Tick에 바로 쓰입니다.
    a.send(&input_with(21, (0.0, 0.0), false));
    rig.run_ticks(3);
    let snapshot = last_snapshot(&mut b);
    assert_eq!(player(&snapshot, a_id).last_input_seq, 21);
    assert_near(
        position(&snapshot, a_id).x,
        START_X + 2.0 * STEP,
        "the player stopped on the tick the input arrived",
    );
    let loadout = player(&snapshot, a_id).loadout;
    assert_eq!(
        (loadout.held, loadout.spare),
        (WireWeaponKind::Bow, Some(WireWeaponKind::Sword)),
        "the held inputs did not press Q or F again"
    );
    assert_eq!(
        ready_ids(&snapshot),
        vec![a_id],
        "the held inputs did not press R again"
    );
}

#[test]
fn a_burst_of_twenty_inputs_keeps_the_tower_kind_press_and_the_build_key_held_through_it() {
    let mut tuning = Tuning::default();
    tuning.wagon.start_stash = 1000;
    let mut rig = rig_in_expedition(tuning);
    let (mut a, a_id) = rig.join_ok("test");

    for seq in 1..=20 {
        a.send(&ClientMsg::Input(InputMsg {
            seq,
            aim: WireVec2::new(0.0, -1.0),
            build: true,
            cycle_tower: seq == 6,
            ..InputMsg::default()
        }));
    }
    rig.run_ticks(1);

    let snapshot = last_snapshot(&mut a);
    assert_eq!(player(&snapshot, a_id).last_input_seq, 19);
    assert_eq!(
        player(&snapshot, a_id).build_kind,
        WireStructureKind::SlowTower,
        "E was pressed once"
    );
    let [tower] = &snapshot.towers[..] else {
        panic!(
            "B was held, so one tower is being built: {:?}",
            snapshot.towers
        );
    };
    assert_eq!(
        tower.kind,
        WireStructureKind::SlowTower,
        "B built the kind that E chose in the same tick"
    );
}
