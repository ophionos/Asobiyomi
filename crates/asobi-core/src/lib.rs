//! Everything behind the screens (docs/ARCHITECTURE.md). A request is JSON with a name; its answers are events with the
//! request's number. Nothing here waits for the interface, and the interface never waits for anything here.
//!
//! Requests and their events:
//!
//! | Request | Events |
//! |---|---|
//! | `ping` | `pong` with `version`, `library` |
//! | `diagnostics`, `test`: `measure` (with `files`: where the invented pages are), `offline`, `live`, `endurance` or `writes` | `line` with `text`, then `done` with `ok` |
//! | `report`, `name`, `lines` | keeps the results of the benchmarks: `report` with `file` and `codes`, a QR code for each part of it (benchmark.rs) |
//! | `pause`: the app goes to the background | `done` |
//! | `settings`; `set` with `values` | `settings` with `settings`; `done` |
//! | `user_agent`, perhaps with `text` or `reset` | `user_agent` with `text` and `own`: the user chose it. Error of its own: `bad_user_agent` |
//! | `incognito` | incognito.rs |
//! | `space`; `clear_cache` | `space` with bytes of `covers` and `pages`; `done` |
//!
//! extensions.rs, login.rs, web.rs, reading.rs, moving.rs, matching.rs, categories.rs, backups.rs, automatic_backups.rs, downloads.rs, updates.rs,
//! tracking/mod.rs, pictures.rs, statistics.rs and own_file.rs list the rest. local_source.rs answers some of them for the reader's own files.
//!
//! Any request can end in `error` with a code in `error`, and sometimes `detail`: words from an extension or a site. Codes:
//! `bad_request`, `unknown_request`, `busy`, `cancelled`, `no_thread`, `storage`, `no_library`, `not_found`, `not_a_backup`, `old_backup`, `not_logged_in`, `login_ended`, `no_wifi`, `no_door`; from the network
//! `offline`, `no_such_site`, `name_service`, `certificate`, `clock`, `timeout`, `connection`, `too_large`, `bad_address`, `http` (`detail` is
//! the status) and `browser`; from extensions `source`, `memory`, `not_installed`, `extension_broken`; from
//! files on the card `file_gone`, `unreadable_file`, `novel_file`, `locked_file`, `file_memory`, `no_pages`, `not_shown`; and those in extensions.rs,
//! categories.rs and own_file.rs.
//!
//! An event with `bytes` comes with that many bytes of data, which [`Core::take_bytes`] hands over. Events with id 0 come from the
//! core itself: `autorun` with `run` (docs/TESTING.md), `downloads` (downloads.rs)
//! and `update` (updates.rs).

mod app;
pub mod app_update;
mod automatic_backups;
mod automatic_updates;
pub mod backup;
mod backups;
mod benchmark;
mod cache;
mod categories;
mod chapter_file;
mod chapter_names;
mod chromium;
mod diagnostics;
mod door;
mod downloads;
mod epub;
mod expected;
mod extensions;
pub mod ffi;
mod following;
mod found_downloads;
mod incognito;
mod kept_lists;
mod last_run;
mod limits;
pub mod local;
mod local_source;
pub mod log;
mod login;
mod matching;
mod missing;
mod moving;
mod network;
mod own_file;
mod packed;
mod page_loads;
mod pictures;
mod pool;
mod reading;
mod reading_mode;
mod searching;
pub mod signature;
mod sorting;
mod statistics;
pub mod stores;
mod titles;
mod tracking;
mod updates;
mod web;
mod workers;

use app::Message;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;

/// Counts each thread's memory, for the extensions' clean-up.
#[global_allocator]
static MEMORY: asobi_engine::Counting = asobi_engine::Counting;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What differs between a Switch and a PC.
#[derive(Clone, Copy)]
pub struct Platform {
    pub name: &'static str,
    /// Bytes in use and in total. 0 where nobody counts them.
    pub memory_used: fn() -> usize,
    pub memory_total: fn() -> usize,
    /// Whether there is an internet connection, where the system says so.
    pub online: Option<fn() -> bool>,
    /// Where others in the same network find this device, or None without a network.
    pub address: fn() -> Option<[u8; 4]>,
    /// The program's own file, where the app can replace it.
    pub own_file: fn() -> Option<PathBuf>,
    /// Bytes that are free where the app writes, if the system says so.
    pub free_space: fn() -> Option<u64>,
}

impl Default for Platform {
    fn default() -> Self {
        Platform {
            name: "PC",
            memory_used: || 0,
            memory_total: || 0,
            online: None,
            address: || Some([127, 0, 0, 1]),
            own_file: || None,
            free_space: || None,
        }
    }
}

/// Requests that have not ended, each with its "please stop" flag.
type Open = Arc<Mutex<HashMap<u64, network::Stop>>>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Why a request failed: a code for the interface, and words from outside if there are any.
#[derive(Clone, Debug, PartialEq)]
pub struct Fail {
    pub code: String,
    pub detail: String,
}

impl Fail {
    fn new(code: &str) -> Fail {
        Fail { code: code.into(), detail: String::new() }
    }
}

impl From<&str> for Fail {
    fn from(code: &str) -> Fail {
        Fail::new(code)
    }
}

/// Extensions throw "HTTP error 404" or "HTTP 404" when a site answers with an error: that is the site's problem, not theirs.
fn http_status(message: &str) -> Option<&str> {
    let rest = ["HTTP error ", "HTTP "].iter().find_map(|start| message.split_once(start))?.1;
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    (digits == 3).then(|| &rest[..3])
}

/// Extensions ask for Mihon's built-in browser, "WebView", to log in or to pass a site's check.
fn wants_a_browser(message: &str) -> Option<&'static str> {
    let message = message.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|w| message.contains(w));
    (says(&["webview", "web view"])).then(|| if says(&["log in", "login", "log-in", "sign in"]) { "login" } else { "browser" })
}

/// Extensions with an account in their settings say so when it is missing.
fn wants_an_account(message: &str) -> bool {
    let message = message.to_lowercase();
    ["password", "credentials"].iter().any(|w| message.contains(w))
}

/// What the extension's author wrote for people to read, without the kind of exception. Other kinds are mistakes in a program, where
/// the kind says more than the words.
fn own_words(message: &str) -> &str {
    const FOR_PEOPLE: [&str; 5] = ["Exception", "RuntimeException", "IllegalStateException", "UnsupportedOperationException", "Error"];
    let Some((kind, words)) = message.strip_prefix("uncaught java.").and_then(|rest| rest.split_once(": ")) else { return message };
    let known = kind == "io.IOException" || kind.strip_prefix("lang.").is_some_and(|k| FOR_PEOPLE.contains(&k));
    if known && !words.trim().is_empty() { words } else { message }
}

impl From<&asobi_engine::Error> for Fail {
    fn from(e: &asobi_engine::Error) -> Fail {
        if let Some((code, text)) = e.network.as_deref().and_then(|n| n.split_once(": ")) {
            if code.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') {
                return Fail { code: code.into(), detail: text.into() };
            }
        }
        // Vm::clean_up_in_call in dexvm.
        if e.message.contains("needs more memory than there is") {
            return Fail { code: "memory".into(), detail: String::new() };
        }
        if let Some(status) = http_status(&e.message) {
            return Fail { code: "http".into(), detail: status.into() };
        }
        let code = match e.kind.as_str() {
            "not_installed" => "not_installed",
            "no_thread" => "no_thread",
            "file" | "load" | "signature" => "extension_broken",
            _ => "source",
        };
        let words = own_words(&e.message);
        let code = match wants_a_browser(words) {
            _ if code != "source" => code,
            Some(browser) => browser,
            None if words != e.message && wants_an_account(words) => "account",
            None => code,
        };
        Fail { code: code.into(), detail: words.into() }
    }
}

impl From<asobi_engine::Error> for Fail {
    fn from(e: asobi_engine::Error) -> Fail {
        Fail::from(&e)
    }
}

/// Data for the interface that is too large for an event, by the request's number.
type Blobs = Arc<Mutex<HashMap<u64, Vec<u8>>>>;

/// The way back to the interface for one request. The request counts as open until this is dropped.
struct Reply {
    id: u64,
    stop: network::Stop,
    open: Open,
    events: Sender<String>,
    blobs: Blobs,
    /// Who gets the picture instead of the interface.
    taker: Mutex<Option<Taker>>,
}

/// Goes on with a request once its picture is there.
type Taker = Box<dyn FnOnce(Reply, Vec<u8>) + Send>;

impl Reply {
    /// The same request, but the bytes it would end with go to `then`. Whatever else it would end with, such as an error, stays its answer.
    fn with_bytes(self, then: impl FnOnce(Reply, Vec<u8>) + Send + 'static) -> Reply {
        *lock(&self.taker) = Some(Box::new(then));
        self
    }
    fn fail(&self, fail: &Fail) {
        self.send("error", json!({ "error": fail.code, "detail": fail.detail }));
    }
    /// Ends the request with facts, or with what went wrong.
    fn end(&self, event: &str, result: Result<Value, Fail>) {
        match result {
            Ok(facts) => self.send(event, facts),
            Err(fail) => self.fail(&fail),
        }
    }
    fn data(&self, event: &str, bytes: Vec<u8>) {
        if let Some(take) = lock(&self.taker).take() {
            asobi_engine::hand_over(bytes.capacity());
            // The first one goes soon, and the request is not over.
            let (id, stop, open, events, blobs) = (self.id, self.stop.clone(), self.open.clone(), self.events.clone(), self.blobs.clone());
            return take(Reply { id, stop, open, events, blobs, taker: Mutex::default() }, bytes);
        }
        let length = bytes.len();
        // Under the same lock as in `cancel`, so that nothing stays here that nobody will take.
        let mut blobs = lock(&self.blobs);
        if !self.cancelled() {
            asobi_engine::hand_over(bytes.capacity());
            blobs.insert(self.id, bytes);
            drop(blobs);
            self.send(event, json!({ "bytes": length }));
        }
    }
    /// A cancelled request has had its last event already.
    fn send(&self, event: &str, mut facts: Value) {
        if self.cancelled() {
            return;
        }
        facts["id"] = self.id.into();
        facts["event"] = event.into();
        // Fails only when the core is closing.
        let event = facts.to_string();
        asobi_engine::hand_over(event.capacity());
        let _ = self.events.send(event);
    }
    fn error(&self, code: &str) {
        self.send("error", json!({ "error": code }));
    }
    fn cancelled(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

impl Drop for Reply {
    fn drop(&mut self) {
        lock(&self.open).remove(&self.id);
    }
}

/// Dropping it cancels what is running and waits for every thread.
pub struct Core {
    next: AtomicU64,
    messages: Sender<Message>,
    events: Mutex<Receiver<String>>,
    event_sender: Sender<String>,
    open: Open,
    blobs: Blobs,
    thread: Option<JoinHandle<()>>,
}

impl Core {
    /// `dir` holds everything the app writes.
    pub fn start(dir: &Path, platform: Platform) -> std::io::Result<Core> {
        std::fs::create_dir_all(dir)?;
        let (messages, inbox) = channel();
        let (event_sender, events) = channel();
        if let Ok(text) = std::fs::read_to_string(dir.join("autorun")) {
            let run = Some(text.trim()).filter(|r| matches!(*r, "start" | "writes" | "network" | "abort" | "fill")).unwrap_or("tests");
            let _ = event_sender.send(json!({ "id": 0, "event": "autorun", "run": run }).to_string());
        }
        let (dir, to_self, news) = (dir.to_path_buf(), messages.clone(), event_sender.clone());
        let thread =
            std::thread::Builder::new().name("core".into()).spawn(move || app::run(inbox, to_self, news, &dir, platform))?;
        Ok(Core {
            next: AtomicU64::new(1),
            messages,
            events: Mutex::new(events),
            event_sender,
            open: Open::default(),
            blobs: Blobs::default(),
            thread: Some(thread),
        })
    }

    /// Returns at once with the request's number.
    pub fn request(&self, json: &str) -> u64 {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let stop = network::Stop::default();
        lock(&self.open).insert(id, stop.clone());
        let reply = Reply { id, stop, open: self.open.clone(), events: self.event_sender.clone(), blobs: self.blobs.clone(), taker: Mutex::default() };
        let _ = self.messages.send(Message::Request(reply, json.to_string()));
        id
    }

    /// Ends a request with the event `cancelled`, at once. Whoever works on it stops as soon as they notice.
    pub fn cancel(&self, id: u64) {
        if let Some(stop) = lock(&self.open).remove(&id) {
            {
                let mut blobs = lock(&self.blobs);
                stop.store(true, Ordering::Relaxed);
                blobs.remove(&id);
            }
            let _ = self.event_sender.send(json!({ "id": id, "event": "error", "error": "cancelled" }).to_string());
            let _ = self.messages.send(Message::Cancelled);
        }
    }

    /// The data of an event with `bytes`. Once.
    pub fn take_bytes(&self, id: u64) -> Option<Vec<u8>> {
        lock(&self.blobs).remove(&id)
    }

    pub fn next_event(&self) -> Option<String> {
        lock(&self.events).try_recv().ok()
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        for stop in lock(&self.open).values() {
            stop.store(true, Ordering::Relaxed);
        }
        let _ = self.messages.send(Message::Quit);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_extensions_say() {
        let fail = |message: &str| {
            let fail = Fail::from(&asobi_engine::Error::new("java", message));
            (fail.code, fail.detail)
        };
        let is = |code: &str, detail: &str| (code.to_string(), detail.to_string());
        assert_eq!(fail("uncaught java.lang.Exception: Log in via WebView to read this book"), is("login", "Log in via WebView to read this book"));
        assert_eq!(fail("uncaught java.lang.Exception: Solve the captcha in WebView"), is("browser", "Solve the captcha in WebView"));
        assert_eq!(fail("uncaught java.lang.Exception: HTTP error 403"), is("http", "403"));
        let empty = "Username or password cannot be empty";
        assert_eq!(fail(&format!("uncaught java.io.IOException: {empty}")), is("account", empty));
        assert_eq!(fail("uncaught java.lang.IllegalStateException: No chapters"), is("source", "No chapters"));
        assert_eq!(fail("uncaught java.lang.Exception: "), is("source", "uncaught java.lang.Exception: "));
        assert_eq!(fail("uncaught java.lang.NullPointerException: x"), is("source", "uncaught java.lang.NullPointerException: x"));
    }
}
