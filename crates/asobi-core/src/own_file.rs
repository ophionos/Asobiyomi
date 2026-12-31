//! The app's own file: replacing it by a newer release (docs/decisions/2026-12-31-the-app-replaces-itself.md).
//!
//! | Request | Events |
//! |---|---|
//! | `look_for_app` | `app`: `version`, this one; `new`: null, or `version`, `notes`, `size` of the newer one; `ready`: a version that waits for the app to close |
//! | `fetch_app`: what was found | `part` with `done`, `total` bytes; then `ready` with `version`, `file` |
//!
//! Errors of their own: `unusable_release`, `damaged_download`, `no_space` (`detail`: the bytes it needs), and `no_own_file`: the app can't tell where it is.
//!
//! While the app runs, its pictures and texts are read from its file, so the file can't be replaced then. It happens in this order, and
//! after each step the Homebrew Menu shows at least one whole version:
//!
//! 1. The checked release is written to `asobiyomi.nro.part`, which gets the name `asobiyomi.nro.new` when it is complete.
//! 2. The app closes. Its file becomes `asobiyomi-before-update.nro`.
//! 3. The new one becomes `asobiyomi.nro`. If the app ended before this, the next start of the old one does it.
//! 4. When the new one has run for a while without a crash, it removes the old one.

use crate::app::App;
use crate::app_update::{self, Release};
use crate::{log, network, Fail, Reply, VERSION};
use serde_json::{json, Value};
use std::io::{Result, Write};
use std::path::{Path, PathBuf};

/// Added to the name of the version before.
const BEFORE: &str = "-before-update";
/// A release's file is packed. Unpacked it has about twice the size, and the card needs some room for itself.
const UNPACKED: u64 = 3;

pub(crate) struct OwnFile {
    app: PathBuf,
    new: PathBuf,
    part: PathBuf,
    before: PathBuf,
    /// This is the version before, which the user started because something went wrong.
    is_before: bool,
    /// Tests want time between the steps, to end the app there.
    slow: PathBuf,
    found: Option<Release>,
    /// The version that waits.
    ready: Option<String>,
}

impl OwnFile {
    /// `running` is None on a PC and in an emulator, which tells an app nothing about its file. A test says it in the file `own-file`.
    pub fn of(running: Option<PathBuf>, dir: &Path) -> Option<OwnFile> {
        let test = || std::fs::read_to_string(dir.join("test-sites/own-file")).ok().map(|name| {
            let here = dir.join("test-sites").join(name.trim());
            if here.exists() { here } else { name.trim().into() }
        });
        let running = running.or_else(test);
        let own = running.as_deref().and_then(|running| OwnFile::find(running, dir));
        if let (None, Some(running)) = (&own, running) {
            log::line(&format!("the app doesn't find its own file: {running:?}"));
        }
        own
    }

    /// `running` is what was started. Finishes a replacement that was cut short, or removes what one left.
    pub fn find(running: &Path, dir: &Path) -> Option<OwnFile> {
        let named = running.file_name()?.to_str()?.strip_suffix(".nro")?;
        if !running.is_file() {
            return None;
        }
        let name = named.strip_suffix(BEFORE).unwrap_or(named);
        let beside = |end: &str| running.with_file_name(format!("{name}{end}"));
        let own = OwnFile {
            app: beside(".nro"),
            new: beside(".nro.new"),
            part: beside(".nro.part"),
            before: beside(&format!("{BEFORE}.nro")),
            is_before: name != named,
            slow: dir.join("test-sites/slow-replacing"),
            found: None,
            ready: None,
        };
        let _ = std::fs::remove_file(&own.part);
        if own.new.exists() {
            // Only a complete file has this name.
            let done = if own.app.exists() { std::fs::remove_file(&own.new) } else { std::fs::rename(&own.new, &own.app) };
            log::line(&format!("an update of the app was cut short: {done:?}"));
        }
        Some(own)
    }

    /// When the app closes, and has let go of its file.
    pub fn replace(&self) {
        if self.ready.is_some() {
            let result = self.steps(|| {
                if self.slow.exists() {
                    std::thread::sleep(std::time::Duration::from_secs(4));
                }
                Ok(())
            });
            log::line(&match result {
                Ok(()) => "the app's file was replaced".to_string(),
                Err(e) => format!("FAILED the app's file was not replaced: {e}"),
            });
        }
    }

    /// `between` runs before each step.
    fn steps(&self, between: impl Fn() -> Result<()>) -> Result<()> {
        between()?;
        // The console's rename doesn't replace a file.
        if self.is_before {
            if self.app.exists() {
                std::fs::remove_file(&self.app)?;
            }
        } else {
            if self.before.exists() {
                std::fs::remove_file(&self.before)?;
            }
            between()?;
            std::fs::rename(&self.app, &self.before)?;
        }
        between()?;
        std::fs::rename(&self.new, &self.app).inspect_err(|_| {
            if !self.is_before {
                let _ = std::fs::rename(&self.before, &self.app);
            }
        })
    }

    /// This version works, so the one before isn't needed any more.
    pub fn healthy(&self) {
        if !self.is_before && self.before.exists() {
            log::line(&format!("the version before the update was removed: {:?}", std::fs::remove_file(&self.before)));
        }
    }
}

/// Until it is complete, so that nobody takes a part for the whole.
fn write(part: &Path, app: &[u8]) -> std::result::Result<(), Fail> {
    let written = std::fs::File::create(part).and_then(|mut file| {
        file.write_all(app)?;
        file.sync_all()
    });
    written.map_err(|e| {
        let _ = std::fs::remove_file(part);
        log::line(&format!("FAILED the new version of the app could not be written: {e}"));
        Fail::new("storage")
    })
}

fn enough(free: Option<u64>, needed: u64) -> std::result::Result<(), Fail> {
    match free {
        Some(free) if free < needed => Err(Fail { code: "no_space".into(), detail: needed.to_string() }),
        _ => Ok(()),
    }
}

impl App {
    pub(crate) fn own_file_request(&mut self, name: &str, reply: Reply) -> Option<Reply> {
        let ready = self.own.as_ref().and_then(|own| own.ready.clone());
        match name {
            "look_for_app" if ready.is_some() => reply.send("app", json!({ "version": VERSION, "new": null, "ready": ready })),
            "look_for_app" => {
                let back = self.back.clone();
                self.fetch_with(reply.stop.clone(), move |fetch| match app_update::find(VERSION, fetch) {
                    Ok(found) => back.run(move |app| {
                        let new = found.as_ref().map_or(Value::Null, |r| json!({ "version": r.version, "notes": r.notes, "size": r.size }));
                        log::line(&format!("the newest version of the app: {}", new["version"].as_str().unwrap_or("this one")));
                        if let Some(own) = &mut app.own {
                            own.found = found;
                        }
                        reply.send("app", json!({ "version": VERSION, "new": new, "ready": null }));
                    }),
                    Err(fail) => reply.fail(&fail),
                });
            }
            "fetch_app" => {
                let Some(own) = &self.own else {
                    reply.error("no_own_file");
                    return None;
                };
                let Some(release) = own.found.clone().filter(|_| ready.is_none()) else {
                    reply.error("not_found");
                    return None;
                };
                if let Err(fail) = enough(self.free_space(), release.size.saturating_mul(UNPACKED)) {
                    reply.fail(&fail);
                    return None;
                }
                self.fetch_own(own, reply, release);
            }
            _ => return Some(reply),
        }
        None
    }

    fn fetch_own(&self, own: &OwnFile, reply: Reply, release: Release) {
        let back = self.back.clone();
        let reply = std::sync::Arc::new(reply);
        let part = own.part.clone();
        self.pool.run(reply.stop.clone(), move |host| {
            let (to, total) = (reply.clone(), release.size);
            let told = std::cell::Cell::new(0);
            let tell = move |bytes: usize| {
                let bytes = bytes as u64;
                // Not the small file with the checksums, and not each time.
                if bytes < told.get() || bytes - told.get() > total / 100 {
                    told.set(bytes);
                    to.send("part", json!({ "done": bytes.min(total), "total": total }));
                }
            };
            let fetched = network::telling(tell, || app_update::fetch(&release, &mut |a| network::get(host, a, Vec::new())));
            match fetched.and_then(|file| write(&part, &file)) {
                Ok(()) => back.run(move |app| app.keep_own(&reply, release.version)),
                Err(fail) => {
                    log::line(&format!("the new version of the app was not taken: {}", fail.code));
                    reply.fail(&fail);
                }
            }
        });
    }

    fn keep_own(&mut self, reply: &Reply, version: String) {
        let Some(own) = &mut self.own else { return };
        if reply.cancelled() {
            let _ = std::fs::remove_file(&own.part);
            return;
        }
        if let Err(e) = std::fs::rename(&own.part, &own.new) {
            log::line(&format!("FAILED the new version of the app has no name: {e}"));
            return reply.error("storage");
        }
        log::line(&format!("version {version} of the app is ready"));
        reply.send("ready", json!({ "version": version, "file": own.app }));
        own.ready = Some(version);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("asobi-own-file-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Name and content of each file, by name.
    fn there(dir: &Path) -> Vec<(String, String)> {
        let files = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path());
        let mut all: Vec<_> =
            files.map(|f| (f.file_name().unwrap().to_string_lossy().into(), std::fs::read_to_string(&f).unwrap())).collect();
        all.sort();
        all
    }

    fn is(dir: &Path, files: &[(&str, &str)]) -> bool {
        there(dir).iter().map(|(n, c)| (n.as_str(), c.as_str())).eq(files.iter().copied())
    }

    /// Ends the replacement before step `cut`. True when it came to its end.
    fn replace(own: &OwnFile, cut: usize) -> bool {
        std::fs::write(&own.new, "new").unwrap();
        let step = Cell::new(0);
        let done = own.steps(|| {
            step.set(step.get() + 1);
            if step.get() > cut { Err(std::io::ErrorKind::Interrupted.into()) } else { Ok(()) }
        });
        done.is_ok()
    }

    #[test]
    fn cut_short_at_each_step() {
        // The names are the user's: another folder and another name work too.
        for start in ["my app.nro", "my app-before-update.nro"] {
            for cut in 0.. {
                let dir = folder("cut");
                std::fs::write(dir.join("my app.nro"), if start == "my app.nro" { "old" } else { "broken" }).unwrap();
                std::fs::write(dir.join("my app-before-update.nro"), if start == "my app.nro" { "older" } else { "old" }).unwrap();
                let done = replace(&OwnFile::find(&dir.join(start), &dir).unwrap(), cut);
                // What the Homebrew Menu shows: something whole that works, also when the last one was broken.
                let shown: Vec<_> = there(&dir).into_iter().filter(|f| f.0.ends_with(".nro")).collect();
                let works = shown.iter().find(|f| f.1 == "old" || f.1 == "new").expect("a version that works").0.clone();
                OwnFile::find(&dir.join(&works), &dir).unwrap();
                let after = there(&dir);
                assert!(after.iter().all(|f| f.0.ends_with(".nro")), "nothing is left over: {after:?}");
                assert!(after.iter().any(|f| f.1 == "old" || f.1 == "new"), "{after:?}");
                if done {
                    assert!(is(&dir, &[("my app-before-update.nro", "old"), ("my app.nro", "new")]), "{after:?}");
                    OwnFile::find(&dir.join("my app.nro"), &dir).unwrap().healthy();
                    assert!(is(&dir, &[("my app.nro", "new")]));
                    let _ = std::fs::remove_dir_all(&dir);
                    break;
                }
                let _ = std::fs::remove_dir_all(&dir);
            }
        }
    }

    #[test]
    fn a_start_finishes_or_clears_up() {
        let dir = folder("start");
        let file = |name: &str, content: &str| std::fs::write(dir.join(name), content).unwrap();
        file("a-before-update.nro", "old");
        file("a.nro.new", "new");
        file("a.nro.part", "ne");
        let own = OwnFile::find(&dir.join("a-before-update.nro"), &dir).unwrap();
        assert!(is(&dir, &[("a-before-update.nro", "old"), ("a.nro", "new")]), "the last step was missing");
        own.healthy();
        assert!(dir.join("a-before-update.nro").exists(), "it is the one that runs");
        // Fetched, but the console was switched off before the app closed.
        file("a.nro.new", "newer");
        OwnFile::find(&dir.join("a.nro"), &dir).unwrap();
        assert!(is(&dir, &[("a-before-update.nro", "old"), ("a.nro", "new")]));
        for other in ["gone.nro", "a.nro.new", "", "a"] {
            assert!(OwnFile::find(&dir.join(other), &dir).is_none(), "{other}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_new_file_that_does_not_move_brings_the_old_one_back() {
        let dir = folder("back");
        std::fs::write(dir.join("a.nro"), "old").unwrap();
        let own = OwnFile::find(&dir.join("a.nro"), &dir).unwrap();
        assert!(own.steps(|| Ok(())).is_err());
        assert!(is(&dir, &[("a.nro", "old")]));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
