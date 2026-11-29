//! 글자 폭입니다. 화면의 글꼴(GalmuriMono)은 영문자와 숫자와 공백이 한 칸이고 한글이 두 칸이므로, 표는 바이트 수나 글자 수가 아니라 칸의 수로 맞춥니다.

/// 이름과 숫자의 칸을 세는 데 필요한 범위에서 두 칸을 차지하는 글자입니다. 한글(자모와 완성형 음절), 한자와 가나, 전각 기호입니다.
/// 화살표와 말줄임표처럼 글꼴에서 두 칸이어도 표에 들어가지 않는 글자는 세지 않습니다.
fn is_wide(c: char) -> bool {
    matches!(
        c,
        '\u{1100}'..='\u{115F}'
            | '\u{2E80}'..='\u{A4CF}'
            | '\u{AC00}'..='\u{D7A3}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{FE30}'..='\u{FE6F}'
            | '\u{FF00}'..='\u{FF60}'
            | '\u{FFE0}'..='\u{FFE6}'
    )
}

/// 글꼴에서 차지하는 칸의 수입니다. 영문자, 숫자, 공백은 한 칸이고 한글은 두 칸입니다.
pub fn display_width(text: &str) -> usize {
    text.chars().map(|c| if is_wide(c) { 2 } else { 1 }).sum()
}

/// `width`칸이 되도록 오른쪽에 공백을 붙입니다. 이미 넘으면 그대로입니다.
pub fn pad_end(text: &str, width: usize) -> String {
    let fill = width.saturating_sub(display_width(text));
    format!("{text}{}", " ".repeat(fill))
}

/// `width`칸이 되도록 왼쪽에 공백을 붙입니다. 이미 넘으면 그대로입니다.
pub fn pad_start(text: &str, width: usize) -> String {
    let fill = width.saturating_sub(display_width(text));
    format!("{}{text}", " ".repeat(fill))
}
