//! The core as the interface sees it: an app in its own folder, with invented sites.
#![allow(dead_code)]

use asobi_core::{Core, Platform};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub struct App {
    pub core: Core,
    pub dir: PathBuf,
}

/// The invented store, made once. tools/test-core.sh has made one for all test files.
pub fn store() -> &'static Path {
    static STORE: OnceLock<PathBuf> = OnceLock::new();
    STORE.get_or_init(|| {
        if let Some(made) = std::env::var_os("ASOBI_TEST_STORE") {
            return made.into();
        }
        let to = std::env::temp_dir().join(format!("asobi-store-{}", std::process::id()));
        let from = format!("{}/../../fixtures", env!("CARGO_MANIFEST_DIR"));
        let status = std::process::Command::new(env!("CARGO"))
            .args(["run", "--release", "-q", "-p", "asobi-core", "--example", "make-test-store", "--", &from])
            .arg(&to)
            .status();
        assert!(status.unwrap().success(), "run tools/fetch-fixtures.sh first");
        to
    })
}

pub fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for f in std::fs::read_dir(from).unwrap().map(|f| f.unwrap().path()) {
        let target = to.join(f.file_name().unwrap());
        if f.is_dir() { copy(&f, &target) } else { std::fs::copy(&f, &target).map(drop).unwrap() }
    }
}

pub const ADDRESS: &str = "https://store.example/index.min.json";

impl App {
    pub fn new(name: &str) -> App {
        let dir = std::env::temp_dir().join(format!("asobi-reading-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        copy(store(), &dir.join("test-sites"));
        App { core: Core::start(&dir, Platform::default()).unwrap(), dir }
    }

    pub fn restart(self) -> App {
        self.restart_after(|_| ())
    }

    /// With something done while the app doesn't run.
    pub fn restart_after(self, change: impl FnOnce(&Path)) -> App {
        let App { core, dir } = self;
        drop(core);
        change(&dir);
        App { core: Core::start(&dir, Platform::default()).unwrap(), dir }
    }

    /// The last event of a request.
    pub fn wait(&self, id: u64) -> Value {
        let started = Instant::now();
        loop {
            while let Some(e) = self.core.next_event() {
                let e: Value = serde_json::from_str(&e).unwrap();
                if e["id"] == id {
                    return e;
                }
            }
            assert!(started.elapsed() < Duration::from_secs(60), "no event came");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    pub fn ask(&self, name: &str, mut facts: Value) -> Value {
        facts["request"] = name.into();
        self.wait(self.core.request(&facts.to_string()))
    }

    pub fn ok(&self, name: &str, facts: Value) -> Value {
        let e = self.ask(name, facts);
        assert_ne!(e["event"], "error", "{name}: {e}");
        e
    }

    pub fn error(&self, name: &str, facts: Value) -> String {
        let e = self.ask(name, facts);
        assert_eq!(e["event"], "error", "{name}: {e}");
        e["error"].as_str().unwrap().to_string()
    }

    pub fn image(&self, facts: Value) -> Vec<u8> {
        let e = self.ok("image", facts);
        let bytes = self.core.take_bytes(e["id"].as_u64().unwrap()).unwrap();
        assert_eq!(e["bytes"], bytes.len());
        bytes
    }

    pub fn install(&self, package: &str) -> Value {
        self.ask("install", json!({ "package": package, "store": "https://store.example/repo.json" }))
    }

    /// The sources, without the one for the reader's own files, which is always there.
    pub fn from_extensions(&self) -> Vec<Value> {
        let mut all = self.ok("sources", json!({}))["sources"].as_array().unwrap().clone();
        all.retain(|s| s["local"] != true);
        all
    }

    pub fn state(&self, name: &str) -> String {
        let list = self.ok("extensions", json!({}));
        let list = list["extensions"].as_array().unwrap();
        list.iter().find(|e| e["package"] == name || e["file"] == name).map_or("missing", |e| e["state"].as_str().unwrap()).into()
    }

    pub fn change_list(&self, change: impl FnOnce(&mut Value)) {
        let file = self.dir.join("test-sites/index.min.json");
        let mut list: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        change(&mut list);
        std::fs::write(&file, list.to_string()).unwrap();
        self.ok("extensions", json!({ "refresh": true }));
    }
}

pub const DEX: &str = "eu.kanade.tachiyomi.extension.all.mangadex";
pub const PILL: &str = "eu.kanade.tachiyomi.extension.en.mangapill";
pub const SUSHI: &str = "eu.kanade.tachiyomi.extension.en.mangasushi";
pub const JUMP: &str = "eu.kanade.tachiyomi.extension.ja.shonenjumpplus";

pub fn opened(name: &str, package: &str) -> (App, Value) {
    let app = App::new(name);
    app.ok("add_store", json!({ "url": ADDRESS }));
    assert_eq!(app.install(package)["event"], "done");
    let sources = app.ok("sources", json!({}))["sources"].clone();
    let source = sources.as_array().unwrap().iter().find(|s| s["language"] == "en" || package == JUMP).unwrap()["id"].clone();
    let manga = app.ok("browse", json!({ "source": source, "list": "popular" }))["manga"][0]["id"].clone();
    let chapter = app.ok("manga", json!({ "id": manga, "refresh": true }))["next"]["id"].clone();
    app.ok("pages", json!({ "chapter": chapter }));
    (app, chapter)
}

impl App {
    pub fn slow(&self, milliseconds: u32) {
        std::fs::write(self.dir.join("test-sites/slow"), milliseconds.to_string()).unwrap();
    }

    pub fn page(&self, chapter: &Value, index: usize) -> u64 {
        self.core.request(&json!({ "request": "image", "kind": "page", "chapter": chapter, "index": index }).to_string())
    }

    /// The last events of these requests, in the order they came.
    pub fn all(&self, mut asked: Vec<u64>) -> Vec<Value> {
        let (started, mut came) = (Instant::now(), Vec::new());
        while !asked.is_empty() {
            assert!(started.elapsed() < Duration::from_secs(60), "no event came for {asked:?}");
            while let Some(e) = self.core.next_event() {
                let e: Value = serde_json::from_str(&e).unwrap();
                if let Some(at) = asked.iter().position(|id| e["id"] == *id) {
                    asked.remove(at);
                    came.push(e);
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        came
    }

    pub fn asked(&self) -> Vec<String> {
        let file = self.dir.join("test-sites/asked");
        let asked = std::fs::read_to_string(&file).unwrap_or_default();
        std::fs::write(&file, "").unwrap();
        asked.lines().map(String::from).collect()
    }
}
