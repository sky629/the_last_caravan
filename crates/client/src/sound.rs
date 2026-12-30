//! 효과음과 음악을 틉니다.
//!
//! 어떤 일에 어떤 소리를 얼마나 크게 낼지와 단계마다의 음악은 Bevy 없이 `caravan_client_core`의 `SoundDesk`와 `track`이 정합니다. 일어난 일은 이펙트 그림과 같은 것(`FxRegistry::bursts`)을 씁니다.
//! 이 파일은 소리 파일을 올리고, 낼 소리마다 개체를 만들고, 음악을 천천히 바꿉니다. 소리를 실제로 내는 일과 끝난 효과음의 개체를 지우는 일은 Bevy가 합니다.
//!
//! 소리 파일은 `assets/sound/`에 있고 `include_bytes!`로 실행 파일에 들어갑니다. 파일의 출처는 같은 폴더의 `SOURCES.txt`에 있습니다.

use bevy::audio::Volume;
use bevy::prelude::*;
use caravan_client_core::{Cue, SoundDesk, Track, track};

use crate::config;
use crate::fx::FxRegistry;
use crate::net::{ClientFlow, CurrentFrame};
use crate::registry::RoomEntity;

/// 소리를 내는 장치가 없으면 Bevy는 효과음을 시작하지도 지우지도 않습니다. 만든 뒤 이 시간(초)이 지나도록 시작하지 않은 효과음은 지워서, 개체가 쌓이지 않게 합니다.
const UNPLAYED_SECS: f32 = 3.0;

/// 올린 소리 파일입니다. `Cue::index`와 `Track::index`의 차례로 놓입니다.
#[derive(Resource)]
pub struct Sounds {
    cues: Vec<Handle<AudioSource>>,
    tracks: Vec<Handle<AudioSource>>,
}

/// 기다리는 효과음과 효과음의 간격입니다. 방을 떠나면 `view::clear_world`가 비웁니다.
#[derive(Resource, Default)]
pub struct SoundRegistry(SoundDesk);

/// 효과음 하나의 개체입니다. `born_secs`는 만든 때(앱이 시작한 뒤의 초)입니다.
#[derive(Component)]
pub struct SoundEffect {
    born_secs: f32,
}

/// 음악 하나의 개체입니다. `level`은 커지고 작아지는 정도(0에서 1)이고, `leaving`이면 작아지다가 0이 되면 사라집니다.
#[derive(Component)]
pub struct Music {
    track: Track,
    level: f32,
    leaving: bool,
}

/// 효과음의 파일입니다. `match`가 모든 효과음을 다루므로, 효과음을 추가하면 여기서 컴파일 오류가 납니다.
fn cue_file(cue: Cue) -> &'static [u8] {
    match cue {
        Cue::SwordSwing => include_bytes!("../assets/sound/sword_swing.ogg"),
        Cue::GreatSwing => include_bytes!("../assets/sound/great_swing.ogg"),
        Cue::SpearThrust => include_bytes!("../assets/sound/spear_thrust.ogg"),
        Cue::BowShot => include_bytes!("../assets/sound/bow_shot.ogg"),
        Cue::CrossbowShot => include_bytes!("../assets/sound/crossbow_shot.ogg"),
        Cue::RifleShot => include_bytes!("../assets/sound/rifle_shot.ogg"),
        Cue::TowerShot => include_bytes!("../assets/sound/tower_shot.ogg"),
        Cue::StunZap => include_bytes!("../assets/sound/stun_zap.ogg"),
        Cue::MonsterHit => include_bytes!("../assets/sound/monster_hit.ogg"),
        Cue::MonsterDeath => include_bytes!("../assets/sound/monster_death.ogg"),
        Cue::BossArrival => include_bytes!("../assets/sound/boss_arrival.ogg"),
        Cue::BossRoar => include_bytes!("../assets/sound/boss_roar.ogg"),
        Cue::BossSlam => include_bytes!("../assets/sound/boss_slam.ogg"),
        Cue::BossDash => include_bytes!("../assets/sound/boss_dash.ogg"),
        Cue::BossDeath => include_bytes!("../assets/sound/boss_death.ogg"),
        Cue::PlayerHit => include_bytes!("../assets/sound/player_hit.ogg"),
        Cue::PlayerDown => include_bytes!("../assets/sound/player_down.ogg"),
        Cue::Revive => include_bytes!("../assets/sound/revive.ogg"),
        Cue::TowerBuilt => include_bytes!("../assets/sound/tower_built.ogg"),
        Cue::TowerHit => include_bytes!("../assets/sound/tower_hit.ogg"),
        Cue::TowerWreck => include_bytes!("../assets/sound/tower_wreck.ogg"),
        Cue::WagonHit => include_bytes!("../assets/sound/wagon_hit.ogg"),
        Cue::WagonWreck => include_bytes!("../assets/sound/wagon_wreck.ogg"),
        Cue::Pickup => include_bytes!("../assets/sound/pickup.ogg"),
        Cue::ChestOpen => include_bytes!("../assets/sound/chest_open.ogg"),
        Cue::Deposit => include_bytes!("../assets/sound/deposit.ogg"),
        Cue::NightHorn => include_bytes!("../assets/sound/night_horn.ogg"),
        Cue::Firework => include_bytes!("../assets/sound/firework.ogg"),
    }
}

/// 음악의 파일입니다. `match`가 모든 음악을 다루므로, 음악을 추가하면 여기서 컴파일 오류가 납니다.
fn track_file(track: Track) -> &'static [u8] {
    match track {
        Track::Camp => include_bytes!("../assets/sound/music_camp.ogg"),
        Track::Day => include_bytes!("../assets/sound/music_day.ogg"),
        Track::Night => include_bytes!("../assets/sound/music_night.ogg"),
        Track::Boss => include_bytes!("../assets/sound/music_boss.ogg"),
        Track::Victory => include_bytes!("../assets/sound/music_victory.ogg"),
        Track::Defeat => include_bytes!("../assets/sound/music_defeat.ogg"),
    }
}

fn source(file: &[u8]) -> AudioSource {
    AudioSource { bytes: file.into() }
}

/// 시작할 때 한 번 실행해서 소리 파일을 모두 올리고 `Sounds`를 넣습니다. 파일은 소리를 틀 때 풀고, 풀 수 있는 파일인지는 이 파일의 테스트가 확인합니다.
pub fn setup_sound(mut commands: Commands, mut sources: ResMut<Assets<AudioSource>>) {
    let mut add = |file| sources.add(source(file));
    commands.insert_resource(Sounds {
        cues: Cue::ALL.map(|cue| add(cue_file(cue))).into(),
        tracks: Track::ALL.map(|track| add(track_file(track))).into(),
    });
}

/// `level`(0에서 1)인 음악의 크기입니다.
fn music_volume(level: f32) -> Volume {
    Volume::Linear(level * config::MUSIC_VOLUME)
}

/// 이번 프레임에 일어난 일의 효과음을 내고, 단계에 맞는 음악으로 천천히 바꿉니다. `fx::sync_fx` 바로 뒤에 실행합니다.
pub fn sync_sound(
    time: Res<Time>,
    flow: Res<ClientFlow>,
    frame: Res<CurrentFrame>,
    fx: Res<FxRegistry>,
    sounds: Res<Sounds>,
    mut registry: ResMut<SoundRegistry>,
    mut commands: Commands,
    unplayed: Query<(Entity, &SoundEffect), Without<AudioSink>>,
    mut playing: Query<(Entity, &mut Music, Option<&mut AudioSink>)>,
) {
    let (Some(frame), Some(joined)) = (&frame.0, flow.joined()) else {
        return;
    };
    let now = time.elapsed_secs();
    for (entity, effect) in &unplayed {
        if now - effect.born_secs >= UNPLAYED_SECS {
            commands.entity(entity).despawn();
        }
    }
    let welcome = &joined.welcome;
    let ears = frame.player(welcome.you).map(|me| me.pos);
    for heard in registry.0.hear(fx.bursts(), frame, ears, welcome.tick_hz) {
        commands.spawn((
            AudioPlayer::new(sounds.cues[heard.cue.index()].clone()),
            PlaybackSettings::DESPAWN
                .with_volume(Volume::Linear(heard.volume * config::SFX_VOLUME)),
            SoundEffect { born_secs: now },
            RoomEntity,
        ));
    }

    let wanted = track(frame);
    let step = time.delta_secs() / config::MUSIC_FADE_SECS;
    let mut wanted_plays = false;
    for (entity, mut music, sink) in &mut playing {
        music.leaving |= music.track != wanted;
        wanted_plays |= !music.leaving;
        let change = if music.leaving { -step } else { step };
        music.level = (music.level + change).clamp(0.0, 1.0);
        if music.leaving && music.level == 0.0 {
            commands.entity(entity).despawn();
        } else if let Some(mut sink) = sink {
            sink.set_volume(music_volume(music.level));
        }
    }
    if !wanted_plays {
        // 결과를 알리는 음악은 끝난 뒤에도 개체가 남아 있어서 다시 시작하지 않습니다.
        let (settings, level) = if wanted.looped() {
            (PlaybackSettings::LOOP, 0.0)
        } else {
            (PlaybackSettings::ONCE, 1.0)
        };
        commands.spawn((
            AudioPlayer::new(sounds.tracks[wanted.index()].clone()),
            settings.with_volume(music_volume(level)),
            Music {
                track: wanted,
                level,
                leaving: false,
            },
            RoomEntity,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fx;
    use crate::testing::{YOU, alive_player, empty_frame, joined_flow};
    use crate::view::{self, Scene};
    use bevy::audio::{Decodable, PlaybackMode, Source};
    use bevy::time::TimeUpdateStrategy;
    use caravan_client_core::{Frame, MonsterView};
    use caravan_protocol::{
        WireMonsterEffects, WireMonsterKind, WireNightStep, WireOutcome, WirePhase,
    };
    use caravan_rules::Vec2 as Ground;
    use std::time::Duration;

    /// 앱이 한 번 도는 동안 흐르는 시간(초)입니다.
    const STEP_SECS: f32 = 0.125;

    /// 방의 세계와 이펙트와 소리의 시스템을 `main.rs`와 같은 순서와 실행 조건으로 놓은 앱입니다.
    /// 소리를 내는 Bevy의 `AudioPlugin`은 넣지 않으므로, 이 컴퓨터에서 소리가 나지 않고 `AudioSink`도 생기지 않습니다.
    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
                STEP_SECS,
            )))
            .init_asset::<Mesh>()
            .init_asset::<ColorMaterial>()
            .init_asset::<Image>()
            .init_asset::<AudioSource>()
            .insert_resource(joined_flow())
            .init_resource::<CurrentFrame>()
            .init_resource::<FxRegistry>()
            .init_resource::<SoundRegistry>()
            .add_systems(
                Startup,
                (
                    crate::palette::setup_palette,
                    crate::art::setup_art,
                    fx::setup_fx,
                    setup_sound,
                ),
            )
            .add_systems(
                Update,
                (
                    view::clear_world
                        .run_if(not(crate::start::in_room).and_then(resource_exists::<Scene>)),
                    view::spawn_world
                        .run_if(crate::start::in_room.and_then(not(resource_exists::<Scene>))),
                    fx::sync_fx.run_if(resource_exists::<Scene>),
                    sync_sound.run_if(resource_exists::<Scene>),
                )
                    .chain(),
            );
        app
    }

    fn show(app: &mut App, frame: &Frame) {
        app.world_mut().resource_mut::<CurrentFrame>().0 = Some(frame.clone());
        app.update();
    }

    fn day() -> WirePhase {
        WirePhase::Day {
            day: 1,
            secs_left: 90.0,
        }
    }

    fn night() -> WirePhase {
        WirePhase::Night {
            day: 1,
            wave_count: 2,
            step: WireNightStep::Waiting {
                next_wave: 1,
                secs_left: 5.0,
            },
        }
    }

    fn victory() -> WirePhase {
        WirePhase::Debrief {
            outcome: WireOutcome::Victory,
            secs_left: 10.0,
            confirmed: Vec::new(),
        }
    }

    /// 내 캐릭터에서 `tiles`만큼 떨어진 곳에 HP가 `hp`인 몬스터가 있는 낮입니다.
    fn beside_a_monster(tick: f64, hp: u32, tiles: f32) -> Frame {
        let me = alive_player(YOU);
        let mut frame = empty_frame(day());
        frame.tick = tick;
        frame.monsters = vec![MonsterView {
            id: 3,
            kind: WireMonsterKind::Grunt,
            effects: WireMonsterEffects::NONE,
            pos: me.pos + Ground::new(tiles, 0.0),
            facing: Ground::new(1.0, 0.0),
            hp,
        }];
        frame.players = vec![me];
        frame
    }

    /// 지금 있는 효과음마다의 효과음의 종류와 크기입니다. 종류는 소리 파일로 알아냅니다.
    fn effects(app: &mut App) -> Vec<(Cue, f32)> {
        let handles = app.world().resource::<Sounds>().cues.clone();
        let world = app.world_mut();
        let mut query =
            world.query_filtered::<(&AudioPlayer, &PlaybackSettings), With<SoundEffect>>();
        query
            .iter(world)
            .map(|(player, settings)| {
                let index = handles.iter().position(|h| *h == player.0).unwrap();
                (Cue::ALL[index], settings.volume.to_linear())
            })
            .collect()
    }

    /// 지금 있는 음악마다의 음악의 종류와 사라지는 중인지입니다. 종류는 소리 파일로 알아냅니다.
    fn music(app: &mut App) -> Vec<(Track, bool)> {
        let handles = app.world().resource::<Sounds>().tracks.clone();
        let world = app.world_mut();
        let mut query = world.query::<(&AudioPlayer, &Music)>();
        let mut found: Vec<(Track, bool)> = query
            .iter(world)
            .map(|(player, music)| {
                let index = handles.iter().position(|h| *h == player.0).unwrap();
                (Track::ALL[index], music.leaving)
            })
            .collect();
        found.sort_by_key(|(track, _)| track.index());
        found
    }

    fn settings_of(app: &mut App, wanted: Track) -> PlaybackSettings {
        let world = app.world_mut();
        let mut query = world.query::<(&PlaybackSettings, &Music)>();
        let found = query.iter(world).find(|(_, music)| music.track == wanted);
        *found.unwrap().0
    }

    #[test]
    fn every_sound_file_decodes_to_a_sound_that_lasts() {
        let cues = Cue::ALL.map(|cue| (format!("{cue:?}"), cue_file(cue)));
        let tracks = Track::ALL.map(|track| (format!("{track:?}"), track_file(track)));
        for (name, file) in cues.into_iter().chain(tracks) {
            let decoder = source(file).decoder();
            let per_sec = decoder.sample_rate().get() * u32::from(decoder.channels().get());
            let secs = decoder.count() as f32 / per_sec as f32;
            assert!(secs > 0.2, "{name} lasts {secs}s");
        }
    }

    #[test]
    fn a_monster_that_loses_hp_near_me_is_heard_and_far_away_it_is_quieter() {
        let volume_at = |tiles| {
            let mut app = app();
            show(&mut app, &beside_a_monster(10.0, 60, tiles));
            assert!(effects(&mut app).is_empty(), "nothing has happened yet");
            show(&mut app, &beside_a_monster(11.0, 50, tiles));
            let heard = effects(&mut app);
            let [(Cue::MonsterHit, volume)] = heard[..] else {
                panic!("one hit makes one sound: {heard:?}");
            };
            show(&mut app, &beside_a_monster(12.0, 50, tiles));
            assert_eq!(effects(&mut app).len(), 1, "one hit is heard once");
            volume
        };
        let near = volume_at(2.0);
        let expected = 0.5 * config::SFX_VOLUME;
        assert!((near - expected).abs() < 1e-5, "{near}");
        let far = volume_at(15.5);
        assert!((far - expected * 0.5).abs() < 1e-4, "{far}");
    }

    #[test]
    fn an_effect_that_never_starts_is_gone_after_3_seconds() {
        let mut app = app();
        show(&mut app, &beside_a_monster(10.0, 60, 2.0));
        let hurt = beside_a_monster(11.0, 50, 2.0);
        show(&mut app, &hurt);
        let steps = (UNPLAYED_SECS / STEP_SECS) as u32;
        for _ in 1..steps {
            show(&mut app, &hurt);
        }
        assert_eq!(effects(&mut app).len(), 1);
        show(&mut app, &hurt);
        assert!(effects(&mut app).is_empty());
    }

    #[test]
    fn the_music_of_the_phase_plays_and_a_new_phase_fades_the_old_music_out() {
        let mut app = app();
        show(&mut app, &empty_frame(day()));
        assert_eq!(music(&mut app), [(Track::Day, false)]);
        let settings = settings_of(&mut app, Track::Day);
        assert!(matches!(settings.mode, PlaybackMode::Loop));
        assert_eq!(settings.volume.to_linear(), 0.0, "it fades in");
        let fade = (config::MUSIC_FADE_SECS / STEP_SECS) as u32;
        for _ in 0..fade {
            show(&mut app, &empty_frame(day()));
        }
        assert_eq!(music(&mut app), [(Track::Day, false)], "only one plays");

        show(&mut app, &empty_frame(night()));
        assert_eq!(music(&mut app), [(Track::Day, true), (Track::Night, false)]);
        for _ in 1..fade - 1 {
            show(&mut app, &empty_frame(night()));
        }
        assert_eq!(music(&mut app), [(Track::Day, true), (Track::Night, false)]);
        show(&mut app, &empty_frame(night()));
        assert_eq!(music(&mut app), [(Track::Night, false)], "the fade is over");
    }

    #[test]
    fn a_phase_that_comes_back_during_the_fade_starts_its_music_again() {
        let mut app = app();
        for phase in [day(), day(), day(), night(), day()] {
            show(&mut app, &empty_frame(phase));
        }
        let playing: Vec<Track> = music(&mut app)
            .into_iter()
            .filter(|(_, leaving)| !leaving)
            .map(|(track, _)| track)
            .collect();
        assert_eq!(playing, [Track::Day]);
    }

    #[test]
    fn the_music_of_a_result_plays_once_at_full_volume_and_is_not_started_again() {
        let mut app = app();
        show(&mut app, &empty_frame(victory()));
        let settings = settings_of(&mut app, Track::Victory);
        assert!(matches!(settings.mode, PlaybackMode::Once));
        assert_eq!(settings.volume.to_linear(), config::MUSIC_VOLUME);
        for _ in 0..40 {
            show(&mut app, &empty_frame(victory()));
        }
        assert_eq!(music(&mut app), [(Track::Victory, false)]);
    }

    #[test]
    fn leaving_the_room_removes_every_sound_and_forgets_the_ones_that_wait() {
        let mut app = app();
        show(&mut app, &beside_a_monster(10.0, 60, 2.0));
        let mut won = beside_a_monster(11.0, 50, 2.0);
        won.phase = victory();
        show(&mut app, &won);
        let mut heard: Vec<Cue> = effects(&mut app).into_iter().map(|(cue, _)| cue).collect();
        heard.sort_by_key(|cue| cue.index());
        assert_eq!(
            heard,
            [Cue::MonsterHit, Cue::Firework],
            "five fireworks wait"
        );

        app.world_mut().resource_mut::<ClientFlow>().0.leave();
        show(&mut app, &won);
        assert!(effects(&mut app).is_empty());
        assert!(music(&mut app).is_empty());

        app.world_mut().insert_resource(joined_flow());
        won.tick = 60.0;
        show(&mut app, &won);
        assert!(
            effects(&mut app).is_empty(),
            "the fireworks of the old room do not go up in the next one"
        );
        assert_eq!(music(&mut app), [(Track::Victory, false)]);
    }
}
