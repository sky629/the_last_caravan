//! 플레이어의 이름입니다. 서버는 `Join`의 이름을, 클라이언트는 시작 화면의 이름 칸을 같은 함수로 검사합니다.
//! 규칙 크레이트는 이름을 알지 못합니다. 이름은 서버의 자리(`Seat`)와 명단 메시지, 결과 화면의 기록에만 있습니다.
//! 오류는 종류(`NameError`)만 정하고, 화면에 보이는 문장은 클라이언트가 언어에 맞게 만듭니다.

use std::fmt;

/// 앞뒤 공백을 지운 뒤 1자 이상 `MAX_CHARS`자 이하이고, 영문 대소문자, 숫자, 한글 완성형 음절(가~힣), 공백, `-`, `_`만 있는 이름입니다. 같은 이름을 허용합니다.
/// 길이는 바이트 수가 아니라 글자 수로 셉니다. 한글 한 글자는 UTF-8에서 3바이트이므로 이름 하나는 최대 36바이트입니다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerName(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameError {
    Empty,
    TooLong { max: usize },
    BadChar(char),
}

impl PlayerName {
    pub const MAX_CHARS: usize = 12;

    /// 이름에 넣을 수 있는 문자입니다. 시작 화면의 이름 칸이 이 함수로 입력을 거릅니다.
    /// 한글은 완성형 음절만 받습니다. 한글 입력기가 조합하는 도중의 자모(ㄱ, ㅏ)와 한자, 이모지는 받지 않습니다.
    pub fn allows(c: char) -> bool {
        c.is_ascii_alphanumeric()
            || c == ' '
            || c == '-'
            || c == '_'
            || ('\u{AC00}'..='\u{D7A3}').contains(&c)
    }

    pub fn parse(raw: &str) -> Result<PlayerName, NameError> {
        let name = raw.trim();
        if name.is_empty() {
            return Err(NameError::Empty);
        }
        if let Some(bad) = name.chars().find(|&c| !PlayerName::allows(c)) {
            return Err(NameError::BadChar(bad));
        }
        if name.chars().count() > Self::MAX_CHARS {
            return Err(NameError::TooLong {
                max: Self::MAX_CHARS,
            });
        }
        Ok(PlayerName(name.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PlayerName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spaces_around_the_name_are_dropped_and_the_rest_is_kept() {
        let name = PlayerName::parse("  Kang Lee ").unwrap();
        assert_eq!(name.as_str(), "Kang Lee");
    }

    #[test]
    fn a_name_of_twelve_letters_is_the_longest_allowed() {
        assert!(PlayerName::parse("ABCDEFGHIJKL").is_ok());
        assert_eq!(
            PlayerName::parse("ABCDEFGHIJKLM"),
            Err(NameError::TooLong { max: 12 })
        );
    }

    #[test]
    fn the_length_is_counted_after_the_spaces_are_dropped() {
        assert!(PlayerName::parse("   ABCDEFGHIJKL   ").is_ok());
    }

    #[test]
    fn a_blank_name_is_empty() {
        assert_eq!(PlayerName::parse(""), Err(NameError::Empty));
        assert_eq!(PlayerName::parse("   "), Err(NameError::Empty));
    }

    #[test]
    fn only_letters_digits_hangul_syllables_spaces_dashes_and_underscores_are_allowed() {
        assert!(PlayerName::parse("Kang_7-b c").is_ok());
        assert!(PlayerName::parse("기태 7_a-b").is_ok());
        assert_eq!(PlayerName::parse("kang!"), Err(NameError::BadChar('!')));
        assert_eq!(PlayerName::parse("a\tb"), Err(NameError::BadChar('\t')));
        assert_eq!(PlayerName::parse("a\nb"), Err(NameError::BadChar('\n')));
    }

    #[test]
    fn every_hangul_syllable_is_allowed_and_nothing_next_to_the_range_is() {
        assert!(PlayerName::allows('가'));
        assert!(PlayerName::allows('힣'));
        assert!(PlayerName::allows('한'));
        assert!(
            !PlayerName::allows('\u{ABFF}'),
            "just below the first syllable"
        );
        assert!(
            !PlayerName::allows('\u{D7A4}'),
            "just above the last syllable"
        );
    }

    #[test]
    fn a_letter_a_hangul_input_method_has_not_finished_is_refused() {
        for jamo in ['ㄱ', 'ㅏ', 'ㅎ', '\u{1100}', '\u{1161}', '\u{3164}'] {
            assert!(!PlayerName::allows(jamo), "{jamo:?}");
            assert_eq!(
                PlayerName::parse(&format!("기{jamo}")),
                Err(NameError::BadChar(jamo)),
                "{jamo:?}"
            );
        }
    }

    #[test]
    fn han_characters_kana_and_emoji_are_refused() {
        for other in ['漢', 'あ', '😀', 'é', '\u{3000}'] {
            assert!(!PlayerName::allows(other), "{other:?}");
        }
        assert_eq!(PlayerName::parse("a😀"), Err(NameError::BadChar('😀')));
    }

    #[test]
    fn the_length_is_counted_in_letters_not_in_bytes() {
        let twelve = "가나다라마바사아자차카타";
        assert_eq!(twelve.chars().count(), 12);
        assert_eq!(twelve.len(), 36, "three bytes a letter");
        assert_eq!(PlayerName::parse(twelve).unwrap().as_str(), twelve);

        assert_eq!(
            PlayerName::parse("가나다라마바사아자차카타파"),
            Err(NameError::TooLong { max: 12 })
        );
        assert!(
            PlayerName::parse("가나다라마 ABCDEF").is_ok(),
            "mixed, 12 letters"
        );
        assert_eq!(
            PlayerName::parse("가나다라마 ABCDEFG"),
            Err(NameError::TooLong { max: 12 })
        );
    }

    #[test]
    fn the_same_name_is_allowed_twice() {
        assert_eq!(PlayerName::parse("KANG"), PlayerName::parse("KANG"));
    }
}
