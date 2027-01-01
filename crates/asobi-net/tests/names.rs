//! DNS over HTTPS against an invented service on this machine. One test: the service counts for the whole program.

use asobi_net::{look_up_names, Client, Kind, Names, Request};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// What was asked, in order: names at the service, and paths with their heads at the site.
type Asked = Arc<Mutex<Vec<String>>>;

/// The service and the site are one server. Its port.
fn server(asked: Asked) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let asked = asked.clone();
            std::thread::spawn(move || serve(stream, port, &asked));
        }
    });
    port
}

fn serve(mut stream: std::net::TcpStream, port: u16, asked: &Asked) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    loop {
        let (mut head, mut length) = (String::new(), 0);
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                return;
            }
            if line.trim().is_empty() {
                break;
            }
            length = line.to_ascii_lowercase().strip_prefix("content-length:").map_or(length, |n| n.trim().parse().unwrap());
            head += &line;
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        let mut answer = |status: &str, headers: &str, body: &[u8]| {
            let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\n{headers}\r\n", body.len());
            let _ = stream.write_all(body);
        };
        if !head.starts_with("POST /dns-query ") {
            asked.lock().unwrap().push(head.clone());
            match head.split(' ').nth(1).unwrap() {
                "/moved" => answer("302 Found", &format!("Location: http://second.example:{port}/there\r\n"), b""),
                "/circle" => answer("302 Found", "Location: /circle\r\n", b""),
                _ => answer("200 OK", "", b"the site"),
            }
            continue;
        }
        assert!(head.contains("application/dns-message"), "{head}");
        let (mut name, mut at) = (Vec::new(), 12);
        while body[at] != 0 {
            let end = at + 1 + usize::from(body[at]);
            name.push(String::from_utf8_lossy(&body[at + 1..end]).into_owned());
            at = end;
        }
        let name = name.join(".");
        asked.lock().unwrap().push(name.clone());
        let mut dns = body.clone();
        (dns[2], dns[3]) = (0x81, 0x80);
        let (seconds, ip) = (if name == "brief.example" { 1 } else { 60 }, [127, 0, 0, 1]);
        match name.as_str() {
            "nobody.example" => dns[3] = 0x83,
            "broken.example" => dns.truncate(5),
            "refused.example" => {
                answer("500 Error", "", b"");
                continue;
            }
            "slow.example" => std::thread::sleep(Duration::from_secs(3)),
            _ => {
                dns[7] = 1;
                dns.extend([0xC0, 12, 0, 1, 0, 1, 0, 0, 0, seconds, 0, 4]);
                dns.extend(ip);
            }
        }
        answer("200 OK", "Content-Type: application/dns-message\r\n", &dns);
    }
}

#[test]
fn names_come_from_the_service() {
    // The environment may name a proxy; it must not get these.
    std::env::set_var("no_proxy", "127.0.0.1,example");
    let asked = Asked::default();
    let port = server(asked.clone());
    let took = || std::mem::take(&mut *asked.lock().unwrap());
    let service = Names { service: format!("http://127.0.0.1:{port}/dns-query"), at: Vec::new() };
    let site = |name: &str| format!("http://{name}.example:{port}/");
    let get = |c: &mut Client, url: &str| c.fetch(&Request::get(url), &|| false);
    let kind = |c: &mut Client, url: &str| get(c, url).unwrap_err().kind;
    let mut c = Client::default();

    // The system doesn't know it. Nobody asks the service before it is chosen.
    assert!(get(&mut c, &site("first")).is_err());
    assert_eq!(took(), Vec::<String>::new());

    look_up_names(Some(service.clone()));
    assert_eq!(get(&mut c, &site("first")).unwrap().body, b"the site");
    assert_eq!(took()[0], "first.example");
    // Once for all threads, as long as it is valid. Another name once more.
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                let mut c = Client::default();
                get(&mut c, &site("first")).unwrap();
                get(&mut c, &site("other")).unwrap();
            });
        }
    });
    assert_eq!(took().iter().filter(|a| a.ends_with(".example")).collect::<Vec<_>>(), ["other.example"]);
    get(&mut c, &site("brief")).unwrap();
    std::thread::sleep(Duration::from_millis(1100));
    get(&mut c, &site("brief")).unwrap();
    assert_eq!(took().iter().filter(|a| *a == "brief.example").count(), 2);

    // A step to another site: its name is asked for too, and a login stays behind.
    let login = Request { headers: vec![("Cookie".into(), "a=b".into()), ("X-Other".into(), "1".into())], ..Request::get(&format!("{}moved", site("first"))) };
    let answer = c.fetch(&login, &|| false).unwrap();
    assert_eq!((answer.status, answer.final_url), (200, format!("{}there", site("second"))));
    let steps = took();
    assert!(steps[0].contains("Cookie: a=b") && steps[1] == "second.example" && !steps[2].contains("Cookie") && steps[2].contains("X-Other"), "{steps:?}");
    let answer = c.fetch(&Request { stay: true, ..login }, &|| false).unwrap();
    assert_eq!(answer.status, 302);
    assert_eq!(kind(&mut c, &format!("{}circle", site("first"))), Kind::Connection);
    took();

    // Names at home, and addresses, are not the service's business.
    get(&mut c, &format!("http://127.0.0.1:{port}/")).unwrap();
    let _ = get(&mut c, &format!("http://nas.local:{port}/"));
    assert_eq!(took().len(), 1);

    assert_eq!(kind(&mut c, &site("nobody")), Kind::NoSuchSite);
    // Who stops doesn't wait for the service, nor for another one who waits.
    std::thread::scope(|s| {
        for after in [200, 400] {
            let url = site("slow");
            s.spawn(move || {
                let started = Instant::now();
                let stopped = Client::default().fetch(&Request::get(&url), &|| started.elapsed() > Duration::from_millis(after));
                assert_eq!(stopped.unwrap_err().kind, Kind::Cancelled);
                assert!(started.elapsed() < Duration::from_secs(2));
            });
        }
    });

    // The service has a problem: said as such, and not tried again at once, except after another choice.
    assert_eq!(kind(&mut c, &site("broken")), Kind::NameService);
    took();
    assert_eq!(kind(&mut c, &site("refused")), Kind::NameService);
    assert_eq!(took(), Vec::<String>::new());
    assert_eq!(get(&mut c, &site("first")).unwrap().status, 200, "what is known still counts");
    let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    look_up_names(Some(Names { service: format!("http://127.0.0.1:{free}/dns-query"), at: Vec::new() }));
    assert_eq!(kind(&mut c, &site("first")), Kind::NameService, "another service: nothing is known, and it is gone");
    // By its name, with the address that comes along.
    look_up_names(Some(Names { service: format!("http://dns.example:{port}/dns-query"), at: vec![[127, 0, 0, 1].into()] }));
    assert_eq!(get(&mut c, &site("first")).unwrap().status, 200);
    look_up_names(None);
    assert!(get(&mut c, &site("first")).is_err());
}
