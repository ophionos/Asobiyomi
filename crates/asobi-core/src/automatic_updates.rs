//! Asking for new chapters without being told (updates.rs), while the app is open.
//!
//! The setting `update_hours` says how old the last update of the whole library gets before the next one starts. 0: none starts by itself.
//! `update_at_start` is the interface's: it asks for one at each start.
//!
//! settings.json holds, beside the user's settings, `updates`: `at`, when the whole library was asked for last, whoever wanted it.

use crate::app::App;
use crate::automatic_backups::is_due;
use crate::limits::{UPDATE_LATER, UPDATE_LOOK};
use crate::log;
use asobi_db::now_ms;
use serde_json::json;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(crate) struct Checks {
    /// When to look whether it is time for one.
    pub look: Instant,
    between: Duration,
    /// None before this.
    not_before: Option<Instant>,
}

impl Checks {
    pub fn new(dir: &Path) -> Checks {
        // For tests: so many milliseconds instead.
        let soon = std::fs::read_to_string(dir.join("test-sites/update-look")).ok().and_then(|t| t.trim().parse().ok());
        let between = soon.map_or(UPDATE_LOOK, Duration::from_millis);
        Checks { look: Instant::now() + between, between, not_before: None }
    }

    /// Not again at once.
    pub fn later(&mut self) {
        self.not_before = Some(Instant::now() + UPDATE_LATER);
    }
}

impl App {
    /// Starts an update if it is time.
    pub(crate) fn look_for_automatic_update(&mut self) {
        let now = Instant::now();
        self.checks.look = now + self.checks.between;
        let last = self.settings["updates"]["at"].as_i64().unwrap_or_default();
        if !is_due(last, now_ms(), self.setting("update_hours", 0)) || self.checks.not_before.is_some_and(|at| now < at) {
            return;
        }
        // After the console slept, the network needs a moment. And a backup that is being restored brings more manga.
        if self.update.runs() || !self.online() || Arc::strong_count(&self.backup) > 1 {
            return;
        }
        log::line("it is time to ask for new chapters");
        self.start_update(&json!({}), None);
    }

    pub(crate) fn library_was_checked(&mut self) {
        self.checks.not_before = None;
        self.settings["updates"] = json!({ "at": now_ms() });
        let _ = self.save_settings();
    }
}
