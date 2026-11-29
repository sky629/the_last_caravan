//! 결합형 한글 자모(초성, 중성, 종성)를 완성형 음절로 합칩니다. macOS의 파일 이름처럼 음절을 자모로 풀어 쓴 글(NFD)을
//! 붙여 넣으면 완성형만 받는 이름 칸이 글자를 모두 버리므로, 칸에 넣기 전에 이 합침을 거칩니다.
//! 자모의 순서는 유니코드의 한글 음절 합성식(초성 19개, 중성 21개, 종성 27개)이고, 표준 라이브러리만 씁니다.

const SYLLABLE_BASE: u32 = 0xAC00;
const LEADING_BASE: u32 = 0x1100;
const VOWEL_BASE: u32 = 0x1161;
/// 종성의 번호는 1부터이고 0은 받침이 없다는 뜻이므로, 첫 종성(U+11A8)은 `TRAILING_BASE + 1`입니다.
const TRAILING_BASE: u32 = 0x11A7;
const LEADING_COUNT: u32 = 19;
const VOWEL_COUNT: u32 = 21;
const TRAILING_COUNT: u32 = 28;
const SYLLABLE_COUNT: u32 = LEADING_COUNT * VOWEL_COUNT * TRAILING_COUNT;

/// `text`에서 붙어 있는 초성과 중성을 음절로, 받침이 없는 음절과 종성을 받침이 있는 음절로 합칩니다.
/// 짝이 없는 자모와 그 밖의 글자는 그대로 둡니다. 이미 완성형인 글자는 바뀌지 않습니다.
pub fn join_jamo(text: &str) -> String {
    let mut joined = String::with_capacity(text.len());
    for c in text.chars() {
        match joined.pop() {
            Some(last) => match join(last, c) {
                Some(syllable) => joined.push(syllable),
                None => {
                    joined.push(last);
                    joined.push(c);
                }
            },
            None => joined.push(c),
        }
    }
    joined
}

/// 앞 글자와 뒤 글자가 한 음절이 되면 그 음절입니다.
fn join(first: char, second: char) -> Option<char> {
    let (first, second) = (first as u32, second as u32);
    let leading = first
        .checked_sub(LEADING_BASE)
        .filter(|&n| n < LEADING_COUNT);
    let vowel = second.checked_sub(VOWEL_BASE).filter(|&n| n < VOWEL_COUNT);
    if let (Some(leading), Some(vowel)) = (leading, vowel) {
        let syllable = SYLLABLE_BASE + (leading * VOWEL_COUNT + vowel) * TRAILING_COUNT;
        return char::from_u32(syllable);
    }
    let without_trailing = first
        .checked_sub(SYLLABLE_BASE)
        .filter(|&n| n < SYLLABLE_COUNT && n % TRAILING_COUNT == 0);
    let trailing = second
        .checked_sub(TRAILING_BASE)
        .filter(|&n| (1..TRAILING_COUNT).contains(&n));
    if let (Some(_), Some(trailing)) = (without_trailing, trailing) {
        return char::from_u32(first + trailing);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leading_jamo_and_a_vowel_make_a_syllable_and_a_trailing_jamo_adds_the_final_consonant() {
        assert_eq!(join_jamo("\u{1100}\u{1175}"), "기");
        assert_eq!(join_jamo("\u{1112}\u{1161}\u{11AB}"), "한");
        assert_eq!(join_jamo("\u{1100}\u{1175}\u{1110}\u{1162}"), "기태");
        assert_eq!(
            join_jamo("\u{1112}\u{1161}\u{11AB}\u{1100}\u{1173}\u{11AF}"),
            "한글"
        );
    }

    #[test]
    fn the_first_and_the_last_syllable_of_the_range_are_made() {
        assert_eq!(join_jamo("\u{1100}\u{1161}"), "가");
        assert_eq!(join_jamo("\u{1100}\u{1161}\u{11A8}"), "각");
        assert_eq!(join_jamo("\u{1112}\u{1175}\u{11C2}"), "힣");
    }

    #[test]
    fn a_whole_syllable_takes_a_trailing_jamo_only_when_it_has_no_final_consonant() {
        assert_eq!(join_jamo("가\u{11A8}"), "각");
        assert_eq!(join_jamo("각\u{11A8}"), "각\u{11A8}");
    }

    #[test]
    fn text_that_is_already_whole_or_has_no_pair_is_left_alone() {
        for text in [
            "",
            "기태 KANG_7-b",
            "\u{1100}",
            "\u{1161}",
            "\u{11A8}",
            "\u{1100}\u{1100}",
            "\u{1161}\u{1100}",
            "\u{1161}\u{11A8}",
            "ㄱㅏ",
            "漢😀é",
        ] {
            assert_eq!(join_jamo(text), text, "{text:?}");
        }
    }

    #[test]
    fn jamo_beside_whole_syllables_and_other_letters_are_joined_only_with_their_own_pair() {
        assert_eq!(
            join_jamo("A\u{1100}\u{1175}B\u{1112}\u{1161}\u{11AB}-7"),
            "A기B한-7"
        );
        assert_eq!(join_jamo("가\u{1100}\u{1161}"), "가가");
    }
}
