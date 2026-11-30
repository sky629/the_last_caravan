//! 화면 위의 HUD입니다 (Bevy UI). 무엇을 표시할지는 `caravan_client_core::Hud`가 정하고, 이 파일은 그 값을 노드에 옮깁니다.
//! 크기와 자리의 수치는 `layout`에 있습니다.
//!
//! 위쪽은 가로 한 줄이고 세 덩어리입니다. 왼쪽에 내 HP와 달리기 게이지, 마차, 동료의 막대(막대마다 그 플레이어의 자리의 색의 띠)가 있고,
//! 가운데에 보스가 나와 있는 동안의 보스 HP 막대와 새 단계가 시작될 때의 할 일 한 줄이 있고,
//! 오른쪽에 날과 낮밤, 낮의 남은 시간이나 무리 번호, 원정 번호, 보관함의 자원, 내가 든 자원, 내가 받은 버프의 이름이 있습니다.
//! 야영지에서는 오른쪽에 방 코드와 `C` 안내, 자리의 색으로 쓴 준비 목록, 시작까지 남은 시간이 더 있습니다.
//! 오른쪽의 긴 문구(자원을 가득 들었을 때의 안내와 시작까지 남은 시간)는 `layout::RIGHT_LINE_WIDTH`에서 줄을 바꿉니다.
//!
//! 아래에는 위에서부터 출혈 시간과 건설과 수리의 거절 이유와 진행 막대(가운데), 조작 바(칸 열 개, 서버가 지금 받아 주는 조작은 밝고 아닌 것은 어둡습니다),
//! 상태 줄(접속 상태와 방 코드가 왼쪽, `H`와 `Esc`의 안내가 오른쪽)이 있습니다.
//! 화면 가운데의 무대는 왼쪽의 막대 셋과 가운데의 보스 막대와 할 일 한 줄의 아래에서 시작하고 조작 바 위에서 끝나며, 접속을 기다리는 안내와 보스가 온다는 경고와 원정의 결과(성공 여부, 요약, 개인별 기록의 표, 확인 안내)가 놓입니다.
//! 조작법 창(`H`)과 나가기 확인 창(`Esc`)은 같은 무대의 가운데에 뜨고, 둘은 함께 떠 있지 않습니다.
//!
//! 그리는 순서는 `compute`가 이번 프레임의 `Hud`를 `ShownHud`에 넣고, 이어서 글자, 막대, 조작 바, 창을 각각 맞추는 시스템이 `ShownHud`를 읽습니다.

use bevy::ecs::schedule::ScheduleConfigs;
use bevy::ecs::system::ScheduleSystem;
use bevy::prelude::*;
use bevy::text::{Justify, LineHeight, TextLayout};
use caravan_client_core::{BannerTone, CellState, Hud, Invite, Meter, SLOT_COUNT, Seat, Tone};

use crate::config;
use crate::layout::{self, HUGE, LARGE, MEDIUM, SMALL};
use crate::net::{ClientFlow, CurrentFrame, InviteFlash};

const PANEL_BACK: Color = Color::srgba(0.0, 0.0, 0.0, 0.55);
/// 결과 화면과 나가기 확인 창과 조작법 창의 뒤판입니다. 뒤의 세계와 이름표가 줄 사이에 비치지 않도록 불투명합니다.
const DIALOG_BACK: Color = Color::srgb(0.03, 0.04, 0.02);
const TEXT: Color = Color::srgb(0.92, 0.92, 0.92);
const TEXT_DIM: Color = Color::srgb(0.65, 0.65, 0.68);
const BLEED: Color = Color::srgb(1.0, 0.45, 0.25);

/// 조작 바의 칸 색입니다. 밝은 칸은 키가 노랗고 글자가 밝으며, 어두운 칸은 뒤판도 글자도 어둡습니다.
const CELL_LIT_BACK: Color = Color::srgba(0.13, 0.15, 0.20, 0.88);
const CELL_DARK_BACK: Color = Color::srgba(0.0, 0.0, 0.0, 0.45);
const CELL_HELD_BACK: Color = Color::srgba(0.26, 0.21, 0.07, 0.92);
const KEY_LIT: Color = Color::srgb(1.0, 0.85, 0.35);
const DARK_TEXT: Color = Color::srgb(0.42, 0.42, 0.45);
const HELD_OUTLINE: Color = Color::srgb(0.98, 0.80, 0.30);
/// 든 무기 칸의 테두리 두께입니다. 테두리는 칸 밖에 그려지므로 칸의 폭을 바꾸지 않습니다.
const HELD_OUTLINE_WIDTH: f32 = 2.0;

fn tone_color(tone: Tone) -> Color {
    match tone {
        Tone::Health => Color::srgb(0.30, 0.78, 0.35),
        Tone::Wagon => Color::srgb(0.80, 0.52, 0.24),
        Tone::Progress => Color::srgb(0.95, 0.80, 0.25),
        Tone::Stamina => Color::srgb(0.30, 0.62, 0.92),
        Tone::Downed => Color::srgb(0.90, 0.40, 0.15),
        Tone::Gone => Color::srgb(0.38, 0.38, 0.40),
        Tone::Boss => Color::srgb(0.78, 0.12, 0.20),
    }
}

fn banner_color(tone: BannerTone) -> Color {
    match tone {
        BannerTone::Info => TEXT,
        BannerTone::Good => Color::srgb(0.45, 1.0, 0.55),
        BannerTone::Bad => Color::srgb(1.0, 0.42, 0.36),
    }
}

/// 조작 바의 한 칸이 보이는 모습입니다.
struct CellLook {
    back: Color,
    key: Color,
    label: Color,
    outline: Color,
}

fn cell_look(state: CellState) -> CellLook {
    match state {
        CellState::Active => CellLook {
            back: CELL_LIT_BACK,
            key: KEY_LIT,
            label: TEXT,
            outline: Color::NONE,
        },
        CellState::Inactive => CellLook {
            back: CELL_DARK_BACK,
            key: DARK_TEXT,
            label: DARK_TEXT,
            outline: Color::NONE,
        },
        CellState::Held => CellLook {
            back: CELL_HELD_BACK,
            key: KEY_LIT,
            label: TEXT,
            outline: HELD_OUTLINE,
        },
    }
}

/// 막대 하나를 이루는 노드들입니다. 뒤판은 값이 생기면 `draw_meters`가 보여 줍니다.
#[derive(Clone, Copy)]
struct MeterIds {
    back: Entity,
    fill: Entity,
    label: Entity,
    /// 막대 왼쪽 끝의 자리의 색의 띠입니다. 어느 플레이어의 막대인지 알 때만 보입니다.
    chip: Entity,
}

/// 조작 바의 칸 하나를 이루는 노드들입니다.
#[derive(Clone, Copy)]
struct BarSlot {
    cell: Entity,
    key: Entity,
    label: Entity,
}

/// 갱신할 노드들의 목록입니다. 시작할 때 만든 것은 처음부터 있고, 동료의 막대와 준비 목록의 줄은 입장한 뒤에 정해집니다.
#[derive(Resource)]
pub struct HudNodes {
    connection: Entity,
    room: Entity,
    /// 조작법 창과 나가기의 키 안내입니다.
    keys: Entity,
    expedition: Entity,
    day: Entity,
    timer: Entity,
    stash: Entity,
    carry: Entity,
    /// 내가 받은 버프의 이름입니다.
    buffs: Entity,
    /// 야영지의 방 코드와 `C` 안내입니다.
    camp_room: Entity,
    /// 야영지의 준비 목록입니다. 한 줄씩 담는 상자이고, 줄은 방의 정원만큼 입장한 뒤에 만듭니다.
    camp_rows_box: Entity,
    camp_rows: Vec<Entity>,
    camp_countdown: Entity,
    /// 새 단계가 시작될 때의 할 일 한 줄입니다. 글자가 없으면 판이 숨습니다.
    goal_panel: Entity,
    goal: Entity,
    bleed: Entity,
    refusal: Entity,
    banner_title: Entity,
    result_panel: Entity,
    result_title: Entity,
    result_summary: Entity,
    /// 개인별 기록의 표입니다. 한 노드에 줄바꿈으로 이은 여러 줄이고, 글꼴의 글자 너비가 같아서 칸이 세로로 나란히 섭니다.
    result_table: Entity,
    result_action: Entity,
    result_countdown: Entity,
    leave_overlay: Entity,
    leave_title: Entity,
    leave_action: Entity,
    help_overlay: Entity,
    /// 조작법 창의 두 열입니다. 키의 열과 하는 일의 열이고, 각각 줄바꿈으로 이은 여러 줄이라서 같은 줄끼리 나란히 섭니다.
    help_keys: Entity,
    help_what: Entity,
    bar: Vec<BarSlot>,
    me: MeterIds,
    stamina: MeterIds,
    wagon: MeterIds,
    boss: MeterIds,
    action: MeterIds,
    allies_panel: Entity,
    allies: Vec<MeterIds>,
    roster_built: bool,
}

/// 이번 프레임에 그릴 HUD입니다. `compute`가 만들고, 그리는 시스템들이 읽습니다.
#[derive(Resource)]
pub struct ShownHud(Hud);

impl Default for ShownHud {
    fn default() -> Self {
        ShownHud(Hud::none())
    }
}

/// 글자 크기에 맞춘 그림자의 거리입니다. 크기 18마다 1픽셀입니다.
fn shadow_offset(size: f32) -> f32 {
    (size / 18.0).round().max(1.0)
}

/// 한 줄 글자입니다. 칸의 폭에 딱 맞는 글자가 줄을 바꾸지 않게 합니다.
fn text_node(commands: &mut Commands, size: f32, color: Color) -> Entity {
    commands
        .spawn((
            Text::new(""),
            TextFont {
                font_size: FontSize::Px(size),
                ..default()
            },
            LineHeight::RelativeToFont(layout::LINE),
            TextLayout::no_wrap(),
            TextColor(color),
            TextShadow {
                offset: Vec2::splat(shadow_offset(size)),
                ..default()
            },
        ))
        .id()
}

/// 오른쪽 덩어리의 글자입니다. 문구가 `RIGHT_LINE_WIDTH`보다 길면 줄을 바꾸고, 줄바꿈한 줄도 오른쪽 끝에 맞춥니다.
fn right_wrapped_text_node(commands: &mut Commands, size: f32, color: Color) -> Entity {
    let node = text_node(commands, size, color);
    commands.entity(node).insert((
        TextLayout::justify(Justify::Right),
        Node {
            max_width: px(layout::RIGHT_LINE_WIDTH),
            ..default()
        },
    ));
    node
}

/// 가운데 맞춤으로 줄을 바꾸는 글자입니다. 할 일 한 줄이 남은 폭보다 길면 줄을 바꿉니다.
fn wrapped_text_node(commands: &mut Commands, size: f32, color: Color) -> Entity {
    let node = text_node(commands, size, color);
    commands
        .entity(node)
        .insert(TextLayout::justify(Justify::Center));
    node
}

/// 막대 하나를 만듭니다. 처음에는 숨겨져 있고, 값이 생기면 `draw_meters`가 보여 줍니다.
fn meter_node(commands: &mut Commands, width: Val, max_width: Val) -> MeterIds {
    let fill = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                height: percent(100),
                width: percent(0),
                ..default()
            },
            BackgroundColor(tone_color(Tone::Health)),
        ))
        .id();
    let chip = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                height: percent(100),
                width: px(layout::SEAT_CHIP_WIDTH),
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::NONE),
        ))
        .id();
    let label = text_node(commands, SMALL, TEXT);
    let back = commands
        .spawn((
            Node {
                width,
                max_width,
                height: px(layout::METER_HEIGHT),
                display: Display::None,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(PANEL_BACK),
        ))
        .add_children(&[fill, chip, label])
        .id();
    MeterIds {
        back,
        fill,
        label,
        chip,
    }
}

fn column(position: Node) -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        ..position
    }
}

/// 조작 바의 칸 하나를 만듭니다. 폭은 그 자리에 들어가는 가장 긴 글자에 맞추어 고정합니다.
fn bar_slot(commands: &mut Commands, slot: usize) -> BarSlot {
    let key = text_node(commands, SMALL, KEY_LIT);
    let label = text_node(commands, SMALL, TEXT);
    let cell = commands
        .spawn((
            Node {
                width: px(layout::slot_width(slot)),
                height: px(layout::BAR_HEIGHT),
                flex_shrink: 0.0,
                padding: UiRect::axes(px(layout::BAR_PAD_X), px(layout::BAR_PAD_Y)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::NONE),
            Outline::new(px(HELD_OUTLINE_WIDTH), px(0), Color::NONE),
        ))
        .add_children(&[key, label])
        .id();
    BarSlot { cell, key, label }
}

/// 무대와 같은 자리를 차지하는 판입니다. 위쪽 줄의 아래에서 조작 바의 위까지이고, 안의 것을 가운데에 놓습니다.
fn stage_node() -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(0),
        right: px(0),
        top: px(layout::STAGE_TOP),
        bottom: px(layout::STAGE_BOTTOM),
        flex_direction: FlexDirection::Column,
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        row_gap: px(layout::RESULT_GAP),
        ..default()
    }
}

/// 시작할 때 한 번 실행해서 HUD의 노드를 만듭니다.
pub fn setup(mut commands: Commands) {
    let me = meter_node(&mut commands, px(layout::METER_WIDTH), Val::Auto);
    let stamina = meter_node(&mut commands, px(layout::METER_WIDTH), Val::Auto);
    let wagon = meter_node(&mut commands, px(layout::METER_WIDTH), Val::Auto);
    let allies_panel = commands
        .spawn(column(Node {
            row_gap: px(layout::METER_GAP),
            ..default()
        }))
        .id();
    let left = commands
        .spawn(column(Node {
            row_gap: px(layout::METER_GAP),
            flex_shrink: 0.0,
            ..default()
        }))
        .add_children(&[me.back, stamina.back, wagon.back, allies_panel])
        .id();

    // 가운데: 보스의 HP와 할 일 한 줄. 남은 폭을 쓰고, 폭이 모자라면 막대가 줄고 글자가 줄을 바꿉니다.
    let boss = meter_node(&mut commands, percent(100), px(layout::BOSS_WIDTH));
    let goal = wrapped_text_node(&mut commands, MEDIUM, TEXT);
    let goal_panel = commands
        .spawn((
            Node {
                display: Display::None,
                max_width: percent(100),
                padding: UiRect::axes(px(layout::WINDOW_GAP), px(layout::WINDOW_GAP / 2.0)),
                ..default()
            },
            BackgroundColor(PANEL_BACK),
        ))
        .add_child(goal)
        .id();
    let middle = commands
        .spawn(column(Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            min_width: px(0),
            align_items: AlignItems::Center,
            row_gap: px(layout::WINDOW_GAP),
            ..default()
        }))
        .add_children(&[boss.back, goal_panel])
        .id();

    // 오른쪽: 날과 낮밤, 낮의 남은 시간이나 무리 번호, 원정 번호, 보관함, 내가 든 자원, 내가 받은 버프. 야영지에서는 방 코드와 준비 목록이 이어집니다.
    let day = text_node(&mut commands, MEDIUM, TEXT);
    let timer = text_node(&mut commands, SMALL, TEXT);
    let expedition = text_node(&mut commands, SMALL, TEXT_DIM);
    let stash = text_node(&mut commands, SMALL, TEXT);
    let carry = right_wrapped_text_node(&mut commands, SMALL, TEXT);
    let buffs = text_node(&mut commands, SMALL, TEXT);
    let camp_room = text_node(&mut commands, SMALL, TEXT);
    let camp_rows_box = commands
        .spawn(column(Node {
            align_items: AlignItems::FlexEnd,
            margin: UiRect::top(px(14)),
            ..default()
        }))
        .id();
    let camp_countdown = right_wrapped_text_node(&mut commands, MEDIUM, TEXT);
    let right = commands
        .spawn(column(Node {
            align_items: AlignItems::FlexEnd,
            flex_shrink: 0.0,
            ..default()
        }))
        .add_children(&[
            day,
            timer,
            expedition,
            stash,
            carry,
            buffs,
            camp_room,
            camp_rows_box,
            camp_countdown,
        ])
        .id();

    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            top: px(0),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::FlexStart,
            column_gap: px(layout::TOP_GAP),
            padding: UiRect {
                left: px(layout::TOP_PAD_LEFT),
                right: px(layout::TOP_PAD_RIGHT),
                top: px(layout::TOP_PAD),
                bottom: px(0),
            },
            ..default()
        })
        .add_children(&[left, middle, right]);

    // 아래 가운데: 출혈 시간, 건설과 수리의 거절 이유, 부활이나 수리나 건설의 진행 막대. 조작 바 위에 놓입니다.
    let bleed = text_node(&mut commands, MEDIUM, BLEED);
    let refusal = text_node(&mut commands, MEDIUM, BLEED);
    let action = meter_node(&mut commands, px(layout::ACTION_WIDTH), Val::Auto);
    commands
        .spawn(column(Node {
            position_type: PositionType::Absolute,
            bottom: px(layout::STAGE_BOTTOM),
            width: percent(100),
            align_items: AlignItems::Center,
            row_gap: px(6),
            ..default()
        }))
        .add_children(&[bleed, refusal, action.back]);

    // 조작 바: 칸 열 개이고, 지금 단계에 없는 칸은 숨습니다.
    let bar: Vec<BarSlot> = (0..SLOT_COUNT)
        .map(|slot| bar_slot(&mut commands, slot))
        .collect();
    let cells: Vec<Entity> = bar.iter().map(|slot| slot.cell).collect();
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            bottom: px(layout::BAR_BOTTOM),
            left: px(0),
            width: percent(100),
            padding: UiRect::horizontal(px(layout::BAR_MARGIN)),
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::Center,
            column_gap: px(layout::BAR_GAP),
            ..default()
        })
        .add_children(&cells);

    // 상태 줄: 접속 상태와 방 코드가 왼쪽, 조작법 창과 나가기의 키 안내가 오른쪽입니다.
    let connection = text_node(&mut commands, SMALL, TEXT_DIM);
    let room = text_node(&mut commands, SMALL, TEXT);
    let keys = text_node(&mut commands, SMALL, TEXT_DIM);
    let status_left = commands
        .spawn(Node {
            column_gap: px(24),
            ..default()
        })
        .add_children(&[connection, room])
        .id();
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            bottom: px(layout::STATUS_BOTTOM),
            left: px(12),
            right: px(12),
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        })
        .add_children(&[status_left, keys]);

    // 무대: 접속과 첫 스냅샷을 기다리는 안내, 보스가 온다는 경고, 원정의 결과.
    let banner_title = text_node(&mut commands, HUGE, TEXT);
    let result_title = text_node(&mut commands, HUGE, TEXT);
    let result_summary = text_node(&mut commands, MEDIUM, TEXT);
    let result_table = text_node(&mut commands, SMALL, TEXT);
    let result_action = text_node(&mut commands, MEDIUM, TEXT);
    let result_countdown = text_node(&mut commands, SMALL, TEXT_DIM);
    let result_panel = commands
        .spawn((
            column(Node {
                display: Display::None,
                align_items: AlignItems::Center,
                row_gap: px(layout::RESULT_GAP),
                padding: UiRect::axes(px(layout::RESULT_PAD_X), px(layout::WINDOW_PAD_Y)),
                ..default()
            }),
            BackgroundColor(DIALOG_BACK),
        ))
        .add_children(&[
            result_title,
            result_summary,
            result_table,
            result_action,
            result_countdown,
        ])
        .id();
    commands
        .spawn(stage_node())
        .add_children(&[banner_title, result_panel]);

    // 나가기 확인 창과 조작법 창입니다. 결과 화면 위에도 뜨도록 무대와 따로 맨 위에 놓습니다.
    let leave_title = text_node(&mut commands, LARGE, TEXT);
    let leave_action = text_node(&mut commands, MEDIUM, TEXT);
    let leave_overlay = commands
        .spawn((
            Node {
                display: Display::None,
                ..stage_node()
            },
            GlobalZIndex(1),
        ))
        .id();
    let leave_panel = commands
        .spawn((
            column(Node {
                align_items: AlignItems::Center,
                row_gap: px(layout::LEAVE_GAP),
                padding: UiRect::axes(px(layout::LEAVE_PAD_X), px(layout::LEAVE_PAD_Y)),
                ..default()
            }),
            BackgroundColor(DIALOG_BACK),
        ))
        .add_children(&[leave_title, leave_action])
        .id();
    commands.entity(leave_overlay).add_child(leave_panel);

    let help_keys = text_node(&mut commands, SMALL, KEY_LIT);
    let help_what = text_node(&mut commands, SMALL, TEXT);
    let help_overlay = commands
        .spawn((
            Node {
                display: Display::None,
                ..stage_node()
            },
            GlobalZIndex(1),
        ))
        .id();
    let help_rows = commands
        .spawn(Node {
            column_gap: px(layout::HELP_COLUMN_GAP),
            ..default()
        })
        .add_children(&[help_keys, help_what])
        .id();
    let help_panel = commands
        .spawn((
            column(Node {
                align_items: AlignItems::Center,
                row_gap: px(layout::WINDOW_GAP),
                padding: UiRect::axes(px(layout::WINDOW_PAD_X), px(layout::WINDOW_PAD_Y)),
                ..default()
            }),
            BackgroundColor(DIALOG_BACK),
        ))
        .add_child(help_rows)
        .id();
    commands.entity(help_overlay).add_child(help_panel);

    commands.insert_resource(HudNodes {
        connection,
        room,
        keys,
        expedition,
        day,
        timer,
        stash,
        carry,
        buffs,
        camp_room,
        camp_rows_box,
        camp_rows: Vec::new(),
        camp_countdown,
        goal_panel,
        goal,
        bleed,
        refusal,
        banner_title,
        result_panel,
        result_title,
        result_summary,
        result_table,
        result_action,
        result_countdown,
        leave_overlay,
        leave_title,
        leave_action,
        help_overlay,
        help_keys,
        help_what,
        bar,
        me,
        stamina,
        wagon,
        boss,
        action,
        allies_panel,
        allies: Vec::new(),
        roster_built: false,
    });
}

/// 입장한 직후 한 번, 동료의 막대와 야영지의 준비 목록의 줄을 만듭니다.
/// 수는 `Welcome`이 알려 준 방의 정원에서 정합니다. `Session`이 입장할 때 정원의 상한을 확인했으므로 그대로 믿습니다.
pub fn build_roster(mut commands: Commands, flow: Res<ClientFlow>, mut nodes: ResMut<HudNodes>) {
    if nodes.roster_built {
        return;
    }
    let Some(joined) = flow.joined() else {
        return;
    };
    // 내 막대는 따로 있으므로 동료 막대는 정원보다 하나 적습니다.
    let ally_rows = (joined.welcome.capacity as usize).saturating_sub(1);
    for _ in 0..ally_rows {
        let row = meter_node(&mut commands, px(layout::METER_WIDTH), Val::Auto);
        commands.entity(nodes.allies_panel).add_child(row.back);
        nodes.allies.push(row);
    }
    for _ in 0..joined.welcome.capacity {
        let row = text_node(&mut commands, SMALL, TEXT);
        commands.entity(nodes.camp_rows_box).add_child(row);
        nodes.camp_rows.push(row);
    }
    nodes.roster_built = true;
}

/// HUD를 그리는 시스템들의 순서입니다. 이번 프레임의 `Hud`를 만들고, 글자, 막대, 조작 바, 창을 차례로 맞춥니다.
pub fn draw() -> ScheduleConfigs<ScheduleSystem> {
    (compute, draw_texts, draw_meters, draw_bar, draw_windows).chain()
}

/// 이번 프레임에 그릴 HUD를 만듭니다.
pub fn compute(
    flow: Res<ClientFlow>,
    frame: Res<CurrentFrame>,
    flash: Res<InviteFlash>,
    time: Res<Time<Real>>,
    mut shown: ResMut<ShownHud>,
) {
    let invite = Invite {
        kind: flow.0.invite_kind(),
        copied: flash.copied(time.elapsed_secs_f64()),
    };
    // 시작 화면에는 방에 관한 값이 없으므로 모든 칸을 비웁니다.
    let hud = match flow.0.session() {
        Some(session) => Hud::of(session, frame.0.as_ref(), invite, flow.0.lang()),
        None => Hud::none(),
    };
    if shown.0 != hud {
        shown.0 = hud;
    }
}

fn set_text(texts: &mut Query<(&mut Text, &mut TextColor)>, entity: Entity, value: &str) {
    if let Ok((mut text, _)) = texts.get_mut(entity)
        && text.0 != value
    {
        text.0 = value.to_string();
    }
}

fn set_text_color(texts: &mut Query<(&mut Text, &mut TextColor)>, entity: Entity, color: Color) {
    if let Ok((_, mut text_color)) = texts.get_mut(entity)
        && text_color.0 != color
    {
        text_color.0 = color;
    }
}

fn set_display(boxes: &mut Query<&mut Node>, entity: Entity, shown: bool) {
    if let Ok(mut node) = boxes.get_mut(entity) {
        let display = if shown { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
}

fn set_back(backs: &mut Query<&mut BackgroundColor>, entity: Entity, color: Color) {
    if let Ok(mut back) = backs.get_mut(entity)
        && back.0 != color
    {
        back.0 = color;
    }
}

/// 글자 노드를 이번 프레임의 `Hud`에 맞춥니다.
pub fn draw_texts(
    shown: Res<ShownHud>,
    nodes: Res<HudNodes>,
    mut texts: Query<(&mut Text, &mut TextColor)>,
) {
    let hud = &shown.0;
    let plain = [
        (nodes.connection, Some(hud.connection.as_str())),
        (nodes.room, hud.room.as_deref()),
        (nodes.keys, hud.keys.as_deref()),
        (nodes.expedition, hud.expedition.as_deref()),
        (nodes.day, hud.day.as_deref()),
        (nodes.timer, hud.timer.as_deref()),
        (nodes.stash, hud.stash.as_deref()),
        (nodes.carry, hud.carry.as_deref()),
        (nodes.buffs, hud.buffs.as_deref()),
        (nodes.goal, hud.goal.as_deref()),
        (nodes.bleed, hud.bleed.as_deref()),
        (nodes.refusal, hud.refusal.as_deref()),
    ];
    for (entity, value) in plain {
        set_text(&mut texts, entity, value.unwrap_or(""));
    }

    let camp = hud.camp.as_ref();
    set_text(
        &mut texts,
        nodes.camp_room,
        camp.map_or("", |panel| panel.room_line.as_str()),
    );
    for (index, row) in nodes.camp_rows.iter().enumerate() {
        match camp.and_then(|panel| panel.rows.get(index)) {
            Some(line) => {
                set_text(&mut texts, *row, &line.text);
                set_text_color(&mut texts, *row, seat_color(line.seat));
            }
            None => set_text(&mut texts, *row, ""),
        }
    }
    set_text(
        &mut texts,
        nodes.camp_countdown,
        camp.and_then(|panel| panel.countdown.as_deref())
            .unwrap_or(""),
    );

    match &hud.banner {
        Some(banner) => {
            set_text(&mut texts, nodes.banner_title, &banner.title);
            set_text_color(&mut texts, nodes.banner_title, banner_color(banner.tone));
        }
        None => set_text(&mut texts, nodes.banner_title, ""),
    }
    match &hud.debrief {
        Some(panel) => {
            set_text(&mut texts, nodes.result_title, &panel.title);
            set_text_color(&mut texts, nodes.result_title, banner_color(panel.tone));
            set_text(
                &mut texts,
                nodes.result_summary,
                panel.summary.as_deref().unwrap_or(""),
            );
            set_text(&mut texts, nodes.result_table, &panel.table.join("\n"));
            set_text(&mut texts, nodes.result_action, &panel.action);
            set_text(&mut texts, nodes.result_countdown, &panel.countdown);
        }
        None => {
            for entity in [
                nodes.result_title,
                nodes.result_summary,
                nodes.result_table,
                nodes.result_action,
                nodes.result_countdown,
            ] {
                set_text(&mut texts, entity, "");
            }
        }
    }

    let leave = hud.leave.as_ref();
    set_text(
        &mut texts,
        nodes.leave_title,
        leave.map_or("", |panel| panel.title.as_str()),
    );
    set_text(
        &mut texts,
        nodes.leave_action,
        leave.map_or("", |panel| panel.action.as_str()),
    );

    let help = hud.help.as_ref();
    let column = |pick: fn(&caravan_client_core::HelpRow) -> &str| {
        help.map_or_else(String::new, |panel| {
            panel.rows.iter().map(pick).collect::<Vec<_>>().join("\n")
        })
    };
    set_text(
        &mut texts,
        nodes.help_keys,
        &column(|row| row.keys.as_str()),
    );
    set_text(
        &mut texts,
        nodes.help_what,
        &column(|row| row.what.as_str()),
    );
}

/// 자리의 색입니다. 캐릭터의 몸통과 같은 색입니다.
fn seat_color(seat: Seat) -> Color {
    config::SEATS[seat.index()]
}

fn show_meter(
    ids: MeterIds,
    meter: Option<&Meter>,
    seat: Option<Seat>,
    boxes: &mut Query<&mut Node>,
    backs: &mut Query<&mut BackgroundColor>,
    texts: &mut Query<(&mut Text, &mut TextColor)>,
) {
    set_display(boxes, ids.back, meter.is_some());
    set_display(boxes, ids.chip, meter.is_some() && seat.is_some());
    let Some(meter) = meter else {
        return;
    };
    if let Some(seat) = seat {
        set_back(backs, ids.chip, seat_color(seat));
    }
    if let Ok(mut fill) = boxes.get_mut(ids.fill) {
        let width = percent(meter.fraction * 100.0);
        if fill.width != width {
            fill.width = width;
        }
    }
    set_back(backs, ids.fill, tone_color(meter.tone));
    set_text(texts, ids.label, &meter.label);
}

/// 막대를 이번 프레임의 `Hud`에 맞춥니다.
pub fn draw_meters(
    shown: Res<ShownHud>,
    nodes: Res<HudNodes>,
    mut boxes: Query<&mut Node>,
    mut backs: Query<&mut BackgroundColor>,
    mut texts: Query<(&mut Text, &mut TextColor)>,
) {
    let hud = &shown.0;
    let plain = [
        (nodes.stamina, hud.stamina.as_ref()),
        (nodes.wagon, hud.wagon.as_ref()),
        (nodes.boss, hud.boss.as_ref()),
        (nodes.action, hud.action.as_ref()),
    ];
    show_meter(
        nodes.me,
        hud.me.as_ref().map(|me| &me.meter),
        hud.me.as_ref().map(|me| me.seat),
        &mut boxes,
        &mut backs,
        &mut texts,
    );
    for (ids, meter) in plain {
        show_meter(ids, meter, None, &mut boxes, &mut backs, &mut texts);
    }
    for (index, ids) in nodes.allies.iter().enumerate() {
        let ally = hud.allies.get(index);
        show_meter(
            *ids,
            ally.map(|ally| &ally.meter),
            ally.map(|ally| ally.seat),
            &mut boxes,
            &mut backs,
            &mut texts,
        );
    }
}

/// 조작 바를 이번 프레임의 `Hud`에 맞춥니다. 단계에 없는 칸은 숨기고, 키가 없는 칸(무기)은 키의 줄을 숨깁니다.
pub fn draw_bar(
    shown: Res<ShownHud>,
    nodes: Res<HudNodes>,
    mut boxes: Query<&mut Node>,
    mut backs: Query<&mut BackgroundColor>,
    mut outlines: Query<&mut Outline>,
    mut texts: Query<(&mut Text, &mut TextColor)>,
) {
    for (index, slot) in nodes.bar.iter().enumerate() {
        let cell = shown.0.bar.as_ref().and_then(|bar| bar.cells.get(index));
        set_display(&mut boxes, slot.cell, cell.is_some());
        let Some(cell) = cell else {
            continue;
        };
        let look = cell_look(cell.state);
        set_back(&mut backs, slot.cell, look.back);
        if let Ok(mut outline) = outlines.get_mut(slot.cell)
            && outline.color != look.outline
        {
            outline.color = look.outline;
        }
        set_display(&mut boxes, slot.key, cell.key.is_some());
        set_text(&mut texts, slot.key, cell.key.as_deref().unwrap_or(""));
        set_text_color(&mut texts, slot.key, look.key);
        set_text(&mut texts, slot.label, &cell.label);
        set_text_color(&mut texts, slot.label, look.label);
    }
}

/// 창과 판의 보임을 이번 프레임의 `Hud`에 맞춥니다.
pub fn draw_windows(shown: Res<ShownHud>, nodes: Res<HudNodes>, mut boxes: Query<&mut Node>) {
    let hud = &shown.0;
    set_display(&mut boxes, nodes.result_panel, hud.debrief.is_some());
    set_display(&mut boxes, nodes.leave_overlay, hud.leave.is_some());
    set_display(&mut boxes, nodes.help_overlay, hud.help.is_some());
    set_display(&mut boxes, nodes.goal_panel, hud.goal.is_some());
}

#[cfg(test)]
mod tests {
    use super::*;
    use caravan_client_core::{Controls, Frame, PlayerView, RoomKey};
    use caravan_protocol::{
        WireBuffs, WireLife, WireLoadout, WireNightStep, WirePhase, WirePrompt, WireStructureKind,
        WireWeaponKind,
    };
    use caravan_rules::{Team, Vec2 as Ground};

    use crate::testing::{
        YOU, alive_player, deliver_phase, deliver_roster, empty_frame, joined_flow,
    };

    fn drawn() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<CurrentFrame>()
            .init_resource::<InviteFlash>()
            .init_resource::<ShownHud>()
            .insert_resource(joined_flow())
            .add_systems(Startup, setup)
            .add_systems(Update, (build_roster, draw()).chain());
        app.update();
        app
    }

    fn text_of(app: &App, pick: impl Fn(&HudNodes) -> Entity) -> String {
        let entity = pick(app.world().resource::<HudNodes>());
        app.world().get::<Text>(entity).unwrap().0.clone()
    }

    fn display_of(app: &App, pick: impl Fn(&HudNodes) -> Entity) -> Display {
        let entity = pick(app.world().resource::<HudNodes>());
        app.world().get::<Node>(entity).unwrap().display
    }

    fn color_of(app: &App, entity: Entity) -> Color {
        app.world().get::<TextColor>(entity).unwrap().0
    }

    fn back_of(app: &App, entity: Entity) -> Color {
        app.world().get::<BackgroundColor>(entity).unwrap().0
    }

    fn press(app: &mut App, key: RoomKey) {
        app.world_mut()
            .resource_mut::<ClientFlow>()
            .0
            .on_room_frame(Some(key), &mut Controls::default());
        app.update();
    }

    fn slot(app: &App, index: usize) -> BarSlot {
        app.world().resource::<HudNodes>().bar[index]
    }

    /// 칸의 키 글자와 하는 일의 글자입니다.
    fn slot_texts(app: &App, index: usize) -> (String, String) {
        let slot = slot(app, index);
        (
            app.world().get::<Text>(slot.key).unwrap().0.clone(),
            app.world().get::<Text>(slot.label).unwrap().0.clone(),
        )
    }

    fn slot_is_shown(app: &App, index: usize) -> bool {
        let cell = slot(app, index).cell;
        app.world().get::<Node>(cell).unwrap().display == Display::Flex
    }

    /// 밤에 내가 `loadout`을 들고 살아 있는 방의 모습입니다.
    fn night_with(loadout: WireLoadout, prompt: Option<WirePrompt>) -> Frame {
        let mut frame = empty_frame(WirePhase::Night {
            day: 1,
            wave_count: 3,
            step: WireNightStep::Fighting { wave: 1 },
        });
        frame.stash = 100;
        frame.players.push(PlayerView {
            id: YOU,
            team: Team::CARAVAN,
            pos: Ground::new(5.0, 5.0),
            facing: Ground::new(1.0, 0.0),
            life: WireLife::Alive {
                hp: 100,
                max_hp: 100,
                carried: 0,
                stamina_points: 16_000,
                interaction: None,
                build_refusal: None,
                buffs: WireBuffs::NONE,
            },
            last_attack: None,
            loadout,
            prompt,
            build_kind: WireStructureKind::Watchtower,
        });
        frame
    }

    fn two_weapons() -> WireLoadout {
        WireLoadout {
            held: WireWeaponKind::Bow,
            spare: Some(WireWeaponKind::Sword),
        }
    }

    fn one_weapon() -> WireLoadout {
        WireLoadout {
            held: WireWeaponKind::Sword,
            spare: None,
        }
    }

    fn show(app: &mut App, frame: Frame) {
        app.world_mut().resource_mut::<CurrentFrame>().0 = Some(frame);
        app.update();
    }

    #[test]
    fn the_bar_writes_the_key_and_the_action_of_every_cell_and_lights_only_what_the_server_accepts()
    {
        let mut app = drawn();
        show(
            &mut app,
            night_with(two_weapons(), Some(WirePrompt::Gather)),
        );

        let expected = [
            ("", "BOW"),
            ("", "SWORD"),
            ("WASD", "MOVE"),
            ("LEFT CLICK", "ATTACK"),
            ("Shift", "SPRINT"),
            ("Q", "SWAP"),
            ("F", "GATHER"),
            ("B", "WATCHTOWER 10 [E]"),
            ("G", "DROP"),
        ];
        for (index, (key, label)) in expected.into_iter().enumerate() {
            assert_eq!(
                slot_texts(&app, index),
                (key.to_string(), label.to_string()),
                "slot {index}"
            );
            assert!(slot_is_shown(&app, index), "slot {index}");
            let cell = slot(&app, index);
            let lit = cell_look(CellState::Active);
            assert_eq!(color_of(&app, cell.label), lit.label, "slot {index}");
            assert_ne!(
                color_of(&app, cell.label),
                cell_look(CellState::Inactive).label
            );
        }
        assert!(
            !slot_is_shown(&app, 9),
            "no ready key during the expedition"
        );

        // 서버가 F로 시작할 일이 없으면 F 칸이 어둡고 글자가 일반 이름으로 돌아갑니다.
        show(&mut app, night_with(two_weapons(), None));
        assert_eq!(
            slot_texts(&app, 6),
            ("F".to_string(), "INTERACT".to_string())
        );
        let dark = cell_look(CellState::Inactive);
        assert_eq!(color_of(&app, slot(&app, 6).label), dark.label);
        assert_eq!(color_of(&app, slot(&app, 6).key), dark.key);
        assert_eq!(back_of(&app, slot(&app, 6).cell), dark.back);
    }

    #[test]
    fn the_swap_and_drop_cells_go_dark_with_one_weapon_and_the_empty_slot_says_so() {
        let mut app = drawn();
        show(&mut app, night_with(two_weapons(), None));
        let lit = cell_look(CellState::Active);
        for index in [5, 8] {
            assert_eq!(
                color_of(&app, slot(&app, index).label),
                lit.label,
                "{index}"
            );
        }

        show(&mut app, night_with(one_weapon(), None));
        let dark = cell_look(CellState::Inactive);
        for index in [1, 5, 8] {
            assert_eq!(
                color_of(&app, slot(&app, index).label),
                dark.label,
                "{index}"
            );
        }
        assert_eq!(slot_texts(&app, 1).1, "EMPTY");
        assert_eq!(slot_texts(&app, 8), ("G".to_string(), "DROP".to_string()));
    }

    #[test]
    fn the_held_weapon_has_an_outline_and_no_key_line_while_the_other_slot_has_neither() {
        let mut app = drawn();
        show(&mut app, night_with(two_weapons(), None));

        let held = slot(&app, 0);
        let spare = slot(&app, 1);
        assert_eq!(
            app.world().get::<Outline>(held.cell).unwrap().color,
            HELD_OUTLINE
        );
        assert_eq!(
            app.world().get::<Outline>(spare.cell).unwrap().color,
            Color::NONE
        );
        for weapon in [held, spare] {
            assert_eq!(
                app.world().get::<Node>(weapon.key).unwrap().display,
                Display::None,
                "a weapon has no key to show"
            );
        }
        assert_eq!(
            app.world().get::<Node>(slot(&app, 2).key).unwrap().display,
            Display::Flex
        );
    }

    #[test]
    fn a_lit_cell_and_a_dark_cell_differ_clearly_in_the_text_and_in_the_back() {
        let (lit, dark) = (cell_look(CellState::Active), cell_look(CellState::Inactive));
        let distance = |a: Color, b: Color| {
            let (a, b) = (a.to_srgba(), b.to_srgba());
            (a.red - b.red)
                .hypot(a.green - b.green)
                .hypot(a.blue - b.blue)
        };
        assert!(distance(lit.label, dark.label) >= 0.4);
        assert!(distance(lit.key, dark.key) >= 0.4);
        assert!(lit.back.to_srgba().alpha > dark.back.to_srgba().alpha);
    }

    #[test]
    fn the_ready_cell_appears_in_the_camp_and_the_confirm_cell_on_the_result_screen() {
        let mut app = drawn();
        let mut camp = empty_frame(WirePhase::Camp {
            ready: vec![],
            starting_in: None,
            struck: vec![],
        });
        camp.players.push(alive_player(YOU));
        show(&mut app, camp);
        assert_eq!(slot_texts(&app, 9), ("R".to_string(), "READY".to_string()));
        assert!(slot_is_shown(&app, 9));

        let mut result = empty_frame(WirePhase::Debrief {
            outcome: caravan_protocol::WireOutcome::Victory,
            secs_left: 30.0,
            confirmed: vec![],
        });
        result.players.push(alive_player(YOU));
        show(&mut app, result);
        assert_eq!(
            slot_texts(&app, 9),
            ("Enter".to_string(), "TO CAMP".to_string())
        );
    }

    #[test]
    fn before_the_first_snapshot_no_cell_is_shown() {
        let app = drawn();
        for index in 0..SLOT_COUNT {
            assert!(!slot_is_shown(&app, index), "slot {index}");
        }
    }

    #[test]
    fn the_leave_prompt_is_drawn_in_the_middle_while_it_is_open_and_gone_after() {
        let mut app = drawn();
        assert_eq!(display_of(&app, |nodes| nodes.leave_overlay), Display::None);
        assert_eq!(text_of(&app, |nodes| nodes.leave_title), "");

        press(&mut app, RoomKey::Escape);
        assert_eq!(display_of(&app, |nodes| nodes.leave_overlay), Display::Flex);
        assert_eq!(text_of(&app, |nodes| nodes.leave_title), "LEAVE THE ROOM?");
        assert_eq!(
            text_of(&app, |nodes| nodes.leave_action),
            "Enter  LEAVE      Esc  STAY"
        );

        press(&mut app, RoomKey::Escape);
        assert_eq!(display_of(&app, |nodes| nodes.leave_overlay), Display::None);
        assert_eq!(text_of(&app, |nodes| nodes.leave_title), "");
        assert_eq!(text_of(&app, |nodes| nodes.leave_action), "");
    }

    #[test]
    fn the_full_load_line_and_the_countdown_wrap_at_the_line_width_and_line_up_on_the_right() {
        let app = drawn();
        let nodes = app.world().resource::<HudNodes>();
        for node in [nodes.carry, nodes.camp_countdown] {
            assert_eq!(
                app.world().get::<Node>(node).unwrap().max_width,
                px(layout::RIGHT_LINE_WIDTH)
            );
            let text_layout = app.world().get::<TextLayout>(node).unwrap();
            assert_eq!(text_layout.justify, Justify::Right);
            assert_eq!(text_layout.linebreak, bevy::text::LineBreak::WordBoundary);
        }
        for node in [
            nodes.day,
            nodes.timer,
            nodes.expedition,
            nodes.stash,
            nodes.buffs,
        ] {
            assert_eq!(
                app.world().get::<TextLayout>(node).unwrap().linebreak,
                bevy::text::LineBreak::NoWrap,
                "the short lines do not wrap"
            );
        }
    }

    #[test]
    fn h_opens_the_help_window_with_one_row_per_control_and_closes_it() {
        let mut app = drawn();
        assert_eq!(display_of(&app, |nodes| nodes.help_overlay), Display::None);
        assert_eq!(text_of(&app, |nodes| nodes.help_keys), "");

        app.world_mut().resource_mut::<ClientFlow>().0.toggle_help();
        app.update();
        assert_eq!(display_of(&app, |nodes| nodes.help_overlay), Display::Flex);
        let keys = text_of(&app, |nodes| nodes.help_keys);
        let what = text_of(&app, |nodes| nodes.help_what);
        assert_eq!(keys.lines().count(), what.lines().count());
        assert_eq!(
            keys.lines().count(),
            caravan_client_core::Control::ALL.len()
        );
        assert_eq!(keys.lines().next(), Some("WASD"));
        assert_eq!(what.lines().next(), Some("MOVE"));

        app.world_mut().resource_mut::<ClientFlow>().0.toggle_help();
        app.update();
        assert_eq!(display_of(&app, |nodes| nodes.help_overlay), Display::None);
        assert_eq!(text_of(&app, |nodes| nodes.help_keys), "");
    }

    #[test]
    fn the_first_camp_on_the_device_opens_the_help_window_by_itself_and_the_next_camp_does_not() {
        let mut app = drawn();
        let camp = || WirePhase::Camp {
            ready: vec![],
            starting_in: None,
            struck: vec![],
        };
        deliver_phase(&mut app.world_mut().resource_mut::<ClientFlow>(), camp());
        app.update();
        assert_eq!(display_of(&app, |nodes| nodes.help_overlay), Display::Flex);

        // H로 닫은 뒤에 야영지가 다시 오면(다음 원정이 끝난 뒤) 저절로 다시 뜨지 않습니다.
        app.world_mut().resource_mut::<ClientFlow>().0.toggle_help();
        let day = WirePhase::Day {
            day: 1,
            secs_left: 60.0,
        };
        deliver_phase(&mut app.world_mut().resource_mut::<ClientFlow>(), day);
        deliver_phase(&mut app.world_mut().resource_mut::<ClientFlow>(), camp());
        app.update();
        assert_eq!(display_of(&app, |nodes| nodes.help_overlay), Display::None);
    }

    #[test]
    fn the_goal_line_shows_in_the_panel_for_four_seconds_and_then_the_panel_hides() {
        let mut app = drawn();
        let day = WirePhase::Day {
            day: 1,
            secs_left: 60.0,
        };
        deliver_phase(
            &mut app.world_mut().resource_mut::<ClientFlow>(),
            day.clone(),
        );
        app.world_mut().resource_mut::<CurrentFrame>().0 = Some(empty_frame(day));
        let advance = |app: &mut App, secs: f64| {
            app.world_mut()
                .resource_mut::<ClientFlow>()
                .0
                .session_mut()
                .unwrap()
                .advance(secs);
            app.update();
        };

        advance(&mut app, 0.0);
        assert_eq!(display_of(&app, |nodes| nodes.goal_panel), Display::Flex);
        assert_eq!(
            text_of(&app, |nodes| nodes.goal),
            "GATHER RESOURCES AND BUILD WATCHTOWERS"
        );

        advance(&mut app, 3.9);
        assert_eq!(display_of(&app, |nodes| nodes.goal_panel), Display::Flex);

        advance(&mut app, 0.2);
        assert_eq!(display_of(&app, |nodes| nodes.goal_panel), Display::None);
        assert_eq!(text_of(&app, |nodes| nodes.goal), "");
    }

    #[test]
    fn the_keys_line_names_the_help_and_leave_keys_in_the_language_of_the_screen() {
        let mut app = drawn();
        assert_eq!(
            text_of(&app, |nodes| nodes.keys),
            "H  CONTROLS      Esc  LEAVE"
        );
        app.world_mut().resource_mut::<ClientFlow>().0.switch_lang();
        app.update();
        assert_eq!(
            text_of(&app, |nodes| nodes.keys),
            "H  조작법      Esc  나가기"
        );
    }

    #[test]
    fn my_meter_and_each_ally_meter_get_a_stripe_in_the_colour_of_their_seat() {
        let mut app = drawn();
        let mut frame = night_with(two_weapons(), None);
        frame.players.push(alive_player(2));
        frame.players.push(alive_player(3));
        show(&mut app, frame);

        let nodes = app.world().resource::<HudNodes>();
        let stripes: Vec<(Display, Color)> =
            [nodes.me, nodes.allies[0], nodes.allies[1], nodes.allies[2]]
                .iter()
                .map(|ids| {
                    (
                        app.world().get::<Node>(ids.chip).unwrap().display,
                        back_of(&app, ids.chip),
                    )
                })
                .collect();
        assert_eq!(
            stripes,
            [
                (Display::Flex, config::SEATS[0]),
                (Display::Flex, config::SEATS[1]),
                (Display::Flex, config::SEATS[2]),
                (Display::None, Color::NONE),
            ],
            "the fourth ally slot has no player, and the wagon and stamina have no stripe"
        );
        for ids in [nodes.stamina, nodes.wagon, nodes.action] {
            assert_eq!(
                app.world().get::<Node>(ids.chip).unwrap().display,
                Display::None
            );
        }
    }

    #[test]
    fn each_camp_row_is_written_in_the_colour_of_the_seat_of_its_player() {
        let mut app = drawn();
        deliver_roster(
            &mut app.world_mut().resource_mut::<ClientFlow>(),
            &[(1, "KANG"), (2, "MIRO"), (3, "ROX")],
        );
        let mut camp = empty_frame(WirePhase::Camp {
            ready: vec![],
            starting_in: None,
            struck: vec![],
        });
        camp.players = vec![alive_player(1), alive_player(2), alive_player(3)];
        show(&mut app, camp);

        let nodes = app.world().resource::<HudNodes>();
        let rows: Vec<(String, Color)> = nodes
            .camp_rows
            .iter()
            .take(3)
            .map(|row| {
                (
                    app.world().get::<Text>(*row).unwrap().0.clone(),
                    color_of(&app, *row),
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                ("KANG  (YOU)  ...".to_string(), config::SEATS[0]),
                ("MIRO  ...".to_string(), config::SEATS[1]),
                ("ROX  ...".to_string(), config::SEATS[2]),
            ]
        );
    }

    #[test]
    fn every_text_of_the_hud_is_a_multiple_of_nine_pixels_so_the_pixel_font_draws_evenly() {
        let mut app = drawn();
        show(&mut app, night_with(two_weapons(), None));
        let world = app.world_mut();
        let mut sizes = world.query::<&TextFont>();
        let mut count = 0;
        for font in sizes.iter(world) {
            let FontSize::Px(size) = font.font_size else {
                panic!("the HUD sizes its text in pixels");
            };
            assert_eq!(size % 9.0, 0.0, "{size}");
            count += 1;
        }
        assert!(count > 40, "{count} texts were checked");
    }

    #[test]
    fn the_bar_the_leave_window_and_the_language_follow_the_screen_language() {
        let mut app = drawn();
        show(&mut app, night_with(two_weapons(), None));
        press(&mut app, RoomKey::Escape);
        assert_eq!(slot_texts(&app, 8), ("G".to_string(), "DROP".to_string()));
        assert_eq!(text_of(&app, |nodes| nodes.leave_title), "LEAVE THE ROOM?");

        app.world_mut().resource_mut::<ClientFlow>().0.switch_lang();
        app.update();

        assert_eq!(slot_texts(&app, 8), ("G".to_string(), "버리기".to_string()));
        assert_eq!(slot_texts(&app, 0).1, "활");
        assert_eq!(
            text_of(&app, |nodes| nodes.leave_title),
            "방을 나가시겠습니까?"
        );
        assert_eq!(
            text_of(&app, |nodes| nodes.leave_action),
            "Enter  나가기      Esc  머무르기"
        );
        assert_eq!(text_of(&app, |nodes| nodes.connection), "접속됨");
    }
}
