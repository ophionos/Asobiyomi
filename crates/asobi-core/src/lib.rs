//! Everything behind the screens (docs/ARCHITECTURE.md). A request is JSON with a name; its answers are events with the
//! request's number. Nothing here waits for the interface, and the interface never waits for anything here.
//!
//! Requests and their events:
//!
//! | Request | Events |
//! |---|---|
//! | `{"request": "ping"}` | `pong` with `version` |
//! | `{"request": "diagnostics", "test": "offline"}`, or `live`, `endurance` | `line` with `text`, then `done` with `ok` |
//!
//! Any request can end in `error` with a code in `error`: `bad_request`, `unknown_request`, `busy`, `cancelled` or
//! `no_thread`. Events with id 0 come from the core itself: `autorun` with `run` (docs/TESTING.md).

mod diagnostics;
pub mod ffi;
pub mod log;

use asobi_engine::Host;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What differs between a Switch and a PC.
#[derive(Clone, Copy)]
pub struct Platform {
    pub name: &'static str,
    /// Bytes in use and in total. 0 where nobody counts them.
    pub memory_used: fn() -> usize,
    pub memory_total: fn() -> usize,
    /// The real network, where there is one.
    pub network: Option<fn() -> Box<dyn Host>>,
}

impl Default for Platform {
    fn default() -> Self {
        Platform { name: "PC", memory_used: || 0, memory_total: || 0, network: None }
    }
}

/// Requests that have not ended, each with its "please stop" flag.
type Open = Arc<Mutex<HashMap<u64, Arc<AtomicBool>>>>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The way back to the interface for one request. The request counts as open until this is dropped.
struct Reply {
    id: u64,
    stop: Arc<AtomicBool>,
    open: Open,
    events: Sender<String>,
}

impl Reply {
    fn send(&self, event: &str, mut facts: Value) {
        facts["id"] = self.id.into();
        facts["event"] = event.into();
        // Fails only when the core is closing.
        let _ = self.events.send(facts.to_string());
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
    requests: Option<Sender<(Reply, String)>>,
    events: Mutex<Receiver<String>>,
    event_sender: Sender<String>,
    open: Open,
    thread: Option<JoinHandle<()>>,
}

impl Core {
    /// `dir` holds everything the app writes.
    pub fn start(dir: &Path, platform: Platform) -> std::io::Result<Core> {
        std::fs::create_dir_all(dir)?;
        let (requests, inbox) = channel();
        let (event_sender, events) = channel();
        if let Ok(text) = std::fs::read_to_string(dir.join("autorun")) {
            let run = if text.trim() == "start" { "start" } else { "tests" };
            let _ = event_sender.send(json!({ "id": 0, "event": "autorun", "run": run }).to_string());
        }
        let dir = dir.to_path_buf();
        let thread = std::thread::Builder::new().name("core".into()).spawn(move || serve(inbox, dir, platform))?;
        Ok(Core {
            next: AtomicU64::new(1),
            requests: Some(requests),
            events: Mutex::new(events),
            event_sender,
            open: Open::default(),
            thread: Some(thread),
        })
    }

    /// Returns at once with the request's number.
    pub fn request(&self, json: &str) -> u64 {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let stop = Arc::<AtomicBool>::default();
        lock(&self.open).insert(id, stop.clone());
        let reply = Reply { id, stop, open: self.open.clone(), events: self.event_sender.clone() };
        if let Some(requests) = &self.requests {
            let _ = requests.send((reply, json.to_string()));
        }
        id
    }

    /// Asks a request to stop. It still ends with an event: `cancelled`, or its answer if that was ready first.
    pub fn cancel(&self, id: u64) {
        if let Some(stop) = lock(&self.open).get(&id) {
            stop.store(true, Ordering::Relaxed);
        }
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
        // The core's thread ends when nobody can send requests any more.
        self.requests = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The core's thread. Slow work goes to a thread of its own, so that this one can always answer.
fn serve(inbox: Receiver<(Reply, String)>, dir: PathBuf, platform: Platform) {
    let mut test: Option<JoinHandle<()>> = None;
    for (reply, text) in inbox {
        let request: Value = serde_json::from_str(&text).unwrap_or_default();
        let name = request["request"].as_str();
        if reply.cancelled() {
            reply.error("cancelled");
            continue;
        }
        match name {
            Some("ping") => {
                log::line("ping answered");
                reply.send("pong", json!({ "version": VERSION }));
            }
            Some("diagnostics") => {
                let Some(which) = request["test"].as_str().and_then(diagnostics::Test::named) else {
                    reply.error("bad_request");
                    continue;
                };
                // One at a time: they measure memory.
                if test.as_ref().is_some_and(|t| !t.is_finished()) {
                    reply.error("busy");
                    continue;
                }
                if let Some(ended) = test.take() {
                    let _ = ended.join();
                }
                test = diagnostics::start(which, reply, dir.clone(), platform);
            }
            Some(_) => reply.error("unknown_request"),
            None => reply.error("bad_request"),
        }
    }
    if let Some(test) = test {
        let _ = test.join();
    }
}
