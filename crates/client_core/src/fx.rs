//! 이펙트 그림과 소리를 낼 일을 찾습니다. 서버는 일어난 일을 이벤트로 보내지 않으므로, 직전에 그린 `Frame`과 지금 그릴 `Frame`을 견줘서 무슨 일이 일어났는지 찾습니다.
//!
//! 찾은 일(`Burst`)은 어떤 일인지와 언제 시작하는지(서버 Tick)와 어디에서 나는지입니다. 어떤 그림을 어떻게 놓을지는 화면 쪽(`crates/client/src/fx`)이 정하고, 어떤 소리를 얼마나 크게 낼지는 `sound`가 정합니다.
//! 그림만 있는 일도 있고(보스의 돌진이 끝남) 소리만 있는 일도 있습니다(활을 쏨, 밤이 됨).
//! 세계가 다시 놓인 프레임(`Setting`이 바뀐 프레임)은 직전의 모습과 견줄 수 없으므로, 기억을 비우고 아무것도 내지 않습니다. 처음 본 프레임에서도 내지 않습니다.
//! 변화만 보므로 스냅샷을 여러 개 건너뛴 클라이언트는 그 사이의 일을 보지 못할 수 있습니다. 예를 들어 건너뛴 사이에 맞고 죽은 몬스터에게서는 맞은 불꽃 없이 처치의 연기만 납니다.
//! 상태가 이어지는 동안 되풀이하는 이펙트(기절한 몬스터의 별, 부활시키는 중인 플레이어의 빛)는 변화가 아니라 지금의 상태에서 정하므로, 화면 쪽이 `Frame`에서 바로 읽습니다.

use std::collections::HashMap;
use std::f32::consts::TAU;

use caravan_protocol::{
    Welcome, WireBossAct, WireDelivery, WireLife, WireMonsterKind, WireOutcome, WirePhase,
    WireStructureKind, WireTowerState, WireWeaponKind,
};
use caravan_rules::Vec2;

use crate::boss::boss_view;
use crate::interp::Frame;

/// 공격한 Tick에서 재생 시각이 이보다 더 지났으면 그 공격의 이펙트를 내지 않습니다. 늦게 본 공격의 그림이 중간부터 나오지 않게 합니다.
const LATE_ATTACK_TICKS: f64 = 4.0;
/// 같은 몬스터, 같은 포탑, 마차에게서 맞은 이펙트가 다시 나기까지의 간격(Tick)입니다. 여러 공격에 잇달아 맞아도 그림이 겹쳐 쌓이지 않게 합니다.
const MONSTER_HIT_GAP_TICKS: f64 = 3.0;
const TOWER_HIT_GAP_TICKS: f64 = 6.0;
const WAGON_HIT_GAP_TICKS: f64 = 6.0;
/// 원정에 성공하면 마차 둘레에 터지는 폭죽의 수와, 폭죽 사이의 간격(초)입니다.
const FIREWORKS: u32 = 6;
const FIREWORK_GAP_SECS: f64 = 0.35;
/// 폭죽이 터지는 자리가 마차의 중심에서 떨어진 거리(타일)입니다.
const FIREWORK_RING_TILES: f32 = 3.0;
/// 다음 폭죽이 앞의 폭죽에서 마차의 중심을 두고 돈 각도(바퀴)입니다. 반 바퀴보다 조금 작아서, 잇달아 터지는 폭죽이 서로 먼 자리에 나고 여섯 개가 모두 다른 자리에 납니다.
const FIREWORK_TURN: f32 = 3.0 / 8.0;

/// 이펙트 그림이나 소리를 낼 일 하나입니다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burst {
    pub kind: BurstKind,
    /// 이펙트가 시작하는 서버 Tick입니다. 지금 그리는 Tick보다 앞일 수 있고(공격), 뒤일 수도 있습니다(원정 성공의 폭죽).
    pub start_tick: f64,
    pub spot: Spot,
}

/// 이펙트가 나는 자리입니다. 플레이어와 몬스터를 가리키면 그 개체를 따라갑니다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    /// 지면 좌표(타일)입니다.
    Ground(Vec2),
    Player(u32),
    Monster(u32),
}

impl Spot {
    /// `frame`에서 이 자리의 지면 위치입니다. 따라가는 개체가 `frame`에 없으면 없습니다.
    pub fn ground(self, frame: &Frame) -> Option<Vec2> {
        match self {
            Spot::Ground(at) => Some(at),
            Spot::Player(id) => frame.player(id).map(|player| player.pos),
            Spot::Monster(id) => frame.monster(id).map(|monster| monster.pos),
        }
    }
}

/// 일어난 일의 종류입니다. 그림을 고르고 놓는 데 필요한 값을 함께 가집니다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BurstKind {
    /// 부채꼴 무기를 휘둘렀습니다. `facing`은 공격의 방향(길이 1의 지면 방향, `AttackView::facing`)이고,
    /// `reach`는 플레이어의 가장자리에서 부채꼴의 끝까지의 거리(타일, 입장 안내의 무기 표의 값)입니다.
    Swing {
        weapon: WireWeaponKind,
        facing: Vec2,
        reach: f32,
    },
    /// 탄환을 날리는 무기(활, 석궁)를 쏘았습니다. 탄환 자체는 `Frame::projectiles`에 있습니다.
    Shot {
        weapon: WireWeaponKind,
    },
    /// 소총을 쏜 총구입니다. `facing`은 공격의 방향입니다.
    MuzzleFlash {
        facing: Vec2,
    },
    /// 소총의 탄환이 닿은 자리입니다. `from`은 쏜 플레이어의 위치입니다.
    BulletImpact {
        from: Vec2,
    },
    MonsterHit,
    MonsterDeath,
    BossDeath,
    BossArrival,
    /// 보스가 있는 동안 몬스터가 새로 나타났습니다. 보스가 포효해서 부른 졸개입니다.
    Summon,
    /// 보스의 내려찍기가 떨어졌습니다.
    Slam,
    DashStart,
    DashEnd,
    Roar,
    /// 살아 있는 플레이어의 HP가 줄었습니다.
    PlayerHit,
    /// 살아 있던 플레이어가 쓰러졌습니다.
    PlayerDown,
    Revive,
    TowerBuilt,
    TowerHit,
    TowerWreck,
    /// 기절 포탑이 아닌 포탑이 쏘았습니다.
    TowerShot,
    /// 기절 포탑이 몬스터를 쏘았습니다. `tower`는 쏜 포탑의 타일 가운데(지면 좌표)입니다.
    Stun {
        tower: Vec2,
    },
    WagonHit,
    WagonWreck,
    /// 원정에 성공해서 터지는 폭죽입니다. `number`는 0부터 센 폭죽의 차례입니다.
    Firework {
        number: u32,
    },
    Pickup,
    ChestOpened,
    Deposit,
    /// 낮이 끝나고 밤이 되었습니다.
    Nightfall,
}

/// 직전에 본 프레임과, 맞은 이펙트를 대상마다 마지막으로 낸 Tick입니다. 프레임마다 `step`에 지금의 프레임을 넘깁니다.
pub struct FxWatch {
    last: Option<Frame>,
    monster_hits: Spacing,
    tower_hits: Spacing,
    wagon_hits: Spacing,
}

impl Default for FxWatch {
    fn default() -> FxWatch {
        FxWatch {
            last: None,
            monster_hits: Spacing::new(MONSTER_HIT_GAP_TICKS),
            tower_hits: Spacing::new(TOWER_HIT_GAP_TICKS),
            wagon_hits: Spacing::new(WAGON_HIT_GAP_TICKS),
        }
    }
}

impl FxWatch {
    /// 직전에 본 프레임과 `frame`을 견줘서 이펙트나 소리를 낼 일을 돌려주고, `frame`을 기억합니다.
    /// `welcome`은 무기가 부채꼴인지와 그 거리, 마차의 자리, Tick 속도를 읽는 입장 안내입니다.
    pub fn step(&mut self, frame: &Frame, welcome: &Welcome) -> Vec<Burst> {
        let last = self.last.replace(frame.clone());
        let Some(last) = last.filter(|last| last.setting() == frame.setting()) else {
            *self = FxWatch {
                last: self.last.take(),
                ..FxWatch::default()
            };
            return Vec::new();
        };
        for spacing in [
            &mut self.monster_hits,
            &mut self.tower_hits,
            &mut self.wagon_hits,
        ] {
            spacing.forget_before(frame.tick);
        }
        let wagon = welcome.world.wagon.to_rect().center();
        let mut out = Vec::new();
        players(&last, frame, welcome, &mut out);
        monsters(&last, frame, &mut self.monster_hits, &mut out);
        boss(&last, frame, &mut out);
        towers(&last, frame, &mut self.tower_hits, &mut out);
        wagon_and_outcome(
            &last,
            frame,
            wagon,
            welcome.tick_hz,
            &mut self.wagon_hits,
            &mut out,
        );
        loot(&last, frame, wagon, &mut out);
        nightfall(&last, frame, wagon, &mut out);
        out
    }
}

/// 대상마다 마지막으로 이펙트를 낸 Tick입니다. 같은 대상의 이펙트 사이에 `gap_ticks`를 둡니다.
struct Spacing {
    gap_ticks: f64,
    last: HashMap<u32, f64>,
}

impl Spacing {
    fn new(gap_ticks: f64) -> Spacing {
        Spacing {
            gap_ticks,
            last: HashMap::new(),
        }
    }

    /// `id`의 이펙트를 `now`에 내도 되면 참을 돌려주고 `now`를 기억합니다.
    fn allows(&mut self, id: u32, now: f64) -> bool {
        if self
            .last
            .get(&id)
            .is_some_and(|at| now - at < self.gap_ticks)
        {
            return false;
        }
        self.last.insert(id, now);
        true
    }

    /// 간격이 이미 지난 기억을 버립니다. 그래서 기억은 최근에 맞은 대상의 수보다 많아지지 않습니다.
    fn forget_before(&mut self, now: f64) {
        let gap = self.gap_ticks;
        self.last.retain(|_, at| now - *at < gap);
    }
}

fn burst(kind: BurstKind, start_tick: f64, spot: Spot) -> Burst {
    Burst {
        kind,
        start_tick,
        spot,
    }
}

/// 플레이어의 공격, 맞음, 쓰러짐, 부활입니다.
fn players(last: &Frame, frame: &Frame, welcome: &Welcome, out: &mut Vec<Burst>) {
    for player in &frame.players {
        let before = last.player(player.id);
        let tick_before = before.and_then(|before| before.last_attack.map(|attack| attack.tick));
        if let Some(attack) = player.last_attack
            && tick_before != Some(attack.tick)
            && frame.tick - attack.tick as f64 <= LATE_ATTACK_TICKS
        {
            let start_tick = attack.tick as f64;
            if let Some(end) = attack.trace_end {
                out.push(burst(
                    BurstKind::MuzzleFlash {
                        facing: attack.facing,
                    },
                    start_tick,
                    Spot::Player(player.id),
                ));
                out.push(burst(
                    BurstKind::BulletImpact { from: player.pos },
                    start_tick,
                    Spot::Ground(end),
                ));
            } else {
                let weapon = attack.weapon;
                let kind = match delivery(welcome, weapon) {
                    Some(WireDelivery::Arc { reach, .. }) => Some(BurstKind::Swing {
                        weapon,
                        facing: attack.facing,
                        reach,
                    }),
                    Some(WireDelivery::Projectile) => Some(BurstKind::Shot { weapon }),
                    Some(WireDelivery::Hitscan) | None => None,
                };
                out.extend(kind.map(|kind| burst(kind, start_tick, Spot::Player(player.id))));
            }
        }
        let Some(before) = before else {
            continue;
        };
        let kind = match (before.life, player.life) {
            (WireLife::Alive { hp: was, .. }, WireLife::Alive { hp, .. }) if hp < was => {
                BurstKind::PlayerHit
            }
            (WireLife::Alive { .. }, WireLife::Downed { .. }) => BurstKind::PlayerDown,
            (WireLife::Downed { .. }, WireLife::Alive { .. }) => BurstKind::Revive,
            _ => continue,
        };
        out.push(burst(kind, frame.tick, Spot::Player(player.id)));
    }
}

/// `weapon`이 공격을 전하는 방식(부채꼴, 탄환, 곧바로 맞힘)입니다. 입장 안내의 무기 표에서 읽습니다.
fn delivery(welcome: &Welcome, weapon: WireWeaponKind) -> Option<WireDelivery> {
    let mut weapons = welcome.world.weapons.iter();
    weapons
        .find(|info| info.kind == weapon)
        .map(|info| info.delivery)
}

/// 몬스터가 맞음, 죽음, 보스가 나타남과 죽음, 보스가 부른 졸개입니다. 야영지의 허수아비가 맞은 것도 몬스터가 맞은 일입니다.
fn monsters(last: &Frame, frame: &Frame, hits: &mut Spacing, out: &mut Vec<Burst>) {
    let has_boss = |frame: &Frame| {
        frame
            .monsters
            .iter()
            .any(|monster| monster.kind == WireMonsterKind::Boss)
    };
    let boss_stays = has_boss(last) && has_boss(frame);
    for monster in &frame.monsters {
        match last.monster(monster.id) {
            Some(before) => {
                let hit = monster.hp < before.hp || struck_anew(last, frame, monster.id);
                if hit && hits.allows(monster.id, frame.tick) {
                    out.push(burst(
                        BurstKind::MonsterHit,
                        frame.tick,
                        Spot::Monster(monster.id),
                    ));
                }
            }
            None => {
                let kind = if monster.kind == WireMonsterKind::Boss {
                    BurstKind::BossArrival
                } else if boss_stays {
                    BurstKind::Summon
                } else {
                    continue;
                };
                out.push(burst(kind, frame.tick, Spot::Ground(monster.pos)));
            }
        }
    }
    for before in &last.monsters {
        if frame.monster(before.id).is_some() {
            continue;
        }
        let kind = if before.kind == WireMonsterKind::Boss {
            BurstKind::BossDeath
        } else {
            BurstKind::MonsterDeath
        };
        out.push(burst(kind, frame.tick, Spot::Ground(before.pos)));
    }
}

/// 야영지의 허수아비 `id`가 `last` 뒤에 새로 맞았는지입니다. 허수아비는 HP가 줄지 않으므로, 단계가 알려 주는 마지막으로 맞은 Tick이 바뀌었는지로 압니다.
fn struck_anew(last: &Frame, frame: &Frame, id: u32) -> bool {
    let struck_tick = |frame: &Frame| match &frame.phase {
        WirePhase::Camp { struck, .. } => struck
            .iter()
            .find(|hit| hit.monster == id)
            .map(|hit| hit.tick),
        _ => None,
    };
    struck_tick(frame).is_some_and(|tick| struck_tick(last) != Some(tick))
}

/// 보스의 행동이 바뀐 때입니다. 내려찍기가 떨어진 때, 돌진이 시작하고 끝난 때, 포효가 시작한 때입니다.
fn boss(last: &Frame, frame: &Frame, out: &mut Vec<Burst>) {
    let Some(boss) = boss_view(frame) else {
        return;
    };
    let before = boss_view(last).map(|boss| boss.state.act);
    let now = boss.state.act;
    let at = Spot::Ground(boss.body.pos);
    let mut emit = |kind, spot| out.push(burst(kind, frame.tick, spot));
    if let Some(WireBossAct::Slam { center, .. }) = before
        && !matches!(now, WireBossAct::Slam { .. })
    {
        emit(BurstKind::Slam, Spot::Ground(center.to_tiles()));
    }
    if matches!(before, Some(WireBossAct::Charge { .. })) && matches!(now, WireBossAct::Dash { .. })
    {
        emit(BurstKind::DashStart, at);
    }
    if matches!(before, Some(WireBossAct::Dash { .. })) && !matches!(now, WireBossAct::Dash { .. })
    {
        emit(BurstKind::DashEnd, at);
    }
    if !matches!(before, Some(WireBossAct::Roar { .. })) && matches!(now, WireBossAct::Roar { .. })
    {
        emit(BurstKind::Roar, at);
    }
}

/// 포탑이 완성됨, 맞음, 부서짐과 포탑의 사격입니다.
fn towers(last: &Frame, frame: &Frame, hits: &mut Spacing, out: &mut Vec<Burst>) {
    for tower in &frame.towers {
        let center = tower.tile.to_tile().center();
        let before = last
            .towers
            .iter()
            .find(|before| before.id == tower.id)
            .map(|before| before.state);
        match (before, tower.state) {
            (Some(WireTowerState::Building { .. }), WireTowerState::Standing { .. }) => {
                out.push(burst(
                    BurstKind::TowerBuilt,
                    frame.tick,
                    Spot::Ground(center),
                ));
            }
            (
                Some(WireTowerState::Standing { hp: was, .. }),
                WireTowerState::Standing { hp, .. },
            ) if hp < was && hits.allows(tower.id, frame.tick) => {
                out.push(burst(BurstKind::TowerHit, frame.tick, Spot::Ground(center)));
            }
            _ => {}
        }
        let shot_before = match before {
            Some(WireTowerState::Standing { last_shot, .. }) => last_shot.map(|shot| shot.tick),
            Some(WireTowerState::Building { .. }) | None => None,
        };
        if let WireTowerState::Standing {
            last_shot: Some(shot),
            ..
        } = tower.state
            && shot_before != Some(shot.tick)
        {
            let start_tick = shot.tick as f64;
            if tower.kind != WireStructureKind::StunTower {
                out.push(burst(
                    BurstKind::TowerShot,
                    start_tick,
                    Spot::Ground(center),
                ));
            } else if frame.monster(shot.target).is_some() {
                out.push(burst(
                    BurstKind::Stun { tower: center },
                    start_tick,
                    Spot::Monster(shot.target),
                ));
            }
        }
    }
    for before in &last.towers {
        let gone = frame.towers.iter().all(|tower| tower.id != before.id);
        if gone && matches!(before.state, WireTowerState::Standing { .. }) {
            out.push(burst(
                BurstKind::TowerWreck,
                frame.tick,
                Spot::Ground(before.tile.to_tile().center()),
            ));
        }
    }
}

/// 마차가 맞음과, 원정이 끝난 때입니다. 실패하면 마차가 부서지고, 성공하면 마차 둘레에 폭죽이 차례로 터집니다.
/// `wagon`은 마차의 중심(지면 좌표)이고, `tick_hz`는 서버가 1초에 진행하는 Tick의 수입니다.
fn wagon_and_outcome(
    last: &Frame,
    frame: &Frame,
    wagon: Vec2,
    tick_hz: u32,
    hits: &mut Spacing,
    out: &mut Vec<Burst>,
) {
    if frame.wagon.hp < last.wagon.hp && hits.allows(0, frame.tick) {
        out.push(burst(BurstKind::WagonHit, frame.tick, Spot::Ground(wagon)));
    }
    if matches!(last.phase, WirePhase::Debrief { .. }) {
        return;
    }
    match frame.phase {
        WirePhase::Debrief {
            outcome: WireOutcome::Defeat,
            ..
        } => out.push(burst(
            BurstKind::WagonWreck,
            frame.tick,
            Spot::Ground(wagon),
        )),
        WirePhase::Debrief {
            outcome: WireOutcome::Victory,
            ..
        } => {
            for number in 0..FIREWORKS {
                let delay = f64::from(number) * FIREWORK_GAP_SECS * f64::from(tick_hz);
                out.push(burst(
                    BurstKind::Firework { number },
                    frame.tick + delay,
                    Spot::Ground(firework_spot(wagon, number)),
                ));
            }
        }
        _ => {}
    }
}

/// `number`번째 폭죽이 터지는 지면 위치입니다. 마차의 중심을 둘러싼 원 위에 있고, 차례마다 `FIREWORK_TURN`만큼 돕니다.
fn firework_spot(wagon: Vec2, number: u32) -> Vec2 {
    let angle = number as f32 * FIREWORK_TURN * TAU;
    wagon + Vec2::new(angle.cos(), angle.sin()) * FIREWORK_RING_TILES
}

/// 자원을 주움, 상자를 엶, 보관함에 넣음입니다. 밤이 되어 사라지는 상자는 연 것으로 세지 않습니다.
fn loot(last: &Frame, frame: &Frame, wagon: Vec2, out: &mut Vec<Burst>) {
    for pile in &last.piles {
        if frame.piles.iter().all(|now| now.id != pile.id) {
            out.push(burst(
                BurstKind::Pickup,
                frame.tick,
                Spot::Ground(pile.pos.to_tiles()),
            ));
        }
    }
    let by_day =
        matches!(last.phase, WirePhase::Day { .. }) && matches!(frame.phase, WirePhase::Day { .. });
    if by_day {
        for chest in &last.chests {
            if frame.chests.iter().all(|now| now.id != chest.id) {
                out.push(burst(
                    BurstKind::ChestOpened,
                    frame.tick,
                    Spot::Ground(chest.tile.to_tile().center()),
                ));
            }
        }
    }
    if frame.stash > last.stash {
        out.push(burst(BurstKind::Deposit, frame.tick, Spot::Ground(wagon)));
    }
}

/// 낮에서 밤으로 바뀐 때입니다. 모두가 지키는 마차(`wagon`은 마차의 중심)를 그 자리로 합니다.
fn nightfall(last: &Frame, frame: &Frame, wagon: Vec2, out: &mut Vec<Burst>) {
    if matches!(last.phase, WirePhase::Day { .. }) && matches!(frame.phase, WirePhase::Night { .. })
    {
        out.push(burst(BurstKind::Nightfall, frame.tick, Spot::Ground(wagon)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interp::{AttackView, MonsterView, PlayerView};
    use caravan_protocol::{
        RoomCode, SeatToken, WireAim, WireBoss, WireBuffs, WireChest, WireLoadout,
        WireMonsterEffects, WireNightStep, WirePile, WirePos, WireShot, WireStruck, WireTile,
        WireTower, WireWagon,
    };
    use caravan_rules::{Seed, Sim, Team, Tile, Tuning};

    fn welcome() -> Welcome {
        let mut sim = Sim::new(Tuning::default(), Seed(1));
        let id = sim.add_player().unwrap();
        let room = RoomCode::parse("test").unwrap();
        Welcome::from_sim(&sim, sim.player(id).unwrap(), &room, SeatToken([7; 16]))
    }

    fn day() -> WirePhase {
        WirePhase::Day {
            day: 1,
            secs_left: 90.0,
        }
    }

    fn frame(tick: f64) -> Frame {
        Frame {
            tick,
            expedition: 1,
            phase: day(),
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

    fn alive(hp: u32) -> WireLife {
        WireLife::Alive {
            hp,
            max_hp: 100,
            carried: 0,
            stamina_points: 16_000,
            interaction: None,
            build_refusal: None,
            buffs: WireBuffs::NONE,
        }
    }

    fn downed() -> WireLife {
        WireLife::Downed {
            bleed_secs_left: 10.0,
            revive_progress: None,
        }
    }

    fn player(id: u32, life: WireLife) -> PlayerView {
        PlayerView {
            id,
            team: Team::CARAVAN,
            pos: Vec2::new(5.0, 6.0),
            facing: Vec2::new(1.0, 0.0),
            life,
            last_attack: None,
            loadout: WireLoadout {
                held: WireWeaponKind::Sword,
                spare: None,
            },
            prompt: None,
            build_kind: WireStructureKind::Watchtower,
        }
    }

    fn attacking(
        id: u32,
        weapon: WireWeaponKind,
        tick: u64,
        trace_end: Option<Vec2>,
    ) -> PlayerView {
        let mut player = player(id, alive(100));
        player.last_attack = Some(AttackView {
            tick,
            weapon,
            facing: Vec2::new(0.0, 1.0),
            trace_end,
        });
        player
    }

    fn monster(id: u32, kind: WireMonsterKind, hp: u32) -> MonsterView {
        MonsterView {
            id,
            kind,
            effects: WireMonsterEffects::NONE,
            pos: Vec2::new(id as f32, 3.0),
            facing: Vec2::new(1.0, 0.0),
            hp,
        }
    }

    fn tower(id: u32, kind: WireStructureKind, state: WireTowerState) -> WireTower {
        WireTower {
            id,
            tile: WireTile { x: 8, y: 9 },
            kind,
            state,
        }
    }

    fn standing(hp: u32, last_shot: Option<WireShot>) -> WireTowerState {
        WireTowerState::Standing { hp, last_shot }
    }

    fn boss_night(act: WireBossAct) -> WirePhase {
        WirePhase::Night {
            day: 3,
            wave_count: 3,
            step: WireNightStep::Boss(WireBoss {
                max_hp: 3000,
                aim: WireAim::Wagon,
                act,
            }),
        }
    }

    /// `first`를 본 뒤에 `then`을 보고 낸 일입니다.
    fn after(first: &Frame, then: &Frame) -> Vec<Burst> {
        let welcome = welcome();
        let mut watch = FxWatch::default();
        assert!(
            watch.step(first, &welcome).is_empty(),
            "the first frame is only remembered"
        );
        watch.step(then, &welcome)
    }

    fn kinds(bursts: &[Burst]) -> Vec<BurstKind> {
        bursts.iter().map(|burst| burst.kind).collect()
    }

    fn wagon_center() -> Vec2 {
        welcome().world.wagon.to_rect().center()
    }

    #[test]
    fn the_first_frame_and_a_frame_in_a_new_setting_bring_nothing_and_what_came_before_is_forgotten()
     {
        let welcome = welcome();
        let mut watch = FxWatch::default();
        let mut hurt = frame(10.0);
        hurt.monsters = vec![monster(1, WireMonsterKind::Grunt, 60)];
        assert!(watch.step(&hurt, &welcome).is_empty());

        let mut camp = frame(11.0);
        camp.phase = WirePhase::Camp {
            ready: Vec::new(),
            starting_in: None,
            struck: Vec::new(),
        };
        assert!(
            watch.step(&camp, &welcome).is_empty(),
            "the monster that is gone with the old world is not a kill"
        );

        let mut next = frame(12.0);
        next.expedition = 2;
        next.monsters = vec![monster(1, WireMonsterKind::Grunt, 10)];
        assert!(
            watch.step(&next, &welcome).is_empty(),
            "a new expedition starts from nothing"
        );
        let mut later = next.clone();
        later.tick = 13.0;
        later.monsters[0].hp = 5;
        assert_eq!(
            kinds(&watch.step(&later, &welcome)),
            [BurstKind::MonsterHit]
        );
    }

    #[test]
    fn a_scarecrow_that_is_struck_in_the_camp_is_hit_though_it_loses_no_hp() {
        let camp = |tick: f64, struck: Vec<WireStruck>| {
            let mut frame = frame(tick);
            frame.phase = WirePhase::Camp {
                ready: Vec::new(),
                starting_in: None,
                struck,
            };
            frame.monsters = vec![monster(4, WireMonsterKind::Scarecrow, 100)];
            frame
        };
        let hit = |tick| WireStruck {
            monster: 4,
            tick,
            amount: 12,
        };
        let struck = [burst(BurstKind::MonsterHit, 11.0, Spot::Monster(4))];
        assert_eq!(
            after(&camp(10.0, Vec::new()), &camp(11.0, vec![hit(10)])),
            struck
        );
        assert!(
            after(&camp(11.0, vec![hit(10)]), &camp(12.0, vec![hit(10)])).is_empty(),
            "the same hit is not a new one"
        );
        assert_eq!(
            after(&camp(15.0, vec![hit(10)]), &camp(16.0, vec![hit(15)])),
            [burst(BurstKind::MonsterHit, 16.0, Spot::Monster(4))],
            "a later hit on the same scarecrow"
        );
    }

    #[test]
    fn a_swing_of_an_arc_weapon_starts_at_its_tick_with_its_facing_and_reaches_as_far_as_the_arc() {
        let welcome = welcome();
        let mut before = frame(10.0);
        before.players = vec![player(1, alive(100))];
        for weapon in [
            WireWeaponKind::Sword,
            WireWeaponKind::Greatsword,
            WireWeaponKind::Spear,
        ] {
            let mut now = frame(11.5);
            now.players = vec![attacking(1, weapon, 11, None)];

            let bursts = after(&before, &now);

            let Some(WireDelivery::Arc { reach, .. }) = welcome
                .world
                .weapons
                .iter()
                .find(|info| info.kind == weapon)
                .map(|info| info.delivery)
            else {
                panic!("{weapon:?} swings an arc");
            };
            assert_eq!(
                bursts,
                [Burst {
                    kind: BurstKind::Swing {
                        weapon,
                        facing: Vec2::new(0.0, 1.0),
                        reach,
                    },
                    start_tick: 11.0,
                    spot: Spot::Player(1),
                }],
                "{weapon:?}"
            );
        }
    }

    #[test]
    fn the_same_attack_seen_again_brings_nothing_and_an_attack_seen_more_than_four_ticks_late_is_left_out()
     {
        let mut before = frame(10.0);
        before.players = vec![attacking(1, WireWeaponKind::Sword, 9, None)];
        let mut same = frame(10.5);
        same.players = vec![attacking(1, WireWeaponKind::Sword, 9, None)];
        assert!(after(&before, &same).is_empty());

        let mut late = frame(15.5);
        late.players = vec![attacking(1, WireWeaponKind::Sword, 11, None)];
        assert!(after(&before, &late).is_empty(), "4.5 ticks late");

        let mut in_time = frame(15.0);
        in_time.players = vec![attacking(1, WireWeaponKind::Sword, 11, None)];
        assert_eq!(after(&before, &in_time).len(), 1, "4 ticks late");
    }

    #[test]
    fn a_rifle_shot_flashes_at_the_shooter_and_sparks_where_it_ends() {
        let mut before = frame(10.0);
        before.players = vec![player(1, alive(100))];
        let mut rifle = frame(11.0);
        let end = Vec2::new(12.0, 6.0);
        rifle.players = vec![attacking(1, WireWeaponKind::Rifle, 11, Some(end))];

        assert_eq!(
            after(&before, &rifle),
            [
                Burst {
                    kind: BurstKind::MuzzleFlash {
                        facing: Vec2::new(0.0, 1.0)
                    },
                    start_tick: 11.0,
                    spot: Spot::Player(1),
                },
                Burst {
                    kind: BurstKind::BulletImpact {
                        from: Vec2::new(5.0, 6.0)
                    },
                    start_tick: 11.0,
                    spot: Spot::Ground(end),
                },
            ]
        );
    }

    #[test]
    fn a_weapon_that_sends_a_bullet_is_heard_at_the_shooter_from_the_tick_of_the_attack() {
        let mut before = frame(10.0);
        before.players = vec![player(1, alive(100))];
        for weapon in [WireWeaponKind::Bow, WireWeaponKind::Crossbow] {
            let mut now = frame(11.5);
            now.players = vec![attacking(1, weapon, 11, None)];
            assert_eq!(
                after(&before, &now),
                [burst(BurstKind::Shot { weapon }, 11.0, Spot::Player(1))]
            );

            let mut late = frame(15.5);
            late.players = vec![attacking(1, weapon, 11, None)];
            assert!(after(&before, &late).is_empty(), "4.5 ticks late");
        }
    }

    #[test]
    fn a_monster_that_loses_hp_sparks_at_most_once_every_three_ticks() {
        let welcome = welcome();
        let mut watch = FxWatch::default();
        let at = |tick: f64, hp| {
            let mut frame = frame(tick);
            frame.monsters = vec![monster(4, WireMonsterKind::Grunt, hp)];
            frame
        };
        watch.step(&at(10.0, 60), &welcome);

        let hit = watch.step(&at(11.0, 50), &welcome);
        assert_eq!(
            hit,
            [Burst {
                kind: BurstKind::MonsterHit,
                start_tick: 11.0,
                spot: Spot::Monster(4),
            }]
        );
        assert!(
            watch.step(&at(12.0, 40), &welcome).is_empty(),
            "1 tick later"
        );
        assert!(
            watch.step(&at(13.5, 30), &welcome).is_empty(),
            "2.5 ticks later"
        );
        assert_eq!(
            watch.step(&at(14.0, 20), &welcome).len(),
            1,
            "3 ticks later"
        );
        assert!(watch.step(&at(18.0, 20), &welcome).is_empty(), "no hp lost");
    }

    #[test]
    fn a_monster_that_is_gone_leaves_a_poof_where_it_was_and_the_boss_leaves_a_dark_burst() {
        let mut before = frame(10.0);
        before.monsters = vec![
            monster(1, WireMonsterKind::Grunt, 10),
            monster(2, WireMonsterKind::Runner, 10),
            monster(3, WireMonsterKind::Boss, 10),
        ];
        let mut now = frame(11.0);
        now.monsters = vec![monster(2, WireMonsterKind::Runner, 10)];

        assert_eq!(
            after(&before, &now),
            [
                Burst {
                    kind: BurstKind::MonsterDeath,
                    start_tick: 11.0,
                    spot: Spot::Ground(Vec2::new(1.0, 3.0)),
                },
                Burst {
                    kind: BurstKind::BossDeath,
                    start_tick: 11.0,
                    spot: Spot::Ground(Vec2::new(3.0, 3.0)),
                },
            ]
        );
    }

    #[test]
    fn the_boss_and_the_monsters_that_appear_while_it_stays_come_through_a_portal_and_other_newcomers_do_not()
     {
        let mut empty = frame(10.0);
        empty.monsters = vec![monster(1, WireMonsterKind::Grunt, 10)];
        let mut boss_comes = frame(11.0);
        boss_comes.monsters = vec![
            monster(1, WireMonsterKind::Grunt, 10),
            monster(5, WireMonsterKind::Boss, 3000),
        ];
        assert_eq!(
            after(&empty, &boss_comes),
            [Burst {
                kind: BurstKind::BossArrival,
                start_tick: 11.0,
                spot: Spot::Ground(Vec2::new(5.0, 3.0)),
            }]
        );

        let mut called = frame(12.0);
        called.monsters = vec![
            monster(1, WireMonsterKind::Grunt, 10),
            monster(5, WireMonsterKind::Boss, 3000),
            monster(6, WireMonsterKind::Runner, 10),
        ];
        assert_eq!(
            after(&boss_comes, &called),
            [Burst {
                kind: BurstKind::Summon,
                start_tick: 12.0,
                spot: Spot::Ground(Vec2::new(6.0, 3.0)),
            }]
        );

        let mut wave = frame(12.0);
        wave.monsters = vec![
            monster(1, WireMonsterKind::Grunt, 10),
            monster(6, WireMonsterKind::Runner, 10),
        ];
        assert!(
            after(&empty, &wave).is_empty(),
            "a wave without a boss is not summoned"
        );
    }

    #[test]
    fn the_slam_lands_where_it_was_aimed_and_the_dash_and_the_roar_are_marked_where_the_boss_stands()
     {
        let at = |tick: f64, act| {
            let mut frame = frame(tick);
            frame.phase = boss_night(act);
            frame.monsters = vec![monster(5, WireMonsterKind::Boss, 3000)];
            frame
        };
        let center = WirePos { x: 640, y: 1280 };
        let (from, to) = (WirePos { x: 0, y: 0 }, WirePos { x: 640, y: 0 });
        let boss_at = Spot::Ground(Vec2::new(5.0, 3.0));

        let slam = at(
            10.0,
            WireBossAct::Slam {
                center,
                progress: 1.0,
            },
        );
        let landed = after(&slam, &at(11.0, WireBossAct::Walking));
        assert_eq!(
            landed,
            [Burst {
                kind: BurstKind::Slam,
                start_tick: 11.0,
                spot: Spot::Ground(center.to_tiles()),
            }]
        );
        let filling = at(
            11.0,
            WireBossAct::Slam {
                center,
                progress: 0.5,
            },
        );
        assert!(after(&slam, &filling).is_empty(), "still winding up");

        let charge = at(
            10.0,
            WireBossAct::Charge {
                from,
                to,
                progress: 1.0,
            },
        );
        let dash = at(11.0, WireBossAct::Dash { from, to });
        assert_eq!(
            after(&charge, &dash),
            [burst(BurstKind::DashStart, 11.0, boss_at)]
        );
        assert_eq!(
            after(&dash, &at(12.0, WireBossAct::Walking)),
            [burst(BurstKind::DashEnd, 12.0, boss_at)]
        );

        let walking = at(10.0, WireBossAct::Walking);
        let roar = at(11.0, WireBossAct::Roar { progress: 0.0 });
        assert_eq!(
            after(&walking, &roar),
            [burst(BurstKind::Roar, 11.0, boss_at)]
        );
        assert!(
            after(&roar, &at(12.0, WireBossAct::Roar { progress: 0.5 })).is_empty(),
            "one roar"
        );

        let mut gone = frame(11.0);
        gone.phase = boss_night(WireBossAct::Walking);
        assert_eq!(
            kinds(&after(&slam, &gone)),
            [BurstKind::BossDeath],
            "a slam cut short by the death of the boss does not land"
        );
    }

    #[test]
    fn a_player_who_loses_hp_is_hit_one_who_falls_is_down_and_a_fallen_one_who_stands_up_is_healed()
    {
        let at = |tick: f64, life| {
            let mut frame = frame(tick);
            frame.players = vec![player(2, life)];
            frame
        };
        let hit = burst(BurstKind::PlayerHit, 11.0, Spot::Player(2));
        assert_eq!(after(&at(10.0, alive(100)), &at(11.0, alive(80))), [hit]);
        assert_eq!(
            after(&at(10.0, alive(10)), &at(11.0, downed())),
            [burst(BurstKind::PlayerDown, 11.0, Spot::Player(2))]
        );
        assert_eq!(
            after(&at(10.0, downed()), &at(11.0, alive(30))),
            [burst(BurstKind::Revive, 11.0, Spot::Player(2))]
        );
        assert!(
            after(&at(10.0, alive(80)), &at(11.0, alive(100))).is_empty(),
            "healed"
        );
        assert!(after(&at(10.0, downed()), &at(11.0, WireLife::Dead)).is_empty());
    }

    #[test]
    fn a_tower_raises_dust_when_it_is_built_is_struck_at_most_once_every_six_ticks_and_is_wrecked_when_it_goes()
     {
        let welcome = welcome();
        let center = Spot::Ground(Tile::new(8, 9).center());
        let at = |tick: f64, state| {
            let mut frame = frame(tick);
            frame.towers = vec![tower(3, WireStructureKind::Watchtower, state)];
            frame
        };
        let building = WireTowerState::Building { progress: 0.9 };
        assert_eq!(
            after(&at(10.0, building), &at(11.0, standing(250, None))),
            [burst(BurstKind::TowerBuilt, 11.0, center)]
        );

        let mut watch = FxWatch::default();
        watch.step(&at(10.0, standing(250, None)), &welcome);
        assert_eq!(
            watch.step(&at(11.0, standing(240, None)), &welcome),
            [burst(BurstKind::TowerHit, 11.0, center)]
        );
        assert!(
            watch
                .step(&at(16.0, standing(230, None)), &welcome)
                .is_empty()
        );
        assert_eq!(
            watch.step(&at(17.0, standing(220, None)), &welcome).len(),
            1
        );

        assert_eq!(
            after(&at(10.0, standing(10, None)), &frame(11.0)),
            [burst(BurstKind::TowerWreck, 11.0, center)]
        );
        assert!(
            after(&at(10.0, building), &frame(11.0)).is_empty(),
            "a building site that is called off is not wrecked"
        );
    }

    #[test]
    fn a_stun_tower_that_shoots_a_monster_strikes_it_from_its_tile_at_the_tick_of_the_shot() {
        let shot = |tick| Some(WireShot { target: 7, tick });
        let at = |tick: f64, kind, last_shot| {
            let mut frame = frame(tick);
            frame.towers = vec![tower(3, kind, standing(250, last_shot))];
            frame.monsters = vec![monster(7, WireMonsterKind::Grunt, 60)];
            frame
        };
        let stun = WireStructureKind::StunTower;
        assert_eq!(
            after(&at(10.0, stun, shot(8)), &at(11.0, stun, shot(10))),
            [Burst {
                kind: BurstKind::Stun {
                    tower: Tile::new(8, 9).center()
                },
                start_tick: 10.0,
                spot: Spot::Monster(7),
            }]
        );
        assert!(after(&at(10.0, stun, shot(10)), &at(11.0, stun, shot(10))).is_empty());
        let mut target_gone = at(11.0, stun, shot(10));
        target_gone.monsters.clear();
        assert_eq!(
            kinds(&after(&at(10.0, stun, None), &target_gone)),
            [BurstKind::MonsterDeath]
        );
    }

    #[test]
    fn a_watchtower_that_shoots_is_marked_at_its_tile_even_when_the_shot_killed_its_target() {
        let at = |tick: f64, last_shot| {
            let mut frame = frame(tick);
            frame.towers = vec![tower(
                3,
                WireStructureKind::Watchtower,
                standing(250, last_shot),
            )];
            frame
        };
        let shot = |tick| Some(WireShot { target: 7, tick });
        let center = Spot::Ground(Tile::new(8, 9).center());
        assert_eq!(
            after(&at(10.0, shot(8)), &at(11.0, shot(10))),
            [burst(BurstKind::TowerShot, 10.0, center)]
        );
        assert!(after(&at(11.0, shot(10)), &at(12.0, shot(10))).is_empty());
    }

    #[test]
    fn the_wagon_is_struck_at_most_once_every_six_ticks_and_breaks_when_the_expedition_is_lost() {
        let welcome = welcome();
        let wagon = Spot::Ground(wagon_center());
        let at = |tick: f64, hp| {
            let mut frame = frame(tick);
            frame.wagon.hp = hp;
            frame
        };
        let mut watch = FxWatch::default();
        watch.step(&at(10.0, 500), &welcome);
        assert_eq!(
            watch.step(&at(11.0, 490), &welcome),
            [burst(BurstKind::WagonHit, 11.0, wagon)]
        );
        assert!(watch.step(&at(13.0, 480), &welcome).is_empty());
        assert_eq!(watch.step(&at(17.0, 470), &welcome).len(), 1);

        let debrief = |outcome| WirePhase::Debrief {
            outcome,
            secs_left: 10.0,
            confirmed: Vec::new(),
        };
        let mut lost = at(12.0, 0);
        lost.phase = debrief(WireOutcome::Defeat);
        assert_eq!(
            kinds(&after(&at(11.0, 5), &lost)),
            [BurstKind::WagonHit, BurstKind::WagonWreck]
        );
        let mut still_lost = lost.clone();
        still_lost.tick = 13.0;
        assert!(
            after(&lost, &still_lost).is_empty(),
            "only when the result opens"
        );
    }

    #[test]
    fn a_won_expedition_sets_off_six_fireworks_around_the_wagon_one_after_another() {
        let tick_hz = f64::from(welcome().tick_hz);
        let mut won = frame(20.0);
        won.phase = WirePhase::Debrief {
            outcome: WireOutcome::Victory,
            secs_left: 10.0,
            confirmed: Vec::new(),
        };

        let fireworks = after(&frame(19.0), &won);

        assert_eq!(fireworks.len(), 6);
        let mut spots = Vec::new();
        for (index, firework) in fireworks.iter().enumerate() {
            assert_eq!(
                firework.kind,
                BurstKind::Firework {
                    number: index as u32
                }
            );
            let delay_secs = (firework.start_tick - 20.0) / tick_hz;
            assert!(
                (delay_secs - 0.35 * index as f64).abs() < 1e-9,
                "firework {index} goes up {delay_secs}s after the first"
            );
            let Spot::Ground(at) = firework.spot else {
                panic!("a firework goes up from the ground");
            };
            assert!((at.distance(wagon_center()) - FIREWORK_RING_TILES).abs() < 1e-4);
            spots.push(at);
        }
        for (index, spot) in spots.iter().enumerate() {
            for other in &spots[index + 1..] {
                assert!(spot.distance(*other) > 1.0, "{spot:?} and {other:?}");
            }
        }
        assert_eq!(
            fireworks,
            after(&frame(19.0), &won),
            "the same spots every time"
        );
    }

    #[test]
    fn picking_up_a_pile_opening_a_chest_by_day_and_filling_the_stash_each_sparkle() {
        let mut before = frame(10.0);
        before.piles = vec![WirePile {
            id: 1,
            pos: WirePos { x: 256, y: 384 },
            amount: 3,
        }];
        before.chests = vec![WireChest {
            id: 2,
            tile: WireTile { x: 4, y: 7 },
        }];
        before.stash = 10;
        let mut now = frame(11.0);
        now.stash = 13;

        assert_eq!(
            after(&before, &now),
            [
                burst(BurstKind::Pickup, 11.0, Spot::Ground(Vec2::new(2.0, 3.0))),
                burst(
                    BurstKind::ChestOpened,
                    11.0,
                    Spot::Ground(Tile::new(4, 7).center())
                ),
                burst(BurstKind::Deposit, 11.0, Spot::Ground(wagon_center())),
            ]
        );

        let mut night = frame(11.0);
        night.phase = WirePhase::Night {
            day: 1,
            wave_count: 2,
            step: WireNightStep::Waiting {
                next_wave: 1,
                secs_left: 5.0,
            },
        };
        night.stash = 10;
        night.piles = before.piles.clone();
        assert_eq!(
            after(&before, &night),
            [burst(
                BurstKind::Nightfall,
                11.0,
                Spot::Ground(wagon_center())
            )],
            "the chests that go at nightfall were not opened"
        );
        let mut later = night.clone();
        later.tick = 12.0;
        assert!(after(&night, &later).is_empty(), "night falls once");
    }

    #[test]
    fn a_spot_on_a_player_or_a_monster_follows_it_and_is_lost_with_it() {
        let mut now = frame(10.0);
        now.players = vec![player(2, alive(100))];
        now.monsters = vec![
            monster(3, WireMonsterKind::Grunt, 10),
            monster(9, WireMonsterKind::Grunt, 10),
        ];

        assert_eq!(Spot::Player(2).ground(&now), Some(Vec2::new(5.0, 6.0)));
        assert_eq!(Spot::Monster(9).ground(&now), Some(Vec2::new(9.0, 3.0)));
        assert_eq!(Spot::Monster(4).ground(&now), None);
        assert_eq!(Spot::Player(1).ground(&now), None);
        let ground = Vec2::new(1.5, 2.5);
        assert_eq!(Spot::Ground(ground).ground(&now), Some(ground));
    }
}
