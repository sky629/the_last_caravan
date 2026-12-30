//! 이펙트 그림(pixelfx가 그린 스프라이트 애니메이션)을 화면에 놓고 움직입니다.
//!
//! 무슨 일이 언제 어디에서 일어났는지는 Bevy 없이 `caravan_client_core::FxWatch`가 직전의 `Frame`과 지금의 `Frame`을 견줘서 정합니다.
//! 이 파일은 그 일(`Burst`)마다 그릴 그림과 놓는 방식을 한 표(`stage`)에서 정하고, 스프라이트를 만들고, 프레임마다 그림의 칸과 위치를 맞추고, 끝난 것을 지웁니다.
//! 기절한 몬스터의 별과 부활시키는 중인 플레이어의 빛은 그 상태가 이어지는 동안 되풀이하므로, 변화가 아니라 `Frame`의 지금 상태에서 정합니다.
//!
//! 시간은 서버 Tick으로 셉니다. 그래서 재생 시각이 멈추면 이펙트도 멈추고, 같은 방의 클라이언트는 같은 때에 같은 칸을 봅니다.
//! 놓는 방식은 셋입니다(`Pose`). 세워서 놓는 그림은 돌리지 않습니다. 지면에 눕히는 그림(근접 공격)은 지면의 방향으로 돌린 뒤 쿼터뷰로 눕힙니다.
//! 겨누는 그림(기절 포탑의 번개)은 화면에서 쏜 쪽에서 맞은 쪽을 향합니다.

mod sheet;
mod table;

pub use sheet::setup_fx;

use bevy::prelude::*;
use bevy::sprite::Anchor;
use caravan_client_core::{
    Burst, BurstKind, Frame, FxWatch, Setting, Spot, TILE_HEIGHT_PX, TILE_WIDTH_PX,
};
use caravan_protocol::{WireLife, WireWeaponKind};
use caravan_rules::Vec2 as Ground;

use crate::characters::monster_body;
use crate::config;
use crate::convert;
use crate::net::{ClientFlow, CurrentFrame};
use crate::registry::{Registry, RoomEntity};
use crate::view::Scene;
use sheet::FxImages;
use table::Fx;

/// 한꺼번에 재생하는 이펙트의 상한입니다. 넘으면 가장 먼저 시작한 것부터 지웁니다. 되풀이하는 이펙트는 세지 않습니다.
const MAX_PLAYING: usize = 160;
/// 기절한 별의 그림은 키가 이만큼(픽셀)인 캐릭터의 머리 위에 맞춰져 있습니다. 몸통의 높이와의 차이만큼 별을 올리거나 내려서 별이 몬스터의 머리 바로 위에 오게 합니다.
const STARS_DRAWN_OVER_PX: f32 = 38.0;
/// 쿼터뷰가 지면의 세로를 줄이는 비율입니다. 지면을 45도 돌린 뒤 세로를 이만큼 줄이면 쿼터뷰의 투영(`ground_to_screen`)이 됩니다.
const GROUND_SQUASH: f32 = TILE_HEIGHT_PX / TILE_WIDTH_PX;

/// 이펙트를 낼 일을 찾는 상태와 지금 재생 중인 이펙트입니다. 방을 떠나면 `view::clear_world`가 비웁니다.
#[derive(Resource, Default)]
pub struct FxRegistry {
    watch: FxWatch,
    /// 이번 프레임에 찾은 일입니다. 찾은 일이 없는 프레임에서는 비어 있습니다.
    bursts: Vec<Burst>,
    /// 재생 중인 이펙트가 놓인 세계입니다. 바뀌면 재생 중인 것을 모두 지웁니다.
    setting: Option<Setting>,
    playing: Vec<Playing>,
    /// 기절한 몬스터의 별과 부활시키는 중인 플레이어의 빛입니다. 몬스터와 플레이어의 번호로 찾습니다.
    stars: Registry,
    blessings: Registry,
}

impl FxRegistry {
    /// `sync_fx`가 이번 프레임에 찾은 일입니다. 소리(`sound::sync_sound`)도 이 일로 냅니다.
    pub fn bursts(&self) -> &[Burst] {
        &self.bursts
    }
}

/// 이펙트 그림의 뿌리 개체입니다. 위치와 보이는지를 가집니다.
#[derive(Component)]
pub struct FxView;

/// 놓는 방식입니다.
#[derive(Clone, Copy, Debug)]
enum Pose {
    /// 세워서 놓기입니다. 돌리지 않고, 좌우는 처음에 정해서 바꾸지 않습니다.
    Upright { flip_x: bool },
    /// 지면에 눕히기입니다. Bevy의 `Transform` 하나로는 「돌린 뒤 세로만 줄이기」를 할 수 없으므로 둘로 나눕니다.
    /// 뿌리는 위치와 세로의 축소(`GROUND_SQUASH`)를 가지고, 그림을 가진 자식은 처음에 정한 회전과 확대(`picture`)를 가집니다.
    Laid { picture: Transform },
    /// 화면에서 겨누기입니다. 화면 좌표 `from`에서 이펙트의 자리로 가는 방향으로 돌리고, 따라가는 개체가 움직이면 다시 돌립니다.
    Aimed { from: Vec2 },
}

/// 재생할 이펙트 하나입니다. 어떤 그림을 언제부터 어디에 어떻게 놓는지입니다.
#[derive(Clone, Copy, Debug)]
struct Effect {
    fx: Fx,
    start_tick: f64,
    spot: Spot,
    /// 따라가는 개체가 마지막으로 있던 지면 위치입니다. 그 개체가 사라지면 이 자리에 남아서 끝까지 재생합니다.
    at: Ground,
    /// 지면에서 띄우는 높이(픽셀)입니다.
    lift: f32,
    pose: Pose,
}

/// 재생 중인 이펙트와 그 개체입니다. 그림은 지면에 눕힌 이펙트에서만 뿌리의 자식에 있고, 다른 이펙트에서는 뿌리에 있습니다.
struct Playing {
    effect: Effect,
    root: Entity,
    picture: Entity,
}

/// 이펙트 하나가 이번 프레임에 보이는 모습입니다.
struct Shown {
    transform: Transform,
    visibility: Visibility,
    rect: Rect,
    flip_x: bool,
    flip_y: bool,
    anchor: Anchor,
}

/// 근접 무기의 그림입니다. 그림에서 기준점부터 끝까지가 `length_px` 픽셀이고, 이 길이가 지면에서 무기의 사거리가 되게 그림을 키웁니다.
/// `turn_deg`는 그림을 공격의 방향에서 더 돌리는 각도(도, 반시계 방향이 양수)입니다.
struct Slash {
    fx: Fx,
    length_px: f32,
    turn_deg: f32,
}

/// 무기의 근접 공격 그림입니다. 근접 공격의 그림이 없는 무기이면 없습니다. `match`가 모든 무기를 다루므로, 무기를 추가하면 여기서 컴파일 오류가 납니다.
fn slash(weapon: WireWeaponKind) -> Option<Slash> {
    let (fx, length_px, turn_deg) = match weapon {
        WireWeaponKind::Sword => (Fx::SwordSlash, 40.0, -20.0),
        WireWeaponKind::Greatsword => (Fx::GreatSlash, 50.0, -20.0),
        WireWeaponKind::Spear => (Fx::Thrust, 75.0, 0.0),
        WireWeaponKind::Bow | WireWeaponKind::Crossbow | WireWeaponKind::Rifle => return None,
    };
    Some(Slash {
        fx,
        length_px,
        turn_deg,
    })
}

/// 일 하나를 그릴 그림과 놓는 방식의 표입니다. README의 「이펙트 그림」의 표가 이 표입니다.
/// 따라갈 개체가 이미 없거나 그릴 그림이 없으면(소리만 있는 일) 없습니다. `match`가 모든 일을 다루므로, 일을 추가하면 여기서 컴파일 오류가 납니다.
fn stage(burst: &Burst, frame: &Frame, scene: &Scene) -> Option<Effect> {
    let at = burst.spot.ground(frame)?;
    let odd = match burst.spot {
        Spot::Player(id) | Spot::Monster(id) => id % 2 == 1,
        Spot::Ground(_) => false,
    };
    let half_body = match burst.spot {
        Spot::Monster(id) => frame
            .monster(id)
            .map_or(0.0, |monster| monster_body(monster.kind).y * 0.5),
        Spot::Ground(_) | Spot::Player(_) => 0.0,
    };
    let upright = |fx, lift, flip_x| (fx, lift, Pose::Upright { flip_x });
    let (fx, lift, pose) = match burst.kind {
        BurstKind::Swing {
            weapon,
            facing,
            reach,
        } => {
            let slash = slash(weapon)?;
            let picture = laid(&slash, facing, scene.player.radius + reach);
            (slash.fx, config::CHEST_LEVEL_PX, Pose::Laid { picture })
        }
        BurstKind::MuzzleFlash { facing } => {
            upright(Fx::MuzzleFlash, 0.0, convert::screen_pos(facing).x < 0.0)
        }
        BurstKind::BulletImpact { from } => upright(
            Fx::BulletImpact,
            0.0,
            convert::screen_pos(at).x < convert::screen_pos(from).x,
        ),
        BurstKind::MonsterHit => upright(Fx::HitSpark, half_body, odd),
        BurstKind::MonsterDeath => upright(Fx::Poof, 0.0, false),
        BurstKind::BossDeath => upright(Fx::DarkBurst, 0.0, false),
        BurstKind::BossArrival | BurstKind::Summon => upright(Fx::Portal, 0.0, false),
        BurstKind::Slam => upright(Fx::GroundSlam, 0.0, false),
        BurstKind::DashStart | BurstKind::DashEnd | BurstKind::TowerBuilt => {
            upright(Fx::DustRing, 0.0, false)
        }
        BurstKind::Roar => upright(Fx::Shockwave, 0.0, false),
        BurstKind::PlayerHit | BurstKind::PlayerDown => {
            upright(Fx::BloodSpark, config::CHEST_LEVEL_PX, odd)
        }
        BurstKind::Revive => upright(Fx::HealRing, 0.0, false),
        BurstKind::TowerHit => upright(Fx::BluntHit, config::TOWER_HEIGHT * 0.4, false),
        BurstKind::TowerWreck | BurstKind::WagonWreck => upright(Fx::Wreck, 0.0, false),
        BurstKind::Stun { tower } => {
            let from = convert::screen_pos(tower) + Vec2::new(0.0, config::TOWER_HEIGHT);
            (Fx::Zap, half_body, Pose::Aimed { from })
        }
        BurstKind::WagonHit => upright(Fx::BluntHit, config::WAGON_HEIGHT * 0.5, false),
        BurstKind::Firework { number } => upright(Fx::Firework, 0.0, number % 2 == 1),
        BurstKind::Pickup | BurstKind::ChestOpened | BurstKind::Deposit => {
            upright(Fx::CollectBurst, 0.0, false)
        }
        BurstKind::Shot { .. } | BurstKind::TowerShot | BurstKind::Nightfall => return None,
    };
    Some(Effect {
        fx,
        start_tick: burst.start_tick,
        spot: burst.spot,
        at,
        lift,
        pose,
    })
}

/// 지면에 눕힌 그림의 자식이 가지는 회전과 확대입니다. 뿌리가 세로를 `GROUND_SQUASH`만큼 줄이므로, 줄이기 전의 화면(지면을 45도 돌리고 키운 모습)에서 정합니다.
/// 그림의 +x는 지면에서 공격의 방향을 `turn_deg`만큼 더 돌린 쪽으로 가고, 그림의 +y는 그 왼쪽(반시계 방향)으로 갑니다.
/// 확대율은 그림의 `length_px`가 지면의 `range`(타일)가 되는 값이므로, 어느 방향으로 공격해도 그림의 끝이 실제로 닿는 거리에 옵니다.
fn laid(slash: &Slash, facing: Ground, range: f32) -> Transform {
    let (sin, cos) = slash.turn_deg.to_radians().sin_cos();
    let turned = Ground::new(
        facing.x * cos - facing.y * sin,
        facing.x * sin + facing.y * cos,
    );
    let on_screen = convert::screen_pos(turned);
    let unsquashed = Vec2::new(on_screen.x, on_screen.y / GROUND_SQUASH);
    Transform::from_rotation(Quat::from_rotation_z(unsquashed.to_angle()))
        .with_scale(Vec3::splat(unsquashed.length() * range / slash.length_px))
}

impl Effect {
    /// 상태가 이어지는 동안 되풀이하는 이펙트입니다. 칸은 재생 시각에서 구하고, `spot`의 개체를 따라갑니다.
    fn looping(fx: Fx, spot: Spot, at: Ground, lift: f32) -> Effect {
        Effect {
            fx,
            start_tick: 0.0,
            spot,
            at,
            lift,
            pose: Pose::Upright { flip_x: false },
        }
    }

    /// 이번 프레임의 모습입니다. 따라가는 개체가 `frame`에 있으면 그 자리로 옮기고, 아직 시작하지 않았으면 숨깁니다. 끝났으면 없습니다.
    fn shown(&mut self, frame: &Frame, tick_hz: f64) -> Option<Shown> {
        if let Some(at) = self.spot.ground(frame) {
            self.at = at;
        }
        let spec = self.fx.spec();
        let secs = (frame.tick - self.start_tick) / tick_hz;
        let (cell, visibility) = if secs < 0.0 {
            (0, Visibility::Hidden)
        } else {
            (spec.frame_at(secs)?, Visibility::Inherited)
        };
        let foot = convert::placement(self.at);
        let translation = Vec3::new(
            foot.x,
            (foot.y + self.lift).round(),
            foot.z + config::FX_Z_LIFT,
        );
        let (rotation, scale, flip_x, flip_y) = match self.pose {
            Pose::Upright { flip_x } => (Quat::IDENTITY, Vec3::ONE, flip_x, false),
            Pose::Laid { .. } => (
                Quat::IDENTITY,
                Vec3::new(1.0, GROUND_SQUASH, 1.0),
                false,
                false,
            ),
            // 왼쪽을 향하면 위아래를 뒤집어서 그림의 위쪽이 화면의 위쪽에 남게 합니다.
            Pose::Aimed { from } => {
                let angle = (translation.truncate() - from).to_angle();
                (
                    Quat::from_rotation_z(angle),
                    Vec3::ONE,
                    false,
                    angle.cos() < 0.0,
                )
            }
        };
        Some(Shown {
            transform: Transform {
                translation,
                rotation,
                scale,
            },
            visibility,
            rect: spec.rect(cell),
            flip_x,
            flip_y,
            anchor: spec.anchor(flip_x, flip_y),
        })
    }
}

/// 이펙트의 개체를 만듭니다. 뿌리와 그림을 가진 개체를 돌려줍니다. 방을 떠나면 지워지도록 뿌리에 `RoomEntity`를 붙입니다.
fn spawn(
    commands: &mut Commands,
    images: &FxImages,
    effect: &Effect,
    shown: &Shown,
) -> (Entity, Entity) {
    let sprite = Sprite {
        image: images.of(effect.fx).clone(),
        rect: Some(shown.rect),
        flip_x: shown.flip_x,
        flip_y: shown.flip_y,
        ..default()
    };
    let root = (shown.transform, shown.visibility, FxView, RoomEntity);
    match effect.pose {
        Pose::Laid { picture } => {
            let child = commands.spawn((sprite, shown.anchor, picture)).id();
            let root = commands.spawn(root).add_child(child).id();
            (root, child)
        }
        Pose::Upright { .. } | Pose::Aimed { .. } => {
            let root = commands.spawn((root, sprite, shown.anchor)).id();
            (root, root)
        }
    }
}

/// 이미 있는 이펙트의 개체를 이번 프레임의 모습에 맞춥니다. 값이 같으면 바꾸지 않습니다.
fn update(
    shown: &Shown,
    (root, picture): (Entity, Entity),
    roots: &mut Query<(&mut Transform, &mut Visibility), With<FxView>>,
    sprites: &mut Query<(&mut Sprite, &mut Anchor)>,
) {
    if let Ok((mut transform, mut visibility)) = roots.get_mut(root) {
        transform.set_if_neq(shown.transform);
        visibility.set_if_neq(shown.visibility);
    }
    if let Ok((mut sprite, mut anchor)) = sprites.get_mut(picture) {
        if sprite.rect != Some(shown.rect) {
            sprite.rect = Some(shown.rect);
        }
        if sprite.flip_x != shown.flip_x {
            sprite.flip_x = shown.flip_x;
        }
        if sprite.flip_y != shown.flip_y {
            sprite.flip_y = shown.flip_y;
        }
        anchor.set_if_neq(shown.anchor);
    }
}

/// 번호로 찾는 되풀이 이펙트 하나를 이번 프레임에 맞춥니다. 처음 보는 번호이면 만듭니다.
fn keep_looping(
    registry: &mut Registry,
    id: u32,
    mut effect: Effect,
    (frame, tick_hz): (&Frame, f64),
    (commands, images): (&mut Commands, &FxImages),
    roots: &mut Query<(&mut Transform, &mut Visibility), With<FxView>>,
    sprites: &mut Query<(&mut Sprite, &mut Anchor)>,
) {
    let Some(shown) = effect.shown(frame, tick_hz) else {
        return;
    };
    match registry.find(id) {
        Some(entity) => update(&shown, (entity, entity), roots, sprites),
        None => {
            let (root, _) = spawn(commands, images, &effect, &shown);
            registry.insert(commands, id, root);
        }
    }
}

/// 이번 프레임에 새로 일어난 일의 이펙트를 만들고, 재생 중인 이펙트의 칸과 위치를 맞추고, 끝난 것을 지웁니다.
/// 기절한 몬스터의 별과 부활시키는 중인 플레이어의 빛은 지금의 상태에 맞춰 만들고 지웁니다.
pub fn sync_fx(
    flow: Res<ClientFlow>,
    frame: Res<CurrentFrame>,
    scene: Res<Scene>,
    images: Res<FxImages>,
    mut registry: ResMut<FxRegistry>,
    mut commands: Commands,
    mut roots: Query<(&mut Transform, &mut Visibility), With<FxView>>,
    mut sprites: Query<(&mut Sprite, &mut Anchor)>,
) {
    let registry = &mut *registry;
    registry.bursts.clear();
    let (Some(frame), Some(joined)) = (&frame.0, flow.joined()) else {
        return;
    };
    let tick_hz = f64::from(joined.welcome.tick_hz);
    if registry.setting.replace(frame.setting()) != Some(frame.setting()) {
        for gone in registry.playing.drain(..) {
            commands.entity(gone.root).despawn();
        }
    }

    registry
        .playing
        .retain_mut(|playing| match playing.effect.shown(frame, tick_hz) {
            Some(shown) => {
                update(
                    &shown,
                    (playing.root, playing.picture),
                    &mut roots,
                    &mut sprites,
                );
                true
            }
            None => {
                commands.entity(playing.root).despawn();
                false
            }
        });
    registry.bursts = registry.watch.step(frame, &joined.welcome);
    for burst in &registry.bursts {
        let Some(mut effect) = stage(burst, frame, &scene) else {
            continue;
        };
        let Some(shown) = effect.shown(frame, tick_hz) else {
            continue;
        };
        let (root, picture) = spawn(&mut commands, &images, &effect, &shown);
        registry.playing.push(Playing {
            effect,
            root,
            picture,
        });
        if registry.playing.len() > MAX_PLAYING {
            let earliest = registry
                .playing
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| a.effect.start_tick.total_cmp(&b.effect.start_tick))
                .map(|(index, _)| index);
            if let Some(index) = earliest {
                commands
                    .entity(registry.playing.swap_remove(index).root)
                    .despawn();
            }
        }
    }

    let now = (frame, tick_hz);
    registry.stars.begin_frame();
    for monster in frame
        .monsters
        .iter()
        .filter(|monster| monster.effects.stunned)
    {
        let lift = monster_body(monster.kind).y - STARS_DRAWN_OVER_PX;
        let stars = Effect::looping(Fx::StunStars, Spot::Monster(monster.id), monster.pos, lift);
        keep_looping(
            &mut registry.stars,
            monster.id,
            stars,
            now,
            (&mut commands, &images),
            &mut roots,
            &mut sprites,
        );
    }
    registry.stars.despawn_unseen(&mut commands);
    registry.blessings.begin_frame();
    for player in &frame.players {
        if let WireLife::Downed {
            revive_progress: Some(_),
            ..
        } = player.life
        {
            let light = Effect::looping(Fx::Blessing, Spot::Player(player.id), player.pos, 0.0);
            keep_looping(
                &mut registry.blessings,
                player.id,
                light,
                now,
                (&mut commands, &images),
                &mut roots,
                &mut sprites,
            );
        }
    }
    registry.blessings.despawn_unseen(&mut commands);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{alive_player, empty_frame, joined_flow};
    use crate::view;
    use bevy::transform::TransformPlugin;
    use caravan_client_core::{AttackView, MonsterView, PlayerView};
    use caravan_protocol::{
        WireAim, WireBoss, WireBossAct, WireChest, WireDelivery, WireMonsterEffects,
        WireMonsterKind, WireNightStep, WireOutcome, WirePhase, WirePile, WirePos, WireShot,
        WireStructureKind, WireTile, WireTower, WireTowerState,
    };

    /// 방의 세계를 만들고 지우는 시스템과 이펙트의 시스템을 `main.rs`와 같은 순서와 실행 조건으로 놓은 앱입니다. 자식의 화면 위치를 보려고 `TransformPlugin`을 더합니다.
    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), TransformPlugin))
            .init_asset::<Mesh>()
            .init_asset::<ColorMaterial>()
            .init_asset::<Image>()
            .insert_resource(joined_flow())
            .init_resource::<CurrentFrame>()
            .init_resource::<FxRegistry>()
            .add_systems(
                Startup,
                (
                    crate::palette::setup_palette,
                    crate::art::setup_art,
                    setup_fx,
                ),
            )
            .add_systems(
                Update,
                (
                    view::clear_world
                        .run_if(not(crate::start::in_room).and_then(resource_exists::<Scene>)),
                    view::spawn_world
                        .run_if(crate::start::in_room.and_then(not(resource_exists::<Scene>))),
                    sync_fx.run_if(resource_exists::<Scene>),
                )
                    .chain(),
            );
        app
    }

    fn tick_hz() -> f64 {
        f64::from(joined_flow().joined().unwrap().welcome.tick_hz)
    }

    fn day() -> WirePhase {
        WirePhase::Day {
            day: 1,
            secs_left: 90.0,
        }
    }

    fn at_tick(tick: f64) -> Frame {
        let mut frame = empty_frame(day());
        frame.tick = tick;
        frame
    }

    fn show(app: &mut App, frame: &Frame) {
        app.world_mut().resource_mut::<CurrentFrame>().0 = Some(frame.clone());
        app.update();
    }

    fn monster(id: u32, kind: WireMonsterKind, hp: u32, x: f32, y: f32) -> MonsterView {
        MonsterView {
            id,
            kind,
            effects: WireMonsterEffects::NONE,
            pos: Ground::new(x, y),
            facing: Ground::new(1.0, 0.0),
            hp,
        }
    }

    fn player_at(id: u32, x: f32, y: f32) -> PlayerView {
        let mut player = alive_player(id);
        player.pos = Ground::new(x, y);
        player
    }

    fn attack(
        mut player: PlayerView,
        weapon: WireWeaponKind,
        tick: u64,
        facing: Ground,
        trace_end: Option<Ground>,
    ) -> PlayerView {
        player.last_attack = Some(AttackView {
            tick,
            weapon,
            facing,
            trace_end,
        });
        player
    }

    /// 화면에 있는 이펙트 그림과 그 개체입니다. 그림의 종류는 스프라이트가 쓰는 이미지로 알아냅니다.
    fn pictures(app: &mut App) -> Vec<(Fx, Entity)> {
        let images = app.world().resource::<FxImages>();
        let handles: Vec<(Fx, Handle<Image>)> = Fx::ALL
            .into_iter()
            .map(|fx| (fx, images.of(fx).clone()))
            .collect();
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &Sprite)>();
        query
            .iter(world)
            .filter_map(|(entity, sprite)| {
                handles
                    .iter()
                    .find(|(_, handle)| *handle == sprite.image)
                    .map(|(fx, _)| (*fx, entity))
            })
            .collect()
    }

    fn of(app: &mut App, fx: Fx) -> Vec<Entity> {
        pictures(app)
            .into_iter()
            .filter(|(shown, _)| *shown == fx)
            .map(|(_, entity)| entity)
            .collect()
    }

    fn sprite(app: &App, entity: Entity) -> &Sprite {
        app.world().get::<Sprite>(entity).unwrap()
    }

    fn translation(app: &App, entity: Entity) -> Vec3 {
        app.world().get::<Transform>(entity).unwrap().translation
    }

    fn visible(app: &App, entity: Entity) -> bool {
        app.world().get::<Visibility>(entity) != Some(&Visibility::Hidden)
    }

    /// 지면 위치 `at`에서 `lift` 픽셀 띄운 이펙트의 위치(정수 픽셀)입니다.
    fn lifted(at: Ground, lift: f32) -> Vec2 {
        let foot = convert::placement(at);
        Vec2::new(foot.x, (foot.y + lift).round())
    }

    fn reach_of(weapon: WireWeaponKind) -> f32 {
        let flow = joined_flow();
        let world = &flow.joined().unwrap().welcome.world;
        let delivery = world
            .weapons
            .iter()
            .find(|info| info.kind == weapon)
            .unwrap()
            .delivery;
        let WireDelivery::Arc { reach, .. } = delivery else {
            panic!("{weapon:?} swings an arc");
        };
        world.player_radius + reach
    }

    #[test]
    fn a_monster_that_loses_hp_sparks_over_its_body_follows_it_and_the_spark_is_gone_after_its_last_frame()
     {
        let mut app = app();
        let spec = Fx::HitSpark.spec();
        let at = |tick, hp, x| {
            let mut frame = at_tick(tick);
            frame.monsters = vec![monster(3, WireMonsterKind::Grunt, hp, x, 8.0)];
            frame
        };
        show(&mut app, &at(10.0, 60, 10.0));
        assert!(pictures(&mut app).is_empty());

        show(&mut app, &at(11.0, 50, 10.0));
        let sparks = of(&mut app, Fx::HitSpark);
        assert_eq!(pictures(&mut app).len(), 1);
        assert_eq!(sparks.len(), 1);
        let spark = sparks[0];
        let half_body = config::MONSTER_BODY.y * 0.5;
        assert_eq!(
            translation(&app, spark).truncate(),
            lifted(Ground::new(10.0, 8.0), half_body)
        );
        assert_eq!(sprite(&app, spark).rect, Some(spec.rect(0)));
        assert!(sprite(&app, spark).flip_x, "monster 3 has an odd number");
        assert!(visible(&app, spark));

        let one_and_a_half_frames = 1.5 / f64::from(spec.fps) * tick_hz();
        show(&mut app, &at(11.0 + one_and_a_half_frames, 50, 10.5));
        assert_eq!(sprite(&app, spark).rect, Some(spec.rect(1)));
        assert_eq!(
            translation(&app, spark).truncate(),
            lifted(Ground::new(10.5, 8.0), half_body),
            "the spark follows the monster"
        );
        show(&mut app, &at(11.0 + one_and_a_half_frames, 50, 10.5));
        assert_eq!(
            sprite(&app, spark).rect,
            Some(spec.rect(1)),
            "the playback stands still and so does the spark"
        );

        let whole = f64::from(spec.frames) / f64::from(spec.fps) * tick_hz();
        show(&mut app, &at(11.0 + whole - 0.1, 50, 10.5));
        assert_eq!(of(&mut app, Fx::HitSpark), [spark]);
        show(&mut app, &at(11.0 + whole + 0.01, 50, 10.5));
        assert!(of(&mut app, Fx::HitSpark).is_empty(), "the spark has ended");
        assert!(app.world().get_entity(spark).is_err());
    }

    #[test]
    fn a_swing_lies_on_the_ground_and_its_tip_reaches_as_far_as_the_weapon_in_every_direction() {
        let mut app = app();
        let diagonal = std::f32::consts::FRAC_1_SQRT_2;
        let facings = [
            Ground::new(1.0, 0.0),
            Ground::new(0.0, 1.0),
            Ground::new(-1.0, 0.0),
            Ground::new(0.0, -1.0),
            Ground::new(diagonal, -diagonal),
        ];
        let weapons = [
            WireWeaponKind::Sword,
            WireWeaponKind::Greatsword,
            WireWeaponKind::Spear,
        ];
        let mut swings = Vec::new();
        for (w, weapon) in weapons.into_iter().enumerate() {
            for (f, facing) in facings.into_iter().enumerate() {
                let id = (w * facings.len() + f) as u32 + 1;
                swings.push((id, weapon, facing, Ground::new(4.0 * id as f32, 30.0)));
            }
        }
        let mut before = at_tick(10.0);
        before.players = swings
            .iter()
            .map(|(id, _, _, at)| player_at(*id, at.x, at.y))
            .collect();
        show(&mut app, &before);
        let mut now = at_tick(11.0);
        now.players = swings
            .iter()
            .map(|(id, weapon, facing, at)| {
                attack(player_at(*id, at.x, at.y), *weapon, 11, *facing, None)
            })
            .collect();
        show(&mut app, &now);

        for (id, weapon, facing, at) in swings {
            let slash = slash(weapon).unwrap();
            let picture = of(&mut app, slash.fx)
                .into_iter()
                .map(|entity| *app.world().get::<GlobalTransform>(entity).unwrap())
                .find(|global| {
                    global
                        .translation()
                        .truncate()
                        .abs_diff_eq(lifted(at, config::CHEST_LEVEL_PX), 1e-3)
                })
                .unwrap_or_else(|| panic!("player {id} swings at chest height"));
            let range = reach_of(weapon);
            let turn = (-slash.turn_deg).to_radians();
            let tip = Vec2::from_angle(turn) * slash.length_px;
            let chest_on_screen = |ground: Ground| {
                convert::screen_pos(ground) + Vec2::new(0.0, config::CHEST_LEVEL_PX)
            };
            let expected_tip = chest_on_screen(at + facing * range);
            let shown_tip = picture.transform_point(tip.extend(0.0)).truncate();
            assert!(
                shown_tip.distance(expected_tip) < 1.0,
                "{weapon:?} facing {facing:?}: the tip is at {shown_tip}, the reach ends at {expected_tip}"
            );
            let left = Ground::new(-facing.y, facing.x);
            let expected_left = chest_on_screen(at + left * range);
            let shown_left = picture.transform_point(tip.perp().extend(0.0)).truncate();
            assert!(
                shown_left.distance(expected_left) < 1.0,
                "{weapon:?} facing {facing:?}: the top of the picture lies on the left of the swing"
            );
        }
    }

    #[test]
    fn a_rifle_shot_flashes_at_the_shooter_and_sparks_where_it_ends_mirrored_when_it_flies_to_the_left()
     {
        let mut app = app();
        let (left_end, right_end) = (Ground::new(6.0, 10.0), Ground::new(30.0, 10.0));
        let mut before = at_tick(10.0);
        before.players = vec![player_at(1, 10.0, 10.0), player_at(2, 20.0, 10.0)];
        show(&mut app, &before);
        let mut now = at_tick(11.0);
        now.players = vec![
            attack(
                player_at(1, 10.0, 10.0),
                WireWeaponKind::Rifle,
                11,
                Ground::new(-1.0, 0.0),
                Some(left_end),
            ),
            attack(
                player_at(2, 20.0, 10.0),
                WireWeaponKind::Rifle,
                11,
                Ground::new(1.0, 0.0),
                Some(right_end),
            ),
        ];
        show(&mut app, &now);

        for (fx, left_spot, right_spot) in [
            (
                Fx::MuzzleFlash,
                Ground::new(10.0, 10.0),
                Ground::new(20.0, 10.0),
            ),
            (Fx::BulletImpact, left_end, right_end),
        ] {
            let shown = of(&mut app, fx);
            assert_eq!(shown.len(), 2, "{fx:?}");
            for (spot, flipped) in [(left_spot, true), (right_spot, false)] {
                let entity = *shown
                    .iter()
                    .find(|entity| translation(&app, **entity).truncate() == lifted(spot, 0.0))
                    .unwrap_or_else(|| panic!("{fx:?} at {spot:?}"));
                assert_eq!(sprite(&app, entity).flip_x, flipped, "{fx:?} at {spot:?}");
                assert_eq!(
                    *app.world().get::<Anchor>(entity).unwrap(),
                    fx.spec().anchor(flipped, false),
                    "{fx:?} at {spot:?} keeps its pivot on the spot"
                );
            }
        }
    }

    #[test]
    fn the_zap_of_a_stun_tower_points_from_the_top_of_the_tower_to_the_monster_and_its_top_stays_up()
     {
        let mut app = app();
        let tower = |id, x| WireTower {
            id,
            tile: WireTile { x, y: 10 },
            kind: WireStructureKind::StunTower,
            state: WireTowerState::Standing {
                hp: 250,
                last_shot: None,
            },
        };
        let (right, left) = (
            monster(5, WireMonsterKind::Sapper, 60, 14.0, 8.0),
            monster(6, WireMonsterKind::Grunt, 60, 30.0, 36.0),
        );
        let mut before = at_tick(10.0);
        before.towers = vec![tower(1, 10), tower(2, 30)];
        before.monsters = vec![right, left];
        show(&mut app, &before);
        let mut now = before.clone();
        now.tick = 11.0;
        for (tower, target) in now.towers.iter_mut().zip([5, 6]) {
            tower.state = WireTowerState::Standing {
                hp: 250,
                last_shot: Some(WireShot { target, tick: 11 }),
            };
        }
        show(&mut app, &now);

        let zaps = of(&mut app, Fx::Zap);
        assert_eq!(zaps.len(), 2);
        for (tile_x, target) in [(10, right), (30, left)] {
            let top = convert::screen_pos(caravan_rules::Tile::new(tile_x, 10).center())
                + Vec2::new(0.0, config::TOWER_HEIGHT);
            let hit = lifted(target.pos, monster_body(target.kind).y * 0.5);
            let zap = *zaps
                .iter()
                .find(|zap| translation(&app, **zap).truncate() == hit)
                .unwrap_or_else(|| panic!("a zap on monster {}", target.id));
            let rotation = app.world().get::<Transform>(zap).unwrap().rotation;
            let pointing = (rotation * Vec3::X).truncate();
            assert!(
                pointing.distance((hit - top).normalize()) < 1e-4,
                "monster {}: {pointing}",
                target.id
            );
            let flip_y = sprite(&app, zap).flip_y;
            let up = (rotation * if flip_y { Vec3::NEG_Y } else { Vec3::Y }).truncate();
            assert!(
                up.y > 0.0,
                "monster {}: the top of the picture is {up}",
                target.id
            );
            assert_eq!(flip_y, hit.x < top.x, "monster {}", target.id);
        }
    }

    #[test]
    fn the_effects_that_play_go_when_the_world_is_set_again_and_when_the_room_is_left() {
        let mut app = app();
        let hurt = |tick, expedition, hp| {
            let mut frame = at_tick(tick);
            frame.expedition = expedition;
            frame.monsters = vec![monster(3, WireMonsterKind::Grunt, hp, 10.0, 8.0)];
            frame
        };
        show(&mut app, &hurt(10.0, 1, 60));
        show(&mut app, &hurt(11.0, 1, 50));
        assert_eq!(pictures(&mut app).len(), 1);

        show(&mut app, &hurt(12.0, 2, 50));
        assert!(pictures(&mut app).is_empty(), "a new expedition");

        show(&mut app, &hurt(13.0, 2, 40));
        assert_eq!(pictures(&mut app).len(), 1);
        app.world_mut().resource_mut::<ClientFlow>().0.leave();
        show(&mut app, &hurt(14.0, 2, 30));
        assert!(pictures(&mut app).is_empty(), "the room is left");
    }

    #[test]
    fn at_most_160_effects_play_at_once_and_the_one_that_started_first_goes_first() {
        let mut app = app();
        let crowd = |tick, hp_a, hp_b| {
            let mut frame = at_tick(tick);
            frame.monsters = (1..=200)
                .map(|id| {
                    let hp = if id <= 100 { hp_a } else { hp_b };
                    monster(id, WireMonsterKind::Grunt, hp, id as f32 * 0.5, 5.0)
                })
                .collect();
            frame
        };
        show(&mut app, &crowd(10.0, 60, 60));
        show(&mut app, &crowd(11.0, 50, 60));
        assert_eq!(of(&mut app, Fx::HitSpark).len(), 100);
        show(&mut app, &crowd(12.0, 50, 50));

        let sparks = of(&mut app, Fx::HitSpark);
        assert_eq!(sparks.len(), 160);
        let half_body = config::MONSTER_BODY.y * 0.5;
        let later = (101..=200)
            .map(|id| lifted(Ground::new(id as f32 * 0.5, 5.0), half_body))
            .filter(|spot| {
                sparks
                    .iter()
                    .any(|spark| translation(&app, *spark).truncate() == *spot)
            })
            .count();
        assert_eq!(later, 100, "the sparks that started later all stay");
    }

    #[test]
    fn a_stunned_monster_wears_stars_over_its_head_while_the_stun_lasts() {
        let mut app = app();
        let at = |tick, stunned, x| {
            let mut boss = monster(9, WireMonsterKind::Boss, 3000, x, 6.0);
            boss.effects.stunned = stunned;
            let mut grunt = monster(4, WireMonsterKind::Grunt, 60, 20.0, 6.0);
            grunt.effects.stunned = true;
            let mut frame = at_tick(tick);
            frame.monsters = vec![grunt, boss];
            frame
        };
        show(&mut app, &at(10.0, true, 6.0));

        let stars = of(&mut app, Fx::StunStars);
        assert_eq!(stars.len(), 2, "on the first frame too");
        let over_head = |kind, at| lifted(at, monster_body(kind).y - STARS_DRAWN_OVER_PX);
        let on_boss = *stars
            .iter()
            .find(|star| {
                translation(&app, **star).truncate()
                    == over_head(WireMonsterKind::Boss, Ground::new(6.0, 6.0))
            })
            .unwrap();
        assert!(stars.iter().any(|star| {
            translation(&app, *star).truncate()
                == over_head(WireMonsterKind::Grunt, Ground::new(20.0, 6.0))
        }));
        let spec = Fx::StunStars.spec();
        assert_eq!(
            sprite(&app, on_boss).rect,
            Some(spec.rect(spec.frame_at(10.0 / tick_hz()).unwrap()))
        );

        show(&mut app, &at(11.0, true, 7.0));
        assert_eq!(
            translation(&app, on_boss).truncate(),
            over_head(WireMonsterKind::Boss, Ground::new(7.0, 6.0)),
            "the stars follow the boss"
        );
        show(&mut app, &at(12.0, false, 7.0));
        assert_eq!(
            of(&mut app, Fx::StunStars).len(),
            1,
            "the boss is free again"
        );
    }

    #[test]
    fn a_downed_player_being_revived_glows_until_nobody_revives_him() {
        let mut app = app();
        let downed = |tick, revive_progress| {
            let mut player = player_at(2, 12.0, 9.0);
            player.life = WireLife::Downed {
                bleed_secs_left: 20.0,
                revive_progress,
            };
            let mut frame = at_tick(tick);
            frame.players = vec![player];
            frame
        };
        show(&mut app, &downed(10.0, None));
        assert!(of(&mut app, Fx::Blessing).is_empty());
        show(&mut app, &downed(11.0, Some(0.3)));
        let light = of(&mut app, Fx::Blessing);
        assert_eq!(light.len(), 1);
        assert_eq!(
            translation(&app, light[0]).truncate(),
            lifted(Ground::new(12.0, 9.0), 0.0)
        );
        show(&mut app, &downed(12.0, None));
        assert!(of(&mut app, Fx::Blessing).is_empty());
    }

    #[test]
    fn the_fireworks_of_a_won_expedition_go_up_one_after_another() {
        let mut app = app();
        show(&mut app, &at_tick(19.0));
        let mut won = at_tick(20.0);
        won.phase = WirePhase::Debrief {
            outcome: WireOutcome::Victory,
            secs_left: 10.0,
            confirmed: Vec::new(),
        };
        show(&mut app, &won);
        let fireworks = of(&mut app, Fx::Firework);
        assert_eq!(fireworks.len(), 6);
        let up = |app: &App| fireworks.iter().filter(|f| visible(app, **f)).count();
        assert_eq!(up(&app), 1, "the first goes up at once");

        won.tick = 20.0 + 0.36 * tick_hz();
        show(&mut app, &won);
        assert_eq!(up(&app), 2);
        won.tick = 20.0 + 1.76 * tick_hz();
        show(&mut app, &won);
        assert_eq!(up(&app), 6);
    }

    #[test]
    fn every_kind_of_happening_is_drawn_with_its_own_picture_and_one_that_is_only_heard_with_none()
    {
        let mut app = app();
        let night = |act| WirePhase::Night {
            day: 3,
            wave_count: 3,
            step: WireNightStep::Boss(WireBoss {
                max_hp: 3000,
                aim: WireAim::Wagon,
                act,
            }),
        };
        let grunt = monster(3, WireMonsterKind::Grunt, 60, 10.0, 8.0);
        let boss = monster(9, WireMonsterKind::Boss, 3000, 14.0, 8.0);
        let with = |phase: WirePhase, monsters: Vec<MonsterView>| {
            let mut frame = empty_frame(phase);
            frame.monsters = monsters;
            frame
        };
        let (from, to) = (WirePos { x: 0, y: 0 }, WirePos { x: 640, y: 0 });
        let slam = WireBossAct::Slam {
            center: WirePos { x: 640, y: 640 },
            progress: 1.0,
        };
        let charge = WireBossAct::Charge {
            from,
            to,
            progress: 1.0,
        };
        let dash = WireBossAct::Dash { from, to };
        let walking = WireBossAct::Walking;
        let roar = WireBossAct::Roar { progress: 0.0 };
        let in_life = |life| {
            let mut frame = empty_frame(day());
            let mut player = player_at(2, 8.0, 8.0);
            player.life = life;
            frame.players = vec![player];
            frame
        };
        let alive = |hp| match alive_player(2).life {
            WireLife::Alive {
                max_hp,
                carried,
                stamina_points,
                interaction,
                build_refusal,
                buffs,
                ..
            } => WireLife::Alive {
                hp,
                max_hp,
                carried,
                stamina_points,
                interaction,
                build_refusal,
                buffs,
            },
            _ => unreachable!("the test player is alive"),
        };
        let downed = WireLife::Downed {
            bleed_secs_left: 20.0,
            revive_progress: None,
        };
        let with_tower = |state| {
            let mut frame = empty_frame(day());
            frame.towers = vec![WireTower {
                id: 1,
                tile: WireTile { x: 12, y: 12 },
                kind: WireStructureKind::Watchtower,
                state,
            }];
            frame
        };
        let standing = |hp| WireTowerState::Standing {
            hp,
            last_shot: None,
        };
        let wagon = |hp| {
            let mut frame = empty_frame(day());
            frame.wagon.hp = hp;
            frame
        };
        let lost = {
            let mut frame = empty_frame(WirePhase::Debrief {
                outcome: WireOutcome::Defeat,
                secs_left: 10.0,
                confirmed: Vec::new(),
            });
            frame.wagon.hp = 500;
            frame
        };
        let with_pile = {
            let mut frame = empty_frame(day());
            frame.piles = vec![WirePile {
                id: 1,
                pos: WirePos { x: 1280, y: 1280 },
                amount: 3,
            }];
            frame
        };
        let with_chest = {
            let mut frame = empty_frame(day());
            frame.chests = vec![WireChest {
                id: 1,
                tile: WireTile { x: 15, y: 15 },
            }];
            frame
        };
        let stashed = {
            let mut frame = empty_frame(day());
            frame.stash = 5;
            frame
        };
        let swinging = |weapon, trace_end| {
            let mut frame = empty_frame(day());
            frame.players = vec![attack(
                player_at(2, 8.0, 8.0),
                weapon,
                1,
                Ground::new(1.0, 0.0),
                trace_end,
            )];
            frame
        };
        let shot_by = |kind, last_shot| {
            let mut frame = empty_frame(day());
            frame.towers = vec![WireTower {
                id: 1,
                tile: WireTile { x: 12, y: 12 },
                kind,
                state: WireTowerState::Standing { hp: 250, last_shot },
            }];
            frame.monsters = vec![grunt];
            frame
        };
        let shot_at_grunt = Some(WireShot { target: 3, tick: 1 });
        let mut hurt_grunt = grunt;
        hurt_grunt.hp = 50;
        let cases: Vec<(&str, Frame, Frame, Vec<Fx>)> = vec![
            (
                "sword",
                in_life(alive(100)),
                swinging(WireWeaponKind::Sword, None),
                vec![Fx::SwordSlash],
            ),
            (
                "greatsword",
                in_life(alive(100)),
                swinging(WireWeaponKind::Greatsword, None),
                vec![Fx::GreatSlash],
            ),
            (
                "spear",
                in_life(alive(100)),
                swinging(WireWeaponKind::Spear, None),
                vec![Fx::Thrust],
            ),
            (
                "rifle",
                in_life(alive(100)),
                swinging(WireWeaponKind::Rifle, Some(Ground::new(14.0, 8.0))),
                vec![Fx::MuzzleFlash, Fx::BulletImpact],
            ),
            (
                "monster hit",
                with(day(), vec![grunt]),
                with(day(), vec![hurt_grunt]),
                vec![Fx::HitSpark],
            ),
            (
                "monster killed",
                with(day(), vec![grunt]),
                with(day(), vec![]),
                vec![Fx::Poof],
            ),
            (
                "boss killed",
                with(night(walking), vec![boss]),
                with(night(walking), vec![]),
                vec![Fx::DarkBurst],
            ),
            (
                "boss comes",
                with(night(walking), vec![]),
                with(night(walking), vec![boss]),
                vec![Fx::Portal],
            ),
            (
                "summoned",
                with(night(roar), vec![boss]),
                with(night(roar), vec![grunt, boss]),
                vec![Fx::Portal],
            ),
            (
                "slam",
                with(night(slam), vec![boss]),
                with(night(walking), vec![boss]),
                vec![Fx::GroundSlam],
            ),
            (
                "dash starts",
                with(night(charge), vec![boss]),
                with(night(dash), vec![boss]),
                vec![Fx::DustRing],
            ),
            (
                "dash ends",
                with(night(dash), vec![boss]),
                with(night(walking), vec![boss]),
                vec![Fx::DustRing],
            ),
            (
                "roar",
                with(night(walking), vec![boss]),
                with(night(roar), vec![boss]),
                vec![Fx::Shockwave],
            ),
            (
                "player hit",
                in_life(alive(100)),
                in_life(alive(90)),
                vec![Fx::BloodSpark],
            ),
            (
                "player downed",
                in_life(alive(10)),
                in_life(downed),
                vec![Fx::BloodSpark],
            ),
            (
                "revived",
                in_life(downed),
                in_life(alive(30)),
                vec![Fx::HealRing],
            ),
            (
                "tower built",
                with_tower(WireTowerState::Building { progress: 0.9 }),
                with_tower(standing(250)),
                vec![Fx::DustRing],
            ),
            (
                "tower hit",
                with_tower(standing(250)),
                with_tower(standing(240)),
                vec![Fx::BluntHit],
            ),
            (
                "tower wrecked",
                with_tower(standing(10)),
                empty_frame(day()),
                vec![Fx::Wreck],
            ),
            (
                "stun",
                shot_by(WireStructureKind::StunTower, None),
                shot_by(WireStructureKind::StunTower, shot_at_grunt),
                vec![Fx::Zap],
            ),
            (
                "watchtower shoots",
                shot_by(WireStructureKind::Watchtower, None),
                shot_by(WireStructureKind::Watchtower, shot_at_grunt),
                vec![],
            ),
            (
                "bow",
                in_life(alive(100)),
                swinging(WireWeaponKind::Bow, None),
                vec![],
            ),
            (
                "nightfall",
                with(day(), vec![]),
                with(night(walking), vec![]),
                vec![],
            ),
            ("wagon hit", wagon(500), wagon(480), vec![Fx::BluntHit]),
            ("wagon wrecked", wagon(500), lost, vec![Fx::Wreck]),
            (
                "pile picked up",
                with_pile,
                empty_frame(day()),
                vec![Fx::CollectBurst],
            ),
            (
                "chest opened",
                with_chest,
                empty_frame(day()),
                vec![Fx::CollectBurst],
            ),
            (
                "deposit",
                empty_frame(day()),
                stashed,
                vec![Fx::CollectBurst],
            ),
        ];
        for (index, (what, mut before, mut after, mut expected)) in cases.into_iter().enumerate() {
            // 일마다 다른 원정이므로, 앞의 일의 이펙트는 지워지고 처음 본 `before`는 기억만 됩니다.
            before.expedition = index as u32 + 1;
            after.expedition = index as u32 + 1;
            after.tick = before.tick + 0.5;
            show(&mut app, &before);
            assert!(pictures(&mut app).is_empty(), "{what}: before");
            show(&mut app, &after);

            let mut shown: Vec<Fx> = pictures(&mut app).into_iter().map(|(fx, _)| fx).collect();
            shown.sort_by_key(|fx| fx.index());
            expected.sort_by_key(|fx| fx.index());
            assert_eq!(shown, expected, "{what}");
        }
    }
}
