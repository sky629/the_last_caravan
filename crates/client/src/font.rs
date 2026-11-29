//! 화면의 모든 글자에 쓰는 글꼴입니다. 한글과 영문을 모두 그리는 도트 글꼴 갈무리(Galmuri)의 GalmuriMono9이고,
//! 실행 파일에 넣어서(`include_bytes!`) 웹과 PC가 같은 글자를 그립니다. 라이선스는 SIL OFL 1.1이고 글은 `assets/fonts/LICENSE-Galmuri.txt`에 있습니다.
//! 웹 빌드는 이 글이 `index.html`의 주석으로 페이지와 함께 가고, 시험이 둘이 같은 글인지 봅니다. PC 빌드를 내줄 때는 실행 파일 곁에 이 글을 함께 둡니다.
//!
//! 이 글꼴은 한 글자의 폭이 정해져 있어서 영문자, 숫자, 공백이 한 칸이고 한글이 두 칸입니다. 결과 화면의 표가 칸을 세어서 맞추는 근거입니다(`caravan_client_core::display_width`).

use bevy::prelude::*;
use bevy::text::Font;

/// 갈무리의 GalmuriMono9입니다. 한글 완성형 11172자와 ASCII를 모두 담고 있습니다.
const GALMURI_MONO: &[u8] = include_bytes!("../assets/fonts/GalmuriMono9.ttf");

/// `TextFont`가 따로 정하지 않았을 때 가리키는 기본 글꼴의 자리에 갈무리를 넣습니다.
/// `Text`와 `Text2d`의 글자는 모두 기본 글꼴을 쓰므로 이 한 번으로 화면의 모든 글자가 갈무리가 됩니다.
/// 글꼴은 첫 프레임의 글자를 그리기 전에 등록되어야 하므로 시작할 때 한 번 실행합니다.
pub fn install(mut fonts: ResMut<Assets<Font>>) {
    if let Err(err) = fonts.insert(AssetId::default(), Font::from_bytes(GALMURI_MONO.to_vec())) {
        error!("cannot install the font: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 글꼴 파일의 `name` 표에 이름이 있는지 봅니다. 표의 글자는 Mac 방식(1바이트)과 Windows 방식(UTF-16)으로 모두 적혀 있습니다.
    fn names(bytes: &[u8], text: &str) -> bool {
        let utf16: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
        let found = |needle: &[u8]| bytes.windows(needle.len()).any(|window| window == needle);
        found(text.as_bytes()) || found(&utf16)
    }

    #[test]
    fn the_font_in_the_executable_is_the_hangul_pixel_font_with_its_license_beside_it() {
        assert_eq!(
            &GALMURI_MONO[..4],
            &[0x00, 0x01, 0x00, 0x00],
            "a TrueType file"
        );
        assert!(names(GALMURI_MONO, "GalmuriMono9"));
        let license = include_str!("../assets/fonts/LICENSE-Galmuri.txt");
        assert!(license.contains("SIL OPEN FONT LICENSE Version 1.1"));
        assert!(license.contains("Lee Minseo"));
    }

    #[test]
    fn the_web_page_carries_the_whole_license_text_of_the_font() {
        let page = include_str!("../index.html");
        let license = include_str!("../assets/fonts/LICENSE-Galmuri.txt");
        assert!(
            page.contains(license.trim_end()),
            "the comment in index.html must hold LICENSE-Galmuri.txt as it is"
        );
    }

    #[test]
    fn installing_replaces_the_default_font_that_every_text_uses() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Font>()
            .add_systems(Startup, install);
        app.update();

        let fonts = app.world().resource::<Assets<Font>>();
        let font = fonts
            .get(AssetId::default())
            .expect("the default font is in place");
        assert_eq!(font.data.as_ref().len(), GALMURI_MONO.len());
        assert_eq!(
            Handle::<Font>::default().id(),
            AssetId::default(),
            "a TextFont that names no font reads this one"
        );
    }
}
