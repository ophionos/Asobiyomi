//! Logging in to a site with a browser that isn't ours (#29). The browser opens a page that the app serves on this device, and a relay
//! fetches the real site behind it. So the login's cookies arrive in the app's own jar, where the extensions find them.
//!
//! | Request | Events |
//! |---|---|
//! | `login` with `source`, and `done`: the words of the button that ends it | `part` with `url`, where the browser must go, then `done` with `cookies`: how many came |
//!
//! The relay runs until that button is pressed or the request is cancelled. Then the cookies are kept too: the user may just close the
//! browser. Nothing here writes an address, a cookie or what was typed to the log.
//!
//! What it can't do: checks like Cloudflare's, and "log in with" another site, which wants to see its own address.

use crate::app::App;
use crate::limits::{LOGIN_CONNECTIONS, LOGIN_REQUEST, LOGIN_THREADS, POOL_STACK};
use crate::network::{stop_with, MakeHost, Stop, USER_AGENT};
use crate::{lock, log, Fail, Reply};
use asobi_engine::{give_back, Host, HttpRequest, HttpResponse};
use serde_json::{json, Value};
use std::hash::{BuildHasher, Hasher};
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The relay's own pages, which no site has.
const OURS: &str = "/.asobi/";
/// Lets the browser in. Another program or device doesn't know its value.
const KEY: &str = "asobi_relay";
/// A connection that never says anything is dropped after this, and a request must be complete after it.
const PATIENCE: Duration = Duration::from_secs(20);

/// For whoever shows the browser and can't take events meanwhile (`asobi_login_state`): 0 before the browser has asked for anything,
/// 1 while it is used, 2 after the end.
pub static STATE: AtomicI32 = AtomicI32::new(2);

pub(crate) struct Running {
    stop: Stop,
    thread: JoinHandle<()>,
}

impl App {
    pub(crate) fn login_request(&mut self, name: &str, reply: Reply, r: &Value) -> Option<Reply> {
        if name != "login" {
            return Some(reply);
        }
        let id = r["source"].as_i64().unwrap_or_default();
        let Some(source) = self.sources.get(&id) else {
            reply.error("not_installed");
            return None;
        };
        let label = r["done"].as_str().unwrap_or("OK").to_string();
        let back = self.back.clone();
        // The extension knows its address, which some let the user change, and what it calls itself. The site may tie a login to that.
        self.workers.run(&source.package.clone(), reply.stop.clone(), move |e| {
            let found = e.map_err(Fail::from).and_then(|e| {
                let home = e.sources()?.into_iter().find(|s| s.id == id).map(|s| s.home).unwrap_or_default();
                let agent = e.headers(id)?.into_iter().find(|(name, _)| name.eq_ignore_ascii_case("user-agent"));
                Ok((home, agent.map_or_else(|| USER_AGENT.to_string(), |(_, value)| value)))
            });
            back.run(move |app| match found {
                Ok((home, agent)) => app.start_login(reply, &home, agent, label),
                Err(fail) => reply.fail(&fail),
            });
        });
        None
    }

    fn start_login(&mut self, reply: Reply, home: &str, agent: String, label: String) {
        self.end_login();
        let Some((origin, path)) = split(home) else { return reply.error("bad_address") };
        let listener = match TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).and_then(|l| l.set_nonblocking(true).map(|()| l)) {
            Ok(listener) => listener,
            Err(e) => {
                log::line(&format!("FAILED login: no place for the browser to go to: {e}"));
                return reply.error("connection");
            }
        };
        let port = listener.local_addr().map_or(0, |a| a.port());
        let relay = Arc::new(Relay::new(origin, port, agent, label));
        let url = format!("{}{OURS}start/{}", relay.local, relay.key);
        *lock(&relay.start) = path;
        let stop = reply.stop.clone();
        STATE.store(0, Ordering::Relaxed);
        let (host, back) = (self.host.clone(), self.back.clone());
        let thread = std::thread::Builder::new().name("login".into()).stack_size(POOL_STACK).spawn(move || {
            log::line("login: the site's pages are ready for a browser");
            reply.send("part", json!({ "url": url }));
            relay.run(&listener, &host, &reply.stop);
            STATE.store(2, Ordering::Relaxed);
            let (cookies, problem) = (relay.cookies.load(Ordering::Relaxed), lock(&relay.problem).take());
            log::line(&format!("login: ended with {cookies} cookies"));
            back.run(move |app| {
                app.save_cookies();
                match problem {
                    Some(fail) => reply.fail(&fail),
                    None => reply.send("done", json!({ "cookies": cookies })),
                }
            });
            give_back();
        });
        // Without a thread, `reply` is gone, and the interface would wait: but then nothing else works either.
        self.login = thread.map_err(|e| log::line(&format!("FAILED login: no thread: {e}"))).ok().map(|thread| Running { stop, thread });
    }

    /// Ends one that runs, and waits for it.
    pub(crate) fn end_login(&mut self) {
        if let Some(login) = self.login.take() {
            login.stop.store(true, Ordering::Relaxed);
            let _ = login.thread.join();
        }
    }
}

/// "https://site.example" and "/path", from an address.
fn split(url: &str) -> Option<(String, String)> {
    let (scheme, rest) = url.trim().split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = rest[..end].to_ascii_lowercase();
    if !matches!(scheme.as_str(), "http" | "https") || host.is_empty() || host.contains(['@', ' ']) {
        return None;
    }
    let path = rest[end..].split('#').next().unwrap_or_default();
    Some((format!("{scheme}://{host}"), if path.starts_with('/') { path.into() } else { format!("/{path}") }))
}

fn random() -> String {
    // Each has keys of its own from the system's random numbers.
    let number = || std::collections::hash_map::RandomState::new().build_hasher().finish();
    format!("{:016x}{:016x}", number(), number())
}

struct Asked {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Asked {
    fn header(&self, name: &str) -> &str {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map_or("", |(_, v)| v)
    }
    /// A page to look at, and not a part of one.
    fn is_page(&self) -> bool {
        self.header("accept").contains("text/html")
    }
}

#[derive(Default)]
struct Answer {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Answer {
    fn to(place: &str) -> Answer {
        // The browser repeats a form's request there.
        Answer { status: 307, headers: vec![("Location".into(), place.into())], ..Default::default() }
    }
    fn page(html: Vec<u8>) -> Answer {
        Answer { status: 200, headers: vec![("Content-Type".into(), "text/html; charset=utf-8".into())], body: html }
    }
}

struct Relay {
    /// "http://127.0.0.1:1234", as the browser sees it.
    local: String,
    key: String,
    /// The host without "www.": what ends with it belongs to the site.
    family: String,
    /// Where paths without a host lead. A login may live on a host of its own.
    origin: Mutex<String>,
    start: Mutex<String>,
    agent: String,
    label: String,
    cookies: AtomicUsize,
    shown: AtomicBool,
    finished: AtomicBool,
    problem: Mutex<Option<Fail>>,
}

impl Relay {
    fn new(origin: String, port: u16, agent: String, label: String) -> Relay {
        let host = origin.split("://").nth(1).unwrap_or_default();
        Relay {
            local: format!("http://127.0.0.1:{port}"),
            key: random(),
            family: host.strip_prefix("www.").unwrap_or(host).to_string(),
            origin: Mutex::new(origin),
            start: Mutex::default(),
            agent,
            label,
            cookies: AtomicUsize::new(0),
            shown: AtomicBool::new(false),
            finished: AtomicBool::new(false),
            problem: Mutex::default(),
        }
    }

    fn run(&self, listener: &TcpListener, host: &MakeHost, stop: &Stop) {
        let (give, take) = channel::<(TcpStream, Vec<u8>)>();
        let take = Mutex::new(take);
        // Ends what is being fetched. Not `stop`: the request has more to say.
        let halt = Stop::default();
        std::thread::scope(|scope| {
            for _ in 0..LOGIN_THREADS {
                let work = || {
                    stop_with(Some(halt.clone()));
                    let mut host = host();
                    while let Some((stream, begun)) = next(&take) {
                        self.serve(stream, begun, host.as_mut());
                    }
                    stop_with(None);
                    drop(host);
                    give_back();
                };
                if let Err(e) = std::thread::Builder::new().name("login".into()).stack_size(POOL_STACK).spawn_scoped(scope, work) {
                    log::line(&format!("login: a thread less: {e}"));
                }
            }
            // A browser opens connections before it needs them. Only those that say something get a thread.
            let mut silent: Vec<(TcpStream, Instant)> = Vec::new();
            while !stop.load(Ordering::Relaxed) && !self.finished.load(Ordering::Relaxed) {
                while let Ok((stream, _)) = listener.accept() {
                    if stream.set_nonblocking(true).is_ok() {
                        if silent.len() == LOGIN_CONNECTIONS {
                            silent.remove(0);
                        }
                        silent.push((stream, Instant::now()));
                    }
                }
                let mut i = 0;
                while i < silent.len() {
                    let mut first = [0; 4096];
                    match silent[i].0.read(&mut first) {
                        Err(e) if e.kind() == ErrorKind::WouldBlock && silent[i].1.elapsed() < PATIENCE => i += 1,
                        Ok(n) if n > 0 => {
                            let _ = give.send((silent.remove(i).0, first[..n].to_vec()));
                        }
                        _ => drop(silent.remove(i)),
                    }
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            halt.store(true, Ordering::Relaxed);
            drop(give);
        });
    }

    fn serve(&self, mut stream: TcpStream, begun: Vec<u8>, host: &mut dyn Host) {
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
        let _ = stream.set_write_timeout(Some(PATIENCE));
        let Some(asked) = read(&mut stream, begun) else { return };
        let answer = self.answer(&asked, host);
        let mut head = format!("HTTP/1.1 {} -\r\nConnection: close\r\nContent-Length: {}\r\n", answer.status, answer.body.len());
        for (name, value) in &answer.headers {
            head += &format!("{name}: {value}\r\n");
        }
        // Referrer: other sites need not learn about this device.
        head += "Cache-Control: no-store\r\nReferrer-Policy: same-origin\r\n\r\n";
        let body: &[u8] = if asked.method == "HEAD" { &[] } else { &answer.body };
        // The browser may have gone on to another page.
        let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(body)).and_then(|()| stream.flush());
        if asked.path == format!("{OURS}done") && answer.status == 200 {
            self.finished.store(true, Ordering::Relaxed);
        }
    }

    fn answer(&self, asked: &Asked, host: &mut dyn Host) -> Answer {
        if asked.path.strip_prefix(OURS).and_then(|p| p.strip_prefix("start/")) == Some(&self.key) {
            STATE.store(1, Ordering::Relaxed);
            let mut answer = Answer::to(&lock(&self.start));
            answer.headers.push(("Set-Cookie".into(), format!("{KEY}={}; Path=/; HttpOnly; SameSite=Lax", self.key)));
            return answer;
        }
        if !pairs(asked.header("cookie")).any(|(name, value)| name == KEY && value == self.key) {
            return Answer { status: 403, ..Default::default() };
        }
        let (origin, path) = match asked.path.strip_prefix(OURS) {
            Some("done") => return Answer::page("<!DOCTYPE html><title>\u{2713}</title><h1>\u{2713}</h1>".into()),
            // Another host of the same site: "at/https/host/path".
            Some(ours) => {
                let mut parts = ours.splitn(4, '/');
                let (at, scheme, name) = (parts.next(), parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
                let path = format!("/{}", parts.next().unwrap_or_default());
                if at != Some("at") || !matches!(scheme, "http" | "https") || !self.is_ours(name) {
                    return Answer { status: 404, ..Default::default() };
                }
                let origin = format!("{scheme}://{name}");
                if asked.is_page() {
                    // From here on, a page's own paths lead there.
                    *lock(&self.origin) = origin;
                    return Answer::to(&path);
                }
                (origin, path)
            }
            None => (lock(&self.origin).clone(), asked.path.clone()),
        };
        self.fetch(asked, &origin, &path, host)
    }

    fn fetch(&self, asked: &Asked, origin: &str, path: &str, host: &mut dyn Host) -> Answer {
        let url = format!("{origin}{}", self.outward(path.as_bytes(), origin).map_or_else(|| path.into(), |b| String::from_utf8_lossy(&b).into_owned()));
        let mut headers: Vec<(String, String)> = vec![("User-Agent".into(), self.agent.clone())];
        for (name, value) in &asked.headers {
            let lower = name.to_ascii_lowercase();
            // Scripts add headers of their own, such as a token against forged requests.
            let pass = matches!(lower.as_str(), "accept" | "accept-language" | "content-type" | "authorization" | "origin" | "referer" | "range")
                || lower.starts_with("x-");
            if pass {
                let value = self.outward(value.as_bytes(), origin).map_or_else(|| value.clone(), |b| String::from_utf8_lossy(&b).into_owned());
                headers.push((name.clone(), value));
            }
        }
        // The jar decides. The browser only adds what a script of the page has set.
        let mut cookies = asobi_engine::cookies_for(&url).unwrap_or_default();
        for (name, value) in pairs(asked.header("cookie")).filter(|(name, _)| *name != KEY) {
            if !pairs(&cookies).any(|(known, _)| known == name) {
                asobi_engine::keep_cookie(&url, &format!("{name}={value}; Path=/"));
                cookies += &format!("{}{name}={value}", if cookies.is_empty() { "" } else { "; " });
            }
        }
        if !cookies.is_empty() {
            headers.push(("Cookie".into(), cookies));
        }
        let body = (!asked.body.is_empty() || asked.method == "POST")
            .then(|| self.outward(&asked.body, origin).unwrap_or_else(|| asked.body.clone()));
        let request = HttpRequest { method: asked.method.clone(), url: url.clone(), headers, body, follow: false };
        match host.http(&request) {
            Ok(answer) => self.pass_on(asked, origin, &url, answer),
            Err(e) => {
                let (code, detail) = e.split_once(": ").unwrap_or(("connection", &e));
                if !asked.is_page() || code == "cancelled" {
                    return Answer { status: 502, ..Default::default() };
                }
                log::line(&format!("login: a page failed: {code}"));
                // A check that only a real browser passes comes again and again. Anything else may work the next time.
                if code == "browser" || !self.shown.load(Ordering::Relaxed) {
                    *lock(&self.problem) = Some(Fail { code: code.into(), detail: detail.into() });
                    self.finished.store(true, Ordering::Relaxed);
                }
                let again = self.with_button("<h1><a href=\"\">\u{21bb}</a></h1>".into());
                Answer { status: 502, ..Answer::page(again) }
            }
        }
    }

    /// The site's answer, as the browser gets it.
    fn pass_on(&self, asked: &Asked, origin: &str, url: &str, answer: HttpResponse) -> Answer {
        let mut headers = Vec::new();
        let mut kind = String::new();
        for (name, value) in answer.headers {
            match name.to_ascii_lowercase().as_str() {
                "set-cookie" => {
                    asobi_engine::keep_cookie(url, &value);
                    self.cookies.fetch_add(1, Ordering::Relaxed);
                    // Scripts of the page may read those that aren't HttpOnly.
                    if let Some(line) = for_scripts(&value) {
                        headers.push((name, line));
                    }
                }
                "location" => {
                    let place = self.inward(value.as_bytes(), origin, true).map(|b| String::from_utf8_lossy(&b).into_owned());
                    headers.push((name, place.unwrap_or(value)));
                }
                "content-type" => {
                    kind = value.to_ascii_lowercase();
                    headers.push((name, value));
                }
                "content-language" | "content-disposition" | "content-range" | "accept-ranges" | "retry-after" | "refresh" => headers.push((name, value)),
                // The rest is about the connection to the site, or forbids pages to be used like this.
                name if name.starts_with("x-") && name != "x-frame-options" => headers.push((name.into(), value)),
                _ => {}
            }
        }
        let text = ["html", "css", "javascript", "json"].iter().any(|k| kind.contains(k));
        let mut body = answer.body;
        if text {
            if let Some(changed) = self.inward(&body, origin, false) {
                body = changed;
            }
        }
        if kind.contains("html") && asked.is_page() && !(300..400).contains(&answer.status) {
            self.shown.store(true, Ordering::Relaxed);
            // A file that was changed no longer has the checksum that the page expects.
            for (old, new) in [("Content-Security-Policy", "X-Not-Here"), ("content-security-policy", "x-not-here"), (" integrity=", " data-was=")] {
                body = replace(&body, old, new).unwrap_or(body);
            }
            body = self.with_button(body);
        }
        Answer { status: answer.status, headers, body }
    }

    /// The page with the button that ends the login, at the bottom right.
    fn with_button(&self, mut page: Vec<u8>) -> Vec<u8> {
        let label = self.label.replace('&', "&amp;").replace('<', "&lt;");
        let button = format!(
            "<a href=\"{OURS}done\" style=\"all:initial;position:fixed;right:16px;bottom:16px;z-index:2147483647;padding:16px 28px;\
             background:#2563eb;color:#fff;font:bold 24px sans-serif;border-radius:8px;cursor:pointer\">{label}</a>"
        );
        let lower = page.to_ascii_lowercase();
        let end = lower.windows(7).rposition(|w| w == b"</body>").unwrap_or(page.len());
        page.splice(end..end, button.into_bytes());
        page
    }

    fn is_ours(&self, host: &str) -> bool {
        let host = host.to_ascii_lowercase();
        host == self.family || host.strip_suffix(&self.family).is_some_and(|rest| rest.ends_with('.'))
    }

    /// Where the browser finds what the site has at `scheme://host`.
    fn place(&self, scheme: &str, host: &str, origin: &str) -> String {
        let there = format!("{scheme}://{}", host.to_ascii_lowercase());
        if there == origin { self.local.clone() } else { format!("{}{OURS}at/{scheme}/{}", self.local, host.to_ascii_lowercase()) }
    }

    /// The site's addresses in a text, turned into ours. In scripts a slash may be written `\/`. None if there are none.
    fn inward(&self, text: &[u8], origin: &str, whole: bool) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        let (mut done, mut i) = (0, 0);
        while i < text.len() {
            let slashes: &[u8] = if text[i..].starts_with(b"//") { b"//" } else if text[i..].starts_with(b"\\/\\/") { b"\\/\\/" } else { b"" };
            if slashes.is_empty() {
                i += 1;
                continue;
            }
            let after = i + slashes.len();
            let length = text[after..].iter().take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':')).count();
            let host = std::str::from_utf8(&text[after..after + length]).unwrap_or_default().trim_end_matches([':', '.']);
            let before = &text[done..i];
            let scheme = ["https", "http"].into_iter().find(|s| ends_with(before, format!("{s}:").as_bytes()));
            // Without a scheme it is an address only at the start of something. Elsewhere it may be a comment.
            let bare = if i == 0 { whole } else { matches!(text[i - 1], b'"' | b'\'' | b'(' | b'=' | b'`') };
            let own = origin.split_once("://").map_or("https", |(s, _)| s);
            if let (true, Some(from), scheme) = (self.is_ours(host), scheme.map(|s| i - s.len() - 1).or(bare.then_some(i)), scheme.unwrap_or(own)) {
                let mut place = self.place(scheme, host, origin);
                if slashes.len() > 2 {
                    place = place.replace('/', "\\/");
                }
                out.extend_from_slice(&text[done..from]);
                out.extend_from_slice(place.as_bytes());
                done = after + host.len();
            }
            i = after;
        }
        (done > 0).then(|| {
            out.extend_from_slice(&text[done..]);
            out
        })
    }

    /// The other way: our addresses in what goes to the site, also when they are packed into a form or an address.
    fn outward(&self, text: &[u8], origin: &str) -> Option<Vec<u8>> {
        let packed = |s: &str| s.replace(':', "%3A").replace('/', "%2F");
        let mut now: Option<Vec<u8>> = None;
        // Another host of the site first: its place begins with ours.
        for (local, slash, pack) in [(self.local.clone(), "/", false), (packed(&self.local), "%2F", true)] {
            for scheme in ["https", "http"] {
                let place = format!("{local}{}at{slash}{scheme}{slash}", if pack { packed(OURS) } else { OURS.into() });
                let to = format!("{scheme}://");
                let to = if pack { packed(&to) } else { to };
                now = replace(now.as_deref().unwrap_or(text), &place, &to).or(now);
            }
            let to = if pack { packed(origin) } else { origin.into() };
            now = replace(now.as_deref().unwrap_or(text), &local, &to).or(now);
        }
        now
    }
}

fn ends_with(text: &[u8], end: &[u8]) -> bool {
    text.len() >= end.len() && text[text.len() - end.len()..].eq_ignore_ascii_case(end)
}

fn replace(text: &[u8], from: &str, to: &str) -> Option<Vec<u8>> {
    let from = from.as_bytes();
    let (mut out, mut done, mut i) = (Vec::new(), 0, 0);
    while i + from.len() <= text.len() {
        if text[i] == from[0] && text[i..].starts_with(from) {
            out.extend_from_slice(&text[done..i]);
            out.extend_from_slice(to.as_bytes());
            i += from.len();
            done = i;
        } else {
            i += 1;
        }
    }
    (done > 0).then(|| {
        out.extend_from_slice(&text[done..]);
        out
    })
}

fn pairs(cookies: &str) -> impl Iterator<Item = (&str, &str)> {
    cookies.split(';').filter_map(|c| c.trim().split_once('='))
}

/// A cookie as the browser may have it: for this device instead of the site, and without encryption. None if it is only for the server.
fn for_scripts(line: &str) -> Option<String> {
    let mut parts = line.split(';').map(str::trim);
    let mut out = parts.next()?.to_string();
    for part in parts {
        let name = part.split('=').next().unwrap_or_default().trim().to_ascii_lowercase();
        match name.as_str() {
            "httponly" => return None,
            "path" | "expires" | "max-age" => out += &format!("; {part}"),
            _ => {}
        }
    }
    Some(out)
}

fn next(take: &Mutex<Receiver<(TcpStream, Vec<u8>)>>) -> Option<(TcpStream, Vec<u8>)> {
    // The others wait for the lock meanwhile. It is the same to them.
    lock(take).recv().ok()
}

/// The browser's request, once all of it is there.
fn read(stream: &mut TcpStream, mut text: Vec<u8>) -> Option<Asked> {
    let started = Instant::now();
    let mut head = None;
    loop {
        if head.is_none() {
            if let Some(end) = text.windows(4).position(|w| w == b"\r\n\r\n") {
                head = Some((parse(&text[..end])?, end + 4));
            } else if text.len() > 64 << 10 {
                return None;
            }
        }
        if let Some((asked, from)) = &mut head {
            let length: usize = asked.header("content-length").parse().unwrap_or(0);
            if length > LOGIN_REQUEST {
                return None;
            }
            if text.len() - *from >= length {
                asked.body = text[*from..*from + length].to_vec();
                return head.map(|(asked, _)| asked);
            }
        }
        let mut more = [0; 8192];
        match stream.read(&mut more) {
            Ok(0) => return None,
            Ok(n) => text.extend_from_slice(&more[..n]),
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) && started.elapsed() < PATIENCE => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(_) => return None,
        }
    }
}

fn parse(head: &[u8]) -> Option<Asked> {
    let head = String::from_utf8_lossy(head);
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let (method, path) = (first.next()?.to_string(), first.next()?.to_string());
    let headers = lines.filter_map(|l| l.split_once(':')).map(|(n, v)| (n.trim().to_string(), v.trim().to_string())).collect();
    path.starts_with('/').then_some(Asked { method, path, headers, body: Vec::new() })
}

#[cfg(test)]
#[path = "login_tests.rs"]
mod tests;
