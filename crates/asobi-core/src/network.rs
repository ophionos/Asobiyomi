//! The network as the extensions see it.

use crate::{lock, log, Fail};
use asobi_engine::{Host, HttpRequest, HttpResponse};
use asobi_net::{Client, Names, Request};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, PoisonError, RwLock};
use std::time::{Duration, Instant};

/// What the app calls itself, unless the user chose something else.
pub const USER_AGENT: &str =
    "Mozilla/5.0 (Linux; Android 14; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Mobile Safari/537.36";

static CHOSEN_AGENT: RwLock<Option<String>> = RwLock::new(None);

pub fn user_agent() -> String {
    CHOSEN_AGENT.read().unwrap_or_else(PoisonError::into_inner).clone().unwrap_or_else(|| USER_AGENT.into())
}

/// `None`: ours. Extensions that are open keep the one they know. Whether it is another one than before.
pub fn call_it(agent: Option<String>) -> bool {
    let mut chosen = CHOSEN_AGENT.write().unwrap_or_else(PoisonError::into_inner);
    std::mem::replace(&mut *chosen, agent.clone()) != agent
}

/// What may stand in a header, and says something. Without the spaces around it.
pub fn fit_agent(text: &str) -> Option<String> {
    let text = text.trim();
    let fits = text.len() <= 300 && text.bytes().all(|b| (b' '..=b'~').contains(&b)) && text.bytes().any(|b| b.is_ascii_alphanumeric());
    fits.then(|| text.into())
}

/// Services for DNS over HTTPS, by the setting's number. Ours is HTTP/1.1, which others (Quad9, Mullvad) don't take. Their own addresses are
/// those in Mihon's `DohProviders.kt`. None of these leaves sites out.
pub fn name_service(number: i64) -> Option<(&'static str, Names)> {
    let (name, service, at): (_, _, &[[u8; 4]]) = match number {
        1 => ("Cloudflare", "https://cloudflare-dns.com/dns-query", &[[1, 1, 1, 1], [1, 0, 0, 1], [162, 159, 36, 1], [162, 159, 46, 1]]),
        2 => ("Google", "https://dns.google/dns-query", &[[8, 8, 8, 8], [8, 8, 4, 4]]),
        3 => ("Control D", "https://freedns.controld.com/p0", &[[76, 76, 2, 0], [76, 76, 10, 0]]),
        _ => return None,
    };
    Some((name, Names { service: service.into(), at: at.iter().map(|ip| (*ip).into()).collect() }))
}

/// "Please stop", shared between a request and those who work on it.
pub type Stop = Arc<AtomicBool>;

/// Makes one host for each thread that runs an extension.
pub type MakeHost = Arc<dyn Fn() -> Box<dyn Host> + Send + Sync>;

thread_local! {
    static STOP: RefCell<Option<Stop>> = const { RefCell::new(None) };
}

/// What this thread's network waits for besides the answer.
pub fn stop_with(stop: Option<Stop>) {
    STOP.with(|s| *s.borrow_mut() = stop);
}

pub fn stopped() -> bool {
    STOP.with(|s| s.borrow().as_ref().is_some_and(|s| s.load(Ordering::Relaxed)))
}

thread_local! {
    static ARRIVED: RefCell<Option<Box<dyn Fn(usize)>>> = const { RefCell::new(None) };
}

/// Runs `work`, and tells `arrived` about 20 times a second how many bytes of an answer this thread has.
pub fn telling<T>(arrived: impl Fn(usize) + 'static, work: impl FnOnce() -> T) -> T {
    ARRIVED.with(|a| *a.borrow_mut() = Some(Box::new(arrived)));
    let result = work();
    ARRIVED.with(|a| *a.borrow_mut() = None);
    result
}

fn arrived(bytes: usize) {
    ARRIVED.with(|a| a.borrow().iter().for_each(|tell| tell(bytes)));
}

/// What the network took of this thread's time.
#[derive(Clone, Copy, Default)]
pub struct Spent {
    pub requests: u32,
    pub bytes: usize,
    pub time: Duration,
}

thread_local! {
    static SPENT: Cell<Spent> = const { Cell::new(Spent { requests: 0, bytes: 0, time: Duration::ZERO }) };
}

/// Since this was asked last.
pub fn spent() -> Spent {
    SPENT.with(Cell::take)
}

/// Counts what goes through it.
pub struct Counted(pub Box<dyn Host>);

impl Host for Counted {
    fn http(&mut self, r: &HttpRequest) -> Result<HttpResponse, String> {
        let started = Instant::now();
        let answer = self.0.http(r);
        SPENT.with(|s| {
            let mut spent = s.get();
            spent.requests += 1;
            spent.bytes += answer.as_ref().map_or(0, |a| a.body.len());
            spent.time += started.elapsed();
            s.set(spent);
        });
        answer
    }
}

/// The real network. Errors are "code: text".
#[derive(Default)]
pub struct Real(Client);

impl Real {
    fn send(&mut self, r: &HttpRequest) -> Result<HttpResponse, String> {
        let request = Request {
            method: r.method.clone(),
            url: r.url.clone(),
            headers: r.headers.clone(),
            body: r.body.clone(),
            limit: 0,
            stay: !r.follow,
        };
        let stop = |bytes| {
            arrived(bytes);
            stopped()
        };
        let answer = self.0.fetch_telling(&request, &stop).map_err(|e| e.to_string())?;
        if answer.asks_for_a_browser() {
            return Err(format!("browser: status {}", answer.status));
        }
        Ok(HttpResponse { status: answer.status, headers: answer.headers, body: answer.body, final_url: answer.final_url })
    }
}

impl Host for Real {
    fn http(&mut self, r: &HttpRequest) -> Result<HttpResponse, String> {
        under_a_name_that_fits(r, |r| self.send(r))
    }
}

/// The app's own name. Some sites refuse a program that calls itself a browser but isn't one, and take it under this name (#29).
const OWN_NAME: &str = concat!("Asobiyomi/", env!("CARGO_PKG_VERSION"));
/// A site that refused both names isn't asked twice each time for so long.
const BOTH_REFUSED: Duration = Duration::from_secs(600);

enum Takes {
    OwnName,
    Neither(Instant),
}

/// By the site's host. Until the app closes.
static TAKES: LazyLock<Mutex<HashMap<String, Takes>>> = LazyLock::new(Mutex::default);

/// Sends a request again under the other name if the site asks for a browser. Only where the app's default name was used: what the user or
/// an extension chose stays.
fn under_a_name_that_fits(
    r: &HttpRequest,
    mut send: impl FnMut(&HttpRequest) -> Result<HttpResponse, String>,
) -> Result<HttpResponse, String> {
    let refused = |answer: &Result<HttpResponse, String>| answer.as_ref().is_err_and(|e| e.starts_with("browser:"));
    let is_name = |(name, value): &(String, String)| name.eq_ignore_ascii_case("user-agent") && value == USER_AGENT;
    let host = r.url.split("://").nth(1).and_then(|rest| rest.split(['/', '?', '#']).next()).unwrap_or_default().to_ascii_lowercase();
    if !r.headers.iter().any(is_name) {
        return send(r);
    }
    let mut own = r.clone();
    own.headers.iter_mut().filter(|h| is_name(h)).for_each(|h| h.1 = OWN_NAME.into());
    let (own_first, once) = match lock(&TAKES).get(&host) {
        Some(Takes::OwnName) => (true, false),
        Some(Takes::Neither(since)) => (false, since.elapsed() < BOTH_REFUSED),
        None => (false, false),
    };
    let (first, second) = if own_first { (&own, r) } else { (r, &own) };
    let answer = send(first);
    if once || !refused(&answer) {
        return answer;
    }
    let other = send(second);
    if other.is_ok() {
        if own_first {
            lock(&TAKES).remove(&host);
        } else {
            log::line("network: a site takes the app under its own name only");
            lock(&TAKES).insert(host, Takes::OwnName);
        }
        return other;
    }
    if refused(&other) {
        lock(&TAKES).insert(host, Takes::Neither(Instant::now()));
    }
    answer
}

/// Fetches a file. Any answer but success is a failure.
pub fn get(host: &mut dyn Host, address: &str, headers: Vec<(String, String)>) -> Result<Vec<u8>, Fail> {
    let mut headers = headers;
    if !headers.iter().any(|(name, _)| name.eq_ignore_ascii_case("user-agent")) {
        headers.push(("User-Agent".into(), user_agent()));
    }
    let request = HttpRequest { method: "GET".into(), url: address.into(), headers, body: None, follow: true };
    let answer = host.http(&request).map_err(|e| {
        let (code, detail) = e.split_once(": ").unwrap_or(("connection", &e));
        Fail { code: code.into(), detail: detail.into() }
    })?;
    if !(200..300).contains(&answer.status) {
        return Err(Fail { code: "http".into(), detail: answer.status.to_string() });
    }
    Ok(answer.body)
}

/// Answers from asobi-testsites, so that no site is contacted. Files in `store` are at [`TEST_STORE`].
#[derive(Default)]
pub struct TestSites {
    pub store: std::path::PathBuf,
}

const TEST_STORE: &str = "https://store.example/";

impl TestSites {
    /// Other answers than the built-in ones: `answers.json` is a list of [part of the address, file], the first that fits counts.
    /// A file that isn't there is a 404, and "error:" with words fails like the network does. tools/make-awkward-sites.py writes them.
    fn replaced(&self, url: &str) -> Option<Result<HttpResponse, String>> {
        let list = std::fs::read(self.store.join("answers.json")).ok()?;
        let list: Vec<(String, String)> = serde_json::from_slice(&list).ok()?;
        let (_, name) = list.into_iter().find(|(part, _)| url.contains(part.as_str()))?;
        if let Some(words) = name.strip_prefix("error:") {
            return Some(Err(words.into()));
        }
        let body = std::fs::read(self.store.join(&name)).ok();
        let kind = match name.rsplit('.').next() {
            Some("json") => "application/json",
            Some("html") => "text/html",
            Some("png") => "image/png",
            Some("webp") => "image/webp",
            Some("jxl") => "image/jxl",
            _ => "image/jpeg",
        };
        Some(Ok(HttpResponse {
            status: if body.is_some() { 200 } else { 404 },
            headers: vec![("content-type".into(), kind.into())],
            body: body.unwrap_or_default(),
            final_url: url.into(),
            ..Default::default()
        }))
    }
}

/// One of the four sites as it would be if it wanted a login, which its extension leaves to a browser. The password is "test". It uses what
/// real ones do: full addresses, also in scripts, another host for the login itself, a redirect, and a cookie that scripts can't see.
fn wants_a_login(r: &HttpRequest) -> Option<Result<HttpResponse, String>> {
    let (host, path) = r.url.strip_prefix("https://")?.split_once('/')?;
    if !matches!(host, "mangapill.com" | "account.mangapill.com") {
        return None;
    }
    let header = |name: &str| r.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map_or("", |(_, v)| v);
    // This extension calls itself a browser too, with more headers than the relay passes on.
    let (known, browser) = (header("cookie").contains("session=secret"), header("upgrade-insecure-requests").is_empty());
    let answer = |status, headers: &[(&str, &str)], body: &str| {
        let headers = [("Content-Type", "text/html"), ("Content-Security-Policy", "default-src 'self'")].iter().chain(headers);
        let headers = headers.map(|(n, v)| (n.to_string(), v.to_string())).collect();
        Some(Ok(HttpResponse { status, headers, body: body.into(), final_url: r.url.clone() }))
    };
    match (host, path) {
        ("account.mangapill.com", "enter") if r.method == "POST" => {
            let body = String::from_utf8_lossy(r.body.as_deref().unwrap_or_default()).into_owned();
            // A site refuses a form that seems to come from elsewhere.
            if !body.contains("password=test") || header("origin") != "https://account.mangapill.com" {
                return answer(403, &[], "<title>Wrong</title><h1>Wrong</h1>");
            }
            answer(302, &[
                ("Location", "https://mangapill.com/"),
                ("Set-Cookie", "session=secret; Domain=mangapill.com; Path=/; Max-Age=86400; Secure; HttpOnly"),
                ("Set-Cookie", "seen=1; Domain=mangapill.com; Path=/; Secure"),
            ], "")
        }
        ("account.mangapill.com", _) => answer(200, &[], "<title>Log in</title><style>*{font-size:32px;margin:12px}</style><h1>Log in</h1>\
            <form method=post action=\"/enter\"><input name=user><input name=password type=password><button>Go</button></form></body>"),
        _ if browser && known => answer(200, &[], "<title>Welcome</title><h1>Welcome</h1></body>"),
        _ if browser => answer(200, &[], "<title>Home</title><h1>Home</h1><p id=place></p><a href=\"https://account.mangapill.com/\">Log in</a>\
            <script>document.getElementById('place').textContent='https:\\/\\/account.mangapill.com\\/'</script></body>"),
        _ if known => None,
        _ => Some(Err("login: Log in via WebView".into())),
    }
}

/// Two of the four sites, with a video instead of a chapter's pages.
fn has_a_video(r: &HttpRequest) -> Option<HttpResponse> {
    let path = r.url.strip_prefix("https://mangapill.com/").or_else(|| r.url.strip_prefix("https://mangadex.org/"))?;
    let (kind, body) = match path {
        "video.mp4" => ("video/mp4", ""),
        _ if path.starts_with("chapter") => ("text/html", "<title>A video</title><video controls><source src=\"/video.mp4\"></video>"),
        _ => return None,
    };
    Some(HttpResponse { status: 200, headers: vec![("content-type".into(), kind.into())], body: body.into(), final_url: r.url.clone() })
}

impl Host for TestSites {
    fn http(&mut self, r: &HttpRequest) -> Result<HttpResponse, String> {
        if stopped() {
            return Err("cancelled: ".into());
        }
        // Where a test wants to know what was asked for.
        if let Ok(mut asked) = std::fs::OpenOptions::new().append(true).open(self.store.join("asked")) {
            let _ = writeln!(asked, "{}", r.url);
        }
        if let Ok(mut agents) = std::fs::OpenOptions::new().append(true).open(self.store.join("agents")) {
            let agent = r.headers.iter().find(|(name, _)| name.eq_ignore_ascii_case("user-agent")).map_or("", |(_, value)| value);
            let _ = writeln!(agents, "{agent}");
        }
        // The file may say how many milliseconds.
        if let Ok(slow) = std::fs::read_to_string(self.store.join("slow")) {
            let times = slow.trim().parse().unwrap_or(5000) / 50;
            let length = self.replaced(&r.url).and_then(Result::ok).map_or(0, |answer| answer.body.len());
            for i in 0..times {
                std::thread::sleep(std::time::Duration::from_millis(50));
                arrived(length * i / times);
                if stopped() {
                    return Err("cancelled: ".into());
                }
            }
        }
        if self.store.join("offline").exists() {
            return Err("offline: ".into());
        }
        if let Some(name) = r.url.strip_prefix(TEST_STORE).filter(|n| !n.contains("..")) {
            let body = std::fs::read(self.store.join(name)).ok();
            return Ok(HttpResponse {
                status: if body.is_some() { 200 } else { 404 },
                headers: Vec::new(),
                body: body.unwrap_or_default(),
                final_url: r.url.clone(),
            });
        }
        let token = r.headers.iter().find(|(name, _)| name == "Authorization").map_or("", |(_, value)| value);
        let list = self.store.join("list.json");
        if let Some((status, body)) = asobi_testsites::tracking::answer(&r.method, &r.url, token, r.body.as_deref().unwrap_or_default(), &list) {
            return Ok(HttpResponse { status, body: body.into_bytes(), final_url: r.url.clone(), ..Default::default() });
        }
        if self.store.join("login").exists() {
            if let Some(answer) = wants_a_login(r) {
                return answer;
            }
        }
        // A check that only a real browser passes.
        if self.store.join("check").exists() {
            return Err("browser: ".into());
        }
        // A chapter that is no pictures, such as a video.
        if ["/chapters/", "/at-home/"].iter().any(|part| r.url.contains(part)) && self.store.join("only-web").exists() {
            return Err("browser: Open this chapter in WebView".into());
        }
        if self.store.join("video").exists() {
            if let Some(answer) = has_a_video(r) {
                return Ok(answer);
            }
        }
        if let Some(answer) = self.replaced(&r.url) {
            return answer;
        }
        Ok(match asobi_testsites::answer(&r.url, r.body.as_deref().unwrap_or_default()) {
            Some((body, kind)) => HttpResponse {
                status: 200,
                headers: vec![("content-type".into(), kind.into())],
                body: body.to_vec(),
                final_url: r.url.clone(),
            },
            None => HttpResponse { status: 404, final_url: r.url.clone(), ..Default::default() },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;

    fn request(url: &str, name: &str) -> HttpRequest {
        HttpRequest { method: "GET".into(), url: url.into(), headers: vec![("user-agent".into(), name.into())], body: None, follow: true }
    }

    /// Asks a site that takes only names with `likes` in them, and says which were tried.
    fn ask(url: &str, name: &str, likes: &str) -> (bool, Vec<String>) {
        let mut tried = Vec::new();
        let answer = under_a_name_that_fits(&request(url, name), |r| {
            tried.push(r.headers[0].1.clone());
            if r.headers[0].1.contains(likes) { Ok(HttpResponse::default()) } else { Err("browser: status 403".into()) }
        });
        (answer.is_ok(), tried)
    }

    #[test]
    fn the_own_name_only_where_a_site_wants_it() {
        let both = vec![USER_AGENT.to_string(), OWN_NAME.to_string()];
        let (ours, own) = (&both[..1], &both[1..]);
        assert_eq!(ask("https://usual.example/a", USER_AGENT, "Mozilla"), (true, ours.into()));
        assert_eq!(ask("https://honest.example/a", USER_AGENT, "Asobiyomi"), (true, both.clone()));
        // Remembered, for this site only.
        assert_eq!(ask("https://HONEST.example?b", USER_AGENT, "Asobiyomi"), (true, own.into()));
        assert_eq!(ask("https://usual.example/b", USER_AGENT, "Mozilla"), (true, ours.into()));
        // It changed its mind.
        assert_eq!(ask("https://honest.example/c", USER_AGENT, "Mozilla"), (true, vec![OWN_NAME.into(), USER_AGENT.into()]));
        assert_eq!(ask("https://honest.example/d", USER_AGENT, "Mozilla"), (true, ours.into()));
        // Refuses everything: not asked twice each time.
        assert_eq!(ask("https://strict.example/a", USER_AGENT, "nobody"), (false, both.clone()));
        assert_eq!(ask("https://strict.example/b", USER_AGENT, "nobody"), (false, ours.into()));
        // A name that somebody chose stays.
        assert_eq!(ask("https://chosen.example/", "Chosen/1", "Asobiyomi"), (false, vec!["Chosen/1".into()]));
    }

    #[test]
    fn a_site_that_refuses_a_browsers_name_opens() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let head: Vec<String> = BufReader::new(&stream).lines().map_while(Result::ok).take_while(|l| !l.is_empty()).collect();
                let honest = head.iter().any(|l| l.contains("Asobiyomi/"));
                let (status, more) = if honest { ("200 OK", "") } else { ("403 Forbidden", "cf-mitigated: challenge\r\n") };
                let _ = write!(stream, "HTTP/1.1 {status}\r\n{more}Content-Length: 2\r\nConnection: close\r\n\r\nok");
            }
        });
        let mut real = Real::default();
        assert!(real.send(&request(&url, USER_AGENT)).unwrap_err().starts_with("browser:"));
        assert_eq!(real.http(&request(&url, USER_AGENT)).unwrap().body, b"ok");
    }
}
