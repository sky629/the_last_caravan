//! 플레이어와 몬스터를 그림(스프라이트)으로 만들고 갱신합니다.
//!
//! 서버의 개체 번호에서 Bevy 개체로 가는 표(`Registry`)를 두고, 새 번호만 만들고 사라진 번호만 지웁니다.
//! 프레임마다 모든 개체를 다시 만들지 않으므로 몬스터가 수백 마리여도 매 프레임 하는 일은 위치와 그림의 칸과 막대를 맞추는 것뿐입니다.
//!
//! 캐릭터 하나는 그림자(뿌리)와 그 자식인 몸통의 그림, HP 막대, 이름, 내 캐릭터의 머리 위 표시입니다. 그림자는 규칙이 쓰는 충돌 원을 지면에 그린 타원이고,
//! 막대와 이름과 표시는 정보를 알리는 도형과 글자입니다. 몸통의 그림은 걷는 동안 칸을 바꾸고, 왼쪽을 보면 좌우로 뒤집힙니다(`caravan_client_core::sprite`).

use std::collections::HashSet;

use bevy::prelude::*;
use caravan_client_core::{
    Gait, Lang, MonsterView, Phrase, PlayerView, Posture, Seat, Tint, bar_fraction, faces_left,
    monster_tint, player_figure, walk_cell,
};
use caravan_protocol::{WireLife, WireMonsterKind};
use caravan_rules::Vec2 as Ground;

use crate::art::Art;
use crate::config;
use crate::convert;
use crate::net::{ClientFlow, CurrentFrame};
use crate::palette::{Palette, tint_color};
use crate::parts::{self, PartQuery, Parts};
use crate::registry::Registry;
use crate::sheets::Sheet;
use crate::view::Scene;

#[derive(Resource, Default)]
pub struct Spawned {
    players: Registry,
    monsters: Registry,
}

/// 플레이어 캐릭터 위에 떠 있는 이름입니다. 캐릭터의 뿌리(그림자)의 자식이고, `player`는 이름의 주인입니다.
#[derive(Component)]
pub struct NameLabel {
    player: u32,
}

/// 캐릭터가 걷고 있는지를 위치의 변화에서 알아내는 상태입니다. 캐릭터의 뿌리에 붙습니다.
#[derive(Component, Default)]
pub struct Walker(Gait);

/// 이번 프레임에 캐릭터 하나가 어떻게 보이는지입니다. 플레이어와 몬스터가 같은 구조를 쓰므로 이 값 하나로 둘을 그립니다.
struct Look {
    foot: Ground,
    facing: Ground,
    /// 몸통을 그리는 그림 파일과 그 안의 행, 그림에 입힐 색입니다.
    sheet: Sheet,
    row: usize,
    tint: Tint,
    /// 몸통의 크기입니다. HP 막대와 이름과 표시를 놓을 높이를 정합니다.
    body_size: Vec2,
    /// HP 막대의 채움 비율입니다. 없으면 막대를 숨깁니다.
    bar: Option<f32>,
    /// 내 캐릭터이면 머리 위에 표시를 답니다.
    marked: bool,
    /// 같은 때에 걷는 캐릭터들이 걷는 칸을 한꺼번에 바꾸지 않도록 캐릭터마다 다르게 주는 수입니다.
    phase: u32,
}

/// 캐릭터를 처음 만들 때 한 번 정하는 값입니다.
struct Kit<'a> {
    shadow: &'a Handle<Mesh>,
    bar_fill: &'a Handle<ColorMaterial>,
}

impl Look {
    /// 내 캐릭터 머리 위의 표시가 놓일 자리입니다. 이름의 윗면 바로 위에 끝이 아래를 향해 놓입니다.
    fn mark(&self) -> Transform {
        Transform::from_xyz(
            0.0,
            self.name_y()
                + config::NAME_SIZE * 0.6
                + config::ME_MARK_GAP
                + config::ME_MARK_SIZE.y / 2.0,
            config::NAME_Z_LIFT,
        )
        .with_scale(config::ME_MARK_SIZE.extend(1.0))
    }

    fn bar_y(&self) -> f32 {
        self.body_size.y + config::BAR_GAP
    }

    /// 이름이 떠 있는 높이입니다. 몸통 위의 HP 막대 자리에서 한 칸 더 위이고, 막대가 숨겨져도(쓰러지거나 죽었을 때) 몸통과의 간격은 그대로입니다.
    fn name_y(&self) -> f32 {
        self.bar_y() + config::BAR_SIZE.y + config::NAME_GAP
    }

    /// 이 모습에서 그림의 칸이 몇 개인지입니다.
    fn cells(&self) -> u32 {
        self.sheet.spec().rows[self.row]
    }

    /// 몸통의 그림이 이번 프레임에 가져야 할 칸, 뒤집힘, 색입니다. `was_left`는 그 전에 그린 방향입니다.
    fn picture(&self, walking: bool, now: f64, was_left: bool, art: &Art) -> Picture {
        let cell = walk_cell(self.cells(), walking, now, self.phase);
        let shaded = matches!(self.tint, Tint::Effect(_));
        Picture {
            rect: art.rect(self.sheet, self.row, cell, shaded),
            flip_x: faces_left(self.facing, was_left),
            color: tint_color(self.tint),
        }
    }
}

/// 몸통의 그림에서 프레임마다 바뀌는 것입니다.
struct Picture {
    rect: Rect,
    flip_x: bool,
    color: Color,
}

fn spawn_character(
    commands: &mut Commands,
    palette: &Palette,
    art: &Art,
    kit: &Kit,
    look: &Look,
) -> Entity {
    let picture = look.picture(false, 0.0, false, art);
    let shaded = matches!(look.tint, Tint::Effect(_));
    let (mut sprite, anchor) = art.sprite(look.sheet, look.row, 0, shaded, picture.color);
    sprite.rect = Some(picture.rect);
    sprite.flip_x = picture.flip_x;
    let body = commands
        .spawn((
            sprite,
            anchor,
            Transform::from_xyz(0.0, 0.0, config::PART_Z_STEP),
        ))
        .id();
    let bar = parts::spawn_bar(commands, palette, kit.bar_fill, look.bar_y(), look.bar);
    let [bar_back, bar_fill] = bar.entities();
    let mark = look.marked.then(|| {
        commands
            .spawn((
                Mesh2d(palette.triangle.clone()),
                MeshMaterial2d(palette.me_mark.clone()),
                look.mark(),
            ))
            .id()
    });
    let root = commands
        .spawn((
            Mesh2d(kit.shadow.clone()),
            MeshMaterial2d(palette.shadow.clone()),
            Transform::from_translation(convert::placement(look.foot)),
            Parts { body, bar, mark },
            Walker::default(),
        ))
        .add_children(&[body, bar_back, bar_fill])
        .id();
    if let Some(mark) = mark {
        commands.entity(root).add_child(mark);
    }
    root
}

/// 이미 있는 캐릭터를 이번 프레임의 모습에 맞춥니다. 값이 같으면 바꾸지 않아서 수백 마리를 매 프레임 갱신해도 불필요한 변경 표시가 생기지 않습니다.
fn update_character(
    look: &Look,
    parts: Parts,
    (transform, walker): (&mut Transform, &mut Walker),
    part_query: &mut PartQuery,
    sprites: &mut Query<&mut Sprite>,
    (art, now): (&Art, f64),
) {
    transform.translation = convert::placement(look.foot);
    parts.bar.place(part_query, look.bar_y(), look.bar);
    if let Some(mark) = parts.mark {
        parts::set_part(part_query, mark, look.mark(), true);
    }
    let walking = walker.0.walking(look.foot, now);
    if let Ok(mut sprite) = sprites.get_mut(parts.body) {
        let picture = look.picture(walking, now, sprite.flip_x, art);
        if sprite.rect != Some(picture.rect) {
            sprite.rect = Some(picture.rect);
        }
        if sprite.flip_x != picture.flip_x {
            sprite.flip_x = picture.flip_x;
        }
        if sprite.color != picture.color {
            sprite.color = picture.color;
        }
    }
}

/// 플레이어의 몸통입니다. 산 플레이어는 자리의 색이고, `away`이면 그 색을 투명하게 그립니다. 쓰러졌거나 죽은 플레이어는 그 상태의 자세와 색이 먼저입니다.
/// 내 캐릭터는 몸통이 아니라 머리 위의 표시로 구분합니다.
fn player_look(player: &PlayerView, scene: &Scene, away: bool) -> Look {
    let seat = Seat::of(player.id);
    let (posture, tint) = player_figure(&player.life, seat, away);
    let (row, height, bar) = match (posture, &player.life) {
        (Posture::Upright, WireLife::Alive { hp, max_hp, .. }) => {
            (0, config::PLAYER_BODY.y, Some(bar_fraction(*hp, *max_hp)))
        }
        (Posture::Upright, _) => (0, config::PLAYER_BODY.y, None),
        (Posture::Downed, _) => (1, config::DOWNED_BODY_HEIGHT, None),
        (Posture::Dead, _) => (2, config::DEAD_BODY_HEIGHT, None),
    };
    Look {
        foot: player.pos,
        facing: player.facing,
        sheet: Sheet::Player,
        row,
        tint,
        body_size: Vec2::new(config::PLAYER_BODY.x, height),
        bar,
        marked: player.id == scene.you,
        phase: player.id,
    }
}

/// 몬스터의 HP 막대는 피해를 입었을 때만 보입니다. 수백 마리가 막대를 모두 달고 있으면 화면이 복잡해집니다.
/// 허수아비는 맞아도 HP가 줄지 않으므로 막대가 없고, 맞은 피해는 숫자로 보입니다(`camp::sync_strikes`).
/// 보스의 HP는 화면 위쪽 가운데의 큰 막대(`Hud::boss`)에 있으므로, 몸 위에는 막대를 달지 않습니다.
/// 효과에 걸린 몸통은 효과의 색입니다. 스냅샷이 알려 준 효과만 그리고, 효과가 끝나면 다음 프레임에 종류의 색으로 돌아갑니다.
/// `match`가 모든 종류를 다루므로, 몬스터 종류를 추가하면 여기서 컴파일 오류가 납니다.
fn monster_look(monster: &MonsterView, max_hp: u32) -> Look {
    let hurt_bar = (monster.hp < max_hp).then(|| bar_fraction(monster.hp, max_hp));
    let bar = match monster.kind {
        WireMonsterKind::Grunt | WireMonsterKind::Runner | WireMonsterKind::Sapper => hurt_bar,
        WireMonsterKind::Scarecrow | WireMonsterKind::Boss => None,
    };
    Look {
        foot: monster.pos,
        facing: monster.facing,
        sheet: Sheet::of_monster(monster.kind),
        row: 0,
        tint: monster_tint(monster),
        body_size: monster_body(monster.kind),
        bar,
        marked: false,
        phase: monster.id,
    }
}

/// 몬스터 종류의 몸통의 크기입니다. 그림의 칸의 크기이고, HP 막대와 이펙트 그림(`fx`)을 놓을 높이를 정합니다.
/// `match`가 모든 종류를 다루므로, 몬스터 종류를 추가하면 여기서 컴파일 오류가 납니다.
pub fn monster_body(kind: WireMonsterKind) -> Vec2 {
    match kind {
        WireMonsterKind::Grunt => config::MONSTER_BODY,
        WireMonsterKind::Runner => config::RUNNER_BODY,
        WireMonsterKind::Sapper => config::SAPPER_BODY,
        WireMonsterKind::Scarecrow => config::SCARECROW_BODY,
        WireMonsterKind::Boss => config::BOSS_BODY,
    }
}

/// 플레이어와 몬스터의 그림을 이번 프레임의 모습에 맞춥니다.
pub fn sync_characters(
    flow: Res<ClientFlow>,
    frame: Res<CurrentFrame>,
    scene: Res<Scene>,
    palette: Res<Palette>,
    art: Res<Art>,
    time: Res<Time<Real>>,
    mut spawned: ResMut<Spawned>,
    mut commands: Commands,
    mut roots: Query<(&mut Transform, &Parts, &mut Walker)>,
    mut part_query: PartQuery,
    mut sprites: Query<&mut Sprite>,
) {
    let Some(frame) = &frame.0 else {
        return;
    };
    let now = time.elapsed_secs_f64();
    spawned.players.begin_frame();
    spawned.monsters.begin_frame();

    let player_kit = Kit {
        shadow: &scene.player.shadow,
        bar_fill: &palette.bar_player,
    };
    for player in &frame.players {
        let look = player_look(player, &scene, is_away(&flow, player.id));
        match spawned.players.find(player.id) {
            Some(entity) => {
                if let Ok((mut transform, parts, mut walker)) = roots.get_mut(entity) {
                    update_character(
                        &look,
                        *parts,
                        (&mut transform, &mut walker),
                        &mut part_query,
                        &mut sprites,
                        (&art, now),
                    );
                }
            }
            None => {
                let entity = spawn_character(&mut commands, &palette, &art, &player_kit, &look);
                spawned.players.insert(&mut commands, player.id, entity);
            }
        }
    }

    for monster in &frame.monsters {
        let Some(kind) = scene.monster(monster.kind) else {
            continue;
        };
        let look = monster_look(monster, kind.max_hp);
        match spawned.monsters.find(monster.id) {
            Some(entity) => {
                if let Ok((mut transform, parts, mut walker)) = roots.get_mut(entity) {
                    update_character(
                        &look,
                        *parts,
                        (&mut transform, &mut walker),
                        &mut part_query,
                        &mut sprites,
                        (&art, now),
                    );
                }
            }
            None => {
                let kit = Kit {
                    shadow: &kind.footprint.shadow,
                    bar_fill: &palette.bar_monster,
                };
                let entity = spawn_character(&mut commands, &palette, &art, &kit, &look);
                spawned.monsters.insert(&mut commands, monster.id, entity);
            }
        }
    }

    spawned.players.despawn_unseen(&mut commands);
    spawned.monsters.despawn_unseen(&mut commands);
}

/// 서버가 명단으로 알려 준 대로 이 플레이어가 자리를 비웠는지입니다. 명단에 없는 플레이어는 자리에 있는 것으로 봅니다.
fn is_away(flow: &ClientFlow, player: u32) -> bool {
    flow.joined().is_some_and(|joined| {
        joined
            .roster
            .iter()
            .any(|member| member.id == player && !member.here)
    })
}

/// 캐릭터 위에 쓰는 글자입니다. 자리를 비운 플레이어는 이름 뒤에 자리를 비웠다는 글자(`AWAY`, 한국어는 `자리 비움`)가 붙습니다.
fn label_text(name: &str, away: bool, lang: Lang) -> String {
    if away {
        format!("{name}  {}", lang.say(&Phrase::Away))
    } else {
        name.to_string()
    }
}

/// 플레이어 캐릭터 위의 이름을 명단에 맞춥니다. 명단에서 이름을 알게 된 플레이어에게만 이름을 달고,
/// 이미 달린 이름은 위치와 글자를 이번 프레임에 맞춥니다. 캐릭터가 사라지면 자식인 이름도 함께 지워집니다.
pub fn sync_name_labels(
    flow: Res<ClientFlow>,
    frame: Res<CurrentFrame>,
    scene: Res<Scene>,
    spawned: Res<Spawned>,
    mut commands: Commands,
    mut labels: Query<(&NameLabel, &mut Text2d, &mut Transform)>,
) {
    let (Some(joined), Some(frame)) = (flow.joined(), &frame.0) else {
        return;
    };
    let lang = flow.0.lang();
    let mut labelled = HashSet::new();
    for (label, mut text, mut transform) in &mut labels {
        labelled.insert(label.player);
        let Some(player) = frame.player(label.player) else {
            continue;
        };
        let Some(member) = joined
            .roster
            .iter()
            .find(|member| member.id == label.player)
        else {
            continue;
        };
        let wanted = label_text(&member.name, !member.here, lang);
        if text.0 != wanted {
            text.0 = wanted;
        }
        let look = player_look(player, &scene, !member.here);
        transform.translation.y = look.name_y();
    }
    for player in &frame.players {
        if labelled.contains(&player.id) {
            continue;
        }
        let Some(member) = joined.roster.iter().find(|member| member.id == player.id) else {
            continue;
        };
        let Some(root) = spawned.players.entity_of(player.id) else {
            continue;
        };
        let look = player_look(player, &scene, !member.here);
        commands.entity(root).with_child((
            NameLabel { player: player.id },
            Text2d::new(label_text(&member.name, !member.here, lang)),
            TextFont {
                font_size: FontSize::Px(config::NAME_SIZE),
                ..default()
            },
            TextColor(config::NAME),
            Transform::from_xyz(0.0, look.name_y(), config::NAME_Z_LIFT),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::Located;
    use crate::testing::{YOU, deliver_presence, deliver_roster, joined_flow};
    use crate::view;
    use bevy::time::TimeUpdateStrategy;
    use caravan_client_core::{Frame, ShownEffect, WALK_CELL_SECS};
    use caravan_protocol::{
        WireBuffs, WireLoadout, WireMonsterEffects, WirePhase, WireStructureKind, WireWagon,
        WireWeaponKind,
    };
    use caravan_rules::Team;
    use std::time::Duration;

    /// 시험의 한 프레임이 지나는 시간입니다. 프레임마다 정확히 이만큼 시계가 가므로 걷는 칸이 정해진 대로 바뀝니다.
    const FRAME: Duration = Duration::from_millis(100);

    /// 화면과 GPU 없이 시스템만 돌리는 앱입니다. 입장을 마친 세션을 가집니다.
    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<ColorMaterial>()
            .init_asset::<Image>()
            // 화면이 있는 앱에서는 `VisibilityPlugin`이 모든 도형에 보임 상태를 붙입니다. 같은 일을 해야 도형의 위치가 갱신됩니다.
            .register_required_components::<Mesh2d, Visibility>()
            .insert_resource(joined_flow())
            .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME))
            .init_resource::<CurrentFrame>()
            .init_resource::<Spawned>()
            .add_systems(
                Startup,
                (crate::palette::setup_palette, crate::art::setup_art),
            )
            .add_systems(
                Update,
                (
                    view::spawn_world.run_if(not(resource_exists::<Scene>)),
                    sync_characters.run_if(resource_exists::<Scene>),
                    sync_name_labels.run_if(resource_exists::<Scene>),
                )
                    .chain(),
            );
        app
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
            bleed_secs_left: 20.0,
            revive_progress: None,
        }
    }

    fn player(id: u32, x: f32, y: f32, life: WireLife) -> PlayerView {
        PlayerView {
            id,
            team: Team::CARAVAN,
            pos: Ground::new(x, y),
            facing: Ground::new(1.0, 0.0),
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

    fn monster(id: u32, x: f32, y: f32, hp: u32) -> MonsterView {
        MonsterView {
            id,
            kind: WireMonsterKind::Grunt,
            effects: WireMonsterEffects::NONE,
            pos: Ground::new(x, y),
            facing: Ground::new(0.0, 1.0),
            hp,
        }
    }

    fn frame(players: Vec<PlayerView>, monsters: Vec<MonsterView>) -> Frame {
        Frame {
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
            players,
            monsters,
            projectiles: Vec::new(),
        }
    }

    fn show(app: &mut App, frame: Frame) {
        app.world_mut().resource_mut::<CurrentFrame>().0 = Some(frame);
        app.update();
    }

    fn shapes(app: &mut App) -> HashSet<Entity> {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<Parts>>();
        query.iter(world).collect()
    }

    fn monster_entity(app: &App, id: u32) -> Entity {
        app.world()
            .resource::<Spawned>()
            .monsters
            .entity_of(id)
            .unwrap()
    }

    fn player_entity(app: &App, id: u32) -> Entity {
        app.world()
            .resource::<Spawned>()
            .players
            .entity_of(id)
            .unwrap()
    }

    /// 캐릭터의 몸통의 그림입니다.
    fn body(app: &App, root: Entity) -> Sprite {
        let parts = *app.world().get::<Parts>(root).unwrap();
        app.world().get::<Sprite>(parts.body).unwrap().clone()
    }

    /// 몸통의 그림이 그림판의 어느 칸을 보이는지입니다.
    fn located(app: &App, root: Entity) -> Located {
        app.world()
            .resource::<Art>()
            .locate(&body(app, root))
            .expect("the body shows a cell of the atlas")
    }

    #[test]
    fn a_monster_is_spawned_once_kept_while_it_lives_and_removed_when_it_is_gone() {
        let mut app = app();
        let me = player(YOU, 12.0, 9.0, alive(100));
        show(
            &mut app,
            frame(
                vec![me.clone()],
                vec![monster(1, 3.0, 3.0, 60), monster(2, 4.0, 3.0, 60)],
            ),
        );
        let first = shapes(&mut app);
        assert_eq!(first.len(), 3, "one player and two monsters");
        let kept = monster_entity(&app, 2);

        // 같은 상태를 다시 그려도 새로 만들지 않습니다.
        show(
            &mut app,
            frame(
                vec![me.clone()],
                vec![monster(1, 3.5, 3.0, 60), monster(2, 4.5, 3.0, 60)],
            ),
        );
        assert_eq!(shapes(&mut app), first);

        // 몬스터 1이 죽고 3이 나타납니다. 2는 같은 개체로 남습니다.
        show(
            &mut app,
            frame(
                vec![me],
                vec![monster(2, 5.0, 3.0, 60), monster(3, 6.0, 3.0, 60)],
            ),
        );
        let after = shapes(&mut app);
        assert_eq!(after.len(), 3);
        assert_eq!(
            after.intersection(&first).count(),
            2,
            "me and monster 2 stay"
        );
        assert_eq!(monster_entity(&app, 2), kept);
    }

    /// 이름표(`NameLabel`)가 달린 글자와 그 글자가 달린 부모 개체입니다. 글자 순서대로 돌려줍니다.
    fn name_labels(app: &mut App) -> Vec<(String, Entity, f32)> {
        let world = app.world_mut();
        let mut query = world.query::<(&NameLabel, &Text2d, &ChildOf, &Transform)>();
        let mut labels: Vec<_> = query
            .iter(world)
            .map(|(_, text, parent, transform)| {
                (text.0.clone(), parent.parent(), transform.translation.y)
            })
            .collect();
        labels.sort_by(|a, b| a.0.cmp(&b.0));
        labels
    }

    #[test]
    fn each_player_the_roster_names_wears_the_name_and_monsters_wear_none() {
        let mut app = app();
        deliver_roster(
            &mut app.world_mut().resource_mut::<ClientFlow>(),
            &[(YOU, "KANG"), (2, "MIRO")],
        );
        let players = vec![
            player(YOU, 12.0, 9.0, alive(100)),
            player(2, 14.0, 9.0, alive(100)),
        ];

        show(&mut app, frame(players, vec![monster(1, 3.0, 3.0, 60)]));

        let labels = name_labels(&mut app);
        let texts: Vec<_> = labels.iter().map(|label| label.0.as_str()).collect();
        assert_eq!(texts, ["KANG", "MIRO"]);
        assert_eq!(labels[0].1, player_entity(&app, YOU), "hangs on its player");
        assert_eq!(labels[1].1, player_entity(&app, 2));
    }

    #[test]
    fn a_name_is_added_when_the_roster_arrives_and_is_not_made_twice() {
        let mut app = app();
        let players = vec![player(YOU, 12.0, 9.0, alive(100))];

        show(&mut app, frame(players.clone(), Vec::new()));
        assert!(name_labels(&mut app).is_empty(), "no name is known yet");

        deliver_roster(
            &mut app.world_mut().resource_mut::<ClientFlow>(),
            &[(YOU, "KANG")],
        );
        show(&mut app, frame(players.clone(), Vec::new()));
        show(&mut app, frame(players, Vec::new()));
        assert_eq!(name_labels(&mut app).len(), 1);
        assert_eq!(name_labels(&mut app)[0].0, "KANG");
    }

    #[test]
    fn a_name_follows_the_roster_and_leaves_with_its_player() {
        let mut app = app();
        deliver_roster(
            &mut app.world_mut().resource_mut::<ClientFlow>(),
            &[(YOU, "KANG"), (2, "MIRO")],
        );
        let both = vec![
            player(YOU, 12.0, 9.0, alive(100)),
            player(2, 14.0, 9.0, alive(100)),
        ];
        show(&mut app, frame(both.clone(), Vec::new()));

        deliver_roster(
            &mut app.world_mut().resource_mut::<ClientFlow>(),
            &[(YOU, "KANG"), (2, "MIRA")],
        );
        show(&mut app, frame(both.clone(), Vec::new()));
        let texts: Vec<_> = name_labels(&mut app).into_iter().map(|l| l.0).collect();
        assert_eq!(texts, ["KANG", "MIRA"], "a changed name is rewritten");

        show(&mut app, frame(vec![both[0].clone()], Vec::new()));
        app.update();
        let texts: Vec<_> = name_labels(&mut app).into_iter().map(|l| l.0).collect();
        assert_eq!(texts, ["KANG"], "the name of the player who left is gone");
    }

    fn alpha_of(app: &App, id: u32) -> f32 {
        body(app, player_entity(app, id)).color.alpha()
    }

    #[test]
    fn a_player_who_is_away_wears_away_on_the_name_and_is_drawn_see_through() {
        let mut app = app();
        deliver_roster(
            &mut app.world_mut().resource_mut::<ClientFlow>(),
            &[(YOU, "KANG"), (2, "MIRO")],
        );
        let players = vec![
            player(YOU, 12.0, 9.0, alive(100)),
            player(2, 14.0, 9.0, alive(100)),
        ];
        show(&mut app, frame(players.clone(), Vec::new()));
        let texts: Vec<_> = name_labels(&mut app).into_iter().map(|l| l.0).collect();
        assert_eq!(texts, ["KANG", "MIRO"]);
        let present = body(&app, player_entity(&app, 2)).color;
        assert_eq!(present.alpha(), 1.0);

        deliver_presence(
            &mut app.world_mut().resource_mut::<ClientFlow>(),
            &[(YOU, "KANG", true), (2, "MIRO", false)],
        );
        show(&mut app, frame(players.clone(), Vec::new()));
        let texts: Vec<_> = name_labels(&mut app).into_iter().map(|l| l.0).collect();
        assert_eq!(
            texts,
            ["KANG", "MIRO  AWAY"],
            "only the absent one is marked"
        );
        assert!(alpha_of(&app, 2) < 1.0);
        assert_eq!(alpha_of(&app, YOU), 1.0);

        deliver_roster(
            &mut app.world_mut().resource_mut::<ClientFlow>(),
            &[(YOU, "KANG"), (2, "MIRO")],
        );
        show(&mut app, frame(players, Vec::new()));
        let texts: Vec<_> = name_labels(&mut app).into_iter().map(|l| l.0).collect();
        assert_eq!(texts, ["KANG", "MIRO"], "the mark goes when he returns");
        assert_eq!(
            body(&app, player_entity(&app, 2)).color,
            present,
            "and the body is solid again"
        );
    }

    #[test]
    fn yourself_an_ally_and_a_rival_who_are_away_are_see_through_in_their_own_color() {
        let mut app = app();
        let rival = PlayerView {
            team: Team(2),
            ..player(3, 9.0, 12.0, alive(100))
        };
        let players = vec![
            player(YOU, 12.0, 9.0, alive(100)),
            player(2, 8.0, 12.0, alive(100)),
            rival,
        ];
        show(&mut app, frame(players.clone(), Vec::new()));
        let solid: Vec<Color> = [YOU, 2, 3]
            .into_iter()
            .map(|id| body(&app, player_entity(&app, id)).color)
            .collect();

        deliver_presence(
            &mut app.world_mut().resource_mut::<ClientFlow>(),
            &[(YOU, "KANG", false), (2, "MIRO", false), (3, "ROX", false)],
        );
        show(&mut app, frame(players, Vec::new()));

        for (id, solid) in [YOU, 2, 3].into_iter().zip(solid) {
            let faded = body(&app, player_entity(&app, id)).color;
            assert!(faded.alpha() < 1.0, "player {id} is see-through");
            assert_eq!(faded.with_alpha(1.0), solid, "player {id} keeps the hue");
        }
    }

    #[test]
    fn a_player_who_is_away_when_first_drawn_is_already_marked() {
        let mut app = app();
        deliver_presence(
            &mut app.world_mut().resource_mut::<ClientFlow>(),
            &[(YOU, "KANG", true), (2, "MIRO", false)],
        );
        show(
            &mut app,
            frame(
                vec![
                    player(YOU, 12.0, 9.0, alive(100)),
                    player(2, 14.0, 9.0, alive(100)),
                ],
                Vec::new(),
            ),
        );

        let texts: Vec<_> = name_labels(&mut app).into_iter().map(|l| l.0).collect();
        assert_eq!(texts, ["KANG", "MIRO  AWAY"]);
        assert!(alpha_of(&app, 2) < 1.0);
    }

    #[test]
    fn the_name_of_an_away_player_says_so_in_the_language_of_the_screen_and_keeps_a_hangul_name_whole()
     {
        let mut app = app();
        deliver_presence(
            &mut app.world_mut().resource_mut::<ClientFlow>(),
            &[(YOU, "기태", true), (2, "미로", false)],
        );
        let both = frame(
            vec![
                player(YOU, 12.0, 9.0, alive(100)),
                player(2, 14.0, 9.0, alive(100)),
            ],
            Vec::new(),
        );
        show(&mut app, both);
        let texts: Vec<_> = name_labels(&mut app).into_iter().map(|l| l.0).collect();
        assert_eq!(texts, ["기태", "미로  AWAY"]);

        app.world_mut().resource_mut::<ClientFlow>().0.switch_lang();
        app.update();

        let texts: Vec<_> = name_labels(&mut app).into_iter().map(|l| l.0).collect();
        assert_eq!(texts, ["기태", "미로  자리 비움"]);
    }

    #[test]
    fn a_player_who_is_down_keeps_the_color_of_being_down_even_when_away() {
        let mut app = app();
        deliver_presence(
            &mut app.world_mut().resource_mut::<ClientFlow>(),
            &[(YOU, "KANG", false)],
        );
        show(
            &mut app,
            frame(vec![player(YOU, 12.0, 9.0, downed())], Vec::new()),
        );

        assert_eq!(alpha_of(&app, YOU), 1.0);
        assert_eq!(
            name_labels(&mut app)[0].0,
            "KANG  AWAY",
            "the name still says it"
        );
    }

    #[test]
    fn the_name_stays_just_above_the_body_when_the_player_goes_down() {
        let mut app = app();
        deliver_roster(
            &mut app.world_mut().resource_mut::<ClientFlow>(),
            &[(YOU, "KANG")],
        );
        let height = |body: f32| body + config::BAR_GAP + config::BAR_SIZE.y + config::NAME_GAP;

        show(
            &mut app,
            frame(vec![player(YOU, 12.0, 9.0, alive(100))], Vec::new()),
        );
        assert_eq!(name_labels(&mut app)[0].2, height(config::PLAYER_BODY.y));

        show(
            &mut app,
            frame(vec![player(YOU, 12.0, 9.0, downed())], Vec::new()),
        );
        assert_eq!(
            name_labels(&mut app)[0].2,
            height(config::DOWNED_BODY_HEIGHT)
        );
    }

    #[test]
    fn a_player_who_left_disappears() {
        let mut app = app();
        show(
            &mut app,
            frame(
                vec![
                    player(YOU, 12.0, 9.0, alive(100)),
                    player(2, 8.0, 12.0, alive(100)),
                ],
                vec![],
            ),
        );
        assert_eq!(shapes(&mut app).len(), 2);

        show(
            &mut app,
            frame(vec![player(YOU, 12.0, 9.0, alive(100))], vec![]),
        );
        assert_eq!(shapes(&mut app).len(), 1);
    }

    #[test]
    fn the_point_lower_on_the_screen_is_in_front() {
        let mut app = app();
        show(
            &mut app,
            frame(
                vec![],
                vec![monster(1, 10.0, 5.0, 60), monster(2, 10.0, 10.0, 60)],
            ),
        );
        let near = app
            .world()
            .get::<Transform>(monster_entity(&app, 1))
            .unwrap();
        let far = app
            .world()
            .get::<Transform>(monster_entity(&app, 2))
            .unwrap();
        assert!(
            near.translation.y < far.translation.y,
            "lower on the screen"
        );
        assert!(near.translation.z > far.translation.z, "and drawn in front");
    }

    #[test]
    fn the_picture_of_a_character_is_drawn_just_in_front_of_its_own_shadow_and_behind_whatever_stands_lower()
     {
        let mut app = app();
        show(
            &mut app,
            frame(
                vec![],
                vec![monster(1, 10.0, 5.0, 60), monster(2, 10.0, 10.0, 60)],
            ),
        );
        let z = |app: &App, entity: Entity| {
            let root = app.world().get::<Transform>(entity).unwrap().translation.z;
            let parts = *app.world().get::<Parts>(entity).unwrap();
            let picture = app
                .world()
                .get::<Transform>(parts.body)
                .unwrap()
                .translation
                .z;
            (root, root + picture)
        };
        let (near_root, near_picture) = z(&app, monster_entity(&app, 1));
        let (_, far_picture) = z(&app, monster_entity(&app, 2));
        assert!(near_picture > near_root, "the picture is over the shadow");
        assert!(
            far_picture < near_root,
            "the picture of the one farther up is under the one lower, shadow and all"
        );
        assert!(near_picture > far_picture);
    }

    #[test]
    fn a_character_stands_on_a_whole_world_pixel_and_its_picture_is_not_scaled() {
        let mut app = app();
        show(
            &mut app,
            frame(
                vec![player(YOU, 12.3, 9.17, alive(100))],
                vec![monster(1, 3.21, 3.77, 60)],
            ),
        );
        for root in [player_entity(&app, YOU), monster_entity(&app, 1)] {
            let at = app.world().get::<Transform>(root).unwrap().translation;
            assert_eq!(at.truncate(), at.truncate().round(), "{at}");
            let parts = *app.world().get::<Parts>(root).unwrap();
            let picture = app.world().get::<Transform>(parts.body).unwrap();
            assert_eq!(picture.scale, Vec3::ONE);
            assert_eq!(picture.translation.truncate(), Vec2::ZERO);
            let sprite = body(&app, root);
            assert_eq!(
                sprite.custom_size, None,
                "one picture pixel is one world pixel"
            );
        }
    }

    #[test]
    fn the_atlas_is_sampled_at_the_nearest_pixel_so_the_pictures_stay_sharp() {
        use bevy::image::{ImageFilterMode, ImageSampler};
        let mut app = app();
        app.update();
        let handle = app.world().resource::<Art>().image().clone();
        let image = app
            .world()
            .resource::<Assets<Image>>()
            .get(&handle)
            .unwrap();
        let ImageSampler::Descriptor(descriptor) = &image.sampler else {
            panic!("the atlas sets its own sampler");
        };
        assert_eq!(descriptor.mag_filter, ImageFilterMode::Nearest);
        assert_eq!(descriptor.min_filter, ImageFilterMode::Nearest);
    }

    #[test]
    fn an_alive_player_wears_the_colour_of_the_seat_and_a_downed_or_dead_player_the_colour_of_the_state()
     {
        let mut app = app();
        show(
            &mut app,
            frame(
                vec![
                    player(YOU, 12.0, 9.0, alive(100)),
                    player(2, 8.0, 12.0, alive(100)),
                    player(3, 9.0, 12.0, downed()),
                    player(4, 10.0, 12.0, WireLife::Dead),
                ],
                vec![],
            ),
        );

        let expected = [
            (YOU, config::SEATS[Seat::of(YOU).index()], 0),
            (2, config::SEATS[Seat::of(2).index()], 0),
            (3, config::DOWNED, 1),
            (4, config::DEAD, 2),
        ];
        for (id, color, row) in expected {
            let root = player_entity(&app, id);
            assert_eq!(body(&app, root).color, color, "player {id}");
            let shown = located(&app, root);
            assert_eq!(
                (shown.sheet, shown.row),
                (Sheet::Player, row),
                "player {id}"
            );
        }
    }

    #[test]
    fn the_four_seats_wear_four_different_colours_taken_from_the_seat_table_and_stay_the_same_in_every_frame()
     {
        let mut app = app();
        let players = || {
            (1..=4)
                .map(|id| player(id, 8.0 + id as f32, 12.0, alive(100)))
                .collect::<Vec<_>>()
        };
        show(&mut app, frame(players(), vec![]));
        let colors = |app: &App| -> Vec<Color> {
            (1..=4)
                .map(|id| body(app, player_entity(app, id)).color)
                .collect()
        };
        let first = colors(&app);
        for (index, color) in first.iter().enumerate() {
            assert_eq!(*color, config::SEATS[index], "seat {index}");
            assert!(
                first[index + 1..].iter().all(|other| other != color),
                "four seats, four colours"
            );
        }

        show(&mut app, frame(players(), vec![]));
        assert_eq!(
            first,
            colors(&app),
            "a player keeps the colour from frame to frame"
        );
    }

    /// 몸 위의 표시가 있으면 그 개체와 재질과 높이입니다.
    fn mark_of(app: &App, id: u32) -> Option<(Handle<ColorMaterial>, f32)> {
        let root = player_entity(app, id);
        let mark = app.world().get::<Parts>(root).unwrap().mark?;
        Some((
            app.world()
                .get::<MeshMaterial2d<ColorMaterial>>(mark)
                .unwrap()
                .0
                .clone(),
            app.world().get::<Transform>(mark).unwrap().translation.y,
        ))
    }

    #[test]
    fn only_my_character_has_a_mark_above_the_name_and_the_mark_is_below_the_boss_aim_mark() {
        let mut app = app();
        show(
            &mut app,
            frame(
                vec![
                    player(YOU, 12.0, 9.0, alive(100)),
                    player(2, 14.0, 9.0, alive(100)),
                ],
                vec![monster(1, 3.0, 3.0, 60)],
            ),
        );

        assert_eq!(mark_of(&app, 2), None, "an ally has no mark");
        let palette = app.world().resource::<Palette>();
        let (material, y) = mark_of(&app, YOU).expect("my character has the mark");
        assert_eq!(material, palette.me_mark);
        let name_top = config::PLAYER_BODY.y
            + config::BAR_GAP
            + config::BAR_SIZE.y
            + config::NAME_GAP
            + config::NAME_SIZE * 0.6;
        let tip = y - config::ME_MARK_SIZE.y / 2.0;
        let top = y + config::ME_MARK_SIZE.y / 2.0;
        assert!(
            (tip - name_top - config::ME_MARK_GAP).abs() < 1e-3,
            "the tip is {} above the name, and the name ends at {name_top}",
            tip - name_top
        );
        assert!(top < config::BOSS_TARGET_LIFT_PX);
        assert_eq!(top, config::ME_MARK_TOP_PX);
        let monsters = app.world().resource::<Spawned>().monsters.entity_of(1);
        let monster_parts = *app.world().get::<Parts>(monsters.unwrap()).unwrap();
        assert_eq!(monster_parts.mark, None, "a monster has no mark");
    }

    #[test]
    fn the_mark_goes_down_with_the_name_when_my_character_goes_down() {
        let mut app = app();
        show(
            &mut app,
            frame(vec![player(YOU, 12.0, 9.0, alive(100))], vec![]),
        );
        let standing = mark_of(&app, YOU).unwrap().1;

        show(
            &mut app,
            frame(vec![player(YOU, 12.0, 9.0, downed())], vec![]),
        );
        let lying = mark_of(&app, YOU).unwrap().1;

        assert_eq!(
            standing - lying,
            config::PLAYER_BODY.y - config::DOWNED_BODY_HEIGHT
        );
    }

    /// 몬스터 `id`의 몸통의 그림이 보이는 칸과 HP 막대가 보이는지입니다.
    fn monster_look_of(app: &App, id: u32) -> (Located, Visibility) {
        let root = monster_entity(app, id);
        let parts = *app.world().get::<Parts>(root).unwrap();
        (
            located(app, root),
            *app.world()
                .get::<Visibility>(parts.bar.entities()[0])
                .unwrap(),
        )
    }

    fn of_kind(kind: WireMonsterKind, id: u32, hp: u32) -> MonsterView {
        MonsterView {
            kind,
            ..monster(id, 4.0, 3.0, hp)
        }
    }

    #[test]
    fn every_kind_of_monster_is_drawn_from_its_own_picture_in_its_own_colour_and_size() {
        let mut app = app();
        let kinds = [
            (WireMonsterKind::Grunt, Sheet::Grunt, config::MONSTER_BODY),
            (WireMonsterKind::Runner, Sheet::Runner, config::RUNNER_BODY),
            (WireMonsterKind::Sapper, Sheet::Sapper, config::SAPPER_BODY),
            (
                WireMonsterKind::Scarecrow,
                Sheet::Scarecrow,
                config::SCARECROW_BODY,
            ),
            (WireMonsterKind::Boss, Sheet::Boss, config::BOSS_BODY),
        ];
        let monsters = kinds
            .iter()
            .enumerate()
            .map(|(index, (kind, _, _))| of_kind(*kind, index as u32 + 1, 60))
            .collect();
        show(&mut app, frame(vec![], monsters));

        for (index, (_, sheet, size)) in kinds.iter().enumerate() {
            let id = index as u32 + 1;
            let shown = monster_look_of(&app, id).0;
            assert_eq!(
                (shown.sheet, shown.shaded, shown.row, shown.cell),
                (*sheet, false, 0, 0),
                "monster {id}"
            );
            let root = monster_entity(&app, id);
            let sprite = body(&app, root);
            assert_eq!(
                sprite.color,
                Color::WHITE,
                "a monster keeps the colours it is drawn in"
            );
            let cell = sheet.spec().cell;
            assert_eq!(
                (cell.x as f32, cell.y as f32),
                (size.x, size.y),
                "the cell of {sheet:?} is the body box that lays out its bar"
            );
        }
        let sizes: Vec<_> = kinds
            .iter()
            .map(|(_, sheet, _)| sheet.spec().cell)
            .collect();
        assert!(
            sizes[2].x > sizes[0].x && sizes[2].y > sizes[0].y,
            "a sapper is bigger than a grunt"
        );
        assert!(
            sizes[1].x < sizes[0].x && sizes[1].y < sizes[0].y,
            "a runner is smaller"
        );
        assert!(
            sizes[3].y > sizes[0].y,
            "a scarecrow is taller than a grunt"
        );
        assert!(
            sizes[4].x > sizes[2].x && sizes[4].y > sizes[2].y,
            "the boss is the biggest"
        );
    }

    #[test]
    fn a_scarecrow_has_one_cell_and_never_shows_an_hp_bar_while_a_hurt_grunt_does() {
        let mut app = app();
        show(
            &mut app,
            frame(
                vec![],
                vec![
                    monster(1, 3.0, 3.0, 10),
                    of_kind(WireMonsterKind::Scarecrow, 2, 10),
                ],
            ),
        );

        assert_eq!(
            monster_look_of(&app, 1).1,
            Visibility::Inherited,
            "a hurt grunt shows its bar"
        );
        assert_eq!(
            monster_look_of(&app, 2).1,
            Visibility::Hidden,
            "a scarecrow never does"
        );
        assert_eq!(
            Sheet::Scarecrow.spec().rows,
            &[1],
            "one cell, it never walks"
        );
    }

    #[test]
    fn a_runner_and_a_sapper_show_a_bar_only_once_hurt() {
        let mut app = app();
        let tuning = caravan_rules::Tuning::default();
        for (kind, max_hp) in [
            (WireMonsterKind::Runner, tuning.monsters.runner.max_hp),
            (WireMonsterKind::Sapper, tuning.monsters.sapper.max_hp),
        ] {
            show(&mut app, frame(vec![], vec![of_kind(kind, 2, max_hp)]));
            assert_eq!(
                monster_look_of(&app, 2).1,
                Visibility::Hidden,
                "{kind:?} whole"
            );

            show(&mut app, frame(vec![], vec![of_kind(kind, 2, max_hp - 1)]));
            assert_eq!(
                monster_look_of(&app, 2).1,
                Visibility::Inherited,
                "{kind:?} hurt"
            );
        }
        let scene = app.world().resource::<Scene>();
        let radius = |kind| scene.monster(kind).unwrap().footprint.radius;
        assert!(radius(WireMonsterKind::Runner) < radius(WireMonsterKind::Grunt));
        assert_eq!(
            radius(WireMonsterKind::Sapper),
            radius(WireMonsterKind::Grunt),
            "the sapper walks with the grunt's body, so only the drawn size differs"
        );
    }

    #[test]
    fn a_monster_under_an_effect_is_drawn_from_the_shaded_picture_in_the_colour_of_the_effect_and_gets_its_own_back_when_it_ends()
     {
        let mut app = app();
        let afflicted = |kind, stunned, slowed, bleeding| MonsterView {
            kind,
            effects: WireMonsterEffects {
                stunned,
                slowed,
                bleeding,
            },
            ..monster(1, 3.0, 3.0, 60)
        };
        let one_monster = |view: MonsterView| frame(vec![], vec![view]);
        let seen = |app: &App| {
            let root = monster_entity(app, 1);
            (located(app, root), body(app, root).color)
        };
        let (grunt, scarecrow) = (WireMonsterKind::Grunt, WireMonsterKind::Scarecrow);

        show(&mut app, one_monster(afflicted(grunt, false, false, false)));
        assert_eq!(
            seen(&app),
            (
                Located {
                    sheet: Sheet::Grunt,
                    shaded: false,
                    row: 0,
                    cell: 0
                },
                Color::WHITE
            ),
            "no effect, its own colours"
        );

        for (effects, color) in [
            ((false, false, true), config::EFFECT_BLEED),
            ((false, true, true), config::EFFECT_SLOW),
            ((true, true, true), config::EFFECT_STUN),
        ] {
            show(
                &mut app,
                one_monster(afflicted(grunt, effects.0, effects.1, effects.2)),
            );
            let (located, tinted) = seen(&app);
            assert_eq!(
                (located.sheet, located.shaded),
                (Sheet::Grunt, true),
                "{effects:?}"
            );
            assert_eq!(
                tinted, color,
                "the first of stun, slow and bleed wins: {effects:?}"
            );
        }

        show(&mut app, one_monster(afflicted(grunt, false, false, false)));
        assert_eq!(
            seen(&app),
            (
                Located {
                    sheet: Sheet::Grunt,
                    shaded: false,
                    row: 0,
                    cell: 0
                },
                Color::WHITE
            ),
            "the effect ended, its own picture and colours are back"
        );

        show(
            &mut app,
            one_monster(afflicted(scarecrow, false, false, true)),
        );
        let (located, tinted) = seen(&app);
        assert_eq!((located.sheet, located.shaded), (Sheet::Scarecrow, true));
        assert_eq!(
            tinted,
            config::EFFECT_BLEED,
            "a scarecrow wears the same colours"
        );
        show(
            &mut app,
            one_monster(afflicted(scarecrow, false, false, false)),
        );
        assert_eq!(seen(&app).1, Color::WHITE);
        let [stun, slow, bleed] = [ShownEffect::Stun, ShownEffect::Slow, ShownEffect::Bleed]
            .map(|effect| tint_color(Tint::Effect(effect)));
        assert!(stun != slow && slow != bleed && stun != bleed);
    }

    #[test]
    fn a_character_faces_the_side_it_looks_toward_and_keeps_the_side_when_it_looks_straight_up_the_screen()
     {
        let mut app = app();
        let facing = |facing: Ground| MonsterView {
            facing,
            ..monster(1, 3.0, 3.0, 60)
        };
        let flipped = |app: &App| body(app, monster_entity(app, 1)).flip_x;

        show(&mut app, frame(vec![], vec![facing(Ground::new(1.0, 0.0))]));
        assert!(!flipped(&app), "east is the right of the screen");
        show(&mut app, frame(vec![], vec![facing(Ground::new(0.0, 1.0))]));
        assert!(flipped(&app), "north is the left of the screen");
        let straight_up = std::f32::consts::FRAC_1_SQRT_2;
        show(
            &mut app,
            frame(vec![], vec![facing(Ground::new(straight_up, straight_up))]),
        );
        assert!(flipped(&app), "straight up keeps the left");
        show(
            &mut app,
            frame(vec![], vec![facing(Ground::new(0.0, -1.0))]),
        );
        assert!(!flipped(&app), "south is the right of the screen");
        show(
            &mut app,
            frame(vec![], vec![facing(Ground::new(straight_up, straight_up))]),
        );
        assert!(!flipped(&app), "straight up keeps the right");
    }

    #[test]
    fn a_walking_character_goes_through_the_cells_of_its_picture_and_a_standing_one_stays_on_the_first()
     {
        let mut app = app();
        let at = |x: f32| frame(vec![], vec![monster(1, x, 3.0, 60)]);
        // 시험의 시계는 프레임마다 0.1초 가고 걷는 칸은 0.18초마다 바뀝니다.
        let mut cells = Vec::new();
        for step in 0..8 {
            show(&mut app, at(3.0 + step as f32 * 0.2));
            cells.push(located(&app, monster_entity(&app, 1)).cell);
        }
        assert_eq!(cells[0], 0, "the first frame has nothing to compare with");
        assert!(cells.contains(&0) && cells.contains(&1), "{cells:?}");
        assert!(
            cells.windows(2).any(|pair| pair[0] != pair[1]),
            "the cell changes while it walks: {cells:?}"
        );
        assert!(
            f64::from(FRAME.as_secs_f32()) < WALK_CELL_SECS,
            "the clock of the test is finer than the step of the walk"
        );

        // 멈추면 잠시 뒤에 첫 칸으로 돌아와서 그대로 있습니다.
        for _ in 0..8 {
            show(&mut app, at(4.6));
        }
        for _ in 0..4 {
            show(&mut app, at(4.6));
            assert_eq!(located(&app, monster_entity(&app, 1)).cell, 0);
        }
    }

    #[test]
    fn two_monsters_whose_numbers_differ_by_one_or_two_change_their_cells_in_different_frames_when_they_walk_side_by_side()
     {
        for (first, second) in [(1, 2), (1, 3)] {
            let mut app = app();
            let pair = |x: f32| {
                frame(
                    vec![],
                    vec![monster(first, x, 3.0, 60), monster(second, x, 5.0, 60)],
                )
            };
            let cells =
                |app: &App| [first, second].map(|id| located(app, monster_entity(app, id)).cell);
            // 처음 본 프레임은 걷는 것으로 보지 않으므로, 걷는 칸이 정해진 뒤의 프레임부터 비교합니다.
            for step in 0..3 {
                show(&mut app, pair(3.0 + step as f32 * 0.2));
            }
            let mut before = cells(&app);
            let (mut first_changes, mut second_changes) = (Vec::new(), Vec::new());
            for step in 3..11 {
                show(&mut app, pair(3.0 + step as f32 * 0.2));
                let now = cells(&app);
                first_changes.push(now[0] != before[0]);
                second_changes.push(now[1] != before[1]);
                before = now;
            }
            assert!(first_changes.contains(&true) && second_changes.contains(&true));
            assert_ne!(
                first_changes, second_changes,
                "{first} and {second} changed their cells in the same frames"
            );
        }
    }

    #[test]
    fn a_picture_is_the_only_part_of_a_character_drawn_from_a_file_and_the_bar_and_the_mark_stay_shapes()
     {
        let mut app = app();
        show(
            &mut app,
            frame(
                vec![player(YOU, 12.0, 9.0, alive(100))],
                vec![monster(1, 3.0, 3.0, 20)],
            ),
        );
        for root in [player_entity(&app, YOU), monster_entity(&app, 1)] {
            let parts = *app.world().get::<Parts>(root).unwrap();
            assert!(app.world().get::<Sprite>(parts.body).is_some());
            assert!(
                app.world()
                    .get::<MeshMaterial2d<ColorMaterial>>(parts.body)
                    .is_none(),
                "the body is not painted in the colour of a shape"
            );
            for bar in parts.bar.entities() {
                assert!(
                    app.world().get::<Mesh2d>(bar).is_some(),
                    "the bar is a shape"
                );
            }
            assert!(
                app.world().get::<Mesh2d>(root).is_some(),
                "the shadow shows the footprint"
            );
            let children = app.world().get::<Children>(root).unwrap();
            let drawn_from_a_file = children
                .iter()
                .filter(|child| app.world().get::<Sprite>(*child).is_some())
                .count();
            assert_eq!(drawn_from_a_file, 1, "only the body");
        }
    }

    #[test]
    fn a_bar_for_a_player_whose_max_hp_is_zero_is_empty_and_has_a_valid_position() {
        let mut app = app();
        let broken = WireLife::Alive {
            hp: 0,
            max_hp: 0,
            carried: 0,
            stamina_points: 16_000,
            interaction: None,
            build_refusal: None,
            buffs: WireBuffs::NONE,
        };
        show(
            &mut app,
            frame(vec![player(YOU, 12.0, 9.0, broken)], vec![]),
        );

        let root = app
            .world()
            .resource::<Spawned>()
            .players
            .entity_of(YOU)
            .unwrap();
        let parts = *app.world().get::<Parts>(root).unwrap();
        let [_, fill] = parts.bar.entities();
        let transform = app.world().get::<Transform>(fill).unwrap();
        assert!(transform.translation.is_finite() && transform.scale.is_finite());
    }

    #[test]
    fn a_player_of_another_team_wears_the_colour_of_the_seat_like_everyone_else() {
        let mut app = app();
        let rival = PlayerView {
            team: Team(2),
            ..player(3, 9.0, 12.0, alive(100))
        };
        show(
            &mut app,
            frame(
                vec![
                    player(YOU, 12.0, 9.0, alive(100)),
                    player(2, 8.0, 12.0, alive(100)),
                    rival,
                ],
                vec![],
            ),
        );

        for id in [2, 3] {
            assert_eq!(
                body(&app, player_entity(&app, id)).color,
                config::SEATS[Seat::of(id).index()],
                "player {id}"
            );
        }
    }
}
