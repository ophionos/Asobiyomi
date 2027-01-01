//! Asking the sources of the whole library for new chapters.
//!
//! | Request | Events |
//! |---|---|
//! | `update_library`, perhaps with `category` (categories.rs): starts, unless one runs already | `done` with `total`: how many manga it will ask for; `already`: whether one ran |
//! | `stop_update` | `done` |
//! | `update` | `update`: how it stands, and `failures`: a list of `manga`, `title`, `error`, `detail` |
//! | `new_chapters` with `before`: `at` and `chapter` of the last one, and perhaps `only`: names of [`FILTERS`] that must all fit | `new_chapters`: a list, newest first; `more`; `newest`: when the newest one was found, whatever fits |
//! | `new_seen` with `at`: the user has seen those found until then, so they no longer count (`counts` in extensions.rs) | `done` |
//! | `forget_new`: empties that list | `done` |
//!
//! The core tells by itself how it stands, with the event `update`: `running`, `done` of `total` manga, how many chapters are `new`,
//! how many manga `failed`, and `stuck` with a code when it could not go on.
//!
//! Each extension gets one question at a time, so that whoever reads waits for one at most. A few extensions work at once; one of
//! those that may be open stays free (D44).

use crate::app::App;
use crate::limits::{NEW_CHAPTERS, OPEN_EXTENSIONS, SITE_IS_GONE};
use crate::local::SOURCE;
use crate::local_source::Found;
use crate::network::Stop;
use crate::{log, Fail, Reply};
use asobi_db::{DownloadState, Manga, NewChapter};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::Ordering;
use std::time::Instant;

/// As Mihon calls them.
const COMPLETED: i64 = 2;
const ONLY_ONCE: &str = "ONLY_FETCH_ONCE";

/// What the list of new chapters can be narrowed down to.
type Filter = (&'static str, fn(&NewChapter) -> bool);
const FILTERS: &[Filter] = &[
    ("downloaded", |c| c.download == Some(DownloadState::There)),
    ("unread", |c| !c.read),
    ("started", |c| !c.read && c.last_page > 0),
    ("bookmarked", |c| c.bookmark),
];

/// The manga of one extension, or of a source without one.
struct Lane {
    package: Result<String, Fail>,
    left: VecDeque<Manga>,
    /// Failures of its site, one after the other.
    in_a_row: usize,
}

#[derive(Default)]
pub(crate) struct Update {
    lanes: VecDeque<Lane>,
    working: usize,
    stop: Stop,
    total: usize,
    done: usize,
    new: usize,
    failures: Vec<Value>,
    stuck: Option<Fail>,
    started: Option<Instant>,
}

impl Update {
    fn runs(&self) -> bool {
        self.working > 0
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.lanes.clear();
        self.working = 0;
    }

    fn facts(&self) -> Value {
        let mut facts = json!({ "running": self.runs(), "done": self.done, "total": self.total, "new": self.new, "failed": self.failures.len() });
        if let Some(fail) = &self.stuck {
            facts["stuck"] = json!({ "error": fail.code, "detail": fail.detail });
        }
        facts
    }
}

/// Whether another question to the same site would fare as badly.
pub(crate) fn site_is_gone(code: &str) -> bool {
    matches!(code, "timeout" | "connection" | "no_such_site" | "certificate" | "browser" | "login" | "account" | "extension_broken" | "no_thread")
}

impl App {
    /// Gives the request back when it isn't one of these.
    pub(crate) fn update_request(&mut self, name: &str, reply: Reply, r: &Value) -> Option<Reply> {
        match name {
            "update_library" => {
                let already = self.update.runs();
                let total = if already { Ok(self.update.total) } else { self.start_update(r) };
                reply.end("done", total.map(|total| json!({ "total": total, "already": already })));
            }
            "stop_update" => {
                if self.update.runs() {
                    log::line("the update of the library was stopped");
                    self.update.stop();
                    self.tell("update", self.update.facts());
                }
                reply.send("done", json!({}));
            }
            "update" => {
                let mut facts = self.update.facts();
                facts["failures"] = json!(self.update.failures);
                reply.send("update", facts);
            }
            "new_chapters" => {
                let before = (r["before"]["at"].as_i64().unwrap_or(i64::MAX), r["before"]["chapter"].as_i64().unwrap_or_default());
                let only: Vec<_> = FILTERS.iter().filter(|(name, _)| r["only"].as_array().is_some_and(|o| o.iter().any(|n| n == name))).collect();
                let list = self.library(|l| Ok((l.new_chapters(before, NEW_CHAPTERS, |c| only.iter().all(|(_, fits)| fits(c)))?, l.newest_new()?)));
                reply.end("new_chapters", list.map(|(list, newest)| {
                    let more = list.len() == NEW_CHAPTERS;
                    let list: Value = (list.iter())
                        .map(|c| {
                            json!({ "manga": c.manga, "chapter": c.chapter, "title": c.title, "name": c.name, "scanlators": c.scanlators,
                                "read": c.read, "at": c.at, "download": c.download.map(crate::downloads::state) })
                        })
                        .collect();
                    json!({ "new_chapters": list, "more": more, "newest": newest })
                }));
            }
            "new_seen" => {
                let at = r["at"].as_i64().unwrap_or_default();
                if at == self.setting("new_seen", 0) { reply.send("done", json!({})) } else { self.set(reply, &json!({ "new_seen": at })) }
            }
            "forget_new" => {
                let result = self.library(|l| l.forget_new());
                reply.end("done", result.map(|()| json!({})));
            }
            _ => return Some(reply),
        }
        None
    }

    fn start_update(&mut self, r: &Value) -> Result<usize, Fail> {
        let also_finished = self.is_on("update_finished");
        let wanted = |m: &Manga| m.chapters == 0 || (also_finished || m.info.status != COMPLETED) && m.info.update_strategy != ONLY_ONCE;
        let mut lanes: HashMap<Result<String, i64>, Lane> = HashMap::new();
        let mut total = 0;
        for manga in self.to_update(r)?.into_iter().map(|e| e.manga).filter(wanted) {
            let package = self.package_of(manga.source);
            let key = package.clone().map_err(|_| manga.source);
            total += 1;
            lanes.entry(key).or_insert_with(|| Lane { package, left: VecDeque::new(), in_a_row: 0 }).left.push_back(manga);
        }
        // The longest first: it decides when all are done.
        let mut lanes: Vec<Lane> = lanes.into_values().collect();
        lanes.sort_by_key(|l| (std::cmp::Reverse(l.left.len()), l.left.front().map(|m| m.id)));
        log::line(&format!("updating the library: {total} manga from {} extensions", lanes.len()));
        self.update = Update { lanes: lanes.into(), total, started: Some(Instant::now()), ..Default::default() };
        for _ in 0..OPEN_EXTENSIONS - 1 {
            if let Some(lane) = self.update.lanes.pop_front() {
                self.update.working += 1;
                self.update_next(lane);
            }
        }
        self.tell("update", self.update.facts());
        Ok(total)
    }

    fn update_next(&mut self, mut lane: Lane) {
        loop {
            let Some(manga) = lane.left.pop_front() else {
                match self.update.lanes.pop_front() {
                    Some(next) => {
                        lane = next;
                        continue;
                    }
                    None => return self.update_lane_ends(),
                }
            };
            let own = manga.source == SOURCE;
            let package = match &lane.package {
                _ if own => String::new(),
                Ok(package) => package.clone(),
                Err(fail) => {
                    let fail = fail.clone();
                    self.update_failed(&manga, &fail);
                    continue;
                }
            };
            let (back, stop) = (self.back.clone(), self.update.stop.clone());
            let (asked, until) = (manga.clone(), stop.clone());
            let came = move |answer: Result<Found, Fail>| {
                back.run(move |app| {
                    // Another update may have begun since.
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    let known = manga.chapters > 0;
                    let result = answer.and_then(|(details, chapters)| app.take_update(&manga, details, chapters));
                    app.update.done += 1;
                    match result {
                        Ok(merged) => {
                            lane.in_a_row = 0;
                            if known {
                                app.update.new += merged.new.len();
                                if let Err(fail) = app.download_new(manga.id, &merged.new) {
                                    log::line(&format!("new chapters were not queued: {}", fail.code));
                                }
                            }
                        }
                        Err(fail) if fail.code == "offline" => {
                            app.update.stuck = Some(fail);
                            app.update.stop();
                            log::line("the update of the library stopped: offline");
                            return app.tell("update", app.update.facts());
                        }
                        Err(fail) => {
                            app.update.done -= 1;
                            app.update_failed(&manga, &fail);
                            lane.in_a_row = if site_is_gone(&fail.code) { lane.in_a_row + 1 } else { 0 };
                            if lane.in_a_row >= SITE_IS_GONE {
                                for other in std::mem::take(&mut lane.left) {
                                    app.update_failed(&other, &fail);
                                }
                            }
                        }
                    }
                    app.update_next(lane);
                    app.tell("update", app.update.facts());
                });
            };
            if own {
                let local = self.local.clone();
                return self.pool.run(until, move |_| came(local.look(&asked)));
            }
            return self.workers.run(&package, until, move |extension| {
                came(crate::reading::ask_for_update(extension, &asked).map_err(Fail::from));
            });
        }
    }

    fn update_failed(&mut self, manga: &Manga, fail: &Fail) {
        self.update.done += 1;
        self.update.failures.push(json!({ "manga": manga.id, "title": manga.info.title, "error": fail.code, "detail": fail.detail }));
    }

    fn update_lane_ends(&mut self) {
        self.update.working -= 1;
        if self.update.working == 0 {
            let seconds = self.update.started.map_or(0.0, |s| s.elapsed().as_secs_f32());
            let u = &self.update;
            log::line(&format!("the library is updated: {} manga, {} new chapters, {} failed, {seconds:.1} s", u.total, u.new, u.failures.len()));
        }
    }
}
