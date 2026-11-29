//! 프록시(터널) 뒤의 서버가 접속을 요청의 머리에 적힌 주소로 세는지를 `127.0.0.1`의 실제 소켓으로 확인합니다.
//! 시험은 모두 `127.0.0.1`에서 접속하므로, 프록시 뒤의 접속과 같은 모양입니다. 접속은 `std`의 TCP 소켓으로 요청을 직접 써서 엽니다.
//! 접속 한도를 2로 낮추어서, 한도에 닿는 일을 접속 몇 개로 확인합니다.

use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use caravan_protocol::{PeerKey, ServerEvent, ServerLimits, ServerTransport};
use caravan_ws_server::{ClientIpHeader, WebFiles, WsServer};

const HEADER: &str = "CF-Connecting-IP";
/// RFC 6455가 예로 드는 `Sec-WebSocket-Key`입니다.
const WEBSOCKET_KEY: &str = "dGhlIHNhbXBsZSBub25jZQ==";

/// 주소 하나가 동시에 열 수 있는 접속의 수(`max_links_per_ip`)를 2로 낮춘 한도입니다.
fn limits() -> ServerLimits {
    ServerLimits {
        max_links_per_ip: 2,
        ..ServerLimits::default()
    }
}

/// 페이지 하나가 있는 폴더입니다. 버려지면 지웁니다.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "client-ip-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).expect("make a temporary folder");
        std::fs::write(path.join("index.html"), "<html></html>").expect("write the page");
        Folder(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn header() -> ClientIpHeader {
    ClientIpHeader::parse(HEADER).expect("a header name")
}

/// 옵션이 꺼진 서버입니다. 파일도 내줍니다.
fn server_without_the_option(folder: &Folder) -> WsServer {
    let files = WebFiles::load(&folder.0, None).expect("the folder has a page");
    WsServer::bind_with_files("127.0.0.1:0", limits(), files).expect("bind a free port")
}

/// 옵션이 켜진 서버입니다. `with_files`이면 파일도 내줍니다.
fn server_behind_a_proxy(folder: &Folder, with_files: bool) -> WsServer {
    let files = with_files.then(|| WebFiles::load(&folder.0, None).expect("the folder has a page"));
    WsServer::bind_behind_proxy("127.0.0.1:0", limits(), files, header()).expect("bind a free port")
}

/// 요청을 보내고 응답의 머리가 끝날 때까지(또는 서버가 닫을 때까지) 읽은 바이트입니다.
fn answer_of(stream: &mut TcpStream, request: &str) -> String {
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("set a read timeout");
    // 서버가 요청을 읽기 전에 닫으면 쓰기가 실패할 수 있습니다. 그때는 읽은 것이 없는 응답으로 봅니다.
    let _ = stream.write_all(request.as_bytes());
    let mut bytes = Vec::new();
    let mut byte = [0u8; 1];
    while !bytes.ends_with(b"\r\n\r\n") {
        match stream.read(&mut byte) {
            Ok(1) => bytes.push(byte[0]),
            _ => break,
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn upgrade_request(headers: &[(&str, &str)]) -> String {
    let mut request = format!(
        "GET / HTTP/1.1\r\nHost: x\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Key: {WEBSOCKET_KEY}\r\nSec-WebSocket-Version: 13\r\n"
    );
    for (name, value) in headers {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    request.push_str("\r\n");
    request
}

fn page_request(headers: &[(&str, &str)]) -> String {
    let mut request = String::from("GET / HTTP/1.1\r\nHost: x\r\n");
    for (name, value) in headers {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    request.push_str("\r\n");
    request
}

/// 게임 접속을 열고, 서버가 받아들였으면 열어 둔 소켓을 돌려줍니다. 서버가 거절해서 닫았으면 `None`입니다.
fn open_link(addr: SocketAddr, headers: &[(&str, &str)]) -> Option<TcpStream> {
    let mut stream = TcpStream::connect(addr).expect("connect to the server");
    let answer = answer_of(&mut stream, &upgrade_request(headers));
    answer.starts_with("HTTP/1.1 101").then_some(stream)
}

/// 서버가 닫힌 접속을 알아채고 자리를 돌려줄 때까지 기다리면서 게임 접속을 엽니다. 5초 안에 열지 못하면 `None`입니다.
fn open_link_once_a_seat_is_free(addr: SocketAddr, headers: &[(&str, &str)]) -> Option<TcpStream> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(stream) = open_link(addr, headers) {
            return Some(stream);
        }
        if Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// 파일 요청의 응답의 첫 줄입니다. 서버가 답하지 않고 닫았으면 빈 글자입니다.
fn page_status(addr: SocketAddr, headers: &[(&str, &str)]) -> String {
    let mut stream = TcpStream::connect(addr).expect("connect to the server");
    let answer = answer_of(&mut stream, &page_request(headers));
    answer.lines().next().unwrap_or("").to_string()
}

/// `Connected`가 올 때까지 서버의 이벤트를 비우고, 그 접속의 상대를 구분하는 열쇠를 돌려줍니다.
fn connected_key(server: &mut WsServer) -> PeerKey {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        match server.poll() {
            Some(ServerEvent::Connected(_, key)) => return key,
            Some(_) => {}
            None => std::thread::sleep(Duration::from_millis(5)),
        }
    }
    panic!("no link was opened");
}

fn key_of(address: &str) -> PeerKey {
    PeerKey::of(address.parse::<IpAddr>().expect("an address"))
}

#[test]
fn without_the_option_every_link_is_counted_as_the_peer_whatever_the_header_says() {
    let folder = Folder::new();
    let server = server_without_the_option(&folder);
    let addr = server.local_addr();

    let first = open_link(addr, &[(HEADER, "203.0.113.1")]);
    let second = open_link(addr, &[(HEADER, "203.0.113.2")]);
    let third = open_link(addr, &[(HEADER, "203.0.113.3")]);

    assert!(first.is_some() && second.is_some());
    assert!(
        third.is_none(),
        "the header is not read, so the three links are one peer"
    );
}

#[test]
fn with_the_option_every_address_in_the_header_has_its_own_limit() {
    let folder = Folder::new();
    let server = server_behind_a_proxy(&folder, true);
    let addr = server.local_addr();

    let first = open_link(addr, &[(HEADER, "203.0.113.1")]);
    let second = open_link(addr, &[(HEADER, "203.0.113.1")]);
    let over_the_limit = open_link(addr, &[(HEADER, "203.0.113.1")]);
    let other = open_link(addr, &[(HEADER, "203.0.113.2")]);

    assert!(first.is_some() && second.is_some());
    assert!(over_the_limit.is_none(), "the address is at its limit");
    assert!(other.is_some(), "another address still gets in");
}

#[test]
fn a_header_that_is_missing_or_not_an_address_or_repeated_is_counted_as_the_peer() {
    let folder = Folder::new();
    let server = server_behind_a_proxy(&folder, true);
    let addr = server.local_addr();

    let not_an_address = open_link(addr, &[(HEADER, "not-an-address")]);
    let missing = open_link(addr, &[]);
    let over_the_limit = open_link(addr, &[(HEADER, "203.0.113.1"), (HEADER, "203.0.113.2")]);
    let valid = open_link(addr, &[(HEADER, "203.0.113.9")]);

    assert!(not_an_address.is_some() && missing.is_some());
    assert!(
        over_the_limit.is_none(),
        "two header lines do not say which address is the client, so they count as the peer"
    );
    assert!(
        valid.is_some(),
        "the peer's own limit does not hold back others"
    );
}

#[test]
fn the_address_of_the_header_is_reduced_to_the_same_group_as_any_other_address() {
    let limits = ServerLimits {
        max_links_per_ip: 1,
        ..ServerLimits::default()
    };
    let server = WsServer::bind_behind_proxy("127.0.0.1:0", limits, None, header())
        .expect("bind a free port");
    let addr = server.local_addr();

    let first = open_link(addr, &[(HEADER, "2001:db8:0:1::1")]);
    let same_group = open_link(addr, &[(HEADER, "2001:db8:0:1:aaaa::2")]);
    let other_group = open_link(addr, &[(HEADER, "2001:db8:0:2::1")]);

    assert!(first.is_some());
    assert!(same_group.is_none(), "the same /64 group counts once");
    assert!(other_group.is_some());
}

#[test]
fn the_game_server_is_told_the_address_of_the_header() {
    let folder = Folder::new();
    let mut server = server_behind_a_proxy(&folder, true);
    let addr = server.local_addr();

    let _link = open_link(addr, &[(HEADER, "203.0.113.7")]).expect("a link");

    assert_eq!(connected_key(&mut server), key_of("203.0.113.7"));
}

#[test]
fn the_game_server_is_told_the_address_of_the_peer_when_the_header_cannot_be_read() {
    let folder = Folder::new();
    let mut server = server_behind_a_proxy(&folder, true);
    let addr = server.local_addr();

    let _link = open_link(addr, &[(HEADER, "garbage")]).expect("a link");

    assert_eq!(connected_key(&mut server), key_of("127.0.0.1"));
}

#[test]
fn a_file_request_is_counted_for_the_address_of_the_header_too() {
    let folder = Folder::new();
    let server = server_behind_a_proxy(&folder, true);
    let addr = server.local_addr();
    let _first = open_link(addr, &[(HEADER, "203.0.113.1")]).expect("a link");
    let _second = open_link(addr, &[(HEADER, "203.0.113.1")]).expect("a link");

    assert_eq!(
        page_status(addr, &[(HEADER, "203.0.113.1")]),
        "",
        "the address has used its links, so the request is closed without an answer"
    );
    assert_eq!(
        page_status(addr, &[(HEADER, "203.0.113.2")]),
        "HTTP/1.1 200 OK"
    );
}

#[test]
fn the_seats_counted_for_the_address_of_the_header_come_back_when_the_links_close() {
    let folder = Folder::new();
    let server = server_behind_a_proxy(&folder, true);
    let addr = server.local_addr();
    let headers = [(HEADER, "203.0.113.1")];
    let first = open_link(addr, &headers).expect("a link");
    let second = open_link(addr, &headers).expect("a link");
    assert!(
        open_link(addr, &headers).is_none(),
        "the address is at its limit"
    );

    drop((first, second));

    let again = open_link_once_a_seat_is_free(addr, &headers);
    assert!(again.is_some(), "the first seat came back");
    let both = open_link_once_a_seat_is_free(addr, &headers);
    assert!(
        both.is_some(),
        "the second seat came back while the first is taken again"
    );
}

#[test]
fn a_file_request_gives_back_the_seat_counted_for_the_address_of_the_header() {
    let folder = Folder::new();
    let server = server_behind_a_proxy(&folder, true);
    let addr = server.local_addr();

    // 한도(2)보다 많은 요청이 차례로 와도 요청마다 자리를 돌려주므로, 모두 답을 받습니다.
    for request in 1..=5 {
        assert_eq!(
            page_status(addr, &[(HEADER, "203.0.113.1")]),
            "HTTP/1.1 200 OK",
            "request {request}"
        );
    }
}

#[test]
fn a_server_that_serves_no_files_reads_the_header_and_answers_nothing_to_a_plain_request() {
    let folder = Folder::new();
    let server = server_behind_a_proxy(&folder, false);
    let addr = server.local_addr();

    let first = open_link(addr, &[(HEADER, "203.0.113.1")]);
    let second = open_link(addr, &[(HEADER, "203.0.113.1")]);
    let over_the_limit = open_link(addr, &[(HEADER, "203.0.113.1")]);
    let other = open_link(addr, &[(HEADER, "203.0.113.2")]);

    assert!(first.is_some() && second.is_some() && other.is_some());
    assert!(over_the_limit.is_none());
    assert_eq!(
        page_status(addr, &[]),
        "",
        "there are no files to answer with"
    );
}
