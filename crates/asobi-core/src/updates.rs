//! Asking the sources of the whole library for new chapters.
//!
//! | Request | Events |
//! |---|---|
//! | `update_library`, perhaps with `category` (categories.rs): starts, unless one runs already | `done` with `total`: how many manga it will ask for; `skipped`: how many the settings leave out; `already`: whether one ran |
//! | `stop_update` | `done` |
//! | `update` | `update`: how it stands, and `failures`: a list of `manga`, `title`, `error`, `detail` |
//! | `new_chapters` with `before`: `at` and `chapter` of the last one, and perhaps `only`: names of [`FILTERS`] that must all fit | `new_chapters`: a list, newest first; `more`; `newest`: when the newest one was found, whatever fits |
//! | `new_seen` with `at`: the user has seen those found until then, so they no longer count (`counts` in extensions.rs) | `done` |
//! | `forget_new`: empties that list | `done` |
//!
//! The core tells by itself how it stands, with the event `update`: `running`, `done` of `total` manga, how many chapters are `new`,
//! how many manga `failed`, how many were `skipped`, `by_itself` if nobody asked for it (automatic_updates.rs), and `stuck` with a code when
//! it could not go on.
//!
//! Settings say which manga aren't asked for, also in an update of one category: completed ones unless `update_finished` is on, and with
//! `update_skip_unread` those with unread chapters, with `update_skip_unstarted` those nobody began to read, with `update_skip_early` those
//! whose next chapter isn't expected before the day after tomorrow (expected.rs). A manga without chapters is always asked for.
//!
//! Each extension gets one question at a time, so that whoever reads waits for one at most. A few extensions work at once; one of
//! those that may be open stays free (D44).

use crate::app::App;
use crate::limits::{GUESSES_AT_ONCE, NEW_CHAPTERS, OPEN_EXTENSIONS, SITE_IS_GONE};
use crate::local::SOURCE;
use crate::local_source::Found;
use crate::reading::started;
use crate::network::Stop;
use crate::{log, Fail, Reply};
use asobi_db::{DownloadState, LibraryEntry, Manga, NewChapter};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::Ordering;
use std::time::Instant;

/// As Mihon calls them.
const COMPLETED: i64 = 2;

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

/// The manga of an update, before it is clear which of them are asked for.
struct Choosing {
    left: VecDeque<Manga>,
    chosen: Vec<Manga>,
    /// None when nobody asked for the update.
    reply: Option<Reply>,
}

#[derive(Default)]
pub(crate) struct Update {
    /// [`Choosing`] goes on.
    choosing: bool,
    /// Of the whole library, not of one category.
    whole: bool,
    by_itself: bool,
    skipped: usize,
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
    pub fn runs(&self) -> bool {
        self.choosing || self.working > 0
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.lanes.clear();
        self.working = 0;
        self.choosing = false;
    }

    fn facts(&self) -> Value {
        let mut facts = json!({ "running": self.runs(), "done": self.done, "total": self.total, "new": self.new, "failed": self.failures.len(),
            "skipped": self.skipped, "by_itself": self.by_itself });
        if let Some(fail) = &self.stuck {
            facts["stuck"] = json!({ "error": fail.code, "detail": fail.detail });
        }
        facts
    }
}

/// Whether another question to the same site would fare as badly.
pub(crate) fn site_is_gone(code: &str) -> bool {
    matches!(code, "timeout" | "connection" | "no_such_site" | "name_service" | "certificate" | "browser" | "login" | "account" | "extension_broken" | "no_thread")
}

impl App {
    /// Gives the request back when it isn't one of these.
    pub(crate) fn update_request(&mut self, name: &str, reply: Reply, r: &Value) -> Option<Reply> {
        match name {
            "update_library" => {
                if self.update.runs() {
                    reply.send("done", json!({ "total": self.update.total, "skipped": self.update.skipped, "already": true }));
                } else {
                    self.start_update(r, Some(reply));
                }
            }
            "stop_update" => {
                if self.update.runs() {
                    log::line("the update of the library was stopped");
                    self.update.stop();
                    self.checks.later();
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

    /// What an update leaves out as the settings say, without asking when the next chapter is expected.
    pub(crate) fn skipped(&self) -> impl Fn(&LibraryEntry) -> bool {
        let (finished, unread, unstarted) =
            (!self.is_on("update_finished"), self.is_on("update_skip_unread"), self.is_on("update_skip_unstarted"));
        move |e| {
            let m = &e.manga;
            m.has_chapters() && (finished && m.info.status == COMPLETED || unread && m.unread > 0 || unstarted && !started(e))
        }
    }

    /// Without a `reply`, the app does it by itself.
    pub(crate) fn start_update(&mut self, r: &Value, reply: Option<Reply>) {
        let all = match self.to_update(r) {
            Ok(all) => all,
            Err(fail) => {
                // The next look may fare better.
                if let Some(reply) = reply {
                    reply.fail(&fail);
                }
                return;
            }
        };
        let skip = self.skipped();
        // Those that never change aren't the user's choice, so nobody counts them.
        let all: Vec<_> = all.into_iter().filter(|e| !e.manga.never_changes()).collect();
        let count = all.len();
        let left: VecDeque<Manga> = all.into_iter().filter(|e| !skip(e)).map(|e| e.manga).collect();
        self.update = Update {
            choosing: true,
            whole: !r["category"].is_i64(),
            by_itself: reply.is_none(),
            skipped: count - left.len(),
            total: left.len(),
            started: Some(Instant::now()),
            ..Default::default()
        };
        if self.is_on("update_skip_early") {
            self.choose(Choosing { left, chosen: Vec::new(), reply });
        } else {
            self.ask_all(left.into(), reply);
        }
    }

    /// Leaves out those whose next chapter isn't expected yet. Some manga at a time, as in expected.rs.
    fn choose(&mut self, mut c: Choosing) {
        for _ in 0..GUESSES_AT_ONCE {
            let Some(m) = c.left.pop_front() else { return self.ask_all(c.chosen, c.reply) };
            // One that can't be read is asked for.
            let early = m.has_chapters() && self.library(|l| l.chapters(m.id)).is_ok_and(|chapters| self.is_early(&m, &chapters));
            if early {
                self.update.skipped += 1;
                self.update.total -= 1;
            } else {
                c.chosen.push(m);
            }
        }
        let stop = self.update.stop.clone();
        self.back.clone().run(move |app| {
            if !stop.load(Ordering::Relaxed) {
                app.choose(c);
            } else if let Some(reply) = c.reply {
                reply.send("done", json!({ "total": c.left.len() + c.chosen.len(), "skipped": 0, "already": false }));
            }
        });
    }

    fn ask_all(&mut self, chosen: Vec<Manga>, reply: Option<Reply>) {
        self.update.choosing = false;
        let (total, skipped) = (chosen.len(), self.update.skipped);
        let mut lanes: HashMap<Result<String, i64>, Lane> = HashMap::new();
        for manga in chosen {
            let package = self.package_of(manga.source);
            let key = package.clone().map_err(|_| manga.source);
            lanes.entry(key).or_insert_with(|| Lane { package, left: VecDeque::new(), in_a_row: 0 }).left.push_back(manga);
        }
        // The longest first: it decides when all are done.
        let mut lanes: Vec<Lane> = lanes.into_values().collect();
        lanes.sort_by_key(|l| (std::cmp::Reverse(l.left.len()), l.left.front().map(|m| m.id)));
        log::line(&format!("updating the library: {total} manga from {} extensions, {skipped} skipped", lanes.len()));
        if let Some(reply) = reply {
            reply.send("done", json!({ "total": total, "skipped": skipped, "already": false }));
        }
        if total == 0 {
            return self.update_ended();
        }
        self.update.lanes = lanes.into();
        for _ in 0..OPEN_EXTENSIONS - 1 {
            if let Some(lane) = self.update.lanes.pop_front() {
                self.update.working += 1;
                self.update_next(lane);
            }
        }
        self.tell("update", self.update.facts());
    }

    /// Not when it was stopped, or had no network.
    fn update_ended(&mut self) {
        let u = &self.update;
        if u.total > 0 && u.failures.len() == u.total {
            // More likely the network than all the sites.
            self.checks.later();
        } else if u.whole {
            self.library_was_checked();
        }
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
                    let known = manga.has_chapters();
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
            self.update_ended();
        }
    }
}
