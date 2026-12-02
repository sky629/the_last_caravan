//! 이름, 방 코드, 서버 주소를 정하는 곳입니다.
//!
//! PC: `caravan-client --name KANG --room k7m2q --server ws://127.0.0.1:7777 --debug-net --lag 150:50 --profile two`
//! 웹: `http://127.0.0.1:8080/?room=k7m2q&name=KANG&server=ws://127.0.0.1:7777&debug-net&lag=150:50`
//! 두 방식 모두 `from_values`에서 같은 규칙으로 검사합니다. 서버 주소가 없을 때 PC는 `DEFAULT_SERVER`를, 웹은 페이지가 정한 서버(`from_page`)를 씁니다. 이름과 방 코드는 시작 화면의 칸을 미리 채우고,
//! 둘 다 있으면 시작 화면 없이 입장합니다. 값이 없으면 마지막으로 입장한 방과 이름을 기기에서 불러오고, 그것도 없으면 칸이 빕니다.

use caravan_protocol::{RoomCode, RoomCodeError};

use crate::hangul::join_jamo;
use crate::lag::Lag;
use crate::page::Page;

pub const DEFAULT_SERVER: &str = "ws://127.0.0.1:7777";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchOptions {
    /// 링크나 인자에 있던 방 코드입니다. 시작 화면의 방 코드 칸을 채웁니다.
    pub room: Option<RoomCode>,
    /// 링크나 인자에 있던 이름입니다. 자모로 풀어 쓴 한글은 합쳐 놓은 값입니다. 방 코드와 함께 있으면 시작 화면 없이 입장합니다. 이름은 시작 화면이나 서버가 검사합니다.
    pub name: Option<String>,
    pub server_url: String,
    /// 켜면 주고받는 메시지를 읽을 수 있는 형태로 로그에 출력합니다.
    pub debug_net: bool,
    /// 링크나 인자에 있던 지연입니다. 개발용이고, 보내고 받는 메시지를 이만큼 늦춥니다. 없으면 늦추지 않습니다.
    pub lag: Option<Lag>,
    /// PC에서 이 기기가 기억하는 것(이름, 마지막 방, 자리의 표식)을 담는 파일을 고릅니다. 없으면 기본 파일입니다.
    /// 같은 컴퓨터에서 클라이언트 두 개를 실행해 두 사람을 시험할 때, 서로 다른 값을 주면 한 자리를 서로 가져가지 않습니다.
    /// 웹은 브라우저의 프로필이 그 일을 하므로 이 값이 없습니다.
    pub profile: Option<String>,
}

/// 기억 파일을 고르는 이름의 최대 길이입니다.
pub(crate) const MAX_PROFILE_LEN: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LaunchError {
    UnknownArgument(String),
    MissingValue(&'static str),
    BadRoomCode(RoomCodeError),
    BadServerUrl(String),
    /// `Lag::parse`가 받지 않은 지연의 값입니다.
    BadLag(String),
    BadProfile(String),
}

impl LaunchOptions {
    /// PC의 실행 인자를 해석합니다. 프로그램 이름은 빼고 넘깁니다.
    pub fn from_args(args: &[String]) -> Result<LaunchOptions, LaunchError> {
        let mut room = None;
        let mut name = None;
        let mut server = None;
        let mut debug_net = false;
        let mut lag = None;
        let mut profile = None;
        let mut rest = args.iter();
        while let Some(arg) = rest.next() {
            match arg.as_str() {
                "--room" => {
                    room = Some(
                        rest.next()
                            .ok_or(LaunchError::MissingValue("--room"))?
                            .clone(),
                    )
                }
                "--name" => {
                    name = Some(
                        rest.next()
                            .ok_or(LaunchError::MissingValue("--name"))?
                            .clone(),
                    )
                }
                "--server" => {
                    server = Some(
                        rest.next()
                            .ok_or(LaunchError::MissingValue("--server"))?
                            .clone(),
                    )
                }
                "--lag" => {
                    lag = Some(
                        rest.next()
                            .ok_or(LaunchError::MissingValue("--lag"))?
                            .clone(),
                    )
                }
                "--profile" => {
                    let raw = rest.next().ok_or(LaunchError::MissingValue("--profile"))?;
                    profile = Some(valid_profile(raw)?);
                }
                "--debug-net" => debug_net = true,
                other => return Err(LaunchError::UnknownArgument(other.to_string())),
            }
        }
        let mut options = LaunchOptions::from_values(room, name, server, debug_net, lag)?;
        options.profile = profile;
        Ok(options)
    }

    /// 웹 페이지 주소의 값을 해석합니다. 서버 주소가 없으면 `page`가 정한 서버를 씁니다.
    pub fn from_page(
        room: Option<String>,
        name: Option<String>,
        server: Option<String>,
        debug_net: bool,
        lag: Option<String>,
        page: &Page,
    ) -> Result<LaunchOptions, LaunchError> {
        let server = present(server).unwrap_or_else(|| page.default_server.clone());
        LaunchOptions::from_values(room, name, Some(server), debug_net, lag)
    }

    /// 서버 주소가 없으면 기본값을 사용하고, 방 코드와 서버 주소와 지연이 있으면 검사합니다. 비어 있는 값은 없는 것으로 봅니다.
    pub fn from_values(
        room: Option<String>,
        name: Option<String>,
        server: Option<String>,
        debug_net: bool,
        lag: Option<String>,
    ) -> Result<LaunchOptions, LaunchError> {
        let room = present(room)
            .map(|raw| RoomCode::parse(&raw).map_err(LaunchError::BadRoomCode))
            .transpose()?;
        // 이름이 들어오는 곳은 인자와 링크가 모두 이 함수이므로, 자모로 풀어 쓴 한글은 여기서 한 번 합칩니다.
        let name = present(name).map(|raw| join_jamo(&raw));
        let server_url = present(server).unwrap_or_else(|| DEFAULT_SERVER.to_string());
        if !(server_url.starts_with("ws://") || server_url.starts_with("wss://")) {
            return Err(LaunchError::BadServerUrl(server_url));
        }
        let lag = present(lag)
            .map(|raw| Lag::parse(&raw).ok_or(LaunchError::BadLag(raw)))
            .transpose()?;
        Ok(LaunchOptions {
            room,
            name,
            server_url,
            debug_net,
            lag,
            profile: None,
        })
    }
}

/// 파일 이름에 들어가므로 영문자, 숫자, `-`, `_`만 받습니다.
fn valid_profile(raw: &str) -> Result<String, LaunchError> {
    let fits = !raw.is_empty()
        && raw.len() <= MAX_PROFILE_LEN
        && raw
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if fits {
        Ok(raw.to_string())
    } else {
        Err(LaunchError::BadProfile(raw.to_string()))
    }
}

/// 공백뿐인 값(`?room=`처럼 값이 비어 있는 주소)은 없는 것으로 봅니다.
fn present(value: Option<String>) -> Option<String> {
    value.filter(|text| !text.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lag::MAX_ROUND_TRIP_MS;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn no_arguments_means_no_room_and_no_name_on_the_local_server() {
        let options = LaunchOptions::from_args(&[]).unwrap();
        assert_eq!(options.room, None);
        assert_eq!(options.name, None);
        assert_eq!(options.server_url, "ws://127.0.0.1:7777");
        assert!(!options.debug_net);
        assert_eq!(options.lag, None, "no delay unless asked for");
    }

    #[test]
    fn a_blank_value_is_the_same_as_no_value() {
        let options = LaunchOptions::from_values(
            Some(String::new()),
            Some("  ".to_string()),
            Some(String::new()),
            false,
            Some(" ".to_string()),
        )
        .unwrap();
        assert_eq!(options.room, None);
        assert_eq!(options.name, None);
        assert_eq!(options.server_url, "ws://127.0.0.1:7777");
        assert_eq!(options.lag, None);
    }

    #[test]
    fn the_web_takes_the_pages_server_unless_the_link_names_one() {
        let page = Page::open(
            "https://quiet-river-1234.trycloudflare.com",
            "/",
            Some("https://quiet-river-1234.trycloudflare.com"),
        );
        let from = |server: Option<&str>| {
            LaunchOptions::from_page(None, None, server.map(str::to_string), false, None, &page)
                .unwrap()
                .server_url
        };
        assert_eq!(from(None), "wss://quiet-river-1234.trycloudflare.com");
        assert_eq!(from(Some("  ")), "wss://quiet-river-1234.trycloudflare.com");
        assert_eq!(from(Some("ws://10.0.0.5:9000")), "ws://10.0.0.5:9000");
        assert_eq!(
            LaunchOptions::from_page(None, None, Some("http://x".to_string()), false, None, &page),
            Err(LaunchError::BadServerUrl("http://x".to_string())),
            "the same check as the desktop"
        );
        let dev = Page::open("http://127.0.0.1:8080", "/", None);
        assert_eq!(
            LaunchOptions::from_page(None, None, None, false, None, &dev)
                .unwrap()
                .server_url,
            DEFAULT_SERVER,
            "a page from trunk serve connects to the default server"
        );
    }

    #[test]
    fn flags_set_room_server_and_debug_logging() {
        let options = LaunchOptions::from_args(&args(&[
            "--room",
            "Night",
            "--name",
            "KANG",
            "--server",
            "ws://10.0.0.5:9000",
            "--debug-net",
        ]))
        .unwrap();
        assert_eq!(options.room.as_ref().map(RoomCode::as_str), Some("night"));
        assert_eq!(options.name.as_deref(), Some("KANG"));
        assert_eq!(options.server_url, "ws://10.0.0.5:9000");
        assert!(options.debug_net);
    }

    /// macOS의 파일 이름처럼 음절을 자모로 풀어 쓴 글(NFD)입니다. 「기태」입니다.
    const DECOMPOSED: &str = "\u{1100}\u{1175}\u{1110}\u{1162}";

    #[test]
    fn a_name_written_in_separate_jamo_comes_in_joined_from_an_argument_and_from_a_link() {
        let from_arg = LaunchOptions::from_args(&args(&["--name", DECOMPOSED])).unwrap();
        assert_eq!(from_arg.name.as_deref(), Some("기태"));

        let page = Page::open("http://127.0.0.1:8080", "/", None);
        let from_link =
            LaunchOptions::from_page(None, Some(DECOMPOSED.to_string()), None, false, None, &page)
                .unwrap();
        assert_eq!(from_link.name.as_deref(), Some("기태"));

        let values =
            LaunchOptions::from_values(None, Some(format!(" {DECOMPOSED}")), None, false, None)
                .unwrap();
        assert_eq!(
            values.name.as_deref(),
            Some(" 기태"),
            "only the jamo are joined, the rest of the value is left for the name rules"
        );
    }

    #[test]
    fn a_lag_from_a_flag_or_a_link_delays_by_that_round_trip_and_jitter() {
        let page = Page::open("http://127.0.0.1:8080", "/", None);
        for (text, lag) in [
            ("150", Lag::new(150, 0)),
            ("150:50", Lag::new(150, 50)),
            ("0", Lag::new(0, 0)),
        ] {
            let flag = LaunchOptions::from_args(&args(&["--lag", text])).unwrap();
            assert_eq!(flag.lag, Some(lag), "--lag {text}");
            let link =
                LaunchOptions::from_page(None, None, None, false, Some(text.to_string()), &page)
                    .unwrap();
            assert_eq!(link.lag, Some(lag), "?lag={text}");
            let values =
                LaunchOptions::from_values(None, None, None, false, Some(text.to_string()))
                    .unwrap();
            assert_eq!(values.lag, Some(lag), "{text}");
        }
        let with_others = LaunchOptions::from_args(&args(&[
            "--room",
            "night",
            "--lag",
            "150",
            "--debug-net",
            "--profile",
            "two",
        ]))
        .unwrap();
        assert_eq!(with_others.lag, Some(Lag::new(150, 0)));
        assert!(with_others.debug_net);
        assert_eq!(with_others.profile.as_deref(), Some("two"));
    }

    #[test]
    fn a_lag_that_is_not_a_round_trip_with_an_optional_jitter_is_reported_instead_of_guessed() {
        let page = Page::open("http://127.0.0.1:8080", "/", None);
        for bad in ["abc", "150:", "-1", "1.5", "100:101", "1001", "150:50:1"] {
            assert_eq!(
                LaunchOptions::from_args(&args(&["--lag", bad])),
                Err(LaunchError::BadLag(bad.to_string())),
                "--lag {bad}"
            );
            assert_eq!(
                LaunchOptions::from_page(None, None, None, false, Some(bad.to_string()), &page),
                Err(LaunchError::BadLag(bad.to_string())),
                "?lag={bad}: the same check as the desktop"
            );
        }
        assert_eq!(
            LaunchOptions::from_args(&args(&["--lag"])),
            Err(LaunchError::MissingValue("--lag"))
        );
        assert_eq!(
            LaunchOptions::from_args(&args(&["--lag", &MAX_ROUND_TRIP_MS.to_string()]))
                .unwrap()
                .lag,
            Some(Lag::new(MAX_ROUND_TRIP_MS, 0)),
            "the longest round trip is allowed"
        );
    }

    #[test]
    fn a_profile_names_the_file_this_client_remembers_in() {
        let options = LaunchOptions::from_args(&args(&["--profile", "two_B-1"])).unwrap();
        assert_eq!(options.profile.as_deref(), Some("two_B-1"));
        let longest = LaunchOptions::from_args(&args(&["--profile", "abcdefghijklmnop"])).unwrap();
        assert_eq!(longest.profile.as_deref(), Some("abcdefghijklmnop"));
        assert_eq!(LaunchOptions::from_args(&[]).unwrap().profile, None);

        for bad in ["", "a b", "../x", "a/b", "한글", "abcdefghijklmnopq"] {
            assert_eq!(
                LaunchOptions::from_args(&args(&["--profile", bad])),
                Err(LaunchError::BadProfile(bad.to_string())),
                "{bad:?}"
            );
        }
        assert_eq!(
            LaunchOptions::from_args(&args(&["--profile"])),
            Err(LaunchError::MissingValue("--profile"))
        );
    }

    #[test]
    fn bad_input_is_reported_instead_of_guessed() {
        assert_eq!(
            LaunchOptions::from_args(&args(&["--room"])),
            Err(LaunchError::MissingValue("--room"))
        );
        assert_eq!(
            LaunchOptions::from_args(&args(&["--nickname", "A"])),
            Err(LaunchError::UnknownArgument("--nickname".to_string()))
        );
        assert_eq!(
            LaunchOptions::from_values(Some("my room".to_string()), None, None, false, None),
            Err(LaunchError::BadRoomCode(RoomCodeError::BadChar(' ')))
        );
        assert_eq!(
            LaunchOptions::from_values(
                None,
                None,
                Some("http://127.0.0.1:7777".to_string()),
                false,
                None
            ),
            Err(LaunchError::BadServerUrl(
                "http://127.0.0.1:7777".to_string()
            ))
        );
    }
}
