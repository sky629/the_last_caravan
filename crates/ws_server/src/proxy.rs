//! 프록시(터널) 뒤의 서버가 접속의 상대를 요청의 머리에서 읽는 규칙입니다.
//!
//! 프록시 뒤에서는 모든 접속의 상대 주소가 프록시의 주소(이 컴퓨터의 루프백)이므로, 주소마다의 한도가 모든 사람에게 함께 적용됩니다.
//! 프록시가 원래 주소를 머리에 적어 주면(예: `cf-connecting-ip`) 그 주소로 셉니다. 누구나 머리를 꾸밀 수 있으므로 이 머리는 프록시가 보낸 요청에서만 믿습니다.
//! 프록시는 서버와 같은 컴퓨터에서 접속하므로, 상대가 루프백인 접속의 머리만 믿고 다른 상대의 머리는 읽지 않은 것처럼 무시합니다.

use std::fmt;
use std::net::IpAddr;

/// 프록시가 원래 주소를 적어 주는 요청의 머리 이름입니다. 이 옵션을 켠 서버만 이 머리를 읽습니다.
/// 서버가 프록시(터널) 뒤의 루프백에서만 접속을 받을 때 켭니다. 프록시가 이 머리를 항상 직접 적어야 하고(손님이 보낸 값을 그대로 넘기면 안 됩니다),
/// 루프백의 다른 프로그램이 이 서버에 접속하지 않아야 합니다. 그런 프로그램은 머리를 꾸며서 다른 주소인 척할 수 있기 때문입니다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientIpHeader(String);

/// 머리 이름으로 쓸 수 없는 글자입니다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientIpHeaderError(String);

impl fmt::Display for ClientIpHeaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:?} is not a header name such as cf-connecting-ip (letters, digits and - only)",
            self.0
        )
    }
}

impl ClientIpHeader {
    /// 글자와 숫자와 `-`로만 이루어진 이름을 받습니다. 대소문자는 구분하지 않습니다.
    pub fn parse(name: &str) -> Result<ClientIpHeader, ClientIpHeaderError> {
        let fits = !name.is_empty()
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
        if fits {
            Ok(ClientIpHeader(name.to_string()))
        } else {
            Err(ClientIpHeaderError(name.to_string()))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// 요청의 머리 줄 가운데 이 이름의 줄이 하나뿐이고 그 값이 주소이면 그 주소입니다.
    /// 줄이 없거나, 둘 이상이어서 어느 것이 프록시가 적은 것인지 알 수 없거나, 값이 주소가 아니면 `None`입니다.
    pub(crate) fn address_in(&self, lines: &[httparse::Header<'_>]) -> Option<IpAddr> {
        let mut named = lines
            .iter()
            .filter(|line| line.name.eq_ignore_ascii_case(&self.0));
        let (Some(line), None) = (named.next(), named.next()) else {
            return None;
        };
        std::str::from_utf8(line.value).ok()?.trim().parse().ok()
    }
}

/// 이 상대가 프록시일 수 있는지입니다. 프록시는 서버와 같은 컴퓨터에서 접속하므로 상대가 루프백일 때뿐입니다.
pub(crate) fn may_be_a_proxy(peer: IpAddr) -> bool {
    peer.to_canonical().is_loopback()
}

/// 접속을 세는 데 쓸 주소입니다. 머리가 알려 준 주소(`header_address`)는 상대(`peer`)가 프록시일 수 있을 때만 믿고,
/// 그 밖의 상대는 누구나 머리를 꾸밀 수 있으므로 머리가 있어도 상대 주소 그대로입니다. 머리가 없거나 읽을 수 없으면 `header_address`가 `None`이고 상대 주소 그대로입니다.
pub(crate) fn counted_address(peer: IpAddr, header_address: Option<IpAddr>) -> IpAddr {
    match header_address {
        Some(address) if may_be_a_proxy(peer) => address,
        _ => peer,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn address(text: &str) -> IpAddr {
        text.parse().expect("an address")
    }

    fn lines<'a>(pairs: &[(&'a str, &'a str)]) -> Vec<httparse::Header<'a>> {
        pairs
            .iter()
            .map(|(name, value)| httparse::Header {
                name,
                value: value.as_bytes(),
            })
            .collect()
    }

    #[test]
    fn the_header_of_a_peer_that_is_not_a_proxy_is_ignored() {
        let forged = Some(address("198.51.100.1"));

        for peer in [
            "203.0.113.9",
            "192.168.0.4",
            "2001:db8::9",
            "::ffff:203.0.113.9",
        ] {
            assert_eq!(
                counted_address(address(peer), forged),
                address(peer),
                "anyone can write the header, so {peer} counts as itself"
            );
        }
    }

    #[test]
    fn the_header_of_a_loopback_peer_gives_the_address_to_count() {
        let behind = Some(address("198.51.100.1"));

        for peer in ["127.0.0.1", "127.0.0.2", "::1", "::ffff:127.0.0.1"] {
            assert_eq!(
                counted_address(address(peer), behind),
                address("198.51.100.1")
            );
        }
    }

    #[test]
    fn a_loopback_peer_without_a_readable_header_counts_as_itself() {
        assert_eq!(
            counted_address(address("127.0.0.1"), None),
            address("127.0.0.1")
        );
    }

    #[test]
    fn a_header_name_is_letters_digits_and_hyphens_in_any_case() {
        assert!(ClientIpHeader::parse("cf-connecting-ip").is_ok());
        assert!(ClientIpHeader::parse("X-Real-IP").is_ok());
        for bad in ["", "a b", "a:b", "x\r\ny", "ip_address", "한글"] {
            assert!(ClientIpHeader::parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_address_is_read_from_the_one_line_of_the_name_in_any_case() {
        let header = ClientIpHeader::parse("cf-connecting-ip").unwrap();

        let read = |pairs: &[(&str, &str)]| header.address_in(&lines(pairs));

        assert_eq!(
            read(&[("Host", "x"), ("CF-Connecting-IP", " 203.0.113.7 ")]),
            Some(address("203.0.113.7"))
        );
        assert_eq!(
            read(&[("cf-connecting-ip", "2001:db8::7")]),
            Some(address("2001:db8::7"))
        );
        assert_eq!(read(&[("Host", "x")]), None, "no line");
        assert_eq!(read(&[("cf-connecting-ip", "unknown")]), None);
        assert_eq!(read(&[("cf-connecting-ip", "203.0.113.7, 10.0.0.1")]), None);
        assert_eq!(read(&[("cf-connecting-ip", "")]), None);
        assert_eq!(
            read(&[
                ("cf-connecting-ip", "203.0.113.7"),
                ("CF-Connecting-Ip", "203.0.113.8")
            ]),
            None,
            "two lines do not say which one the proxy wrote"
        );
    }
}
