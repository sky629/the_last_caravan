//! 웹의 한글 입력기입니다. 브라우저는 편집할 수 없는 캔버스에는 입력기의 조합을 시작하지 않고(winit도 웹에서 입력기를 지원하지 않습니다),
//! 글자를 칠 수 있는 요소에 초점이 있을 때만 조합이 일어납니다. 그래서 이름 칸에 입력이 있는 동안 화면에 보이지 않는 입력 칸(`<input>`)에 초점을 주고,
//! 그 칸의 이벤트를 `FormKey`로 바꿔서 폼에 줍니다. 입력 칸에 초점이 있으면 캔버스는 키보드 이벤트를 받지 못하므로, 이 동안의 모든 글자와
//! 지우기, Enter, Tab, 화살표, 붙여 넣기가 이 파일을 거칩니다. 이름 칸이 아니면(방 코드 칸, 언어 칸, 방 안) 초점을 캔버스에 돌려줍니다.
//!
//! - 조합 중인 글자(`compositionupdate`)는 `FormKey::Compose`, 조합이 끝난 글자(`compositionend`)와 조합 없이 입력된 글자(`input`)는 `FormKey::Commit`입니다.
//! - 조합하는 동안의 키(`keydown`)는 입력기의 것이므로 폼에 주지 않습니다. 입력기가 확정에 쓴 Enter가 입장으로 읽히지 않게 하는 것입니다.
//! - 붙여 넣기는 입력 칸의 `paste` 이벤트에서 글자를 읽으므로 브라우저의 읽기 권한을 묻지 않습니다.

#[cfg(any(target_arch = "wasm32", test))]
use caravan_client_core::{FormKey, Lang, Phrase};

/// 스크린 리더가 숨은 입력 칸을 읽을 때 쓰는 이름입니다. 이름 칸의 이름표와 같은 글자를 지금 언어로 말합니다.
#[cfg(any(target_arch = "wasm32", test))]
fn aria_label(lang: Lang) -> String {
    lang.say(&Phrase::NameLabel)
}

/// 입력 칸의 `keydown`이 폼에 주는 키입니다. 글자를 입력하는 키는 `input` 이벤트가 글자로 알려 주므로 여기서는 없습니다.
/// 조합하는 중의 키는 입력기의 것이고, 누르고 있어서 되풀이되는 것은 글자 지우기뿐입니다. 입장과 칸 이동과 언어 바꾸기가 되풀이되면 안 됩니다.
#[cfg(any(target_arch = "wasm32", test))]
fn key_for(key: &str, composing: bool, repeat: bool) -> Option<FormKey> {
    if composing {
        return None;
    }
    match key {
        "Backspace" => Some(FormKey::Backspace),
        "Enter" if !repeat => Some(FormKey::Enter),
        "Tab" if !repeat => Some(FormKey::Tab),
        "ArrowLeft" if !repeat => Some(FormKey::Left),
        "ArrowRight" if !repeat => Some(FormKey::Right),
        _ => None,
    }
}

/// 입력 칸의 `input` 이벤트가 폼에 주는 글자입니다. 조합 없이 입력된 글자(`insertText`)만 받습니다.
/// 조합 중에 오는 `input`(`insertCompositionText`)은 `compositionend`가 확정한 글자와 겹치므로 버립니다.
#[cfg(any(target_arch = "wasm32", test))]
fn typed(input_type: &str, composing: bool, data: Option<String>) -> Option<FormKey> {
    if composing || input_type != "insertText" {
        return None;
    }
    data.filter(|data| !data.is_empty()).map(FormKey::Commit)
}

#[cfg(target_arch = "wasm32")]
pub use browser::{deliver, focus, install};

#[cfg(target_arch = "wasm32")]
mod browser {
    use std::cell::RefCell;
    use std::rc::Rc;

    use bevy::clipboard::Clipboard;
    use bevy::prelude::*;
    use bevy::ui::{ComputedNode, UiGlobalTransform};
    use caravan_client_core::{Focus, FormKey};
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;
    use web_sys::{
        ClipboardEvent, CompositionEvent, Event, HtmlElement, HtmlInputElement, InputEvent,
        KeyboardEvent,
    };

    use super::{aria_label, key_for, typed};
    use crate::net::{ClientFlow, Net, run_commands};
    use crate::start::{StartNodes, ime_anchor};

    /// 브라우저가 입력 칸에서 받은 키를 프레임이 올 때까지 모아 둡니다.
    type Queue = Rc<RefCell<Vec<FormKey>>>;

    /// 화면에 보이지 않는 입력 칸입니다. 브라우저의 이벤트 처리기는 칸이 사라질 때까지 살아 있어야 하므로 이 값이 가지고 있습니다.
    pub struct Hidden {
        input: HtmlInputElement,
        queue: Queue,
        _listeners: Vec<Closure<dyn FnMut(Event)>>,
    }

    /// `target`의 `name` 이벤트마다 `handler`를 부르게 하고, 처리기를 살려 둘 값을 돌려줍니다. 다른 종류의 이벤트는 건너뜁니다.
    fn listen<E: JsCast + 'static>(
        target: &web_sys::EventTarget,
        name: &str,
        mut handler: impl FnMut(E) + 'static,
    ) -> Option<Closure<dyn FnMut(Event)>> {
        let closure = Closure::<dyn FnMut(Event)>::wrap(Box::new(move |event: Event| {
            if let Ok(event) = event.dyn_into::<E>() {
                handler(event);
            }
        }));
        target
            .add_event_listener_with_callback(name, closure.as_ref().unchecked_ref())
            .ok()?;
        Some(closure)
    }

    impl Hidden {
        /// 입력 칸을 만들어서 페이지에 붙입니다. 브라우저가 칸을 주지 않으면 없습니다.
        fn create() -> Option<Hidden> {
            let document = web_sys::window()?.document()?;
            let input: HtmlInputElement = document.create_element("input").ok()?.dyn_into().ok()?;
            input.set_type("text");
            for (name, value) in [
                ("autocomplete", "off"),
                ("autocapitalize", "off"),
                ("autocorrect", "off"),
                ("spellcheck", "false"),
                ("tabindex", "-1"),
            ] {
                input.set_attribute(name, value).ok()?;
            }
            input
                .style()
                .set_css_text(
                    "position:fixed;left:0;top:0;width:1px;height:1px;padding:0;margin:0;border:0;\
                     outline:none;opacity:0;pointer-events:none;z-index:-1;caret-color:transparent;",
                );
            document.body()?.append_child(&input).ok()?;

            let queue: Queue = Rc::default();
            let push = |queue: &Queue| {
                let queue = queue.clone();
                move |key: FormKey| queue.borrow_mut().push(key)
            };
            let mut listeners = Vec::new();
            let target: &web_sys::EventTarget = input.as_ref();

            let compose = push(&queue);
            listeners.extend(listen::<CompositionEvent>(
                target,
                "compositionupdate",
                move |event| compose(FormKey::Compose(event.data().unwrap_or_default())),
            ));

            let (end, cleared) = (push(&queue), input.clone());
            listeners.extend(listen::<CompositionEvent>(
                target,
                "compositionend",
                move |event| {
                    if let Some(text) = event.data().filter(|text| !text.is_empty()) {
                        end(FormKey::Commit(text));
                    }
                    end(FormKey::Compose(String::new()));
                    cleared.set_value("");
                },
            ));

            let (insert, cleared) = (push(&queue), input.clone());
            listeners.extend(listen::<InputEvent>(target, "input", move |event| {
                if let Some(key) = typed(&event.input_type(), event.is_composing(), event.data()) {
                    insert(key);
                }
                if !event.is_composing() {
                    cleared.set_value("");
                }
            }));

            let special = push(&queue);
            listeners.extend(listen::<KeyboardEvent>(target, "keydown", move |event| {
                let composing =
                    event.is_composing() || event.key_code() == 229 || event.key() == "Process";
                if let Some(key) = key_for(&event.key(), composing, event.repeat()) {
                    event.prevent_default();
                    special(key);
                } else if !composing
                    && matches!(
                        event.key().as_str(),
                        "Enter" | "Tab" | "ArrowLeft" | "ArrowRight"
                    )
                {
                    // 되풀이되는 키는 폼에 주지 않지만, 브라우저가 초점을 옮기지 못하게는 막습니다.
                    event.prevent_default();
                }
            }));

            let paste = push(&queue);
            listeners.extend(listen::<ClipboardEvent>(target, "paste", move |event| {
                event.prevent_default();
                if let Some(text) = event
                    .clipboard_data()
                    .and_then(|data| data.get_data("text").ok())
                {
                    paste(FormKey::Paste(text));
                }
            }));

            Some(Hidden {
                input,
                queue,
                _listeners: listeners,
            })
        }
    }

    /// 입력 칸을 만들어서 `App`에 넣습니다. 만들지 못하면 한글 조합만 되지 않고 나머지는 그대로 동작합니다.
    pub fn install(app: &mut App) {
        match Hidden::create() {
            Some(hidden) => {
                app.insert_non_send(hidden);
            }
            None => warn!("the browser gave no input element, so a hangul name can only be pasted"),
        }
    }

    /// 입력 칸이 모은 키를 폼에 줍니다. `read_form_keys`와 같은 자리에서 실행하며, 시작 화면이 아닐 때 온 키는 버립니다.
    pub fn deliver(
        hidden: Option<NonSendMut<Hidden>>,
        mut net: NonSendMut<Net>,
        mut flow: ResMut<ClientFlow>,
        mut clipboard: ResMut<Clipboard>,
    ) {
        let Some(hidden) = hidden else {
            return;
        };
        let keys: Vec<FormKey> = hidden.queue.take();
        if flow.0.form().is_none() {
            return;
        }
        for key in keys {
            let commands = flow.0.on_key(key);
            run_commands(commands, &mut flow.0, &mut net, &mut clipboard);
        }
    }

    /// 이름 칸에 입력이 있는 동안만 입력 칸에 초점을 주고, 아니면 캔버스에 돌려줍니다. 입력 칸은 이름 칸 아래에 놓아서 입력기의 후보 창이 그 곁에 뜨게 합니다.
    /// 입력 칸의 접근성 이름(`aria-label`)은 프레임마다 지금 언어의 「이름」과 맞춥니다.
    pub fn focus(
        hidden: Option<NonSend<Hidden>>,
        flow: Res<ClientFlow>,
        nodes: Option<Res<StartNodes>>,
        boxes: Query<(&ComputedNode, &UiGlobalTransform)>,
    ) {
        let Some(hidden) = hidden else {
            return;
        };
        let label = aria_label(flow.0.lang());
        if hidden.input.get_attribute("aria-label").as_deref() != Some(label.as_str()) {
            let _ = hidden.input.set_attribute("aria-label", &label);
        }
        let wanted = flow.0.form().is_some_and(|form| form.focus == Focus::Name);
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return;
        };
        let focused = document
            .active_element()
            .is_some_and(|active| active == *hidden.input.as_ref());
        if wanted && !focused {
            let _ = hidden.input.focus();
        } else if !wanted && focused {
            hidden.input.blur().ok();
            if let Some(canvas) = document
                .query_selector("#bevy")
                .ok()
                .flatten()
                .and_then(|element| element.dyn_into::<HtmlElement>().ok())
            {
                let _ = canvas.focus();
            }
        }
        if wanted
            && let Some((node, transform)) =
                nodes.and_then(|nodes| boxes.get(nodes.name_box()).ok())
        {
            let anchor = ime_anchor(transform.translation, node.size, node.inverse_scale_factor);
            let style = hidden.input.style();
            let _ = style.set_property("left", &format!("{}px", anchor.x));
            let _ = style.set_property("top", &format!("{}px", anchor.y));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hidden_input_is_named_name_in_the_language_of_the_screen() {
        assert_eq!(aria_label(Lang::Ko), "이름");
        assert_eq!(aria_label(Lang::En), "NAME");
    }

    #[test]
    fn the_keys_that_do_not_type_a_letter_go_to_the_form_once() {
        for (key, expected) in [
            ("Backspace", FormKey::Backspace),
            ("Enter", FormKey::Enter),
            ("Tab", FormKey::Tab),
            ("ArrowLeft", FormKey::Left),
            ("ArrowRight", FormKey::Right),
        ] {
            assert_eq!(key_for(key, false, false), Some(expected), "{key}");
        }
        assert_eq!(
            key_for("a", false, false),
            None,
            "a letter comes as an input event"
        );
        assert_eq!(key_for("Escape", false, false), None);
    }

    #[test]
    fn holding_a_key_keeps_erasing_but_never_joins_or_moves_or_switches_again() {
        assert_eq!(key_for("Backspace", false, true), Some(FormKey::Backspace));
        for key in ["Enter", "Tab", "ArrowLeft", "ArrowRight"] {
            assert_eq!(key_for(key, false, true), None, "{key}");
        }
    }

    #[test]
    fn a_key_pressed_while_the_input_method_composes_belongs_to_the_input_method() {
        for key in ["Backspace", "Enter", "Tab", "ArrowLeft", "ArrowRight"] {
            assert_eq!(key_for(key, true, false), None, "{key}");
        }
    }

    #[test]
    fn only_a_letter_typed_without_composition_is_a_commit() {
        assert_eq!(
            typed("insertText", false, Some("K".to_string())),
            Some(FormKey::Commit("K".to_string()))
        );
        assert_eq!(
            typed("insertText", false, Some("한".to_string())),
            Some(FormKey::Commit("한".to_string()))
        );
        assert_eq!(
            typed("insertCompositionText", true, Some("한".to_string())),
            None,
            "the composition ends with compositionend, which commits it"
        );
        assert_eq!(
            typed("insertCompositionText", false, Some("한".to_string())),
            None,
            "a browser that reports it after the composition would commit it twice"
        );
        assert_eq!(typed("insertText", true, Some("a".to_string())), None);
        assert_eq!(typed("insertText", false, None), None);
        assert_eq!(typed("insertText", false, Some(String::new())), None);
        assert_eq!(typed("deleteContentBackward", false, None), None);
        assert_eq!(typed("insertLineBreak", false, None), None);
    }
}
