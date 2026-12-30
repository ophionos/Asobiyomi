//! The hidden diagnostics screen's tests: the extensions on the SD card, from opening the APK to a page image, with the
//! time and memory of each step. Their lines are log lines, so they are English and not in the label files.

use crate::{log, Platform, Reply};
use asobi_engine::{run_flow, set_host, set_memory_guard, Extension, Host, HttpRequest, HttpResponse};
use serde_json::json;
use std::fs;
use std::path::PathBuf;
use std::thread::JoinHandle;
use std::time::Instant;

const USER_AGENT: &str =
    "Mozilla/5.0 (Linux; Android 14; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Mobile Safari/537.36";
const MB: usize = 1 << 20;
/// dexvm cleans up between operations once the app uses more than this.
const MEMORY_GUARD: usize = 64 * MB;
/// dexvm calls itself deeply.
const STACK: usize = 16 * MB;
/// How often the endurance test unscrambles a page.
const PAGES: usize = 200;

#[derive(Clone, Copy)]
pub enum Test {
    /// Every extension, on built-in answers.
    Offline,
    /// Every extension, on its real site.
    Live,
    /// Many scrambled pages, the hardest case for memory, on built-in answers.
    Endurance,
}

impl Test {
    pub fn named(name: &str) -> Option<Test> {
        Some(match name {
            "offline" => Test::Offline,
            "live" => Test::Live,
            "endurance" => Test::Endurance,
            _ => return None,
        })
    }
}

/// Runs a test on its own thread. `None` when there is no memory for one, which the reply then says.
pub fn start(test: Test, reply: Reply, dir: PathBuf, platform: Platform) -> Option<JoinHandle<()>> {
    // Shared, because a thread that doesn't start takes its reply with it.
    let reply = std::sync::Arc::new(reply);
    let run = Run { reply: reply.clone(), dir, platform };
    match std::thread::Builder::new().name("diagnostics".into()).stack_size(STACK).spawn(move || run.run(test)) {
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
}

impl Run {
    fn run(self, test: Test) {
        set_memory_guard(self.platform.memory_used, MEMORY_GUARD);
        for folder in ["extensions", "out"] {
            let _ = fs::create_dir_all(self.dir.join(folder));
        }
        let result = match test {
            Test::Offline => self.every_extension(|| Box::new(Offline)),
            Test::Live => match self.platform.network {
                Some(network) => self.every_extension(network),
                None => Err("no network in this build".into()),
            },
            Test::Endurance => self.endurance(),
        };
        if self.reply.cancelled() {
            self.line("cancelled");
            return self.reply.error("cancelled");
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

    fn every_extension(&self, host: impl Fn() -> Box<dyn Host>) -> Result<(), String> {
        let list = self.extensions();
        if list.is_empty() {
            return Err("no .apk files in the extensions folder".into());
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
        set_host(Box::new(Offline));
        let text = |e: asobi_engine::Error| e.to_string();
        let apk = fs::read(&path).map_err(|e| e.to_string())?;
        let ext = Extension::open(&apk, USER_AGENT).map_err(text)?;
        let source = ext.sources().map_err(text)?.into_iter().next().ok_or("no source")?;
        let manga = ext.popular(&source, 1).map_err(text)?.manga.into_iter().next().ok_or("no manga")?;
        let chapter = ext.update(&source, &manga).map_err(text)?.1.into_iter().next().ok_or("no chapter")?;
        let pages = ext.pages(&source, &chapter).map_err(text)?;
        let (started, mut most) = (Instant::now(), 0);
        for (i, page) in pages.iter().cycle().take(PAGES).enumerate() {
            if self.reply.cancelled() {
                return Ok(());
            }
            ext.image(&source, page).map_err(text)?;
            most = most.max(self.memory());
            if (i + 1) % 20 == 0 {
                let each = started.elapsed().as_millis() / (i as u128 + 1);
                self.line(&format!("{:3} pages  {each} ms each  {} MB now, {most} MB at most", i + 1, self.memory()));
            }
        }
        self.line("OK");
        Ok(())
    }
}

/// Answers from asobi-testsites, so that no site is contacted.
struct Offline;
impl Host for Offline {
    fn http(&mut self, r: &HttpRequest) -> Result<HttpResponse, String> {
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
