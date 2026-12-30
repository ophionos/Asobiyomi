//! The client against a server on this machine that misbehaves on request.

use asobi_net::{Client, Kind, Request};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Seen {
    connections: AtomicUsize,
    requests: AtomicUsize,
}

struct Server {
    address: String,
    seen: Arc<Seen>,
}

fn server() -> Server {
    // The environment may name a proxy; it must not get these.
    std::env::set_var("no_proxy", "127.0.0.1");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::<Seen>::default();
    let ours = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let number = ours.connections.fetch_add(1, SeqCst);
            let seen = ours.clone();
            std::thread::spawn(move || serve(stream, number, &seen));
        }
    });
    Server { address, seen }
}

fn serve(mut stream: TcpStream, number: usize, seen: &Seen) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    loop {
        let mut head = Vec::new();
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                return;
            }
            if line.trim().is_empty() {
                break;
            }
            head.push(line.trim().to_string());
        }
        let request = seen.requests.fetch_add(1, SeqCst);
        let length = head
            .iter()
            .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|n| n.trim().parse().unwrap()))
            .unwrap_or(0);
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        let path = head[0].split(' ').nth(1).unwrap().to_string();
        let mut answer = |status: &str, headers: &str, body: &[u8]| {
            let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\n{headers}\r\n", body.len());
            let _ = stream.write_all(body);
        };
        match path.as_str() {
            "/echo" => {
                let mut all = head.join("\n").into_bytes();
                all.extend(b"\n\n");
                all.extend(body);
                answer("200 OK", "X-Two: a\r\nX-Two: b\r\n", &all);
            }
            "/moved" => answer("302 Found", "Location: /echo\r\nX-First: yes\r\n", b""),
            "/circle" => answer("302 Found", "Location: /circle\r\n", b""),
            "/packed" => {
                let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
                gz.write_all(&b"text ".repeat(10_000)).unwrap();
                answer("200 OK", "Content-Encoding: gzip\r\n", &gz.finish().unwrap());
            }
            "/large" => answer("200 OK", "", &vec![7; 5 << 20]),
            "/missing" => answer("404 Not Found", "", b"no"),
            "/cloudflare" => answer("403 Forbidden", "cf-mitigated: challenge\r\n", b"Just a moment"),
            "/never" => std::thread::sleep(Duration::from_secs(60)),
            // Closes without an answer the first time.
            "/lost" if request == 0 => return,
            "/lost" => answer("200 OK", "", format!("connection {number}").as_bytes()),
            "/always-lost" => return,
            "/half" => {
                let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nhalf");
                return;
            }
            _ => answer("500 Error", "", b""),
        }
    }
}

fn go(client: &mut Client, url: String) -> Result<asobi_net::Response, asobi_net::Error> {
    client.fetch(&Request::get(&url), &|| false)
}

#[test]
fn requests_arrive_as_they_were_made() {
    let s = server();
    let mut c = Client::default();
    let r = c
        .fetch(
            &Request {
                method: "POST".into(),
                url: format!("{}/echo", s.address),
                headers: vec![
                    ("User-Agent".into(), "Test".into()),
                    ("X-Empty".into(), String::new()),
                    ("X-Trick".into(), "a\r\nX-Injected: b".into()),
                ],
                body: Some(b"a\0b".to_vec()),
                ..Request::default()
            },
            &|| false,
        )
        .unwrap();
    let text = String::from_utf8_lossy(&r.body).into_owned();
    assert_eq!(r.status, 200);
    assert!(text.starts_with("POST /echo HTTP/1.1") && text.ends_with("\n\na\0b"), "{text}");
    assert!(text.contains("User-Agent: Test") && text.contains("X-Empty:"), "{text}");
    assert!(!text.contains("\nX-Injected"), "{text}");
    assert_eq!(r.headers.iter().filter(|(k, _)| k == "X-Two").count(), 2);
}

#[test]
fn redirects() {
    let s = server();
    let mut c = Client::default();
    let r = go(&mut c, format!("{}/moved", s.address)).unwrap();
    assert_eq!((r.status, r.final_url), (200, format!("{}/echo", s.address)));
    assert!(!r.headers.iter().any(|(k, _)| k == "X-First"), "only the last answer's headers");
    assert!(go(&mut c, format!("{}/circle", s.address)).is_err());
    let r = c.fetch(&Request { stay: true, ..Request::get(&format!("{}/moved", s.address)) }, &|| false).unwrap();
    assert_eq!((r.status, r.header("Location"), r.header("X-First")), (302, Some("/echo"), Some("yes")), "the step itself");
}

#[test]
fn compressed_and_large_answers() {
    let s = server();
    let mut c = Client::default();
    let r = go(&mut c, format!("{}/packed", s.address)).unwrap();
    assert_eq!((r.body.len(), r.header("content-encoding")), (50_000, None));
    assert_eq!(go(&mut c, format!("{}/large", s.address)).unwrap().body.len(), 5 << 20);
    let small = Request { limit: 1 << 20, ..Request::get(&format!("{}/large", s.address)) };
    assert_eq!(c.fetch(&small, &|| false).unwrap_err().kind, Kind::TooLarge);
    // It also stops something small that unpacks to something large.
    let small = Request { limit: 10_000, ..Request::get(&format!("{}/packed", s.address)) };
    assert_eq!(c.fetch(&small, &|| false).unwrap_err().kind, Kind::TooLarge);
}

#[test]
fn a_connection_is_used_again() {
    let s = server();
    let mut c = Client::default();
    for _ in 0..5 {
        go(&mut c, format!("{}/echo", s.address)).unwrap();
    }
    assert_eq!(s.seen.connections.load(SeqCst), 1);
    c.idle = Duration::from_millis(20);
    std::thread::sleep(Duration::from_millis(50));
    go(&mut c, format!("{}/echo", s.address)).unwrap();
    assert_eq!(s.seen.connections.load(SeqCst), 2, "not after sleep");
}

#[test]
fn a_lost_connection_is_tried_once_more_for_reads() {
    let s = server();
    let mut c = Client::default();
    assert_eq!(go(&mut c, format!("{}/lost", s.address)).unwrap().body, b"connection 1");
    let mut c = Client::default();
    let before = s.seen.requests.load(SeqCst);
    assert_eq!(go(&mut c, format!("{}/always-lost", s.address)).unwrap_err().kind, Kind::Connection);
    assert_eq!(s.seen.requests.load(SeqCst), before + 2);
    let post = Request { method: "POST".into(), ..Request::get(&format!("{}/always-lost", s.address)) };
    assert_eq!(c.fetch(&post, &|| false).unwrap_err().kind, Kind::Connection);
    assert_eq!(s.seen.requests.load(SeqCst), before + 3, "a change is not sent twice");
    assert_eq!(go(&mut c, format!("{}/half", s.address)).unwrap_err().kind, Kind::Connection);
}

#[test]
fn stopping_takes_no_time() {
    let s = server();
    let mut c = Client::default();
    let started = Instant::now();
    let url = format!("{}/never", s.address);
    let e = c.fetch(&Request::get(&url), &|| started.elapsed() > Duration::from_millis(200)).unwrap_err();
    assert_eq!(e.kind, Kind::Cancelled);
    assert!(started.elapsed() < Duration::from_millis(300), "{:?}", started.elapsed());
    go(&mut c, format!("{}/echo", s.address)).unwrap();
}

#[test]
fn clear_errors() {
    let s = server();
    let mut c = Client::default();
    let r = go(&mut c, format!("{}/missing", s.address)).unwrap();
    assert_eq!((r.status, r.asks_for_a_browser()), (404, false));
    assert!(go(&mut c, format!("{}/cloudflare", s.address)).unwrap().asks_for_a_browser());
    for (url, kind) in [
        ("http://127.0.0.1:1/", Kind::Connection),
        ("nonsense://x/", Kind::BadAddress),
        ("file:///etc/passwd", Kind::BadAddress),
        ("http://a\0b/", Kind::BadAddress),
    ] {
        assert_eq!(go(&mut c, url.into()).unwrap_err().kind, kind, "{url}");
    }
}
