//! 스냅샷(`Snapshot`)이 믿고 쓸 만한 값인지 확인합니다. 클라이언트는 받은 스냅샷을 쓰기 전에 한 번 확인하고, 통과하지 못한 스냅샷은 버립니다.
//!
//! 전송 형식은 실수를 검사하지 않으므로 스냅샷의 실수는 NaN이나 무한대일 수 있습니다. 클라이언트는 내 플레이어의 위치와 밀려나는 걸음에서
//! 서버와 같은 이동 계산(`advance`)을 이어 가고, 남은 시간과 진행도로 글자와 막대를 그리므로, 유한하지 않은 값이 하나라도 있는 스냅샷은 통째로 믿지 않습니다.
//! 서버는 플레이어를 맵 안에만 두므로, 맵 밖에 있는 플레이어가 실린 스냅샷도 믿지 않습니다.
//! 실수를 가진 타입은 모두 필드와 갈래를 이름으로 받으므로, 스냅샷에 실수가 늘면 여기서 컴파일되지 않고 그 값을 확인하게 됩니다.

use caravan_rules::Vec2;

use crate::messages::WireVec2;
use crate::snapshot::{
    Snapshot, WireBoss, WireBossAct, WireInteraction, WireLife, WireNightStep, WirePhase,
    WirePlayer, WireTower, WireTowerState,
};
use crate::welcome::WorldInfo;

/// 믿을 수 없는 값이 있으면 그 이유를 영어 문장으로 돌려줍니다. `world`는 같은 접속의 입장 안내에 있던 세계입니다.
pub fn check_snapshot(snapshot: &Snapshot, world: &WorldInfo) -> Result<(), String> {
    let Snapshot {
        tick: _,
        expedition: _,
        phase,
        wagon: _,
        stash: _,
        towers,
        nodes: _,
        piles: _,
        players,
        monsters: _,
        chests: _,
        ground_weapons: _,
        projectiles: _,
    } = snapshot;
    check_phase(phase)?;
    for tower in towers {
        check_tower(tower)?;
    }
    let map = world.size.to_tiles();
    for player in players {
        check_player(player, map)?;
    }
    Ok(())
}

fn check_phase(phase: &WirePhase) -> Result<(), String> {
    match phase {
        WirePhase::Day { day: _, secs_left }
        | WirePhase::Dawn {
            next_day: _,
            secs_left,
        }
        | WirePhase::Debrief {
            outcome: _,
            secs_left,
            confirmed: _,
        } => finite("seconds left", *secs_left),
        WirePhase::Camp {
            ready: _,
            starting_in,
            struck: _,
        } => starting_in.map_or(Ok(()), |secs| finite("start countdown", secs)),
        WirePhase::Night {
            day: _,
            wave_count: _,
            step,
        } => match step {
            WireNightStep::Waiting {
                next_wave: _,
                secs_left,
            }
            | WireNightStep::Warning { secs_left } => finite("seconds left", *secs_left),
            WireNightStep::Fighting { wave: _ } => Ok(()),
            WireNightStep::Boss(WireBoss {
                max_hp: _,
                aim: _,
                act,
            }) => match act {
                WireBossAct::Walking | WireBossAct::Dash { from: _, to: _ } => Ok(()),
                WireBossAct::Slam {
                    center: _,
                    progress,
                }
                | WireBossAct::Charge {
                    from: _,
                    to: _,
                    progress,
                }
                | WireBossAct::Roar { progress } => finite("boss progress", *progress),
            },
        },
    }
}

fn check_tower(tower: &WireTower) -> Result<(), String> {
    let WireTower {
        id: _,
        tile: _,
        kind: _,
        state,
    } = tower;
    match state {
        WireTowerState::Building { progress } => finite("build progress", *progress),
        WireTowerState::Standing {
            hp: _,
            last_shot: _,
        } => Ok(()),
    }
}

fn check_player(player: &WirePlayer, map: Vec2) -> Result<(), String> {
    let WirePlayer {
        id,
        team: _,
        pos,
        facing: _,
        life,
        last_input_seq: _,
        last_attack: _,
        loadout: _,
        prompt: _,
        build_kind: _,
    } = player;
    finite_vec("player position", *pos)?;
    if !(0.0..=map.x).contains(&pos.x) || !(0.0..=map.y).contains(&pos.y) {
        return Err(format!(
            "player {id} at ({}, {}) is outside the {} x {} map",
            pos.x, pos.y, map.x, map.y
        ));
    }
    match life {
        WireLife::Alive {
            hp: _,
            max_hp: _,
            carried: _,
            stamina_points: _,
            interaction,
            build_refusal: _,
            buffs: _,
        } => match interaction {
            None
            | Some(
                WireInteraction::Repairing {
                    target: _,
                    stash_short: _,
                }
                | WireInteraction::Building { tower: _ }
                | WireInteraction::Gathering { node: _ },
            ) => Ok(()),
            Some(
                WireInteraction::Reviving {
                    target: _,
                    progress,
                }
                | WireInteraction::Opening { chest: _, progress },
            ) => finite("work progress", *progress),
            Some(WireInteraction::Knocked {
                step,
                ticks_left: _,
            }) => finite_vec("knock step", *step),
        },
        WireLife::Downed {
            bleed_secs_left,
            revive_progress,
        } => {
            finite("bleed seconds", *bleed_secs_left)?;
            revive_progress.map_or(Ok(()), |progress| finite("revive progress", progress))
        }
        WireLife::Dead => Ok(()),
    }
}

fn finite(name: &str, value: f32) -> Result<(), String> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(format!("{name} {value} is not a finite number"))
    }
}

fn finite_vec(name: &str, value: WireVec2) -> Result<(), String> {
    finite(name, value.x)?;
    finite(name, value.y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RoomCode, SeatToken, Welcome, WireStructureKind, WireTile};
    use caravan_rules::{Seed, Sim, Start, Tuning};

    /// 플레이어 둘이 원정의 낮에 있는 방의 스냅샷과 입장 안내의 세계입니다.
    fn day() -> (Snapshot, WorldInfo) {
        let mut tuning = Tuning::default();
        tuning.camp.start = Start::AtOnce;
        let mut sim = Sim::new(tuning, Seed(1));
        let first = sim.add_player().unwrap();
        sim.add_player().unwrap();
        sim.step(&Default::default());
        let room = RoomCode::parse("test").unwrap();
        let welcome =
            Welcome::from_sim(&sim, sim.player(first).unwrap(), &room, SeatToken([7; 16]));
        (Snapshot::from_sim(&sim), welcome.world)
    }

    fn alive(snapshot: &mut Snapshot) -> &mut Option<WireInteraction> {
        let WireLife::Alive { interaction, .. } = &mut snapshot.players[1].life else {
            panic!("the second player is alive");
        };
        interaction
    }

    #[test]
    fn a_snapshot_the_server_sends_is_accepted() {
        let (snapshot, world) = day();
        assert_eq!(check_snapshot(&snapshot, &world), Ok(()));
    }

    /// 서버가 보낸 스냅샷의 값 하나를 믿을 수 없는 값으로 바꿉니다.
    type Spoil = fn(&mut Snapshot);

    #[test]
    fn a_snapshot_with_a_value_that_is_not_finite_or_a_player_off_the_map_is_refused() {
        let cases: [(&str, Spoil); 9] = [
            ("player position", |s| s.players[1].pos.x = f32::NAN),
            ("player position", |s| s.players[0].pos.y = f32::INFINITY),
            ("outside the", |s| s.players[1].pos.x = -0.5),
            ("outside the", |s| s.players[0].pos.y = 1000.0),
            ("knock step", |s| {
                *alive(s) = Some(WireInteraction::Knocked {
                    step: WireVec2::new(0.1, f32::NAN),
                    ticks_left: 3,
                });
            }),
            ("work progress", |s| {
                *alive(s) = Some(WireInteraction::Opening {
                    chest: 1,
                    progress: f32::NEG_INFINITY,
                });
            }),
            ("seconds left", |s| {
                s.phase = WirePhase::Day {
                    day: 1,
                    secs_left: f32::NAN,
                }
            }),
            ("build progress", |s| {
                s.towers.push(WireTower {
                    id: 9,
                    tile: WireTile { x: 3, y: 3 },
                    kind: WireStructureKind::Watchtower,
                    state: WireTowerState::Building { progress: f32::NAN },
                })
            }),
            ("bleed seconds", |s| {
                s.players[1].life = WireLife::Downed {
                    bleed_secs_left: f32::INFINITY,
                    revive_progress: None,
                }
            }),
        ];
        for (reason, spoil) in cases {
            let (mut snapshot, world) = day();
            spoil(&mut snapshot);
            let refused = check_snapshot(&snapshot, &world).expect_err(reason);
            assert!(refused.contains(reason), "{refused}");
        }
    }
}
