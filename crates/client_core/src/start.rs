//! 시작 화면의 상태입니다. Bevy를 모르므로 키 하나를 넣고 결과를 보는 테스트로 확인합니다.
//! 화면을 그리는 것과 Bevy의 키보드 이벤트를 `FormKey`로 바꾸는 것은 `caravan_client`의 `start.rs`가 합니다.
//! 언어는 기기가 기억하는 값이므로 `Flow`가 가지고, 이 화면은 언어 칸에 입력이 있는지(`Focus::Language`)만 압니다.

use caravan_protocol::{PlayerName, RoomCode};

use crate::hangul::join_jamo;
use crate::text::Phrase;

/// 글자를 넣는 입력 칸입니다. 칸마다 받는 문자와 길이의 상한이 다릅니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Name,
    Room,
}

/// 키가 가는 곳입니다. 글자를 넣는 칸 둘과, 언어를 고르는 칸입니다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Name,
    Room,
    /// 글자를 넣지 않고 왼쪽과 오른쪽 화살표로 언어를 고르는 칸입니다.
    Language,
}

impl Field {
    fn max_chars(self) -> usize {
        match self {
            Field::Name => PlayerName::MAX_CHARS,
            Field::Room => RoomCode::MAX_LEN,
        }
    }

    /// 입력한 문자를 칸에 넣을 문자로 바꿉니다. 칸이 받지 않는 문자이면 `None`입니다.
    /// 방 코드는 대문자를 소문자로 바꿔서 넣으므로, 칸에 보이는 글자가 서버가 쓰는 코드와 같습니다.
    fn accept(self, c: char) -> Option<char> {
        match self {
            Field::Name => PlayerName::allows(c).then_some(c),
            Field::Room => {
                let c = c.to_ascii_lowercase();
                RoomCode::allows(c).then_some(c)
            }
        }
    }
}

/// 시작 화면이 받는 키입니다. 글자는 Bevy가 알려 준 문자 그대로이고, 칸이 받지 않는 문자는 칸이 거릅니다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormKey {
    Char(char),
    Backspace,
    /// 다음 칸으로 갑니다. 마지막 칸이면 첫 칸으로 돌아갑니다.
    Tab,
    Enter,
    /// 왼쪽 화살표입니다. 언어 칸에서만 일을 하고, `Flow`가 언어를 바꿉니다.
    Left,
    /// 오른쪽 화살표입니다. 언어 칸에서만 일을 하고, `Flow`가 언어를 바꿉니다.
    Right,
    /// 클립보드에서 읽은 글자입니다. 이름 칸에는 한 글자씩 넣은 것과 같고, 방 코드 칸에는 칸의 글자를 바꿔 넣습니다.
    Paste(String),
    /// 한글 입력기가 조합을 끝내고 확정한 글자입니다. 한 글자씩 넣은 것과 같습니다.
    Commit(String),
    /// 한글 입력기가 조합하는 중인 글자입니다. 아직 칸의 글자가 아니고, 이름 칸의 끝에 보여 주기만 합니다. 비어 있으면 조합이 끝났거나 취소되었습니다.
    Compose(String),
}

/// 글자 입력 칸 하나입니다. 글자는 끝에만 더하고 끝에서만 지웁니다(커서 이동은 없습니다).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextField {
    field: Field,
    text: String,
}

impl TextField {
    /// `text`에서 칸이 받는 글자만 상한까지 넣은 칸입니다. 기기에 저장된 값과 주소의 값은 믿을 수 없으므로 거릅니다.
    pub fn new(field: Field, text: &str) -> TextField {
        let mut input = TextField {
            field,
            text: String::new(),
        };
        text.chars().for_each(|c| input.push(c));
        input
    }

    /// 칸이 받지 않는 글자와 상한을 넘는 글자는 버립니다. 맨 앞의 공백도 버립니다.
    /// 이름의 규칙은 앞뒤의 공백을 지운 뒤에 글자를 세므로, 맨 앞의 공백을 받으면 칸의 상한과 규칙의 상한이 어긋나서 끝 글자가 잘립니다.
    pub fn push(&mut self, c: char) {
        if self.text.chars().count() >= self.field.max_chars() || (c == ' ' && self.text.is_empty())
        {
            return;
        }
        if let Some(c) = self.field.accept(c) {
            self.text.push(c);
        }
    }

    /// 붙여 넣은 글자와 입력기가 확정한 글자를 한 글자씩 넣은 것과 같게 넣습니다.
    /// 이름 칸은 자모로 풀어 쓴 한글을 완성형으로 먼저 합칩니다. 이름의 규칙은 완성형만 받으므로, 합치지 않으면 글자가 모두 버려집니다.
    pub fn push_str(&mut self, text: &str) {
        match self.field {
            Field::Name => join_jamo(text).chars().for_each(|c| self.push(c)),
            Field::Room => text.chars().for_each(|c| self.push(c)),
        }
    }

    pub fn backspace(&mut self) {
        self.text.pop();
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}

/// 방 코드 칸에 붙여 넣은 글자에서 방 코드로 쓸 부분입니다.
/// - `?`가 있으면 초대 링크(`...?room=k7m2q&server=...`)로 보고, 쿼리에서 이름이 정확히 `room`인 값을 돌려줍니다.
///   `room`이 없는 링크에서는 가져올 것이 없으므로 `None`입니다. 링크를 통째로 넣으면 칸이 받는 글자만 남아서 엉뚱한 코드가 되고,
///   없는 코드는 새 방이 되므로 친구의 방이 아닌 빈 방에 들어가게 됩니다.
/// - `?`가 없으면 글자 전체입니다.
fn room_in_paste(pasted: &str) -> Option<&str> {
    let Some((_, query)) = pasted.split_once('?') else {
        return Some(pasted);
    };
    let query = query.split('#').next().unwrap_or(query);
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find_map(|(key, value)| (key == "room").then_some(value))
        .map(|value| value.split(char::is_whitespace).next().unwrap_or(value))
}

/// 입장을 요청하는 값입니다. 시작 화면이 검사를 마친 값만 담습니다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JoinRequest {
    pub name: PlayerName,
    /// 없으면 서버가 새 방을 만듭니다.
    pub room: Option<RoomCode>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartForm {
    pub name: TextField,
    pub room: TextField,
    pub focus: Focus,
    /// 칸 아래에 보이는 한 줄입니다. 거절된 이유, 끊긴 이유, 잘못 입력한 값의 이유입니다. 문구의 종류로 가지고 있어서 언어를 바꾸면 곧바로 바뀝니다.
    pub notice: Option<Phrase>,
    /// 입력기가 이름 칸에서 조합하는 중인 글자입니다. 이름의 글자가 아니므로 입장 요청에 들어가지 않고, 확정되면 `name`에 들어갑니다.
    pub preedit: String,
}

impl StartForm {
    /// 칸을 미리 채운 시작 화면입니다. 이름 칸이 비어 있으면 이름 칸에서, 아니면 방 코드 칸에서 시작합니다.
    pub fn new(name: &str, room: &str, notice: Option<Phrase>) -> StartForm {
        let name = TextField::new(Field::Name, name);
        let focus = if name.text().trim().is_empty() {
            Focus::Name
        } else {
            Focus::Room
        };
        StartForm {
            name,
            room: TextField::new(Field::Room, room),
            focus,
            notice,
            preedit: String::new(),
        }
    }

    /// Enter가 하는 일의 안내입니다. 방 코드 칸이 비어 있으면 새 방을 만든다고 알려 줍니다.
    pub fn enter_hint(&self) -> Phrase {
        if self.room.text().trim().is_empty() {
            Phrase::EnterCreate
        } else {
            Phrase::EnterJoin
        }
    }

    /// 글자가 들어가는 칸입니다. 언어 칸에는 글자가 들어가지 않습니다.
    fn focused(&mut self) -> Option<&mut TextField> {
        match self.focus {
            Focus::Name => Some(&mut self.name),
            Focus::Room => Some(&mut self.room),
            Focus::Language => None,
        }
    }

    /// 방 코드 칸에 붙여 넣습니다. 칸에 있던 글자를 붙여 넣은 방 코드로 바꿔 넣습니다.
    /// 칸이 마지막 방 코드로 채워져 있을 때 이어 붙이면 두 코드가 합쳐져서, 친구의 방이 아닌 빈 방에 혼자 들어가게 되기 때문입니다.
    /// 붙여 넣은 글자에서 방 코드로 쓸 글자가 하나도 나오지 않으면 칸을 그대로 둡니다. 칸이 비는 것은 새 방을 만든다는 뜻이기 때문입니다.
    fn paste_room(&mut self, pasted: &str) {
        let Some(code) = room_in_paste(pasted) else {
            return;
        };
        let pasted = TextField::new(Field::Room, code);
        if !pasted.text().is_empty() {
            self.room = pasted;
        }
    }

    /// 키 하나를 처리합니다. Enter에서 두 칸이 모두 맞으면 입장 요청을 돌려주고, 맞지 않으면 `notice`에 이유를 적고 틀린 칸으로 갑니다.
    pub fn press(&mut self, key: FormKey) -> Option<JoinRequest> {
        match key {
            FormKey::Char(c) => {
                self.notice = None;
                if let Some(field) = self.focused() {
                    field.push(c);
                }
            }
            FormKey::Commit(text) => {
                self.notice = None;
                self.preedit.clear();
                if let Some(field) = self.focused() {
                    field.push_str(&text);
                }
            }
            FormKey::Compose(text) => {
                // 조합은 이름 칸에서만 보여 줍니다. 다른 칸에 들어온 조합은 입력기가 아직 이전 칸을 보고 있는 것이므로 버립니다.
                self.preedit = if self.focus == Focus::Name {
                    text
                } else {
                    String::new()
                };
            }
            FormKey::Paste(text) => {
                self.notice = None;
                match self.focus {
                    Focus::Name => self.name.push_str(&text),
                    Focus::Room => self.paste_room(&text),
                    Focus::Language => {}
                }
            }
            FormKey::Backspace => {
                if let Some(field) = self.focused() {
                    field.backspace();
                }
            }
            FormKey::Tab => {
                self.preedit.clear();
                self.focus = match self.focus {
                    Focus::Name => Focus::Room,
                    Focus::Room => Focus::Language,
                    Focus::Language => Focus::Name,
                };
            }
            FormKey::Left | FormKey::Right => {}
            FormKey::Enter => return self.submit(),
        }
        None
    }

    fn submit(&mut self) -> Option<JoinRequest> {
        self.preedit.clear();
        let name = match PlayerName::parse(self.name.text()) {
            Ok(name) => name,
            Err(err) => {
                self.notice = Some(Phrase::NameProblem(err));
                self.focus = Focus::Name;
                return None;
            }
        };
        let room = if self.room.text().trim().is_empty() {
            None
        } else {
            match RoomCode::parse(self.room.text()) {
                Ok(room) => Some(room),
                Err(err) => {
                    self.notice = Some(Phrase::RoomProblem(err));
                    self.focus = Focus::Room;
                    return None;
                }
            }
        };
        Some(JoinRequest { name, room })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use caravan_protocol::NameError;

    fn type_text(form: &mut StartForm, text: &str) {
        for c in text.chars() {
            form.press(FormKey::Char(c));
        }
    }

    #[test]
    fn pasting_an_invite_link_into_the_room_field_takes_only_its_room_code() {
        let mut form = StartForm::new("KANG", "", None);
        assert_eq!(form.focus, Focus::Room);
        form.press(FormKey::Paste(
            "http://127.0.0.1:8080/?room=K7m2q&server=ws://10.0.0.5:7777".to_string(),
        ));
        assert_eq!(form.room.text(), "k7m2q");

        let mut plain = StartForm::new("KANG", "", None);
        plain.press(FormKey::Paste("k7m2q".to_string()));
        assert_eq!(plain.room.text(), "k7m2q", "a bare code is taken as it is");

        let mut name = StartForm::new("", "", None);
        assert_eq!(name.focus, Focus::Name);
        name.press(FormKey::Paste("room=abc".to_string()));
        assert_eq!(
            name.name.text(),
            "roomabc",
            "the name field takes what it is given"
        );
    }

    #[test]
    fn pasting_into_a_room_field_that_is_already_filled_replaces_it_instead_of_joining_two_codes() {
        // 칸이 마지막 방 코드로 채워져 있을 때 붙여 넣으면 두 코드가 이어 붙어서 빈 새 방에 혼자 들어가게 됩니다.
        let mut form = StartForm::new("KANG", "oldroom", None);
        assert_eq!(form.focus, Focus::Room);
        form.press(FormKey::Paste("k7m2q".to_string()));
        assert_eq!(form.room.text(), "k7m2q");

        form.press(FormKey::Paste(
            "http://127.0.0.1:8080/?room=night&server=ws://10.0.0.5:7777".to_string(),
        ));
        assert_eq!(form.room.text(), "night", "a link replaces it as well");
    }

    #[test]
    fn only_a_query_value_named_exactly_room_is_taken_from_a_link() {
        let paste = |link: &str| {
            let mut form = StartForm::new("KANG", "oldroom", None);
            form.press(FormKey::Paste(link.to_string()));
            form.room.text().to_string()
        };
        assert_eq!(
            paste("http://x/?classroom=abc&room=k7m2q"),
            "k7m2q",
            "a name that merely ends in room is not room"
        );
        assert_eq!(
            paste("http://x/?room=a&room=b"),
            "a",
            "the first value wins"
        );
        assert_eq!(paste("http://x/?sub-room=abc"), "oldroom");
        assert_eq!(
            paste("http://x/?x=1#room=abc"),
            "oldroom",
            "a fragment is not the query"
        );
        assert_eq!(paste("http://x/?room=k7m2q#top"), "k7m2q");
        assert_eq!(paste("http://x/?room=k7m2q \n"), "k7m2q");
    }

    #[test]
    fn a_paste_with_no_room_code_in_it_leaves_the_field_as_it_was() {
        // 칸이 비는 것은 새 방을 만든다는 뜻이므로, 붙여 넣은 것에서 코드가 나오지 않으면 칸을 비우지 않습니다.
        for nothing in [
            "",
            "   ",
            "!!!",
            "http://x/?server=ws://a:1",
            "http://x/?room=",
            "한글",
        ] {
            let mut form = StartForm::new("KANG", "oldroom", None);
            form.press(FormKey::Paste(nothing.to_string()));
            assert_eq!(form.room.text(), "oldroom", "{nothing:?}");
        }
    }

    #[test]
    fn a_space_in_front_is_not_taken_so_the_last_letter_is_not_cut_off() {
        let name = TextField::new(Field::Name, " ABCDEFGHIJKL");
        assert_eq!(name.text(), "ABCDEFGHIJKL");

        let mut typed = TextField::new(Field::Name, "");
        " A B".chars().for_each(|c| typed.push(c));
        assert_eq!(typed.text(), "A B", "a space inside the name stays");
    }

    #[test]
    fn a_field_takes_only_the_letters_its_kind_allows() {
        let mut name = TextField::new(Field::Name, "");
        for c in "Ka ng_1-!한ㄱ漢😀\t\n".chars() {
            name.push(c);
        }
        assert_eq!(
            name.text(),
            "Ka ng_1-한",
            "a hangul syllable stays, a jamo and the rest do not"
        );

        let mut room = TextField::new(Field::Room, "");
        for c in "K7m 2Q_-!한".chars() {
            room.push(c);
        }
        assert_eq!(
            room.text(),
            "k7m2q_-",
            "a room code is lowercase and has no spaces"
        );
    }

    #[test]
    fn a_field_stops_at_its_limit() {
        let mut name = TextField::new(Field::Name, "");
        "ABCDEFGHIJKLMNOP".chars().for_each(|c| name.push(c));
        assert_eq!(name.text(), "ABCDEFGHIJKL", "12 letters");

        let mut room = TextField::new(Field::Room, "");
        "abcdefghijklmnopqrstuvwxyz"
            .chars()
            .for_each(|c| room.push(c));
        assert_eq!(room.text(), "abcdefghijklmnop", "16 letters");
    }

    #[test]
    fn a_value_from_the_device_is_filtered_like_typing() {
        let name = TextField::new(Field::Name, "KANG\n\t한글!!!");
        assert_eq!(name.text(), "KANG한글");
        let room = TextField::new(Field::Room, "../etc/passwd");
        assert_eq!(room.text(), "etcpasswd");
    }

    #[test]
    fn backspace_removes_the_last_letter_and_nothing_from_an_empty_field() {
        let mut field = TextField::new(Field::Name, "AB");
        field.backspace();
        assert_eq!(field.text(), "A");
        field.backspace();
        field.backspace();
        assert_eq!(field.text(), "");
    }

    #[test]
    fn the_form_starts_on_the_name_when_it_is_empty_and_on_the_room_otherwise() {
        assert_eq!(StartForm::new("", "", None).focus, Focus::Name);
        assert_eq!(StartForm::new("  ", "k7m2q", None).focus, Focus::Name);
        assert_eq!(StartForm::new("KANG", "", None).focus, Focus::Room);
    }

    #[test]
    fn typing_goes_to_the_focused_field_and_tab_moves_between_fields() {
        let mut form = StartForm::new("", "", None);
        type_text(&mut form, "KANG");
        form.press(FormKey::Tab);
        type_text(&mut form, "K7M2Q");
        assert_eq!((form.name.text(), form.room.text()), ("KANG", "k7m2q"));

        form.press(FormKey::Backspace);
        assert_eq!(
            form.room.text(),
            "k7m2",
            "backspace works on the focused field"
        );
        form.press(FormKey::Tab);
        assert_eq!(
            form.focus,
            Focus::Language,
            "the language field comes after the room"
        );
        form.press(FormKey::Tab);
        assert_eq!(form.focus, Focus::Name, "tab goes round");
        form.press(FormKey::Backspace);
        assert_eq!(form.name.text(), "KAN");
    }

    #[test]
    fn a_paste_goes_in_letter_by_letter_through_the_same_filter() {
        let mut form = StartForm::new("KANG", "", None);
        assert_eq!(form.focus, Focus::Room);
        form.press(FormKey::Paste("  K7M-2Q!\n".to_string()));
        assert_eq!(form.room.text(), "k7m-2q");
        form.press(FormKey::Paste("x".repeat(40)));
        assert_eq!(
            form.room.text().len(),
            16,
            "a long paste stops at the limit"
        );
    }

    #[test]
    fn enter_with_a_name_and_a_room_asks_to_join_that_room() {
        let mut form = StartForm::new("  KANG ", "K7M2Q", None);
        let request = form.press(FormKey::Enter).expect("both fields are fine");
        assert_eq!(request.name.as_str(), "KANG");
        assert_eq!(request.room.as_ref().map(RoomCode::as_str), Some("k7m2q"));
    }

    #[test]
    fn enter_with_a_blank_room_asks_for_a_new_room() {
        let mut form = StartForm::new("KANG", "", None);
        let request = form.press(FormKey::Enter).expect("a blank room is allowed");
        assert_eq!(request.room, None);
    }

    #[test]
    fn enter_without_a_name_says_so_and_moves_to_the_name() {
        let mut form = StartForm::new("   ", "k7m2q", None);
        form.focus = Focus::Room;
        assert_eq!(form.press(FormKey::Enter), None);
        assert_eq!(form.notice, Some(Phrase::NameProblem(NameError::Empty)));
        assert_eq!(form.focus, Focus::Name);
        assert_eq!(form.room.text(), "k7m2q", "what was typed stays");
    }

    #[test]
    fn the_enter_hint_says_whether_a_room_is_made_or_joined() {
        assert_eq!(
            StartForm::new("KANG", "", None).enter_hint(),
            Phrase::EnterCreate
        );
        assert_eq!(
            StartForm::new("KANG", "k7m2q", None).enter_hint(),
            Phrase::EnterJoin
        );
    }

    #[test]
    fn typing_clears_the_notice_but_moving_does_not() {
        let mut form = StartForm::new("", "", None);
        form.press(FormKey::Enter);
        assert!(form.notice.is_some());
        form.press(FormKey::Tab);
        assert!(form.notice.is_some());
        form.press(FormKey::Char('a'));
        assert_eq!(form.notice, None);
    }

    #[test]
    fn a_hangul_name_is_typed_pasted_and_counted_in_letters() {
        let mut form = StartForm::new("", "", None);
        type_text(&mut form, "기태");
        assert_eq!(form.name.text(), "기태");
        form.press(FormKey::Paste("님 7".to_string()));
        assert_eq!(form.name.text(), "기태님 7");

        let mut full = StartForm::new("", "", None);
        form_paste(&mut full, "가나다라마바사아자차카타파하");
        assert_eq!(
            full.name.text(),
            "가나다라마바사아자차카타",
            "twelve letters, which is thirty-six bytes"
        );
        let request = full.press(FormKey::Enter).expect("a full hangul name fits");
        assert_eq!(request.name.as_str(), "가나다라마바사아자차카타");
    }

    fn form_paste(form: &mut StartForm, text: &str) {
        form.press(FormKey::Paste(text.to_string()));
    }

    #[test]
    fn a_hangul_letter_that_is_not_finished_is_not_typed_into_the_name() {
        let mut form = StartForm::new("", "", None);
        type_text(&mut form, "ㄱㅏ기ㅎ");
        assert_eq!(form.name.text(), "기");
        form_paste(&mut form, "ㄴㅏ漢😀태");
        assert_eq!(form.name.text(), "기태");
    }

    #[test]
    fn hangul_that_arrives_as_separate_jamo_is_joined_into_syllables_in_the_name() {
        // macOS가 파일 이름에서 복사하는 「기태」는 초성, 중성, 종성이 따로 떨어진 글자입니다.
        let mut form = StartForm::new("", "", None);
        form.press(FormKey::Paste(
            "\u{1100}\u{1175}\u{1110}\u{1162}".to_string(),
        ));
        assert_eq!(form.name.text(), "기태");

        form.press(FormKey::Commit("\u{1112}\u{1161}\u{11AB}".to_string()));
        assert_eq!(form.name.text(), "기태한");
        let request = form.press(FormKey::Enter).expect("the name is complete");
        assert_eq!(request.name.as_str(), "기태한");
    }

    #[test]
    fn what_the_input_method_commits_goes_in_like_typing_and_what_it_composes_does_not() {
        let mut form = StartForm::new("", "", None);
        form.press(FormKey::Compose("ㅎ".to_string()));
        assert_eq!(form.preedit, "ㅎ", "shown while it is composed");
        assert_eq!(form.name.text(), "", "but it is not part of the name yet");
        form.press(FormKey::Compose("하".to_string()));
        assert_eq!(form.preedit, "하");

        form.press(FormKey::Commit("한".to_string()));
        assert_eq!(form.name.text(), "한");
        assert_eq!(
            form.preedit, "",
            "the composition is over once it is committed"
        );

        form.press(FormKey::Compose("ㄱ".to_string()));
        form.press(FormKey::Compose(String::new()));
        assert_eq!(form.preedit, "", "an empty composition clears it");
        assert_eq!(form.name.text(), "한");
    }

    #[test]
    fn a_commit_goes_through_the_same_filter_and_limit_as_typing() {
        let mut form = StartForm::new("", "", None);
        form.press(FormKey::Commit("ㄱ한ㅏ漢😀글!".to_string()));
        assert_eq!(form.name.text(), "한글");

        form.press(FormKey::Commit("가나다라마바사아자차카타파".to_string()));
        assert_eq!(form.name.text().chars().count(), 12);

        let mut room = StartForm::new("KANG", "", None);
        assert_eq!(room.focus, Focus::Room);
        room.press(FormKey::Commit("K7한".to_string()));
        assert_eq!(room.room.text(), "k7", "the room code takes no hangul");
    }

    #[test]
    fn a_composition_is_shown_only_in_the_name_and_ends_when_the_field_changes() {
        let mut form = StartForm::new("", "", None);
        form.press(FormKey::Compose("하".to_string()));
        form.press(FormKey::Tab);
        assert_eq!(
            form.preedit, "",
            "tab leaves the name, and the composition with it"
        );

        form.press(FormKey::Compose("하".to_string()));
        assert_eq!(form.preedit, "", "the room code has nothing to show");

        let mut entering = StartForm::new("", "", None);
        entering.press(FormKey::Compose("ㅎ".to_string()));
        entering.press(FormKey::Enter);
        assert_eq!(
            entering.preedit, "",
            "an empty name asks again with nothing half-typed"
        );
    }

    #[test]
    fn tab_goes_from_the_name_to_the_room_to_the_language_and_round() {
        let mut form = StartForm::new("", "", None);
        let mut seen = Vec::new();
        for _ in 0..4 {
            seen.push(form.focus);
            form.press(FormKey::Tab);
        }
        assert_eq!(
            seen,
            [Focus::Name, Focus::Room, Focus::Language, Focus::Name]
        );
    }

    #[test]
    fn the_language_field_takes_no_letters_and_the_arrows_change_nothing_in_the_form() {
        let mut form = StartForm::new("KANG", "k7m2q", None);
        form.focus = Focus::Language;
        type_text(&mut form, "abc한");
        form_paste(&mut form, "xyz");
        form.press(FormKey::Commit("한".to_string()));
        form.press(FormKey::Backspace);
        form.press(FormKey::Left);
        form.press(FormKey::Right);

        assert_eq!((form.name.text(), form.room.text()), ("KANG", "k7m2q"));
        assert_eq!(form.focus, Focus::Language);
    }

    #[test]
    fn enter_on_the_language_field_still_asks_to_join() {
        let mut form = StartForm::new("KANG", "k7m2q", None);
        form.focus = Focus::Language;
        assert!(form.press(FormKey::Enter).is_some());
    }
}
