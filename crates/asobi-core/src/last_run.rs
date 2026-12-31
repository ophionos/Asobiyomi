//! How the last run ended, so that a crash is told once and a crash at every start can be got out of.
//!
//! - `running` is there while the app runs, and holds how many runs before this one ended within their first seconds.
//! - `crash.txt` is written by whoever notices the crash (switch/crash.c, or the interface for its own exceptions).

use crate::log;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A run this long is not a crash at the start.
pub(crate) const HEALTHY: Duration = Duration::from_secs(20);
/// So many early ends in a row look like something stored makes the app crash. One may be the user or an empty battery.
const TOO_MANY: u32 = 2;
/// Then the log goes to log-before.txt, and a new one begins.
const LOG_LIMIT: u64 = 1 << 20;

pub(crate) struct LastRun {
    file: PathBuf,
    /// For the interface: `ok`, `crashed`, or `early` for several in a row.
    pub state: &'static str,
}

impl LastRun {
    pub fn read(dir: &Path) -> LastRun {
        let file = dir.join("running");
        let before: Option<u32> = std::fs::read_to_string(&file).ok().map(|t| t.trim().parse().unwrap_or(0));
        let report = dir.join("crash.txt");
        let crashed = report.exists();
        if crashed {
            let _ = std::fs::remove_file(dir.join("crash-last.txt"));
            let _ = std::fs::rename(&report, dir.join("crash-last.txt"));
            log::line("the last run crashed: see crash-last.txt");
        }
        let early = before.unwrap_or(0);
        let state = match (early >= TOO_MANY, crashed) {
            (true, _) => "early",
            (_, true) => "crashed",
            _ => "ok",
        };
        if state == "early" {
            log::line(&format!("{early} runs in a row ended early: clearing the stored pictures"));
            let _ = std::fs::remove_dir_all(dir.join("cache"));
        }
        let run = LastRun { file, state };
        run.write(early + 1);
        run
    }

    pub fn healthy(&self) {
        self.write(0);
    }

    /// The app was closed the way it should be.
    pub fn ended(&self) {
        let _ = std::fs::remove_file(&self.file);
    }

    fn write(&self, count: u32) {
        let _ = std::fs::write(&self.file, count.to_string());
    }
}

/// Before the log is opened.
pub(crate) fn shorten_log(dir: &Path) {
    let log = dir.join("log.txt");
    if std::fs::metadata(&log).is_ok_and(|m| m.len() > LOG_LIMIT) {
        let _ = std::fs::remove_file(dir.join("log-before.txt"));
        let _ = std::fs::rename(&log, dir.join("log-before.txt"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_told_after_each_kind_of_end() {
        let dir = std::env::temp_dir().join(format!("asobi-last-run-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("cache/covers")).unwrap();
        let state = || LastRun::read(&dir).state;
        LastRun::read(&dir).ended();
        assert_eq!(state(), "ok", "after a proper end");
        assert_eq!(state(), "ok", "after one early end");
        assert!(dir.join("cache").exists());
        assert_eq!(state(), "early");
        assert!(!dir.join("cache").exists());
        LastRun::read(&dir).healthy();
        assert_eq!(state(), "ok", "killed later on");
        std::fs::write(dir.join("crash.txt"), "a report").unwrap();
        assert_eq!(state(), "crashed");
        assert!(!dir.join("crash.txt").exists() && dir.join("crash-last.txt").exists(), "told once");

        std::fs::write(dir.join("log.txt"), vec![b'x'; LOG_LIMIT as usize + 1]).unwrap();
        shorten_log(&dir);
        assert!(!dir.join("log.txt").exists() && dir.join("log-before.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
