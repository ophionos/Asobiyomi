//! The core's thread. It owns the library, and hands slow work to other threads, so that it can always answer.

use crate::network::{MakeHost, Real, TestSites};
use crate::workers::Workers;
use crate::{diagnostics, log, Platform, Reply, VERSION};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;

pub(crate) enum Message {
    Request(Reply, String),
    Quit,
}

pub(crate) struct App {
    dir: PathBuf,
    platform: Platform,
    host: MakeHost,
    workers: Workers,
    test: Option<JoinHandle<()>>,
    /// What cookies.json holds.
    cookies: String,
}

pub(crate) fn run(inbox: Receiver<Message>, _to_self: Sender<Message>, dir: &Path, platform: Platform) {
    let mut app = App::new(dir, platform);
    for message in inbox {
        match message {
            Message::Request(reply, text) => app.request(reply, &text),
            Message::Quit => break,
        }
    }
    app.workers.close();
    if let Some(test) = app.test.take() {
        let _ = test.join();
    }
    app.save_cookies();
}

/// `network.json`, which the user may write: `{"proxy": "http://...", "certificates": "a PEM file beside it"}`.
fn set_up_network(dir: &Path, online: Option<fn() -> bool>) {
    let file: Value =
        std::fs::read_to_string(dir.join("network.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let certificates = file["certificates"].as_str().and_then(|name| std::fs::read_to_string(dir.join(name)).ok());
    asobi_net::setup(asobi_net::Settings {
        proxy: file["proxy"].as_str().map(String::from),
        certificates: certificates.unwrap_or_default(),
        online,
    });
}

impl App {
    fn new(dir: &Path, platform: Platform) -> App {
        set_up_network(dir, platform.online);
        let cookies = std::fs::read_to_string(dir.join("cookies.json")).unwrap_or_default();
        asobi_engine::load_cookies(&cookies);
        // For tests of the whole app: invented answers instead of the network.
        let host: MakeHost = if dir.join("test-sites").exists() {
            Arc::new(|| Box::new(TestSites))
        } else {
            Arc::new(|| Box::<Real>::default())
        };
        App { dir: dir.into(), platform, workers: Workers::new(host.clone()), host, test: None, cookies }
    }

    fn save_cookies(&mut self) {
        let now = asobi_engine::save_cookies();
        if now != self.cookies {
            match replace_file(&self.dir.join("cookies.json"), now.as_bytes()) {
                Ok(()) => self.cookies = now,
                Err(e) => log::line(&format!("cookies not saved: {e}")),
            }
        }
    }

    fn request(&mut self, reply: Reply, text: &str) {
        let request: Value = serde_json::from_str(text).unwrap_or_default();
        match request["request"].as_str() {
            Some("ping") => {
                log::line("ping answered");
                reply.send("pong", json!({ "version": VERSION }));
            }
            Some("diagnostics") => self.diagnostics(reply, &request),
            // The app goes to the background, where the console may end it without asking.
            Some("pause") => {
                self.save_cookies();
                reply.send("done", json!({}));
            }
            Some(_) => reply.error("unknown_request"),
            None => reply.error("bad_request"),
        }
    }

    fn diagnostics(&mut self, reply: Reply, request: &Value) {
        let Some(which) = request["test"].as_str().and_then(diagnostics::Test::named) else {
            return reply.error("bad_request");
        };
        // One at a time: they measure memory.
        if self.test.as_ref().is_some_and(|t| !t.is_finished()) {
            return reply.error("busy");
        }
        if let Some(ended) = self.test.take() {
            let _ = ended.join();
        }
        self.test = diagnostics::start(which, reply, self.dir.clone(), self.platform, self.host.clone());
    }
}

/// Writes a file so that a crash leaves either the old one or the new one.
pub(crate) fn replace_file(path: &Path, content: &[u8]) -> std::io::Result<()> {
    let mut new = path.as_os_str().to_owned();
    new.push(".new");
    let new = PathBuf::from(new);
    let mut file = std::fs::File::create(&new)?;
    std::io::Write::write_all(&mut file, content)?;
    file.sync_all()?;
    drop(file);
    // The console's rename doesn't replace a file.
    #[cfg(target_os = "horizon")]
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    std::fs::rename(&new, path)
}
