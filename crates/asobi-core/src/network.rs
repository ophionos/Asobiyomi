//! The network as the extensions see it.

use crate::Fail;
use asobi_engine::{Host, HttpRequest, HttpResponse};
use asobi_net::{Client, Request};
use std::cell::{Cell, RefCell};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const USER_AGENT: &str =
    "Mozilla/5.0 (Linux; Android 14; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Mobile Safari/537.36";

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

impl Host for Real {
    fn http(&mut self, r: &HttpRequest) -> Result<HttpResponse, String> {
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

/// Fetches a file. Any answer but success is a failure.
pub fn get(host: &mut dyn Host, address: &str, headers: Vec<(String, String)>) -> Result<Vec<u8>, Fail> {
    let mut headers = headers;
    if !headers.iter().any(|(name, _)| name.eq_ignore_ascii_case("user-agent")) {
        headers.push(("User-Agent".into(), USER_AGENT.into()));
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

impl Host for TestSites {
    fn http(&mut self, r: &HttpRequest) -> Result<HttpResponse, String> {
        if stopped() {
            return Err("cancelled: ".into());
        }
        // Where a test wants to know what was asked for.
        if let Ok(mut asked) = std::fs::OpenOptions::new().append(true).open(self.store.join("asked")) {
            let _ = writeln!(asked, "{}", r.url);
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
