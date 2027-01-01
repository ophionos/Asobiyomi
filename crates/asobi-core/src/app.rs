//! The core's thread. It owns the library, and hands slow work to other threads, so that it can always answer.

use crate::automatic_backups::Automatic;
use crate::automatic_updates::Checks;
use crate::cache::Cache;
use crate::downloads::Downloads;
use crate::kept_lists::KeptList;
use crate::last_run::{LastRun, HEALTHY};
use crate::local_source::Local;
use crate::limits::{covers_and_pages, unpack_memory, LITTLE_MEMORY, ON_CARD, POOL_THREADS};
use crate::network::{call_it, fit_agent, name_service, user_agent, MakeHost, Real, Stop, TestSites, USER_AGENT};
use crate::own_file::OwnFile;
use crate::page_loads::{List, Loads};
use crate::pool::Pool;
use crate::stores::Offer;
use crate::tracking::{Tracking, ACCOUNTS};
use crate::updates::Update;
use crate::workers::Workers;
use crate::benchmark::Own;
use crate::{diagnostics, log, Fail, Platform, Reply, VERSION};
use asobi_db::{Library, Opened};
use asobi_engine::Page;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Instant;

/// Work for the core's thread, such as writing down what another thread found out.
pub(crate) type Then = Box<dyn FnOnce(&mut App) + Send>;

pub(crate) enum Message {
    Request(Reply, String),
    Then(Then),
    /// Some request was. Its pages may make room for others.
    Cancelled,
    Quit,
}

/// A chapter's pages, as the extension gave them.
pub(crate) type Pages = Arc<Vec<Page>>;

pub(crate) struct App {
    pub(crate) dir: PathBuf,
    pub(crate) platform: Platform,
    pub(crate) host: MakeHost,
    pub(crate) workers: Workers,
    pub(crate) pool: Pool,
    pub(crate) back: Back,
    test: Option<JoinHandle<()>>,
    pub(crate) login: Option<crate::login::Running>,
    /// What cookies.json holds.
    cookies: String,
    library: Option<Library>,
    /// How opening the library went, for the interface: `ok`, `put_aside`, `newer` or `failed`.
    library_state: &'static str,
    last_run: LastRun,
    pub(crate) covers: Cache,
    pub(crate) pages_on_card: Cache,
    pub(crate) settings: Value,
    /// Nothing that is read is remembered. Never stored: it ends with the app. For single extensions: incognito.rs.
    pub(crate) incognito: bool,
    /// Installed sources, by id.
    pub(crate) sources: HashMap<i64, crate::extensions::Source>,
    /// What each store offered last.
    pub(crate) offers: Vec<(String, Vec<Offer>)>,
    /// The pages of the chapters opened last, newest at the end.
    pub(crate) lists: Vec<List>,
    pub(crate) loads: Loads,
    pub(crate) downloads: Downloads,
    pub(crate) update: Update,
    pub(crate) checks: Checks,
    pub(crate) tracking: Tracking,
    pub(crate) own: Option<OwnFile>,
    pub(crate) local: Local,
    /// Held a second time while a backup is made or restored.
    pub(crate) backup: Arc<()>,
    pub(crate) automatic: Automatic,
    /// When to look again at what waits: a page to try once more, or the network.
    pub(crate) wake: Option<Instant>,
    /// For events that answer no request.
    news: Sender<String>,
    /// Lists of manga, the last ones used at the end.
    pub(crate) kept_lists: Vec<KeptList>,
    /// The headers each source wants for its covers.
    pub(crate) headers: Arc<Mutex<HashMap<i64, Vec<(String, String)>>>>,
}

/// The way for other threads to have something done on the core's thread.
#[derive(Clone)]
pub(crate) struct Back(Sender<Message>);

impl Back {
    pub fn run(&self, then: impl FnOnce(&mut App) + Send + 'static) {
        // Fails only when the core is closing.
        let _ = self.0.send(Message::Then(Box::new(then)));
    }
}

pub(crate) fn run(inbox: Receiver<Message>, to_self: Sender<Message>, news: Sender<String>, dir: &Path, platform: Platform) {
    let mut app = App::new(dir, platform, Back(to_self), news);
    // Once: after a while without a crash.
    let mut healthy = Some(Instant::now() + HEALTHY);
    loop {
        let at = [healthy, app.wake].into_iter().flatten().fold(app.automatic.look.min(app.checks.look), Instant::min);
        let message = match inbox.recv_timeout(at.saturating_duration_since(Instant::now())) {
            Ok(message) => message,
            Err(RecvTimeoutError::Timeout) => {
                let now = Instant::now();
                if healthy.is_some_and(|at| at <= now) {
                    app.last_run.healthy();
                    if let Some(own) = &app.own {
                        own.healthy();
                    }
                    healthy = None;
                }
                if app.wake.is_some_and(|at| at <= now) {
                    app.wake = None;
                    app.download_on();
                    app.send_tracks();
                }
                if app.automatic.look <= now {
                    app.look_for_automatic_backup();
                }
                if app.checks.look <= now {
                    app.look_for_automatic_update();
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => break,
        };
        match message {
            Message::Request(reply, text) => app.request(reply, &text),
            Message::Then(then) => then(&mut app),
            Message::Cancelled => app.load_pages(),
            Message::Quit => break,
        }
    }
    app.end_login();
    app.loads.stop();
    app.downloads.unknown.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    app.update.stop();
    app.tracking.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    app.close_door();
    app.automatic.stop();
    app.workers.close();
    app.loads.pool.close();
    app.pool.close();
    app.local.end();
    // What those had to say before they ended, such as a finished installation.
    for message in inbox.try_iter() {
        if let Message::Then(then) = message {
            then(&mut app);
        }
    }
    if let Some(test) = app.test.take() {
        let _ = test.join();
    }
    app.save_cookies();
    app.last_run.ended();
    if let Some(own) = &app.own {
        own.replace();
    }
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

/// Bytes that covers and pages may take on the card.
fn room_on_card(settings: &Value) -> u64 {
    settings["values"]["card_megabytes"].as_u64().filter(|m| *m >= 100).map_or(ON_CARD, |m| m.saturating_mul(1 << 20))
}

impl App {
    fn new(dir: &Path, platform: Platform, back: Back, news: Sender<String>) -> App {
        log::leave_names_out(false);
        // First: it may clear what is stored.
        let last_run = LastRun::read(dir);
        for file in ["cookies.json", "settings.json", "stores.json", ACCOUNTS] {
            finish_replacing(&dir.join(file));
        }
        set_up_network(dir, platform.online);
        let cookies = std::fs::read_to_string(dir.join("cookies.json")).unwrap_or_default();
        asobi_engine::load_cookies(&cookies);
        // For tests of the whole app: invented answers instead of the network.
        let test_sites = dir.join("test-sites");
        let host: MakeHost = if test_sites.exists() {
            Arc::new(move || Box::new(TestSites { store: test_sites.clone() }))
        } else {
            Arc::new(|| Box::<Real>::default())
        };
        let (library, library_state) = open_library(&dir.join("library.db"));
        let cache = dir.join("cache");
        let settings = Some(read_json(&dir.join("settings.json"))).filter(Value::is_object).unwrap_or_default();
        asobi_archive::limit_memory(unpack_memory((platform.memory_total)()));
        let (covers, pages) = covers_and_pages(room_on_card(&settings));
        let local = Local::new(dir, &host);
        let mut app = App {
            dir: dir.into(),
            platform,
            workers: Workers::new(host.clone(), (platform.memory_total)()),
            pool: Pool::new(&host, POOL_THREADS),
            loads: Loads::new(&host, (platform.memory_total)()),
            back,
            host,
            test: None,
            login: None,
            cookies,
            library,
            library_state,
            last_run,
            covers: Cache::new(&cache.join("covers"), covers),
            pages_on_card: Cache::new(&cache.join("pages"), pages),
            settings,
            incognito: false,
            sources: HashMap::new(),
            offers: Vec::new(),
            lists: Vec::new(),
            kept_lists: Vec::new(),
            downloads: Downloads::new(dir),
            update: Update::default(),
            checks: Checks::new(dir),
            tracking: Tracking::new(dir),
            own: OwnFile::of((platform.own_file)(), dir),
            local,
            backup: Arc::default(),
            automatic: Automatic::new(dir),
            wake: None,
            news,
            headers: Arc::default(),
        };
        if library_state == "put_aside" {
            app.never_delete_older_backups();
        }
        app.start_incognito();
        app.use_network_settings();
        app.load_extensions();
        app.start_downloads();
        app.send_tracks();
        app
    }

    /// An event that answers no request.
    pub(crate) fn tell(&self, event: &str, mut facts: Value) {
        facts["id"] = 0.into();
        facts["event"] = event.into();
        let _ = self.news.send(facts.to_string());
    }

    /// Whether there is an internet connection, as far as the system says.
    pub(crate) fn online(&self) -> bool {
        let sites = self.dir.join("test-sites");
        if sites.exists() { !sites.join("offline").exists() } else { self.platform.online.is_none_or(|online| online()) }
    }

    /// Bytes that are free on the card, if the system says so.
    pub(crate) fn free_space(&self) -> Option<u64> {
        let test = std::fs::read_to_string(self.dir.join("test-sites/free")).ok().and_then(|t| t.trim().parse().ok());
        test.or_else(self.platform.free_space)
    }

    /// A setting's number, or what counts without one.
    pub(crate) fn setting(&self, name: &str, otherwise: i64) -> i64 {
        self.settings["values"][name].as_i64().unwrap_or(otherwise)
    }

    pub(crate) fn is_on(&self, name: &str) -> bool {
        self.settings["values"][name] == true
    }

    /// Runs something on the library. A failure is written to the log; the interface hears that storage failed.
    pub(crate) fn library<T>(&mut self, what: impl FnOnce(&mut Library) -> asobi_db::Result<T>) -> Result<T, Fail> {
        let library = self.library.as_mut().ok_or_else(|| Fail::new("no_library"))?;
        what(library).map_err(|e| {
            log::line(&format!("FAILED library: {e}"));
            Fail::new("storage")
        })
    }

    /// Fetches one address on a thread of the pool.
    pub(crate) fn fetch_with(
        &self,
        stop: Stop,
        work: impl FnOnce(&mut dyn FnMut(&str) -> Result<Vec<u8>, Fail>) + Send + 'static,
    ) {
        self.pool.run(stop, move |host| {
            work(&mut |address| crate::network::get(host, address, Vec::new()));
        });
    }

    pub(crate) fn save_cookies(&mut self) {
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
                reply.send("pong", json!({ "version": VERSION, "library": self.library_state, "last_run": self.last_run.state,
                    "little_memory": (1..LITTLE_MEMORY).contains(&(self.platform.memory_total)()) }));
            }
            Some("diagnostics") => self.diagnostics(reply, &request),
            Some("report") => self.report(reply, &request),
            // The app goes to the background, where the console may end it without asking.
            Some("pause") => {
                self.save_cookies();
                reply.send("done", json!({}));
            }
            Some("settings") => reply.send("settings", json!({ "settings": self.settings["values"] })),
            Some("reset_settings") => {
                // What else is in the file stays: which backups are ours.
                self.settings["values"] = Value::Null;
                self.set(reply, &json!({}));
            }
            Some("user_agent") => self.user_agent(reply, &request),
            Some("set") => self.set(reply, &request["values"]),
            Some("incognito") => self.incognito_request(reply, &request),
            Some("space") => {
                let (covers, pages) = (self.covers.clone(), self.pages_on_card.clone());
                let room = covers_and_pages(room_on_card(&self.settings));
                self.pool.run(reply.stop.clone(), move |_| {
                    // A limit that was set a moment ago may not have been reached yet.
                    covers.set_limit(room.0);
                    pages.set_limit(room.1);
                    reply.send("space", json!({ "covers": covers.used(), "pages": pages.used() }));
                });
            }
            Some("clear_cache") => {
                self.kept_lists.clear();
                let (covers, pages) = (self.covers.clone(), self.pages_on_card.clone());
                self.pool.run(reply.stop.clone(), move |_| {
                    covers.clear();
                    pages.clear();
                    reply.send("done", json!({}));
                });
            }
            Some(name) => {
                let left = (self.extension_request(name, reply, &request))
                    .and_then(|reply| self.login_request(name, reply, &request))
                    .and_then(|reply| self.web_request(name, reply, &request))
                    .and_then(|reply| self.chromium_request(name, reply, &request))
                    .and_then(|reply| self.reading_request(name, reply, &request))
                    .and_then(|reply| self.moving_request(name, reply, &request))
                    .and_then(|reply| self.matching_request(name, reply, &request))
                    .and_then(|reply| self.category_request(name, reply, &request))
                    .and_then(|reply| self.sorting_request(name, reply, &request))
                    .and_then(|reply| self.backup_request(name, reply, &request))
                    .and_then(|reply| self.automatic_backup_request(name, reply))
                    .and_then(|reply| self.download_request(name, reply, &request))
                    .and_then(|reply| self.update_request(name, reply, &request))
                    .and_then(|reply| self.tracking_request(name, reply, &request))
                    .and_then(|reply| self.expected_request(name, reply))
                    .and_then(|reply| self.statistics_request(name, reply))
                    .and_then(|reply| self.pictures_request(name, reply, &request))
                    .and_then(|reply| self.own_file_request(name, reply));
                if let Some(reply) = left {
                    reply.error("unknown_request");
                }
            }
            None => reply.error("bad_request"),
        }
    }

    /// The interface's settings. The core keeps them; it reads only some of them.
    pub(crate) fn set(&mut self, reply: Reply, values: &Value) {
        let Some(values) = values.as_object() else { return reply.error("bad_request") };
        let room = room_on_card(&self.settings);
        self.start_settings();
        for (key, value) in values {
            self.settings["values"][key] = value.clone();
        }
        // After a reset as well.
        let now = room_on_card(&self.settings);
        if now != room || values.is_empty() {
            let (covers, pages) = (self.covers.clone(), self.pages_on_card.clone());
            self.pool.run(Stop::default(), move |_| {
                let room = covers_and_pages(now);
                covers.set_limit(room.0);
                pages.set_limit(room.1);
            });
        }
        self.use_network_settings();
        self.download_on();
        reply.end("done", self.save_settings().map(|()| json!({})));
    }

    fn start_settings(&mut self) {
        if !self.settings["values"].is_object() {
            self.settings["version"] = 1.into();
            self.settings["values"] = json!({});
        }
    }

    /// `dns`: the number of a service (network.rs), 0 for none. `user_agent`: a text, if it isn't ours.
    fn use_network_settings(&self) {
        let service = name_service(self.setting("dns", 0));
        let now = service.as_ref().map(|(_, names)| names.clone());
        if asobi_net::names().as_deref() != now.as_ref() {
            log::line(&format!("names of sites: {}", service.map_or("the system", |(name, _)| name)));
            asobi_net::look_up_names(now);
        }
        if call_it(self.settings["values"]["user_agent"].as_str().and_then(fit_agent)) {
            self.workers.open_anew();
        }
    }

    /// Tells what the app calls itself, after changing it if asked to.
    fn user_agent(&mut self, reply: Reply, r: &Value) {
        let mut saved = Ok(());
        if r["reset"] == true || !r["text"].is_null() {
            let chosen = match r["text"].as_str().and_then(fit_agent) {
                _ if r["reset"] == true => Value::Null,
                Some(text) if text == USER_AGENT => Value::Null,
                Some(text) => text.into(),
                None => return reply.error("bad_user_agent"),
            };
            self.start_settings();
            self.settings["values"]["user_agent"] = chosen;
            self.use_network_settings();
            saved = self.save_settings();
        }
        reply.end("user_agent", saved.map(|()| json!({ "text": user_agent(), "own": user_agent() != USER_AGENT })));
    }

    pub(crate) fn save_settings(&self) -> Result<(), Fail> {
        replace_file(&self.dir.join("settings.json"), self.settings.to_string().as_bytes()).map_err(|e| {
            log::line(&format!("settings not saved: {e}"));
            Fail::new("storage")
        })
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
        // `every`: also the files that the user hasn't allowed. For tests that are started by a file on the card.
        let allowed = (request["every"] != true)
            .then(|| self.library(|l| l.extensions()).unwrap_or_default().into_iter().map(|e| e.file).collect());
        let own = if matches!(which, diagnostics::Test::Measure) { self.own(request) } else { Own::default() };
        self.test = diagnostics::start(which, reply, self.dir.clone(), self.platform, self.host.clone(), allowed, own);
    }
}

fn open_library(path: &Path) -> (Option<Library>, &'static str) {
    match Library::open(path) {
        Ok((library, Opened::Normally)) => (Some(library), "ok"),
        Ok((library, Opened::PutAside(aside))) => {
            log::line(&format!("FAILED the library was damaged. It is {} now, and a new one was made", aside.display()));
            (Some(library), "put_aside")
        }
        Err(e) => {
            log::line(&format!("FAILED the library doesn't open: {e}"));
            (None, if e.to_string().contains("newer app") { "newer" } else { "failed" })
        }
    }
}

pub(crate) fn read_json(path: &Path) -> Value {
    std::fs::read(path).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default()
}

fn beside(path: &Path) -> PathBuf {
    let mut new = path.as_os_str().to_owned();
    new.push(".new");
    new.into()
}

/// Puts a new file in its place if the app ended after the old one was gone. The new one was complete then. Without an old one
/// before it may not be, so ask only for files whose content is checked when they are read.
pub(crate) fn finish_replacing(path: &Path) {
    let new = beside(path);
    if !path.exists() && new.exists() {
        log::line(&format!("{} was being replaced when the app ended: {:?}", path.display(), std::fs::rename(&new, path)));
    }
}

/// Writes a file so that a crash leaves either the old one or the new one, the new one perhaps for [`finish_replacing`].
pub(crate) fn replace_file(path: &Path, content: &[u8]) -> std::io::Result<()> {
    let new = beside(path);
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
