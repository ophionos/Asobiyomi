//! The hidden diagnostics screen's tests: the extensions on the SD card, from opening the APK to a page image, with the
//! time and memory of each step. Their lines are log lines, so they are English and not in the label files.

use crate::limits::{EXTENSION_STACK, MB, PAGE_CACHE};
use crate::network::{stop_with, MakeHost, TestSites, USER_AGENT};
use crate::{log, Platform, Reply};
use asobi_engine::{run_flow, set_host, Extension};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::Instant;

/// How many changes the database test times.
const CHANGES: u32 = 1000;
/// How often the endurance test unscrambles a page.
const PAGES: usize = 200;

#[derive(Clone, Copy)]
pub enum Test {
    /// Every extension, on built-in answers.
    Offline,
    /// Every extension that the user has allowed, on its real site.
    Live,
    /// Many scrambled pages, the hardest case for memory, on built-in answers.
    Endurance,
    /// How long small changes to a database take, with and without the wait until each is safe.
    Database,
    /// Looks at the database that the last run left, then changes it until something stops it: the emulator's kill, a pulled
    /// plug, or leaving the screen.
    Writes,
}

impl Test {
    pub fn named(name: &str) -> Option<Test> {
        Some(match name {
            "offline" => Test::Offline,
            "live" => Test::Live,
            "endurance" => Test::Endurance,
            "database" => Test::Database,
            "writes" => Test::Writes,
            _ => return None,
        })
    }
}

/// Runs a test on its own thread. `None` when there is no memory for one, which the reply then says.
pub fn start(test: Test, reply: Reply, dir: PathBuf, platform: Platform, host: MakeHost, allowed: Option<Vec<String>>)
    -> Option<JoinHandle<()>> {
    // Shared, because a thread that doesn't start takes its reply with it.
    let reply = std::sync::Arc::new(reply);
    let run = Run { reply: reply.clone(), dir, platform, host, allowed };
    match std::thread::Builder::new().name("diagnostics".into()).stack_size(EXTENSION_STACK).spawn(move || run.run(test)) {
        Ok(thread) => Some(thread),
        Err(e) => {
            log::line(&format!("could not start a thread: {e}"));
            reply.error("no_thread");
            None
        }
    }
}

struct Run {
    reply: std::sync::Arc<Reply>,
    dir: PathBuf,
    platform: Platform,
    host: MakeHost,
    /// Files that may use the real network. `None`: all.
    allowed: Option<Vec<String>>,
}

impl Run {
    fn run(self, test: Test) {
        stop_with(Some(self.reply.stop.clone()));
        for folder in ["extensions", "out"] {
            let _ = fs::create_dir_all(self.dir.join(folder));
        }
        let result = match test {
            Test::Offline => self.every_extension(self.extensions(), &|| Box::<TestSites>::default()),
            Test::Live => {
                let (allowed, others): (Vec<_>, Vec<_>) = self.extensions().into_iter().partition(|p| self.allows(p));
                for path in others {
                    self.line(&format!("not allowed yet: {}", path.display()));
                }
                self.every_extension(allowed, &*self.host)
            },
            Test::Endurance => self.endurance(),
            Test::Database => self.database().map_err(|e| e.to_string()),
            Test::Writes => self.writes().map_err(|e| e.to_string()),
        };
        if self.reply.cancelled() {
            return log::line("cancelled");
        }
        if let Err(e) = &result {
            self.line(&format!("FAILED {e}"));
        }
        self.reply.send("done", json!({ "ok": result.is_ok() }));
    }

    fn line(&self, text: &str) {
        log::line(text);
        self.reply.send("line", json!({ "text": text }));
    }

    fn memory(&self) -> usize {
        (self.platform.memory_used)() / MB
    }

    fn extensions(&self) -> Vec<PathBuf> {
        let mut found: Vec<_> = fs::read_dir(self.dir.join("extensions"))
            .map(|d| d.filter_map(|e| e.ok()).map(|e| e.path()).collect())
            .unwrap_or_default();
        found.retain(|p: &PathBuf| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("apk")));
        found.sort();
        found
    }

    fn allows(&self, path: &Path) -> bool {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        self.allowed.as_ref().is_none_or(|a| a.iter().any(|file| *file == name))
    }

    fn every_extension(&self, list: Vec<PathBuf>, host: &dyn Fn() -> Box<dyn asobi_engine::Host>) -> Result<(), String> {
        if list.is_empty() {
            return Err("no extension to test".into());
        }
        let mut passed = 0;
        for path in &list {
            if self.reply.cancelled() {
                return Ok(());
            }
            let name = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            self.line(&format!("== {name}"));
            set_host(host());
            let result = fs::read(path).map_err(|e| e.to_string()).and_then(|apk| {
                run_flow(&apk, "en", USER_AGENT, |s| {
                    self.line(&format!("{:8} {:6} ms  {:4} MB  {}", s.name, s.ms, self.memory(), s.detail));
                })
                .map_err(|e| e.to_string())
            });
            match result {
                Ok(flow) => {
                    passed += 1;
                    let kind = if flow.image.bytes.starts_with(b"\x89PNG") { "png" } else { "jpg" };
                    let _ = fs::write(self.dir.join("out").join(format!("{name}.{kind}")), &flow.image.bytes);
                    self.line("OK");
                }
                Err(e) => self.line(&format!("FAILED {e}")),
            }
        }
        self.line(&format!("{passed} of {} passed", list.len()));
        if passed == list.len() { Ok(()) } else { Err(format!("{} extensions", list.len() - passed)) }
    }

    fn endurance(&self) -> Result<(), String> {
        let path = self
            .extensions()
            .into_iter()
            .find(|p| p.to_string_lossy().contains("shonenjumpplus"))
            .ok_or("this needs the Shonen Jump+ extension")?;
        self.line(&format!("== Endurance: {PAGES} scrambled pages"));
        set_host(Box::<TestSites>::default());
        let text = |e: asobi_engine::Error| e.to_string();
        let apk = fs::read(&path).map_err(|e| e.to_string())?;
        let ext = Extension::open(&apk, USER_AGENT).map_err(text)?;
        let source = ext.sources().map_err(text)?.into_iter().next().ok_or("no source")?;
        let manga = ext.popular(source.id, 1).map_err(text)?.manga.into_iter().next().ok_or("no manga")?;
        let chapter = ext.update(source.id, &manga).map_err(text)?.1.into_iter().next().ok_or("no chapter")?;
        let pages = ext.pages(source.id, &chapter).map_err(text)?;
        // As much as the page cache may hold, so that this is the app at its fullest.
        let cache = vec![1u8; PAGE_CACHE];
        let (started, mut most) = (Instant::now(), 0);
        for (i, page) in pages.iter().cycle().take(PAGES).enumerate() {
            if self.reply.cancelled() {
                return Ok(());
            }
            ext.image(source.id, page).map_err(text)?;
            most = most.max(self.memory());
            if (i + 1) % 20 == 0 {
                let each = started.elapsed().as_millis() / (i as u128 + 1);
                self.line(&format!("{:3} pages  {each} ms each  {} MB now, {most} MB at most", i + 1, self.memory()));
            }
        }
        self.line(&format!("OK, with a page cache of {} MB", cache.len() / MB));
        Ok(())
    }

    fn test_database(&self, name: &str) -> asobi_db::Result<asobi_db::Connection> {
        let db = asobi_db::connect(&self.dir.join("out").join(name).to_string_lossy(), asobi_db::vfs::NAME)?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS log (n INTEGER PRIMARY KEY, text TEXT);
             CREATE TABLE IF NOT EXISTS total (n INTEGER);",
        )?;
        Ok(db)
    }

    fn database(&self) -> asobi_db::Result<()> {
        self.line(&format!("== Database: {CHANGES} small changes"));
        let db = self.test_database("speed.db")?;
        for (safe, what) in [("FULL", "each safe before the next"), ("NORMAL", "without waiting")] {
            db.execute_batch(&format!("PRAGMA synchronous={safe}; DELETE FROM log;"))?;
            let (started, mut longest) = (Instant::now(), 0);
            for n in 0..CHANGES {
                if self.reply.cancelled() {
                    return Ok(());
                }
                let one = Instant::now();
                db.execute("INSERT INTO log VALUES (?1, 'page 12 of 20')", [n])?;
                longest = longest.max(one.elapsed().as_millis());
            }
            let each = started.elapsed().as_micros() as f64 / 1000.0 / f64::from(CHANGES);
            self.line(&format!("{each:6.2} ms each, {longest} ms at most, {what}"));
        }
        self.line("OK");
        Ok(())
    }

    fn writes(&self) -> asobi_db::Result<()> {
        self.line("== Changes until something stops them");
        let mut db = self.test_database("writes.db")?;
        let state: String = db.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        let (log, total): (i64, i64) =
            db.query_row("SELECT (SELECT coalesce(max(n), 0) FROM log), (SELECT coalesce(max(n), 0) FROM total)", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?;
        // tools/check-emulator-run.py reads these two lines.
        if state == "ok" && log == total {
            self.line(&format!("found {total}, undamaged"));
        } else {
            self.line(&format!("FAILED found {total} and {log}: {state}"));
        }
        // Often, so that the kills also hit the moment when changes move into the main file.
        db.pragma_update(None, "wal_autocheckpoint", 16)?;
        for n in total + 1.. {
            if self.reply.cancelled() {
                break;
            }
            let change = db.transaction()?;
            change.execute("INSERT INTO log VALUES (?1, ?2)", (n, "x".repeat(n as usize * 997 % 9000)))?;
            change.execute("DELETE FROM log WHERE n < ?1", [n - 30])?;
            change.execute("DELETE FROM total", [])?;
            change.execute("INSERT INTO total VALUES (?1)", [n])?;
            change.commit()?;
            log::line(&format!("changed {n}"));
            if n % 20 == 0 {
                self.reply.send("line", json!({ "text": format!("changed {n}") }));
            }
        }
        Ok(())
    }
}
