//! Reading without leaving a trace: in the whole app until it closes, or always for what some extensions bring.
//!
//! | Request | Events |
//! |---|---|
//! | `incognito`, perhaps with `on`, or with `package` and `on` for one extension | `incognito` with `on`, and `extensions`: the packages of those that always are |
//!
//! `progress` then writes nothing, no tracking service hears of it, nothing is downloaded ahead or removed, and the log has no names.
//! What the user marks by hand still counts in the library.
//!
//! settings.json holds the extensions beside the settings, so that resetting those doesn't switch it off without a word. It holds their
//! sources too: downloaded chapters can be read after the extension was removed. That says what was installed, not what was read.

use crate::app::App;
use crate::{log, Fail, Reply};
use serde_json::{json, Value};

const KEY: &str = "incognito_extensions";

impl App {
    /// Once, before anything is opened.
    pub(crate) fn start_incognito(&self) {
        let packages: Vec<String> = self.settings[KEY].as_object().into_iter().flatten().map(|(package, _)| package.clone()).collect();
        log::leave_out(packages.into_iter());
    }

    pub(crate) fn incognito_request(&mut self, reply: Reply, r: &Value) {
        let changed = match (r["package"].as_str(), r["on"].as_bool()) {
            (Some(package), Some(on)) => self.set_incognito(package, on),
            (None, Some(on)) => {
                self.incognito = on;
                log::leave_names_out(on);
                Ok(())
            }
            _ => Ok(()),
        };
        let extensions: Vec<&String> = self.settings[KEY].as_object().into_iter().flatten().map(|(package, _)| package).collect();
        reply.end("incognito", changed.map(|()| json!({ "on": self.incognito, "extensions": extensions })));
    }

    fn set_incognito(&mut self, package: &str, on: bool) -> Result<(), Fail> {
        if !self.settings[KEY].is_object() {
            self.settings[KEY] = json!({});
        }
        if on {
            self.settings[KEY][package] = json!([]);
            self.keep_incognito_sources(package);
        } else if let Some(all) = self.settings[KEY].as_object_mut() {
            all.remove(package);
        }
        self.start_incognito();
        self.save_settings()
    }

    /// Notes the sources of an extension that is incognito. Also before it is removed: an update may have brought new ones.
    pub(crate) fn keep_incognito_sources(&mut self, package: &str) -> bool {
        let ids: Vec<i64> = self.sources.iter().filter(|(_, s)| s.package == package).map(|(id, _)| *id).collect();
        let Some(known) = self.settings.get_mut(KEY).and_then(|all| all.get_mut(package)?.as_array_mut()) else { return false };
        for id in ids {
            if !known.iter().any(|k| *k == id) {
                known.push(id.into());
            }
        }
        true
    }

    /// Whether the source's extension is incognito, whatever the mode of the app.
    pub(crate) fn is_incognito(&self, source: i64) -> bool {
        let Some(all) = self.settings[KEY].as_object() else { return false };
        self.sources.get(&source).is_some_and(|s| all.contains_key(&s.package))
            || all.values().any(|ids| ids.as_array().is_some_and(|ids| ids.iter().any(|id| *id == source)))
    }

    /// Whether what is read from a source leaves no trace.
    pub(crate) fn leaves_no_trace(&self, source: i64) -> bool {
        self.incognito || self.is_incognito(source)
    }

    /// For the log: words about something of this source, such as what its site answered.
    pub(crate) fn named_of<'a>(&self, source: i64, words: &'a str) -> &'a str {
        if self.leaves_no_trace(source) { log::HIDDEN } else { log::named(words) }
    }
}
