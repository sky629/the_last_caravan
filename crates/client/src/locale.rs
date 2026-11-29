//! 기기의 언어에서 처음의 화면 언어를 정합니다. 사람이 언어를 고른 적이 없을 때만 씁니다(`caravan_client_core::Flow::new`).
//! 언어 태그를 해석하는 규칙(`Lang::from_locale`)은 Bevy를 모르는 `caravan_client_core`에 있고, 이 파일은 태그를 읽어 오기만 합니다.
//! 웹은 `navigator.language`이고, PC는 운영체제의 설정입니다(macOS와 Windows의 사용자 언어, 그 밖은 환경 변수).

use caravan_client_core::Lang;

/// 기기의 언어입니다. 한국어이면 한국어이고, 다른 언어이거나 알 수 없으면 영어입니다.
pub fn system_lang() -> Lang {
    tag().map_or(Lang::En, |tag| Lang::from_locale(&tag))
}

#[cfg(target_arch = "wasm32")]
fn tag() -> Option<String> {
    web_sys::window()?.navigator().language()
}

#[cfg(not(target_arch = "wasm32"))]
fn tag() -> Option<String> {
    sys_locale::get_locale()
}
