//! 어떤 일에 어떤 효과음을 얼마나 크게 낼지와, 지금의 단계에 맞는 음악이 무엇인지 정합니다. 소리 파일을 읽고 트는 일은 화면 쪽(`crates/client/src/sound.rs`)이 합니다.
//!
//! 일어난 일은 `fx`의 `FxWatch`가 찾은 `Burst`이고, 이펙트 그림과 같은 일을 씁니다. `SoundDesk`는 그 일을 받아서 이번 프레임에 낼 소리(`Heard`)를 돌려줍니다.
//! 아직 시작하지 않은 일(원정 성공의 폭죽)은 그 Tick이 될 때까지 기다렸다가 냅니다. 소리의 크기는 효과음마다의 크기(`Cue::level`)와 내 캐릭터에서 그 일까지의 거리로 정합니다.

use std::collections::HashMap;

use caravan_protocol::{WireMonsterKind, WireOutcome, WirePhase, WireWeaponKind};
use caravan_rules::Vec2;

use crate::fx::{Burst, BurstKind};
use crate::interp::{Frame, Setting};

/// 내 캐릭터에서 이 거리(타일) 안에서 난 소리는 줄지 않습니다.
const FULL_VOLUME_TILES: f32 = 5.0;
/// 내 캐릭터에서 이 거리(타일)부터는 소리가 들리지 않습니다. 두 거리 사이에서는 거리에 비례해서 작아집니다.
const SILENT_TILES: f32 = 26.0;
/// 같은 효과음이 다시 시작하기까지의 간격(초)입니다. 한 무리가 한꺼번에 맞아도 같은 소리가 겹쳐 쌓이지 않게 합니다.
const CUE_GAP_SECS: f64 = 0.07;
/// 이보다 작은 소리는 내지 않습니다.
const MIN_VOLUME: f32 = 0.02;

/// 효과음입니다. 하나가 소리 파일 하나입니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cue {
    SwordSwing,
    GreatSwing,
    SpearThrust,
    BowShot,
    CrossbowShot,
    RifleShot,
    TowerShot,
    StunZap,
    MonsterHit,
    MonsterDeath,
    BossArrival,
    BossRoar,
    BossSlam,
    BossDash,
    BossDeath,
    PlayerHit,
    PlayerDown,
    Revive,
    TowerBuilt,
    TowerHit,
    TowerWreck,
    WagonHit,
    WagonWreck,
    Pickup,
    ChestOpen,
    Deposit,
    NightHorn,
    Firework,
}

impl Cue {
    pub const ALL: [Cue; 28] = [
        Cue::SwordSwing,
        Cue::GreatSwing,
        Cue::SpearThrust,
        Cue::BowShot,
        Cue::CrossbowShot,
        Cue::RifleShot,
        Cue::TowerShot,
        Cue::StunZap,
        Cue::MonsterHit,
        Cue::MonsterDeath,
        Cue::BossArrival,
        Cue::BossRoar,
        Cue::BossSlam,
        Cue::BossDash,
        Cue::BossDeath,
        Cue::PlayerHit,
        Cue::PlayerDown,
        Cue::Revive,
        Cue::TowerBuilt,
        Cue::TowerHit,
        Cue::TowerWreck,
        Cue::WagonHit,
        Cue::WagonWreck,
        Cue::Pickup,
        Cue::ChestOpen,
        Cue::Deposit,
        Cue::NightHorn,
        Cue::Firework,
    ];

    /// `Cue::ALL`에서 이 효과음의 자리입니다.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// 가까이에서 났을 때의 크기(0에서 1)입니다. 자주 나는 소리는 작게, 드물고 중요한 소리는 크게 둡니다. 효과음 사이의 균형은 이 표에서만 맞춥니다.
    const fn level(self) -> f32 {
        match self {
            Cue::TowerShot => 0.35,
            Cue::MonsterHit | Cue::MonsterDeath | Cue::TowerHit | Cue::Pickup => 0.5,
            Cue::SwordSwing | Cue::GreatSwing | Cue::SpearThrust => 0.6,
            Cue::BowShot | Cue::CrossbowShot | Cue::StunZap | Cue::Deposit | Cue::Firework => 0.6,
            Cue::RifleShot | Cue::TowerBuilt | Cue::WagonHit | Cue::ChestOpen => 0.7,
            Cue::PlayerHit | Cue::BossDash => 0.8,
            Cue::BossArrival
            | Cue::BossRoar
            | Cue::BossSlam
            | Cue::BossDeath
            | Cue::PlayerDown
            | Cue::Revive
            | Cue::TowerWreck
            | Cue::WagonWreck
            | Cue::NightHorn => 1.0,
        }
    }

    /// 거리와 상관없이 모두에게 같은 크기로 들리는 소리인지입니다. 방의 모든 사람이 알아야 하는 일의 소리입니다.
    const fn carries_far(self) -> bool {
        matches!(
            self,
            Cue::NightHorn
                | Cue::BossArrival
                | Cue::BossRoar
                | Cue::BossDeath
                | Cue::WagonWreck
                | Cue::Firework
        )
    }
}

/// 음악입니다. 하나가 소리 파일 하나입니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Track {
    Camp,
    Day,
    Night,
    Boss,
    Victory,
    Defeat,
}

impl Track {
    pub const ALL: [Track; 6] = [
        Track::Camp,
        Track::Day,
        Track::Night,
        Track::Boss,
        Track::Victory,
        Track::Defeat,
    ];

    /// `Track::ALL`에서 이 음악의 자리입니다.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// 단계가 이어지는 동안 되풀이하는 음악인지입니다. 원정의 결과를 알리는 음악은 한 번만 납니다.
    pub const fn looped(self) -> bool {
        match self {
            Track::Camp | Track::Day | Track::Night | Track::Boss => true,
            Track::Victory | Track::Defeat => false,
        }
    }
}

/// `frame`의 단계에 맞는 음악입니다. 보스가 있는 밤에는 보스의 음악입니다.
pub fn track(frame: &Frame) -> Track {
    match frame.phase {
        WirePhase::Camp { .. } => Track::Camp,
        WirePhase::Day { .. } | WirePhase::Dawn { .. } => Track::Day,
        WirePhase::Night { .. } => {
            let mut monsters = frame.monsters.iter();
            if monsters.any(|monster| monster.kind == WireMonsterKind::Boss) {
                Track::Boss
            } else {
                Track::Night
            }
        }
        WirePhase::Debrief { outcome, .. } => match outcome {
            WireOutcome::Victory => Track::Victory,
            WireOutcome::Defeat => Track::Defeat,
        },
    }
}

/// 일의 효과음입니다. 소리가 없는 일이면 없습니다. `match`가 모든 일을 다루므로, 일을 추가하면 여기서 컴파일 오류가 납니다.
fn cue_of(kind: BurstKind) -> Option<Cue> {
    let cue = match kind {
        BurstKind::Swing { weapon, .. } => match weapon {
            WireWeaponKind::Sword => Cue::SwordSwing,
            WireWeaponKind::Greatsword => Cue::GreatSwing,
            WireWeaponKind::Spear => Cue::SpearThrust,
            WireWeaponKind::Bow | WireWeaponKind::Crossbow | WireWeaponKind::Rifle => return None,
        },
        BurstKind::Shot { weapon } => match weapon {
            WireWeaponKind::Bow => Cue::BowShot,
            WireWeaponKind::Crossbow => Cue::CrossbowShot,
            WireWeaponKind::Sword
            | WireWeaponKind::Greatsword
            | WireWeaponKind::Spear
            | WireWeaponKind::Rifle => return None,
        },
        BurstKind::MuzzleFlash { .. } => Cue::RifleShot,
        BurstKind::MonsterHit => Cue::MonsterHit,
        BurstKind::MonsterDeath => Cue::MonsterDeath,
        BurstKind::BossDeath => Cue::BossDeath,
        BurstKind::BossArrival => Cue::BossArrival,
        BurstKind::Slam => Cue::BossSlam,
        BurstKind::DashStart => Cue::BossDash,
        BurstKind::Roar => Cue::BossRoar,
        BurstKind::PlayerHit => Cue::PlayerHit,
        BurstKind::PlayerDown => Cue::PlayerDown,
        BurstKind::Revive => Cue::Revive,
        BurstKind::TowerBuilt => Cue::TowerBuilt,
        BurstKind::TowerHit => Cue::TowerHit,
        BurstKind::TowerWreck => Cue::TowerWreck,
        BurstKind::TowerShot => Cue::TowerShot,
        BurstKind::Stun { .. } => Cue::StunZap,
        BurstKind::WagonHit => Cue::WagonHit,
        BurstKind::WagonWreck => Cue::WagonWreck,
        BurstKind::Firework { .. } => Cue::Firework,
        BurstKind::Pickup => Cue::Pickup,
        BurstKind::ChestOpened => Cue::ChestOpen,
        BurstKind::Deposit => Cue::Deposit,
        BurstKind::Nightfall => Cue::NightHorn,
        BurstKind::BulletImpact { .. } | BurstKind::Summon | BurstKind::DashEnd => return None,
    };
    Some(cue)
}

/// 내 캐릭터에서 `tiles`만큼 떨어진 소리가 남는 비율(0에서 1)입니다.
fn nearness(tiles: f32) -> f32 {
    ((SILENT_TILES - tiles) / (SILENT_TILES - FULL_VOLUME_TILES)).clamp(0.0, 1.0)
}

/// 이번 프레임에 낼 효과음 하나입니다. `volume`은 0에서 1이고, 화면 쪽이 효과음 전체의 크기를 곱하기 전의 값입니다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heard {
    pub cue: Cue,
    pub volume: f32,
}

/// 아직 시작하지 않은 일과, 효과음마다 마지막으로 시작한 Tick입니다. 프레임마다 `hear`에 그 프레임에 찾은 일을 넘깁니다.
#[derive(Default)]
pub struct SoundDesk {
    /// 기다리는 일이 일어난 세계입니다. 바뀌면 기다리는 일과 간격을 모두 잊습니다.
    setting: Option<Setting>,
    waiting: Vec<Burst>,
    started: HashMap<Cue, f64>,
}

impl SoundDesk {
    /// `bursts`와 기다리던 일 가운데 시작할 때가 된 것의 효과음을 돌려줍니다. 같은 효과음은 가장 큰 것 하나만 냅니다.
    /// `ears`는 내 캐릭터의 지면 위치이고, 없으면 거리로 줄이지 않습니다. `tick_hz`는 서버가 1초에 진행하는 Tick의 수입니다.
    pub fn hear(
        &mut self,
        bursts: &[Burst],
        frame: &Frame,
        ears: Option<Vec2>,
        tick_hz: u32,
    ) -> Vec<Heard> {
        let setting = frame.setting();
        if self.setting.replace(setting) != Some(setting) {
            self.waiting.clear();
            self.started.clear();
        }
        self.waiting.extend_from_slice(bursts);

        let mut heard: Vec<Heard> = Vec::new();
        let due = self
            .waiting
            .extract_if(.., |burst| burst.start_tick <= frame.tick);
        for burst in due {
            let (Some(cue), Some(at)) = (cue_of(burst.kind), burst.spot.ground(frame)) else {
                continue;
            };
            let near = match ears {
                Some(ears) if !cue.carries_far() => nearness(ears.distance(at)),
                _ => 1.0,
            };
            let volume = cue.level() * near;
            if volume < MIN_VOLUME {
                continue;
            }
            match heard.iter_mut().find(|heard| heard.cue == cue) {
                Some(same) => same.volume = same.volume.max(volume),
                None => heard.push(Heard { cue, volume }),
            }
        }

        let gap_ticks = CUE_GAP_SECS * f64::from(tick_hz);
        heard.retain(|heard| {
            let last = self.started.get(&heard.cue);
            let allowed = last.is_none_or(|last| frame.tick - last >= gap_ticks);
            if allowed {
                self.started.insert(heard.cue, frame.tick);
            }
            allowed
        });
        heard
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fx::Spot;
    use crate::interp::MonsterView;
    use caravan_protocol::{WireMonsterEffects, WireNightStep, WireWagon};
    use std::collections::HashSet;

    const TICK_HZ: u32 = 20;
    const EARS: Vec2 = Vec2::new(10.0, 10.0);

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

    fn camp() -> WirePhase {
        WirePhase::Camp {
            ready: Vec::new(),
            starting_in: None,
            struck: Vec::new(),
        }
    }

    fn debrief(outcome: WireOutcome) -> WirePhase {
        WirePhase::Debrief {
            outcome,
            secs_left: 10.0,
            confirmed: Vec::new(),
        }
    }

    fn frame_in(tick: f64, phase: WirePhase) -> Frame {
        Frame {
            tick,
            expedition: 1,
            phase,
            wagon: WireWagon {
                hp: 500,
                max_hp: 500,
            },
            stash: 0,
            towers: Vec::new(),
            nodes: Vec::new(),
            piles: Vec::new(),
            chests: Vec::new(),
            ground_weapons: Vec::new(),
            players: Vec::new(),
            monsters: Vec::new(),
            projectiles: Vec::new(),
        }
    }

    fn frame(tick: f64) -> Frame {
        frame_in(tick, day())
    }

    /// 내 캐릭터에서 `tiles`만큼 떨어진 자리에서 `tick`에 시작하는 일입니다.
    fn away(kind: BurstKind, tick: f64, tiles: f32) -> Burst {
        Burst {
            kind,
            start_tick: tick,
            spot: Spot::Ground(EARS + Vec2::new(tiles, 0.0)),
        }
    }

    /// 새 `SoundDesk`가 Tick 10에 `kind`를 `tiles`만큼 떨어진 곳에서 들은 소리입니다.
    fn heard_from(kind: BurstKind, tiles: f32) -> Vec<Heard> {
        SoundDesk::default().hear(
            &[away(kind, 10.0, tiles)],
            &frame(10.0),
            Some(EARS),
            TICK_HZ,
        )
    }

    fn cues(heard: &[Heard]) -> Vec<Cue> {
        heard.iter().map(|heard| heard.cue).collect()
    }

    #[test]
    fn every_happening_has_the_sound_it_was_given_and_three_have_none() {
        let facing = Vec2::new(1.0, 0.0);
        let swing = |weapon| BurstKind::Swing {
            weapon,
            facing,
            reach: 1.0,
        };
        let shot = |weapon| BurstKind::Shot { weapon };
        let cases = [
            (swing(WireWeaponKind::Sword), Some(Cue::SwordSwing)),
            (swing(WireWeaponKind::Greatsword), Some(Cue::GreatSwing)),
            (swing(WireWeaponKind::Spear), Some(Cue::SpearThrust)),
            (shot(WireWeaponKind::Bow), Some(Cue::BowShot)),
            (shot(WireWeaponKind::Crossbow), Some(Cue::CrossbowShot)),
            (BurstKind::MuzzleFlash { facing }, Some(Cue::RifleShot)),
            (BurstKind::BulletImpact { from: EARS }, None),
            (BurstKind::MonsterHit, Some(Cue::MonsterHit)),
            (BurstKind::MonsterDeath, Some(Cue::MonsterDeath)),
            (BurstKind::BossDeath, Some(Cue::BossDeath)),
            (BurstKind::BossArrival, Some(Cue::BossArrival)),
            (BurstKind::Summon, None),
            (BurstKind::Slam, Some(Cue::BossSlam)),
            (BurstKind::DashStart, Some(Cue::BossDash)),
            (BurstKind::DashEnd, None),
            (BurstKind::Roar, Some(Cue::BossRoar)),
            (BurstKind::PlayerHit, Some(Cue::PlayerHit)),
            (BurstKind::PlayerDown, Some(Cue::PlayerDown)),
            (BurstKind::Revive, Some(Cue::Revive)),
            (BurstKind::TowerBuilt, Some(Cue::TowerBuilt)),
            (BurstKind::TowerHit, Some(Cue::TowerHit)),
            (BurstKind::TowerWreck, Some(Cue::TowerWreck)),
            (BurstKind::TowerShot, Some(Cue::TowerShot)),
            (BurstKind::Stun { tower: EARS }, Some(Cue::StunZap)),
            (BurstKind::WagonHit, Some(Cue::WagonHit)),
            (BurstKind::WagonWreck, Some(Cue::WagonWreck)),
            (BurstKind::Firework { number: 3 }, Some(Cue::Firework)),
            (BurstKind::Pickup, Some(Cue::Pickup)),
            (BurstKind::ChestOpened, Some(Cue::ChestOpen)),
            (BurstKind::Deposit, Some(Cue::Deposit)),
            (BurstKind::Nightfall, Some(Cue::NightHorn)),
        ];
        for (kind, cue) in cases {
            let heard = heard_from(kind, 0.0);
            assert_eq!(cues(&heard), Vec::from_iter(cue), "{kind:?}");
            assert!(
                heard.iter().all(|h| h.volume > 0.0 && h.volume <= 1.0),
                "{kind:?}: {heard:?}"
            );
        }
        let used: HashSet<Cue> = cases.iter().filter_map(|(_, cue)| *cue).collect();
        assert_eq!(used.len(), Cue::ALL.len(), "no sound is left unused");
    }

    #[test]
    fn every_cue_and_track_is_listed_once_at_its_own_index() {
        for (index, cue) in Cue::ALL.into_iter().enumerate() {
            assert_eq!(cue.index(), index, "{cue:?}");
        }
        for (index, track) in Track::ALL.into_iter().enumerate() {
            assert_eq!(track.index(), index, "{track:?}");
        }
    }

    #[test]
    fn a_sound_is_full_within_5_tiles_half_at_15_and_a_half_and_silent_from_26() {
        let volume = |tiles| match heard_from(BurstKind::PlayerDown, tiles)[..] {
            [heard] => heard.volume,
            [] => 0.0,
            _ => panic!("one happening makes one sound"),
        };
        let full = volume(0.0);
        assert!(full > 0.0);
        assert_eq!(volume(5.0), full);
        assert!((volume(15.5) - full * 0.5).abs() < 1e-3, "{}", volume(15.5));
        assert!(volume(25.0) > 0.0);
        assert!(heard_from(BurstKind::PlayerDown, 26.0).is_empty());
        assert!(heard_from(BurstKind::PlayerDown, 60.0).is_empty());
    }

    #[test]
    fn a_sound_too_faint_to_notice_is_not_made() {
        assert!(!heard_from(BurstKind::TowerShot, 24.0).is_empty());
        assert!(
            heard_from(BurstKind::TowerShot, 25.0).is_empty(),
            "0.35 times 1/21 is below 0.02"
        );
    }

    #[test]
    fn what_everyone_must_know_is_as_loud_far_away_as_nearby() {
        for kind in [
            BurstKind::Nightfall,
            BurstKind::BossArrival,
            BurstKind::Roar,
            BurstKind::BossDeath,
            BurstKind::WagonWreck,
            BurstKind::Firework { number: 0 },
        ] {
            let near = heard_from(kind, 0.0);
            assert_eq!(near.len(), 1, "{kind:?}");
            assert_eq!(heard_from(kind, 80.0), near, "{kind:?}");
        }
    }

    #[test]
    fn without_my_player_nothing_is_far_away_and_a_spot_that_is_gone_is_silent() {
        let far = away(BurstKind::MonsterHit, 10.0, 80.0);
        let near = heard_from(BurstKind::MonsterHit, 0.0);
        let mut desk = SoundDesk::default();
        assert_eq!(desk.hear(&[far], &frame(10.0), None, TICK_HZ), near);

        let gone = Burst {
            spot: Spot::Monster(4),
            ..far
        };
        let mut desk = SoundDesk::default();
        assert!(desk.hear(&[gone], &frame(10.0), None, TICK_HZ).is_empty());
    }

    #[test]
    fn of_several_sounds_of_one_kind_the_loudest_is_made_and_other_kinds_are_not_held_back() {
        let bursts = [
            away(BurstKind::MonsterHit, 10.0, 20.0),
            away(BurstKind::MonsterHit, 10.0, 2.0),
            away(BurstKind::MonsterHit, 10.0, 12.0),
            away(BurstKind::Pickup, 10.0, 2.0),
        ];
        let heard = SoundDesk::default().hear(&bursts, &frame(10.0), Some(EARS), TICK_HZ);
        assert_eq!(cues(&heard), [Cue::MonsterHit, Cue::Pickup]);
        assert_eq!(heard[0], heard_from(BurstKind::MonsterHit, 2.0)[0]);
    }

    #[test]
    fn the_same_sound_starts_again_only_after_0_07_seconds() {
        let mut desk = SoundDesk::default();
        let mut hit_at = |tick: f64| {
            let burst = away(BurstKind::MonsterHit, tick, 0.0);
            desk.hear(&[burst], &frame(tick), Some(EARS), TICK_HZ).len()
        };
        assert_eq!(hit_at(10.0), 1);
        assert_eq!(hit_at(11.3), 0, "0.065 seconds later");
        assert_eq!(hit_at(11.5), 1, "0.075 seconds later");
        assert_eq!(hit_at(12.5), 0, "0.05 seconds after the second");
    }

    #[test]
    fn a_firework_that_goes_up_later_is_heard_once_when_its_tick_comes() {
        let mut desk = SoundDesk::default();
        let bursts = [
            away(BurstKind::Firework { number: 0 }, 10.0, 0.0),
            away(BurstKind::Firework { number: 1 }, 17.0, 0.0),
        ];
        let mut at =
            |tick, bursts: &[Burst]| cues(&desk.hear(bursts, &frame(tick), Some(EARS), TICK_HZ));
        assert_eq!(at(10.0, &bursts), [Cue::Firework], "the first at once");
        assert!(at(16.9, &[]).is_empty());
        assert_eq!(at(17.2, &[]), [Cue::Firework]);
        assert!(at(19.0, &[]).is_empty());
    }

    #[test]
    fn a_world_that_is_set_again_drops_the_sounds_that_wait_and_the_gaps() {
        let mut desk = SoundDesk::default();
        let bursts = [
            away(BurstKind::MonsterHit, 10.0, 0.0),
            away(BurstKind::Firework { number: 1 }, 12.0, 0.0),
        ];
        desk.hear(&bursts, &frame(10.0), Some(EARS), TICK_HZ);

        let hit = away(BurstKind::MonsterHit, 10.5, 0.0);
        let heard = desk.hear(&[hit], &frame_in(10.5, camp()), Some(EARS), TICK_HZ);
        assert_eq!(cues(&heard), [Cue::MonsterHit], "the gap is forgotten");
        let later = frame_in(20.0, camp());
        assert!(desk.hear(&[], &later, Some(EARS), TICK_HZ).is_empty());
    }

    #[test]
    fn each_phase_has_its_music_and_a_night_with_the_boss_has_the_music_of_the_boss() {
        let dawn = WirePhase::Dawn {
            next_day: 2,
            secs_left: 5.0,
        };
        for (phase, expected) in [
            (camp(), Track::Camp),
            (day(), Track::Day),
            (dawn, Track::Day),
            (night(), Track::Night),
            (debrief(WireOutcome::Victory), Track::Victory),
            (debrief(WireOutcome::Defeat), Track::Defeat),
        ] {
            assert_eq!(track(&frame_in(1.0, phase)), expected);
        }

        let with = |kind| {
            let mut frame = frame_in(1.0, night());
            frame.monsters = vec![MonsterView {
                id: 1,
                kind,
                effects: WireMonsterEffects::NONE,
                pos: EARS,
                facing: Vec2::new(1.0, 0.0),
                hp: 10,
            }];
            track(&frame)
        };
        assert_eq!(with(WireMonsterKind::Boss), Track::Boss);
        assert_eq!(with(WireMonsterKind::Grunt), Track::Night);
    }

    #[test]
    fn only_the_music_of_a_result_plays_once() {
        for track in Track::ALL {
            let once = matches!(track, Track::Victory | Track::Defeat);
            assert_eq!(track.looped(), !once, "{track:?}");
        }
    }
}
