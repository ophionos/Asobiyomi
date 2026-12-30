//! Everything behind the screens (docs/ARCHITECTURE.md). A request is JSON with a name; its answers are events with the
//! request's number. Nothing here waits for the interface, and the interface never waits for anything here.
//!
//! Requests and their events:
//!
//! | Request | Events |
//! |---|---|
//! | `{"request": "ping"}` | `pong` with `version` |
//! | `{"request": "diagnostics", "test": "offline"}`, or `live`, `endurance`, `database`, `writes` | `line` with `text`, then `done` with `ok` |
//! | `{"request": "pause"}`: the app goes to the background | `done` |
//!
//! Any request can end in `error` with a code in `error`: `bad_request`, `unknown_request`, `busy`, `cancelled` or
//! `no_thread`. Events with id 0 come from the core itself: `autorun` with `run` (docs/TESTING.md).

mod app;
mod diagnostics;
pub mod ffi;
mod limits;
pub mod log;
mod network;
mod workers;

use app::Message;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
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
}

impl Default for Platform {
    fn default() -> Self {
        Platform { name: "PC", memory_used: || 0, memory_total: || 0, online: None }
    }
}

/// Requests that have not ended, each with its "please stop" flag.
type Open = Arc<Mutex<HashMap<u64, network::Stop>>>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The way back to the interface for one request. The request counts as open until this is dropped.
struct Reply {
    id: u64,
    stop: network::Stop,
    open: Open,
    events: Sender<String>,
}

impl Reply {
    /// A cancelled request has had its last event already.
    fn send(&self, event: &str, mut facts: Value) {
        if self.cancelled() {
            return;
        }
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
    messages: Sender<Message>,
    events: Mutex<Receiver<String>>,
    event_sender: Sender<String>,
    open: Open,
    thread: Option<JoinHandle<()>>,
}

impl Core {
    /// `dir` holds everything the app writes.
    pub fn start(dir: &Path, platform: Platform) -> std::io::Result<Core> {
        std::fs::create_dir_all(dir)?;
        let (messages, inbox) = channel();
        let (event_sender, events) = channel();
        if let Ok(text) = std::fs::read_to_string(dir.join("autorun")) {
            let run = Some(text.trim()).filter(|r| matches!(*r, "start" | "writes" | "network")).unwrap_or("tests");
            let _ = event_sender.send(json!({ "id": 0, "event": "autorun", "run": run }).to_string());
        }
        let (dir, to_self) = (dir.to_path_buf(), messages.clone());
        let thread =
            std::thread::Builder::new().name("core".into()).spawn(move || app::run(inbox, to_self, &dir, platform))?;
        Ok(Core {
            next: AtomicU64::new(1),
            messages,
            events: Mutex::new(events),
            event_sender,
            open: Open::default(),
            thread: Some(thread),
        })
    }

    /// Returns at once with the request's number.
    pub fn request(&self, json: &str) -> u64 {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let stop = network::Stop::default();
        lock(&self.open).insert(id, stop.clone());
        let reply = Reply { id, stop, open: self.open.clone(), events: self.event_sender.clone() };
        let _ = self.messages.send(Message::Request(reply, json.to_string()));
        id
    }

    /// Ends a request with the event `cancelled`, at once. Whoever works on it stops as soon as they notice.
    pub fn cancel(&self, id: u64) {
        if let Some(stop) = lock(&self.open).remove(&id) {
            stop.store(true, Ordering::Relaxed);
            let _ = self.event_sender.send(json!({ "id": id, "event": "error", "error": "cancelled" }).to_string());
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
        let _ = self.messages.send(Message::Quit);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
