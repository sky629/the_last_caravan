//! 몬스터가 많은 밤의 한 프레임에서 그림과 도형을 맞추는 시스템이 쓰는 시간과 그림판의 크기를 잽니다.
//!
//! 화면과 GPU 없이 시스템만 돌리므로, 재는 것은 개체를 만들고 갱신하는 CPU 쪽의 시간뿐입니다.
//! 그리는 시간(모으기, 정렬, 그리기 호출, GPU)은 실제 창에서 `diagnostics`가 찍는 프레임 속도로 봐야 합니다.
//! 이 시험은 `--ignored`로만 실행하고, 그림판의 크기와 개체 수와 프레임당 시간(가장 빠른 묶음과 가운데 묶음)을 출력합니다.
//! `cargo test -p caravan_client --locked --bin caravan-client timing -- --ignored --nocapture`

use std::time::Instant;

use bevy::prelude::*;
use caravan_client_core::{Frame, MonsterView, PlayerView};
use caravan_protocol::{
    WireMonsterEffects, WireMonsterKind, WirePhase, WireStructureKind, WireTile, WireTower,
    WireTowerState,
};
use caravan_rules::Vec2 as Ground;

use crate::characters::{self, Spawned};
use crate::net::CurrentFrame;
use crate::testing::{YOU, alive_player, empty_frame, joined_flow};
use crate::towers::{self, TowerRegistry};
use crate::view::{self, Scene};

const MONSTERS: u32 = 300;
const TOWERS: u32 = 40;
const WARM_UP_FRAMES: u32 = 30;
const BATCHES: u32 = 40;
const FRAMES_PER_BATCH: u32 = 100;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Mesh>()
        .init_asset::<ColorMaterial>()
        .init_asset::<Image>()
        .register_required_components::<Mesh2d, Visibility>()
        .insert_resource(joined_flow())
        .init_resource::<CurrentFrame>()
        .init_resource::<Spawned>()
        .init_resource::<TowerRegistry>()
        .add_systems(
            Startup,
            (crate::palette::setup_palette, crate::art::setup_art),
        )
        .add_systems(
            Update,
            (
                view::spawn_world.run_if(not(resource_exists::<Scene>)),
                towers::sync_towers.run_if(resource_exists::<Scene>),
                characters::sync_characters.run_if(resource_exists::<Scene>),
                characters::sync_name_labels.run_if(resource_exists::<Scene>),
            )
                .chain(),
        );
    app
}

/// 모든 종류의 몬스터가 섞여서 마차 쪽으로 걸어가고 있는 밤의 `step`번째 프레임입니다. 몬스터는 프레임마다 위치가 바뀝니다.
fn night_frame(step: u32) -> Frame {
    let kinds = [
        WireMonsterKind::Grunt,
        WireMonsterKind::Runner,
        WireMonsterKind::Sapper,
        WireMonsterKind::Grunt,
    ];
    let walked = (step % 100) as f32 * 0.02;
    let monsters = (0..MONSTERS)
        .map(|id| MonsterView {
            id: id + 1,
            kind: kinds[id as usize % kinds.len()],
            effects: WireMonsterEffects {
                stunned: id % 20 == 0,
                slowed: id % 20 == 1,
                bleeding: id % 20 == 2,
            },
            pos: Ground::new(2.0 + (id % 20) as f32 + walked, 2.0 + (id / 20) as f32),
            facing: Ground::new(1.0, 0.0),
            hp: if id % 3 == 0 { 20 } else { 60 },
        })
        .collect();
    let towers = (0..TOWERS)
        .map(|id| WireTower {
            id: id + 1,
            tile: WireTile {
                x: 24 + (id % 8) as u8,
                y: 8 + (id / 8) as u8,
            },
            kind: [
                WireStructureKind::Watchtower,
                WireStructureKind::SlowTower,
                WireStructureKind::StunTower,
                WireStructureKind::HasteTower,
                WireStructureKind::SwiftTower,
            ][id as usize % 5],
            state: if id % 10 == 0 {
                WireTowerState::Building { progress: 0.5 }
            } else {
                WireTowerState::Standing {
                    hp: 200,
                    last_shot: None,
                }
            },
        })
        .collect();
    let players = (YOU..YOU + 4)
        .map(|id| PlayerView {
            pos: Ground::new(12.0 + id as f32 + walked, 9.0),
            ..alive_player(id)
        })
        .collect();
    Frame {
        tick: 1.0 + f64::from(step),
        phase: WirePhase::Day {
            day: 1,
            secs_left: 60.0,
        },
        towers,
        players,
        monsters,
        ..empty_frame(WirePhase::Day {
            day: 1,
            secs_left: 60.0,
        })
    }
}

fn draw(app: &mut App, step: u32) {
    app.world_mut().resource_mut::<CurrentFrame>().0 = Some(night_frame(step));
    app.update();
}

#[test]
#[ignore = "시간을 재는 시험이므로 --ignored로만 실행합니다"]
fn the_sync_systems_with_300_monsters_and_40_towers_take_this_long_per_frame() {
    let mut app = app();
    for step in 0..WARM_UP_FRAMES {
        draw(&mut app, step);
    }
    let entities = app.world().entities().count_spawned();
    let mut batches: Vec<f64> = (0..BATCHES)
        .map(|batch| {
            let started = Instant::now();
            for step in 0..FRAMES_PER_BATCH {
                draw(&mut app, WARM_UP_FRAMES + batch * FRAMES_PER_BATCH + step);
            }
            started.elapsed().as_secs_f64() * 1000.0 / f64::from(FRAMES_PER_BATCH)
        })
        .collect();
    batches.sort_by(f64::total_cmp);
    let atlas = app.world().resource::<crate::art::Art>().size();
    println!(
        "atlas {}x{} pixels, {} bytes",
        atlas.x,
        atlas.y,
        atlas.x * atlas.y * 4
    );
    println!(
        "entities {entities} | per frame: fastest batch {:.3} ms, median batch {:.3} ms",
        batches[0],
        batches[batches.len() / 2]
    );
}
