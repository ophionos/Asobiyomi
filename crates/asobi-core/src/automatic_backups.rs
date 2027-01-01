//! Backups that the app makes by itself, and the removal of the older ones (docs/specs/backups.md).
//!
//! | Request | Events |
//! |---|---|
//! | `automatic_backups` | `automatic_backups`: `at`, when the last one was made, or 0; and `error` if one failed since |
//!
//! The setting `backup_hours` says how old the last one gets before the next is made. 0: none are made.
//!
//! settings.json holds, beside the user's settings, `backups`: `at`, and `made`, the names of the files, oldest first. Only those are
//! ever deleted. A file that the user made or brought isn't among them, whatever its name.

use crate::app::App;
use crate::backups::make;
use crate::limits::{BACKUPS_KEPT, BACKUP_FIRST_LOOK, BACKUP_HOURS, BACKUP_LOOK};
use crate::network::Stop;
use crate::{log, Fail, Reply};
use asobi_db::now_ms;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

const HOUR: i64 = 60 * 60 * 1000;

pub(crate) struct Automatic {
    /// When to look whether it is time for one.
    pub look: Instant,
    between: Duration,
    stop: Stop,
    error: Option<Fail>,
}

impl Automatic {
    pub fn new(dir: &Path) -> Automatic {
        // For tests: so many milliseconds instead.
        let soon = std::fs::read_to_string(dir.join("test-sites/backup-look")).ok().and_then(|t| t.trim().parse().ok());
        let soon = soon.map(Duration::from_millis);
        Automatic {
            look: Instant::now() + soon.unwrap_or(BACKUP_FIRST_LOOK),
            between: soon.unwrap_or(BACKUP_LOOK),
            stop: Stop::default(),
            error: None,
        }
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// A clock that was set back must not keep the next one away for years.
pub(crate) fn is_due(last: i64, now: i64, hours: i64) -> bool {
    hours > 0 && (last > now || now - last >= hours.saturating_mul(HOUR))
}

impl App {
    /// Gives the request back when it isn't this one.
    pub(crate) fn automatic_backup_request(&mut self, name: &str, reply: Reply) -> Option<Reply> {
        if name != "automatic_backups" {
            return Some(reply);
        }
        let mut facts = json!({ "at": self.last_automatic_backup() });
        if let Some(fail) = &self.automatic.error {
            facts["error"] = fail.code.clone().into();
        }
        reply.send(name, facts);
        None
    }

    fn last_automatic_backup(&self) -> i64 {
        self.settings["backups"]["at"].as_i64().unwrap_or_default()
    }

    /// Makes one if it is time.
    pub(crate) fn look_for_automatic_backup(&mut self) {
        self.automatic.look = Instant::now() + self.automatic.between;
        let due = is_due(self.last_automatic_backup(), now_ms(), self.setting("backup_hours", BACKUP_HOURS));
        // While the user makes or restores one, it can wait until the next look.
        if !due || Arc::strong_count(&self.backup) > 1 {
            return;
        }
        // One of nothing would only push out those that hold something.
        if !self.library(|l| l.to_back_up()).is_ok_and(|all| !all.is_empty()) {
            return;
        }
        let (busy, back, stop, folder) = (self.backup.clone(), self.back.clone(), self.automatic.stop.clone(), self.dir.join("backups"));
        self.pool.run(stop.clone(), move |_| {
            let result = make(&stop, &|_, _| (), &back, &folder, "asobiyomi_auto");
            // Until its name is written down, no other is made.
            back.run(move |app| {
                app.automatic_backup_ended(result);
                drop(busy);
            });
        });
    }

    fn automatic_backup_ended(&mut self, result: Result<Value, Fail>) {
        let file = match result {
            Ok(facts) => facts["file"].clone(),
            // Only because the app is closing.
            Err(fail) if fail.code == "cancelled" => return,
            Err(fail) => {
                log::line(&format!("FAILED automatic backup: {}", fail.code));
                self.automatic.error = Some(fail);
                return;
            }
        };
        self.automatic.error = None;
        let mut made = self.settings["backups"]["made"].as_array().cloned().unwrap_or_default();
        made.push(file);
        let folder = self.dir.join("backups");
        let too_many = made.len().saturating_sub(BACKUPS_KEPT);
        // One that can't be deleted now is tried again after the next backup.
        let mut left: Vec<Value> = made.drain(..too_many).filter(|name| !removed(&folder, name)).collect();
        left.append(&mut made);
        self.settings["backups"] = json!({ "at": now_ms(), "made": left });
        let _ = self.save_settings();
    }

    /// After the library was lost, the backups from before are all there is of it. From now on they count as the user's.
    pub(crate) fn never_delete_older_backups(&mut self) {
        if self.settings["backups"]["made"].as_array().is_some_and(|made| !made.is_empty()) {
            self.settings["backups"]["made"] = json!([]);
            let _ = self.save_settings();
        }
    }
}

fn removed(folder: &Path, name: &Value) -> bool {
    // Someone may have changed settings.json: no name may lead out of the folder.
    let Some(name) = name.as_str().filter(|n| n.starts_with("asobiyomi_auto_") && !n.contains(['/', '\\', ':'])) else { return true };
    match std::fs::remove_file(folder.join(name)) {
        Ok(()) => true,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
        Err(e) => {
            log::line(&format!("an old backup was not deleted: {e}"));
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn when_it_is_time() {
        let now = 1000 * HOUR;
        assert!(is_due(0, now, 12), "never made one");
        assert!(!is_due(now - 12 * HOUR + 1, now, 12));
        assert!(is_due(now - 12 * HOUR, now, 12));
        assert!(is_due(now + 1, now, 12), "the clock was set back");
        for off in [0, -1] {
            assert!(!is_due(0, now, off));
        }
    }
}
