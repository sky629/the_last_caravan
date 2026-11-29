//! 활과 석궁의 탄환을 그림으로 만들고 갱신합니다.
//!
//! 스냅샷의 탄환 목록과 Bevy 개체를 번호로 맞춥니다(캐릭터와 같은 방식입니다). 탄환은 프레임마다 움직이므로 위치와 방향을 매 프레임 맞춥니다.
//! 그림은 오른쪽을 보고 그려져 있고, 날아가는 방향이 화면에서 향하는 각도로 돌려서 그립니다. 가슴 높이에 떠 있어서 그림자는 없습니다.

use bevy::prelude::*;
use caravan_client_core::ProjectileView;

use crate::art::Art;
use crate::config;
use crate::convert;
use crate::net::CurrentFrame;
use crate::registry::Registry;
use crate::sheets::Sheet;

#[derive(Resource, Default)]
pub struct BulletRegistry(Registry);

#[derive(Component)]
pub struct BulletView;

/// 탄환이 이번 프레임에 놓일 곳과 향할 방향입니다. 위치는 가슴 높이로 띄우고 정수 픽셀에 맞추며, 같은 자리의 캐릭터보다 앞에 그립니다.
/// 그림이 오른쪽을 향하므로, 회전은 화면에서 날아가는 방향이 가리키는 각도입니다.
fn pose(projectile: &ProjectileView) -> Transform {
    let at = convert::placement(projectile.pos);
    let heading = convert::screen_pos(projectile.facing);
    Transform::from_xyz(
        at.x,
        at.y + config::CHEST_LEVEL_PX,
        at.z + config::BULLET_Z_LIFT,
    )
    .with_rotation(Quat::from_rotation_z(heading.to_angle()))
}

/// 스냅샷의 탄환에 맞게 개체를 만들고, 맞추고, 지웁니다.
pub fn sync_bullets(
    frame: Res<CurrentFrame>,
    art: Res<Art>,
    mut registry: ResMut<BulletRegistry>,
    mut commands: Commands,
    mut bullets: Query<&mut Transform, With<BulletView>>,
) {
    let Some(frame) = &frame.0 else {
        return;
    };
    registry.0.begin_frame();
    for projectile in &frame.projectiles {
        let pose = pose(projectile);
        match registry.0.find(projectile.id) {
            Some(entity) => {
                if let Ok(mut transform) = bullets.get_mut(entity) {
                    transform.set_if_neq(pose);
                }
            }
            None => {
                let (sprite, anchor) = art.sprite(Sheet::Bullet, 0, 0, false, Color::WHITE);
                let entity = commands.spawn((sprite, anchor, pose, BulletView)).id();
                registry.0.insert(&mut commands, projectile.id, entity);
            }
        }
    }
    registry.0.despawn_unseen(&mut commands);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::Located;
    use crate::testing::joined_flow;
    use caravan_client_core::Frame;
    use caravan_protocol::{WirePhase, WireWagon};
    use caravan_rules::Vec2 as Ground;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<ColorMaterial>()
            .init_asset::<Image>()
            .insert_resource(joined_flow())
            .init_resource::<CurrentFrame>()
            .init_resource::<BulletRegistry>()
            .add_systems(
                Startup,
                (crate::palette::setup_palette, crate::art::setup_art),
            )
            .add_systems(Update, sync_bullets);
        app
    }

    fn arrow(id: u32, x: f32, y: f32, facing_x: f32, facing_y: f32) -> ProjectileView {
        ProjectileView {
            id,
            pos: Ground::new(x, y),
            facing: Ground::new(facing_x, facing_y),
        }
    }

    fn show(app: &mut App, projectiles: Vec<ProjectileView>) {
        app.world_mut().resource_mut::<CurrentFrame>().0 = Some(Frame {
            tick: 1.0,
            expedition: 1,
            phase: WirePhase::Day {
                day: 1,
                secs_left: 90.0,
            },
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
            projectiles,
        });
        app.update();
    }

    fn entity_of(app: &App, id: u32) -> Entity {
        app.world()
            .resource::<BulletRegistry>()
            .0
            .entity_of(id)
            .expect("the bullet has an entity")
    }

    fn count(app: &mut App) -> usize {
        let world = app.world_mut();
        world.query::<&BulletView>().iter(world).count()
    }

    #[test]
    fn a_bullet_appears_with_the_snapshot_flies_as_the_same_entity_and_goes_when_the_snapshot_drops_it()
     {
        let mut app = app();
        show(
            &mut app,
            vec![arrow(1, 10.0, 8.0, 1.0, 0.0), arrow(2, 12.0, 8.0, 1.0, 0.0)],
        );
        assert_eq!(count(&mut app), 2);
        let kept = entity_of(&app, 1);
        let start = app.world().get::<Transform>(kept).unwrap().translation;

        show(&mut app, vec![arrow(1, 10.5, 8.0, 1.0, 0.0)]);

        assert_eq!(count(&mut app), 1, "bullet 2 hit something");
        assert_eq!(entity_of(&app, 1), kept, "the same entity flies on");
        let moved = app.world().get::<Transform>(kept).unwrap().translation;
        assert_ne!(moved.truncate(), start.truncate());
    }

    #[test]
    fn a_bullet_is_drawn_from_the_bullet_sheet_unscaled_and_with_its_middle_on_the_spot() {
        let mut app = app();
        show(&mut app, vec![arrow(1, 10.0, 8.0, 1.0, 0.0)]);
        let entity = entity_of(&app, 1);

        let sprite = app.world().get::<Sprite>(entity).unwrap();
        let shown: Located = app.world().resource::<Art>().locate(sprite).unwrap();
        assert_eq!(shown.sheet, Sheet::Bullet);
        assert_eq!(
            sprite.custom_size, None,
            "one picture pixel is one world pixel"
        );
        assert_eq!(sprite.color, Color::WHITE);
        assert!(
            app.world()
                .get::<MeshMaterial2d<ColorMaterial>>(entity)
                .is_none(),
            "the bullet is not painted in the colour of a shape"
        );
        assert_eq!(
            app.world().get::<bevy::sprite::Anchor>(entity).unwrap().0,
            Vec2::ZERO,
            "the middle of the picture is the spot"
        );
    }

    #[test]
    fn the_bullet_is_at_chest_height_over_the_spot_it_flies_over() {
        let mut app = app();
        show(&mut app, vec![arrow(1, 10.0, 8.0, 0.0, 1.0)]);

        let at = app
            .world()
            .get::<Transform>(entity_of(&app, 1))
            .unwrap()
            .translation;

        let on_ground = convert::placement(Ground::new(10.0, 8.0));
        assert_eq!(at.x, on_ground.x);
        assert_eq!(at.y, on_ground.y + config::CHEST_LEVEL_PX);
        assert_eq!(at.truncate(), at.truncate().round(), "a whole world pixel");
    }

    #[test]
    fn the_bullet_points_along_the_way_it_moves_on_the_screen_for_every_facing() {
        let mut app = app();
        let diagonal = std::f32::consts::FRAC_1_SQRT_2;
        let facings = [
            (1.0, 0.0),
            (0.0, 1.0),
            (-1.0, 0.0),
            (0.0, -1.0),
            (diagonal, diagonal),
            (diagonal, -diagonal),
        ];
        let bullets = facings
            .iter()
            .enumerate()
            .map(|(index, (x, y))| arrow(index as u32 + 1, 10.0, 8.0, *x, *y))
            .collect();
        show(&mut app, bullets);

        for (index, (x, y)) in facings.iter().enumerate() {
            let transform = app
                .world()
                .get::<Transform>(entity_of(&app, index as u32 + 1))
                .unwrap();
            let pointing = (transform.rotation * Vec3::X).truncate();
            let ahead = convert::screen_pos(Ground::new(10.0 + x, 8.0 + y))
                - convert::screen_pos(Ground::new(10.0, 8.0));
            assert!(
                pointing.normalize().distance(ahead.normalize()) < 1e-4,
                "facing ({x}, {y}): the picture points to {pointing} but the bullet moves to {ahead}"
            );
        }
    }

    #[test]
    fn a_bullet_is_in_front_of_what_stands_where_it_is_and_behind_what_stands_lower_on_the_screen()
    {
        let mut app = app();
        show(&mut app, vec![arrow(1, 10.0, 8.0, 1.0, 0.0)]);
        let at = app
            .world()
            .get::<Transform>(entity_of(&app, 1))
            .unwrap()
            .translation;

        let same_spot = convert::placement(Ground::new(10.0, 8.0));
        let a_little_lower = convert::placement(Ground::new(9.95, 7.95));
        assert!(
            at.z > same_spot.z + 4.0 * config::PART_Z_STEP,
            "over the parts of the same spot"
        );
        assert!(at.z < a_little_lower.z, "under what stands a little lower");
    }
}
