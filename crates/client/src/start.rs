//! 시작 화면을 그리고, Bevy의 키보드 이벤트를 `FormKey`로 바꿉니다. 상태와 규칙은 `caravan_client_core`의 `StartForm`에 있습니다.
//!
//! 글자는 `KeyboardInput`의 `text`(Shift가 반영된 글자)를 씁니다. 웹은 Bevy가 브라우저의 기본 동작을 막으므로(기본값)
//! Tab이 브라우저의 포커스를 옮기지 않습니다. 붙여 넣기(Ctrl+V, Cmd+V)는 Bevy의 클립보드에서 읽습니다.
//! 웹에서는 브라우저가 처음 한 번 읽기 권한을 묻고, 거절하면 칸이 그대로이고 안내 한 줄이 보입니다.
//! 이 설명은 PC와 웹의 방 코드 칸에 해당합니다. 웹의 이름 칸은 `web_ime`이 받으므로 클립보드 권한을 묻지 않습니다.
//!
//! 한글은 입력기가 글자를 조합해서 넘깁니다. PC는 이름 칸에 입력이 있는 동안만 창의 입력기(`Window::ime_enabled`)를 켜고,
//! 입력기의 이벤트(`Ime`)에서 조합 중인 글자(`FormKey::Compose`)와 조합이 끝난 글자(`FormKey::Commit`)를 받습니다.
//! 키보드와 입력기의 이벤트는 서로 다른 채널로 오므로, 한 프레임에 온 이벤트를 운영체제가 보낸 순서대로 읽으려고
//! 둘을 함께 담은 `WindowEvent` 하나만 읽습니다. 조합이 끝난 글자와 그 직후의 Enter, 공백, Tab이 순서대로 폼에 갑니다.
//! 입력기가 필요 없는 칸(방 코드, 언어)과 방 안에서는 입력기를 꺼서 조작 키가 입력기에 먹히지 않게 합니다.
//! 화면의 모든 문구는 지금 언어(`Flow::lang`)로 프레임마다 다시 정하므로, 언어를 바꾸면 곧바로 바뀝니다.

use bevy::clipboard::{Clipboard, ClipboardRead};
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy::window::{Ime, PrimaryWindow, WindowEvent};
use caravan_client_core::{Field, Focus, FormKey, Lang, Phrase, StartForm};

use crate::config;
use crate::net::{ClientFlow, Net, run_commands};

const TEXT: Color = Color::srgb(0.92, 0.92, 0.92);
const TEXT_DIM: Color = Color::srgb(0.60, 0.60, 0.64);
const NOTICE: Color = Color::srgb(1.0, 0.45, 0.25);
const FIELD_BACK: Color = Color::srgba(0.0, 0.0, 0.0, 0.55);
const BORDER_IDLE: Color = Color::srgb(0.30, 0.30, 0.34);
const BORDER_FOCUS: Color = Color::srgb(1.00, 0.84, 0.25);
const LABEL_WIDTH: f32 = 90.0;
const FIELD_WIDTH: f32 = 380.0;

/// 시작 화면의 UI 노드입니다. 시작할 때 한 번 만들고, 시작 화면이 아니면 숨깁니다.
#[derive(Resource)]
pub struct StartNodes {
    root: Entity,
    name_label: Entity,
    name_box: Entity,
    name_text: Entity,
    room_label: Entity,
    room_box: Entity,
    room_text: Entity,
    language_label: Entity,
    language_box: Entity,
    language_text: Entity,
    room_hint: Entity,
    enter: Entity,
    notice: Entity,
    footer: Entity,
}

fn text_node(commands: &mut Commands, size: f32, color: Color, text: &str) -> Entity {
    commands
        .spawn((
            Text::new(text),
            TextFont {
                font_size: FontSize::Px(size),
                ..default()
            },
            TextColor(color),
        ))
        .id()
}

/// 입력 칸 하나를 이루는 노드입니다.
struct FieldRow {
    row: Entity,
    label: Entity,
    boxed: Entity,
    text: Entity,
}

/// 입력 칸 하나입니다. 이름표, 테두리가 있는 상자, 상자 안의 글자로 이루어진 한 줄을 만듭니다. 이름표의 글자는 `draw_form`이 지금 언어로 채웁니다.
fn field_row(commands: &mut Commands) -> FieldRow {
    let name = text_node(commands, 22.0, TEXT_DIM, "");
    let label = commands
        .spawn(Node {
            width: px(LABEL_WIDTH),
            ..default()
        })
        .add_child(name)
        .id();
    let text = text_node(commands, 26.0, TEXT, "");
    let boxed = commands
        .spawn((
            Node {
                width: px(FIELD_WIDTH),
                height: px(48),
                padding: UiRect::horizontal(px(12)),
                border: UiRect::all(px(2)),
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(FIELD_BACK),
            BorderColor::all(BORDER_IDLE),
        ))
        .add_child(text)
        .id();
    let row = commands
        .spawn(Node {
            align_items: AlignItems::Center,
            ..default()
        })
        .add_children(&[label, boxed])
        .id();
    FieldRow {
        row,
        label: name,
        boxed,
        text,
    }
}

/// 시작할 때 한 번 실행해서 시작 화면의 노드를 만듭니다.
pub fn setup(mut commands: Commands) {
    let title = text_node(&mut commands, 64.0, TEXT, config::GAME_TITLE);
    let name = field_row(&mut commands);
    let room = field_row(&mut commands);
    let language = field_row(&mut commands);
    let room_hint = text_node(&mut commands, 16.0, TEXT_DIM, "");
    let enter = text_node(&mut commands, 30.0, TEXT, "");
    let notice = text_node(&mut commands, 22.0, NOTICE, "");
    let footer = text_node(&mut commands, 16.0, TEXT_DIM, "");
    let root = commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: px(16),
            display: Display::None,
            ..default()
        })
        .add_children(&[
            title,
            name.row,
            room.row,
            language.row,
            room_hint,
            enter,
            notice,
            footer,
        ])
        .id();
    commands.insert_resource(StartNodes {
        root,
        name_label: name.label,
        name_box: name.boxed,
        name_text: name.text,
        room_label: room.label,
        room_box: room.boxed,
        room_text: room.text,
        language_label: language.label,
        language_box: language.boxed,
        language_text: language.text,
        room_hint,
        enter,
        notice,
        footer,
    });
}

impl StartNodes {
    /// 이름 칸의 테두리가 있는 상자입니다. 입력기의 후보 창이 이 상자 곁에 뜹니다.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn name_box(&self) -> Entity {
        self.name_box
    }
}

/// 방에 들어가서 세계를 그리고 있는 동안 참입니다.
pub fn in_room(flow: Res<ClientFlow>) -> bool {
    flow.joined().is_some()
}

/// 접속하거나 입장하는 중이거나 방에 있는 동안 참입니다. 세션이 끝나면 `Flow`가 곧바로 시작 화면으로 돌아가므로 끝난 세션은 없습니다.
pub fn playing(flow: Res<ClientFlow>) -> bool {
    flow.0.session().is_some()
}

/// 키보드 이벤트를 읽는 동안 기억할 것입니다. 시작 화면이 떠 있는 동안에만 값이 있고, 방에 있는 동안에는 비어 있습니다.
#[derive(Default)]
pub struct KeyState {
    held: HeldKeys,
    /// 웹은 클립보드를 비동기로 읽으므로, 읽는 중인 일을 다음 프레임에 이어서 확인합니다.
    paste: Option<ClipboardRead>,
}

/// 시작 화면에서 누르고 있는 키입니다.
#[derive(Default)]
struct HeldKeys {
    /// Ctrl이나 Cmd를 누르고 있습니다. 수정 키는 `ButtonInput`이 아니라 이벤트에서 따라갑니다.
    modifier_down: bool,
    /// 시작 화면에서 누르기 시작해서 아직 떼지 않은 키입니다. 방에서 누르기 시작한 키가 시작 화면으로 돌아온 뒤에 되풀이되어도 글자가 되지 않게 합니다.
    pressed_here: Vec<KeyCode>,
}

/// 키보드 이벤트 하나를 읽어서 폼에 줄 키를 `keys`에 더합니다. 붙여 넣기 키이면 참을 돌려줍니다.
fn read_event(held: &mut HeldKeys, event: &KeyboardInput, keys: &mut Vec<FormKey>) -> bool {
    if matches!(
        event.key_code,
        KeyCode::ControlLeft | KeyCode::ControlRight | KeyCode::SuperLeft | KeyCode::SuperRight
    ) {
        held.modifier_down = event.state.is_pressed();
        return false;
    }
    if !event.state.is_pressed() {
        held.pressed_here.retain(|code| *code != event.key_code);
        return false;
    }
    if event.repeat {
        if !held.pressed_here.contains(&event.key_code) {
            return false;
        }
    } else if !held.pressed_here.contains(&event.key_code) {
        held.pressed_here.push(event.key_code);
    }
    match &event.logical_key {
        Key::Backspace => keys.push(FormKey::Backspace),
        // 키를 누르고 있을 때 되풀이되는 것은 글자 지우기뿐입니다. 입장과 칸 이동과 언어 바꾸기가 되풀이되면 안 됩니다.
        Key::Tab if !event.repeat => keys.push(FormKey::Tab),
        Key::Enter if !event.repeat => keys.push(FormKey::Enter),
        Key::ArrowLeft if !event.repeat => keys.push(FormKey::Left),
        Key::ArrowRight if !event.repeat => keys.push(FormKey::Right),
        Key::Character(letter) if held.modifier_down => {
            return letter.eq_ignore_ascii_case("v") && !event.repeat;
        }
        _ => {
            let typed = event.text.iter().flat_map(|text| text.chars());
            keys.extend(typed.filter(|c| !c.is_control()).map(FormKey::Char));
        }
    }
    false
}

/// 입력기가 알린 일을 폼에 줄 키로 바꿉니다. 조합이 끝난 글자와 조합 중인 글자만 읽고, 입력기가 켜지고 꺼진 것은 조합이 끝난 것으로 봅니다.
fn read_ime(event: &Ime, keys: &mut Vec<FormKey>) {
    match event {
        Ime::Commit { value, .. } => keys.push(FormKey::Commit(value.clone())),
        Ime::Preedit { value, .. } => keys.push(FormKey::Compose(value.clone())),
        Ime::Disabled { .. } => keys.push(FormKey::Compose(String::new())),
        Ime::Enabled { .. } => {}
    }
}

/// 창 이벤트 하나를 읽어서 폼에 줄 키를 `keys`에 더합니다. 붙여 넣기 키이면 참을 돌려줍니다.
/// 부르는 쪽이 이벤트를 도착한 차례대로 넘기므로, 키보드와 입력기가 만든 키도 그 차례로 `keys`에 쌓입니다.
fn read_window_event(held: &mut HeldKeys, event: &WindowEvent, keys: &mut Vec<FormKey>) -> bool {
    match event {
        WindowEvent::KeyboardInput(input) => read_event(held, input, keys),
        WindowEvent::Ime(ime) => {
            read_ime(ime, keys);
            false
        }
        WindowEvent::KeyboardFocusLost(_) => {
            *held = HeldKeys::default();
            false
        }
        _ => false,
    }
}

/// 입력기가 후보 창을 띄울 자리입니다. 이름 칸의 왼쪽 아래이고, 창의 왼쪽 위에서 잰 논리 픽셀입니다.
/// `center`와 `size`는 UI 노드의 한가운데와 크기(물리 픽셀)이고, `inverse_scale_factor`는 물리 픽셀을 논리 픽셀로 바꾸는 값입니다.
pub(crate) fn ime_anchor(center: Vec2, size: Vec2, inverse_scale_factor: f32) -> Vec2 {
    Vec2::new(center.x - size.x / 2.0, center.y + size.y / 2.0) * inverse_scale_factor
}

/// 키보드와 입력기의 이벤트를 도착한 순서대로 읽어서 `Flow::on_key`에 넘기고, 돌아온 일을 실행합니다.
/// 시작 화면이 아닐 때도 프레임마다 실행해서 이벤트를 읽어 버립니다. 그래서 방에서 누른 키와 방에 있는 동안 끝난 붙여 넣기가
/// 시작 화면으로 돌아온 뒤에 칸에 들어가지 않습니다.
pub fn read_form_keys(
    mut events: MessageReader<WindowEvent>,
    mut state: Local<KeyState>,
    mut net: NonSendMut<Net>,
    mut flow: ResMut<ClientFlow>,
    mut clipboard: ResMut<Clipboard>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    nodes: Option<Res<StartNodes>>,
    name_boxes: Query<(&ComputedNode, &UiGlobalTransform)>,
) {
    if flow.0.form().is_none() {
        events.clear();
        *state = KeyState::default();
        for mut window in &mut windows {
            if window.ime_enabled {
                window.ime_enabled = false;
            }
        }
        return;
    }
    let mut keys = Vec::new();
    for event in events.read() {
        if read_window_event(&mut state.held, event, &mut keys) {
            state.paste = Some(clipboard.fetch_text());
        }
    }
    if let Some(read) = &mut state.paste
        && let Some(result) = read.poll_result()
    {
        state.paste = None;
        match result {
            Ok(text) => keys.push(FormKey::Paste(text)),
            Err(err) => {
                warn!("cannot read the clipboard: {err}");
                flow.0.on_paste_failed();
            }
        }
    }
    for key in keys {
        let commands = flow.0.on_key(key);
        run_commands(commands, &mut flow.0, &mut net, &mut clipboard);
    }
    // 입력기는 이름 칸에 입력이 있을 때만 켭니다. 켜진 동안은 후보 창이 이름 칸 아래에 뜨게 합니다.
    let wanted = flow.0.form().is_some_and(|form| form.focus == Focus::Name);
    let anchor = nodes
        .and_then(|nodes| name_boxes.get(nodes.name_box).ok())
        .map(|(node, transform)| {
            ime_anchor(transform.translation, node.size, node.inverse_scale_factor)
        });
    for mut window in &mut windows {
        if window.ime_enabled != wanted {
            window.ime_enabled = wanted;
        }
        if let Some(anchor) = anchor
            && wanted
            && window.ime_position != anchor
        {
            window.ime_position = anchor;
        }
    }
}

/// 칸에 보이는 글자입니다. 입력 중인 칸에는 끝에 밑줄이 붙고, 이름 칸에는 입력기가 조합하는 중인 글자가 밑줄 앞에 붙습니다.
fn field_text(form: &StartForm, field: Field) -> String {
    let (text, focused, composing) = match field {
        Field::Name => (
            form.name.text(),
            form.focus == Focus::Name,
            form.preedit.as_str(),
        ),
        Field::Room => (form.room.text(), form.focus == Focus::Room, ""),
    };
    if focused {
        format!("{text}{composing}_")
    } else {
        text.to_string()
    }
}

/// 언어 칸에 보이는 글자입니다. 지금 언어의 이름을 양옆의 화살표가 둘러싸고, 양쪽 화살표가 같은 일을 합니다.
fn language_text(lang: Lang) -> String {
    format!("◀ {} ▶", lang.endonym())
}

fn set_text(texts: &mut Query<&mut Text>, entity: Entity, value: &str) {
    if let Ok(mut text) = texts.get_mut(entity)
        && text.0 != value
    {
        text.0 = value.to_string();
    }
}

fn set_border(borders: &mut Query<&mut BorderColor>, entity: Entity, focused: bool) {
    if let Ok(mut border) = borders.get_mut(entity) {
        let color = BorderColor::all(if focused { BORDER_FOCUS } else { BORDER_IDLE });
        border.set_if_neq(color);
    }
}

/// 시작 화면이면 이름표와 안내와 칸의 글자, 입력 중인 칸의 표시, 안내 한 줄을 지금 언어로 그리고, 아니면 숨깁니다.
pub fn draw_form(
    flow: Res<ClientFlow>,
    nodes: Res<StartNodes>,
    mut layout: Query<&mut Node>,
    mut texts: Query<&mut Text>,
    mut borders: Query<&mut BorderColor>,
) {
    let form = flow.0.form();
    if let Ok(mut root) = layout.get_mut(nodes.root) {
        let display = if form.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if root.display != display {
            root.display = display;
        }
    }
    let Some(form) = form else {
        return;
    };
    let lang = flow.0.lang();
    for (entity, phrase) in [
        (nodes.name_label, Phrase::NameLabel),
        (nodes.room_label, Phrase::RoomLabel),
        (nodes.language_label, Phrase::LanguageLabel),
        (nodes.room_hint, Phrase::RoomBlankHint),
        (nodes.footer, Phrase::FormKeys),
    ] {
        set_text(&mut texts, entity, &lang.say(&phrase));
    }
    set_text(&mut texts, nodes.name_text, &field_text(form, Field::Name));
    set_text(&mut texts, nodes.room_text, &field_text(form, Field::Room));
    set_text(&mut texts, nodes.language_text, &language_text(lang));
    set_border(&mut borders, nodes.name_box, form.focus == Focus::Name);
    set_border(&mut borders, nodes.room_box, form.focus == Focus::Room);
    set_border(
        &mut borders,
        nodes.language_box,
        form.focus == Focus::Language,
    );
    set_text(&mut texts, nodes.enter, &lang.say(&form.enter_hint()));
    set_text(
        &mut texts,
        nodes.notice,
        &form
            .notice
            .as_ref()
            .map_or_else(String::new, |phrase| lang.say(phrase)),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::MemoryStore;
    use bevy::input::ButtonState;
    use bevy::input::keyboard::KeyboardFocusLost;
    use caravan_client_core::{Command, Flow, LaunchOptions, Memory, StartForm};
    use caravan_protocol::{ClientEvent, ClientMsg};

    fn key(key_code: KeyCode, logical_key: Key, text: Option<&str>) -> KeyboardInput {
        KeyboardInput {
            key_code,
            logical_key,
            state: ButtonState::Pressed,
            text: text.map(Into::into),
            repeat: false,
            window: Entity::PLACEHOLDER,
        }
    }

    fn letter(c: &str) -> KeyboardInput {
        key(KeyCode::KeyA, Key::Character(c.into()), Some(c))
    }

    fn modifier(key_code: KeyCode, state: ButtonState) -> KeyboardInput {
        KeyboardInput {
            state,
            ..key(key_code, Key::Control, None)
        }
    }

    /// 이벤트를 차례로 읽어서 (폼에 간 키, 붙여 넣기를 청한 횟수)를 돌려줍니다.
    fn read(events: &[KeyboardInput]) -> (Vec<FormKey>, usize) {
        let (mut held, mut keys, mut pastes) = (HeldKeys::default(), Vec::new(), 0);
        for event in events {
            if read_event(&mut held, event, &mut keys) {
                pastes += 1;
            }
        }
        (keys, pastes)
    }

    #[test]
    fn typed_letters_reach_the_form_as_they_were_typed() {
        let (keys, pastes) = read(&[letter("K"), letter("a"), letter("7")]);
        assert_eq!(
            keys,
            vec![FormKey::Char('K'), FormKey::Char('a'), FormKey::Char('7')]
        );
        assert_eq!(pastes, 0);
    }

    #[test]
    fn control_or_command_with_v_asks_for_a_paste_and_types_nothing() {
        for held in [
            KeyCode::ControlLeft,
            KeyCode::SuperLeft,
            KeyCode::SuperRight,
        ] {
            let (keys, pastes) = read(&[modifier(held, ButtonState::Pressed), letter("v")]);
            assert!(keys.is_empty(), "{held:?} + v types no letter");
            assert_eq!(pastes, 1, "{held:?} + v pastes");
        }
    }

    #[test]
    fn a_letter_after_the_modifier_was_released_is_typed_again() {
        let (keys, pastes) = read(&[
            modifier(KeyCode::ControlLeft, ButtonState::Pressed),
            modifier(KeyCode::ControlLeft, ButtonState::Released),
            letter("v"),
        ]);
        assert_eq!(keys, vec![FormKey::Char('v')]);
        assert_eq!(pastes, 0);
    }

    #[test]
    fn other_letters_with_the_modifier_down_are_not_typed() {
        let (keys, pastes) = read(&[
            modifier(KeyCode::ControlLeft, ButtonState::Pressed),
            letter("c"),
        ]);
        assert!(keys.is_empty());
        assert_eq!(pastes, 0);
    }

    #[test]
    fn holding_enter_or_tab_acts_once_but_holding_backspace_keeps_erasing() {
        let held = |key_code, logical_key| KeyboardInput {
            repeat: true,
            ..key(key_code, logical_key, None)
        };
        let (keys, _) = read(&[
            key(KeyCode::Enter, Key::Enter, None),
            held(KeyCode::Enter, Key::Enter),
            key(KeyCode::Tab, Key::Tab, None),
            held(KeyCode::Tab, Key::Tab),
            key(KeyCode::Backspace, Key::Backspace, None),
            held(KeyCode::Backspace, Key::Backspace),
        ]);
        assert_eq!(
            keys,
            vec![
                FormKey::Enter,
                FormKey::Tab,
                FormKey::Backspace,
                FormKey::Backspace
            ]
        );
    }

    #[test]
    fn a_key_that_was_already_down_when_the_start_screen_appeared_types_nothing_until_pressed_again()
     {
        let repeated = KeyboardInput {
            repeat: true,
            ..letter("d")
        };
        let released = KeyboardInput {
            state: ButtonState::Released,
            ..letter("d")
        };
        let (keys, _) = read(&[
            repeated.clone(),
            repeated.clone(),
            released,
            letter("d"),
            repeated,
        ]);
        assert_eq!(keys, vec![FormKey::Char('d'), FormKey::Char('d')]);
    }

    #[test]
    fn releasing_a_key_and_control_characters_type_nothing() {
        let released = KeyboardInput {
            state: ButtonState::Released,
            ..letter("a")
        };
        let escape = key(KeyCode::Escape, Key::Escape, Some("\u{1b}"));
        let (keys, _) = read(&[released, escape]);
        assert!(keys.is_empty());
    }

    #[test]
    fn the_field_in_use_ends_with_an_underscore_and_the_other_does_not() {
        let mut form = StartForm::new("KANG", "k7m", None);
        assert_eq!(form.focus, Focus::Room);
        assert_eq!(field_text(&form, Field::Name), "KANG");
        assert_eq!(field_text(&form, Field::Room), "k7m_");

        form.focus = Focus::Name;
        assert_eq!(field_text(&form, Field::Name), "KANG_");
        assert_eq!(field_text(&form, Field::Room), "k7m");
    }

    fn drawn(flow: Flow) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(ClientFlow(flow))
            .add_systems(Startup, setup)
            .add_systems(Update, draw_form);
        app.update();
        app
    }

    fn start_flow(name: Option<&str>) -> Flow {
        let launch = LaunchOptions::from_values(None, name.map(str::to_string), None, false, None);
        Flow::new(launch, Memory::default(), None, Lang::En).0
    }

    fn text_of(app: &mut App, pick: impl Fn(&StartNodes) -> Entity) -> String {
        let entity = pick(app.world().resource::<StartNodes>());
        app.world().get::<Text>(entity).unwrap().0.clone()
    }

    fn shown(app: &mut App) -> bool {
        let root = app.world().resource::<StartNodes>().root;
        app.world().get::<Node>(root).unwrap().display == Display::Flex
    }

    #[test]
    fn the_start_screen_shows_the_typed_text_the_next_step_and_the_reason_for_coming_back() {
        let mut flow = start_flow(None);
        for c in "KANG".chars() {
            flow.on_key(FormKey::Char(c));
        }
        flow.on_key(FormKey::Tab);
        for c in "k7m2q".chars() {
            flow.on_key(FormKey::Char(c));
        }
        let mut app = drawn(flow);

        assert!(shown(&mut app));
        assert_eq!(text_of(&mut app, |n| n.name_text), "KANG");
        assert_eq!(text_of(&mut app, |n| n.room_text), "k7m2q_");
        assert_eq!(text_of(&mut app, |n| n.enter), "Enter  JOIN");
        assert_eq!(text_of(&mut app, |n| n.notice), "");
    }

    #[test]
    fn an_empty_room_field_says_that_enter_makes_a_new_room() {
        let mut app = drawn(start_flow(Some("KANG")));
        assert_eq!(text_of(&mut app, |n| n.enter), "Enter  CREATE A NEW ROOM");
    }

    #[test]
    fn the_start_screen_is_hidden_once_the_room_is_entered() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(crate::testing::joined_flow())
            .add_systems(Startup, setup)
            .add_systems(Update, draw_form);
        app.update();
        assert!(!shown(&mut app));
    }

    fn pressed_key(key_code: KeyCode, logical_key: Key, repeat: bool) -> KeyboardInput {
        KeyboardInput {
            repeat,
            ..key(key_code, logical_key, None)
        }
    }

    #[test]
    fn an_arrow_reaches_the_form_once_and_holding_it_does_not_switch_back_and_forth() {
        let (keys, pastes) = read(&[
            pressed_key(KeyCode::ArrowLeft, Key::ArrowLeft, false),
            pressed_key(KeyCode::ArrowLeft, Key::ArrowLeft, true),
            pressed_key(KeyCode::ArrowRight, Key::ArrowRight, false),
            pressed_key(KeyCode::ArrowRight, Key::ArrowRight, true),
        ]);
        assert_eq!(keys, vec![FormKey::Left, FormKey::Right]);
        assert_eq!(pastes, 0);
    }

    fn reported(events: &[Ime]) -> Vec<FormKey> {
        let mut keys = Vec::new();
        events.iter().for_each(|event| read_ime(event, &mut keys));
        keys
    }

    #[test]
    fn what_the_input_method_composes_and_commits_reaches_the_form_in_that_order() {
        let window = Entity::PLACEHOLDER;
        let keys = reported(&[
            Ime::Enabled { window },
            Ime::Preedit {
                window,
                value: "ㅎ".to_string(),
                cursor: Some((0, 3)),
            },
            Ime::Preedit {
                window,
                value: "하".to_string(),
                cursor: Some((0, 3)),
            },
            Ime::Preedit {
                window,
                value: String::new(),
                cursor: None,
            },
            Ime::Commit {
                window,
                value: "한".to_string(),
            },
            Ime::Disabled { window },
        ]);
        assert_eq!(
            keys,
            vec![
                FormKey::Compose("ㅎ".to_string()),
                FormKey::Compose("하".to_string()),
                FormKey::Compose(String::new()),
                FormKey::Commit("한".to_string()),
                FormKey::Compose(String::new()),
            ]
        );
    }

    /// 이벤트를 도착한 차례로 읽어서 (폼에 간 키, 붙여 넣기를 청한 횟수)를 돌려줍니다.
    fn read_in_order(events: Vec<WindowEvent>) -> (Vec<FormKey>, usize) {
        let (mut held, mut keys, mut pastes) = (HeldKeys::default(), Vec::new(), 0);
        for event in &events {
            if read_window_event(&mut held, event, &mut keys) {
                pastes += 1;
            }
        }
        (keys, pastes)
    }

    #[test]
    fn a_commit_and_a_key_reach_the_form_in_the_order_they_arrived_whichever_came_first() {
        let (keys, _) = read_in_order(vec![
            ime_commit("태").into(),
            pressed_key(KeyCode::Enter, Key::Enter, false).into(),
        ]);
        assert_eq!(
            keys,
            vec![FormKey::Commit("태".to_string()), FormKey::Enter]
        );

        let (keys, _) = read_in_order(vec![
            pressed_key(KeyCode::Enter, Key::Enter, false).into(),
            ime_commit("태").into(),
        ]);
        assert_eq!(
            keys,
            vec![FormKey::Enter, FormKey::Commit("태".to_string())]
        );

        let (keys, _) = read_in_order(vec![
            ime_preedit("").into(),
            ime_commit("기").into(),
            key(KeyCode::Space, Key::Space, Some(" ")).into(),
            ime_preedit("태").into(),
        ]);
        assert_eq!(
            keys,
            vec![
                FormKey::Compose(String::new()),
                FormKey::Commit("기".to_string()),
                FormKey::Char(' '),
                FormKey::Compose("태".to_string()),
            ]
        );
    }

    #[test]
    fn losing_the_focus_releases_the_modifier_pressed_before_it_but_not_the_one_pressed_after() {
        let (keys, pastes) = read_in_order(vec![
            modifier(KeyCode::ControlLeft, ButtonState::Pressed).into(),
            WindowEvent::KeyboardFocusLost(KeyboardFocusLost),
            letter("v").into(),
        ]);
        assert_eq!(keys, vec![FormKey::Char('v')], "the key-up was never seen");
        assert_eq!(pastes, 0);

        let (keys, pastes) = read_in_order(vec![
            WindowEvent::KeyboardFocusLost(KeyboardFocusLost),
            modifier(KeyCode::ControlLeft, ButtonState::Pressed).into(),
            letter("v").into(),
        ]);
        assert!(keys.is_empty());
        assert_eq!(pastes, 1);
    }

    #[test]
    fn a_window_event_that_is_not_for_the_form_adds_no_key() {
        let (keys, pastes) = read_in_order(vec![
            WindowEvent::RequestRedraw(bevy::window::RequestRedraw),
            WindowEvent::WindowFocused(bevy::window::WindowFocused {
                window: Entity::PLACEHOLDER,
                focused: true,
            }),
        ]);
        assert!(keys.is_empty());
        assert_eq!(pastes, 0);
    }

    #[test]
    fn the_candidate_window_is_placed_at_the_bottom_left_of_the_box_in_logical_pixels() {
        // 중심이 (400, 300)이고 크기가 (200, 40)인 상자의 왼쪽 아래는 (300, 320)입니다. 화면 배율이 2이면 논리 픽셀은 절반입니다.
        assert_eq!(
            ime_anchor(Vec2::new(400.0, 300.0), Vec2::new(200.0, 40.0), 0.5),
            Vec2::new(150.0, 160.0)
        );
    }

    #[test]
    fn the_name_shows_what_the_input_method_is_composing_before_the_cursor() {
        let mut form = StartForm::new("기", "k7m", None);
        form.focus = Focus::Name;
        form.preedit = "하".to_string();
        assert_eq!(field_text(&form, Field::Name), "기하_");
        assert_eq!(
            field_text(&form, Field::Room),
            "k7m",
            "the room has no composition"
        );

        form.focus = Focus::Room;
        assert_eq!(
            field_text(&form, Field::Name),
            "기",
            "a name that is not being typed shows only what it holds"
        );
    }

    fn app_with_the_start_screen(flow: Flow) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_message::<WindowEvent>()
            .insert_resource(ClientFlow(flow))
            .insert_resource(Clipboard::default())
            .insert_non_send(Net::in_memory(None, &MemoryStore::default()))
            .add_systems(Startup, setup)
            .add_systems(Update, (read_form_keys, draw_form).chain());
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.update();
        app
    }

    fn window_ime(app: &mut App) -> bool {
        let world = app.world_mut();
        let mut windows = world.query_filtered::<&Window, With<PrimaryWindow>>();
        windows.single(world).unwrap().ime_enabled
    }

    /// 운영체제에서 이벤트가 하나 도착한 것으로 합니다. 프레임은 진행하지 않으므로, 한 프레임에 온 이벤트는 부른 차례대로 읽힙니다.
    fn arrive(app: &mut App, event: impl Into<WindowEvent>) {
        app.world_mut().write_message(event.into());
    }

    fn send(app: &mut App, key_code: KeyCode, logical_key: Key) {
        arrive(app, pressed_key(key_code, logical_key, false));
        app.update();
    }

    fn write_ime(app: &mut App, event: Ime) {
        arrive(app, event);
        app.update();
    }

    fn form_of(app: &App) -> StartForm {
        app.world()
            .resource::<ClientFlow>()
            .0
            .form()
            .unwrap()
            .clone()
    }

    #[test]
    fn the_input_method_is_on_only_while_the_name_has_the_input_and_never_in_the_room() {
        let mut app = app_with_the_start_screen(start_flow(None));
        assert!(
            window_ime(&mut app),
            "the name is empty, so it has the input"
        );

        send(&mut app, KeyCode::Tab, Key::Tab);
        assert!(!window_ime(&mut app), "the room code takes no hangul");
        send(&mut app, KeyCode::Tab, Key::Tab);
        assert!(!window_ime(&mut app), "nor does the language");
        send(&mut app, KeyCode::Tab, Key::Tab);
        assert!(window_ime(&mut app), "back on the name");

        *app.world_mut().resource_mut::<ClientFlow>() = crate::testing::joined_flow();
        app.update();
        assert!(
            !window_ime(&mut app),
            "in the room the movement keys must not be taken by the input method"
        );
    }

    #[test]
    fn a_hangul_name_comes_in_through_the_input_method_and_a_composition_does_not_stay() {
        let mut app = app_with_the_start_screen(start_flow(None));
        let window = Entity::PLACEHOLDER;

        write_ime(
            &mut app,
            Ime::Preedit {
                window,
                value: "ㄱ".to_string(),
                cursor: Some((0, 3)),
            },
        );
        assert_eq!(text_of(&mut app, |n| n.name_text), "ㄱ_");
        assert_eq!(form_of(&app).name.text(), "");

        write_ime(
            &mut app,
            Ime::Preedit {
                window,
                value: "기".to_string(),
                cursor: Some((0, 3)),
            },
        );
        assert_eq!(text_of(&mut app, |n| n.name_text), "기_");

        write_ime(
            &mut app,
            Ime::Preedit {
                window,
                value: String::new(),
                cursor: None,
            },
        );
        write_ime(
            &mut app,
            Ime::Commit {
                window,
                value: "기".to_string(),
            },
        );
        write_ime(
            &mut app,
            Ime::Commit {
                window,
                value: "태".to_string(),
            },
        );

        assert_eq!(form_of(&app).name.text(), "기태");
        assert_eq!(text_of(&mut app, |n| n.name_text), "기태_");
        assert_eq!(form_of(&app).preedit, "");
    }

    #[test]
    fn the_input_method_events_of_the_room_do_not_reach_the_start_screen_that_follows() {
        let mut app = app_with_the_start_screen(start_flow(Some("KANG")));
        *app.world_mut().resource_mut::<ClientFlow>() = crate::testing::joined_flow();
        write_ime(
            &mut app,
            Ime::Commit {
                window: Entity::PLACEHOLDER,
                value: "한".to_string(),
            },
        );

        let mut back = start_flow(Some("KANG"));
        back.on_key(FormKey::Tab);
        *app.world_mut().resource_mut::<ClientFlow>() = ClientFlow(back);
        app.update();

        assert_eq!(
            form_of(&app).name.text(),
            "KANG",
            "the commit was read and dropped in the room"
        );
    }

    fn ime_commit(value: &str) -> Ime {
        Ime::Commit {
            window: Entity::PLACEHOLDER,
            value: value.to_string(),
        }
    }

    fn ime_preedit(value: &str) -> Ime {
        Ime::Preedit {
            window: Entity::PLACEHOLDER,
            value: value.to_string(),
            cursor: None,
        }
    }

    #[test]
    fn a_commit_and_the_enter_after_it_in_one_frame_join_with_the_committed_letter() {
        // Enter가 실제로 접속을 시작하므로, 아무도 듣지 않는 포트로 보냅니다.
        let launch = LaunchOptions::from_values(
            None,
            None,
            Some("ws://127.0.0.1:1".to_string()),
            false,
            None,
        );
        let mut app =
            app_with_the_start_screen(Flow::new(launch, Memory::default(), None, Lang::En).0);
        write_ime(&mut app, ime_commit("기"));
        write_ime(&mut app, ime_preedit("태"));

        arrive(&mut app, ime_preedit(""));
        arrive(&mut app, ime_commit("태"));
        arrive(&mut app, pressed_key(KeyCode::Enter, Key::Enter, false));
        app.update();

        let commands = app
            .world_mut()
            .resource_mut::<ClientFlow>()
            .0
            .on_event(ClientEvent::Connected);
        assert!(
            commands.iter().any(
                |command| matches!(command, Command::Send(ClientMsg::Join { name, .. }) if name == "기태")
            ),
            "{commands:?}"
        );
    }

    #[test]
    fn a_commit_and_the_space_after_it_in_one_frame_keep_the_order_they_were_typed() {
        let mut app = app_with_the_start_screen(start_flow(None));
        write_ime(&mut app, ime_commit("김"));
        write_ime(&mut app, ime_preedit("기"));

        arrive(&mut app, ime_commit("기"));
        arrive(&mut app, key(KeyCode::Space, Key::Space, Some(" ")));
        app.update();
        write_ime(&mut app, ime_commit("태"));

        assert_eq!(form_of(&app).name.text(), "김기 태");
    }

    #[test]
    fn a_commit_and_the_tab_after_it_in_one_frame_land_in_the_name_before_the_field_changes() {
        let mut app = app_with_the_start_screen(start_flow(None));

        arrive(&mut app, ime_commit("태"));
        arrive(&mut app, pressed_key(KeyCode::Tab, Key::Tab, false));
        app.update();

        assert_eq!(form_of(&app).name.text(), "태");
        assert_eq!(form_of(&app).focus, Focus::Room);
    }

    #[test]
    fn a_name_typed_in_english_still_comes_in_through_the_keyboard() {
        let mut app = app_with_the_start_screen(start_flow(None));
        arrive(&mut app, letter("K"));
        arrive(&mut app, letter("D"));
        app.update();
        assert_eq!(form_of(&app).name.text(), "KD");
    }

    #[test]
    fn the_start_screen_is_drawn_in_english_and_in_korean() {
        let mut app = drawn(start_flow(None));
        let all = |app: &mut App| -> Vec<String> {
            [
                text_of(app, |n| n.name_label),
                text_of(app, |n| n.room_label),
                text_of(app, |n| n.language_label),
                text_of(app, |n| n.language_text),
                text_of(app, |n| n.room_hint),
                text_of(app, |n| n.enter),
                text_of(app, |n| n.footer),
            ]
            .to_vec()
        };
        assert_eq!(
            all(&mut app),
            [
                "NAME",
                "ROOM",
                "LANGUAGE",
                "◀ English ▶",
                "Leave ROOM blank to start a new room",
                "Enter  CREATE A NEW ROOM",
                "Tab  NEXT FIELD      ← / →  LANGUAGE      Ctrl+V / Cmd+V  PASTE",
            ]
        );

        app.world_mut().resource_mut::<ClientFlow>().0.switch_lang();
        app.update();

        assert_eq!(
            all(&mut app),
            [
                "이름",
                "방",
                "언어",
                "◀ 한국어 ▶",
                "방 코드를 비우면 새 방을 만듭니다",
                "Enter  새 방 만들기",
                "Tab  다음 칸      ← / →  언어 바꾸기      Ctrl+V / Cmd+V  붙여넣기",
            ]
        );
    }

    #[test]
    fn a_notice_on_the_start_screen_changes_language_with_the_screen() {
        let mut flow = start_flow(None);
        flow.on_key(FormKey::Enter);
        let mut app = drawn(flow);
        assert_eq!(text_of(&mut app, |n| n.notice), "Enter a name");

        app.world_mut().resource_mut::<ClientFlow>().0.switch_lang();
        app.update();

        assert_eq!(text_of(&mut app, |n| n.notice), "이름을 입력하십시오");
    }

    #[test]
    fn the_language_box_is_marked_while_it_has_the_input() {
        let mut app = drawn(start_flow(Some("KANG")));
        let border = |app: &mut App, pick: fn(&StartNodes) -> Entity| -> bool {
            let entity = pick(app.world().resource::<StartNodes>());
            app.world().get::<BorderColor>(entity).unwrap().top == BORDER_FOCUS
        };
        assert!(!border(&mut app, |n| n.language_box), "the room has it");
        app.world_mut()
            .resource_mut::<ClientFlow>()
            .0
            .on_key(FormKey::Tab);
        app.update();
        assert!(border(&mut app, |n| n.language_box));
        assert!(!border(&mut app, |n| n.room_box));
    }
}
