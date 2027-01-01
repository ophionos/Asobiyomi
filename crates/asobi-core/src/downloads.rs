//! Chapters to keep on the card (D48).
//!
//! | Request | Events |
//! |---|---|
//! | `download` with `chapters` (ids), or `manga` (one id or several) and `next`: how many of each after the last one read, 0 for all unread | `done` with `count` |
//! | `downloads` | `downloads`: `queue`, `there` with what is there of each manga, `unknown`: how many `chapters` and `bytes` are files whose chapter isn't known (found_downloads.rs), `bytes` of all, `limit`, `now` (below) |
//! | `download_states` with `manga` | `done` with `states`: a word for each chapter that has one |
//! | `cancel_downloads` with `chapters`, or none for all that wait | `done` |
//! | `retry_downloads`: all that failed, and goes on at once | `done` |
//! | `move_downloads` with `chapters`, or `manga` for all of its chapters, `to`: `first` or `last` | `done` |
//! | `sort_downloads` with `by`: `number` or `uploaded`, `down` | `done` |
//! | `remove_downloads` with `chapters`, or `manga` and perhaps `read`: only those, without bookmarked ones; or none for all; or `unknown`: only files whose chapter isn't known | `done` with `count` |
//!
//! The setting `downloads_paused` pauses them. With `downloads_new`, chapters that an update of the library finds are added (`downloads_new_unread`:
//! not if one with that number was read; categories.rs: only of some categories), and `downloads_remove_marked` removes those that are marked as read by hand.
//! `downloads_remove_read` removes what was read to its end, with `downloads_keep_read` only the chapter that many before it. Neither
//! takes one with a bookmark, or of a manga in one of the categories `downloads_remove_not`.
//!
//! The core tells by itself how it stands, with the event `downloads`: `chapter` and `manga` being fetched, `done` of `count` pages,
//! how many are `waiting`, whether it is `paused`, `stuck` with a code when it can't go on, and `changes`: another number when the
//! queue or what is there changed.
//!
//! One chapter is fetched at a time. Its pages go into a folder `parts`, one file each, so that they survive a restart; when all are
//! there they become one file (chapter_file.rs). page_loads.rs fetches them, after whatever someone is reading.

use crate::app::App;
use crate::cache::Cache;
use crate::chapter_file::{about, pack, place, remove};
use crate::found_downloads::{same, Unknown};
use crate::following::{next_chapter, step, worth_downloading};
use crate::limits::{DOWNLOADS, DOWNLOADS_WAIT, DOWNLOAD_AGAIN};
use crate::local::SOURCE;
use crate::network::Stop;
use crate::page_loads::Place;
use crate::reading::in_reading_order;
use crate::{log, titles, Fail, Reply};
use asobi_db::{Chapter, Download, DownloadOrder, DownloadState};
use asobi_engine::Error;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(crate) struct Downloads {
    pub folder: PathBuf,
    /// Why nothing is fetched although chapters wait.
    stuck: Option<Fail>,
    changes: u64,
    /// Read, and to be removed once nobody looks at them any more.
    read: Vec<i64>,
    pub unknown: Unknown,
}

/// The chapter being fetched.
pub(crate) struct Run {
    pub place: Place,
    manga: i64,
    /// Where it goes, below the folder.
    file: String,
    about: String,
    parts: PathBuf,
    /// The pages that are in `parts`. None until the card was looked at.
    have: Option<HashSet<usize>>,
    /// How many there are, once the source said so.
    pub count: Option<usize>,
    bytes: u64,
    /// What the others take.
    others: u64,
    tries: usize,
    /// After a page that failed.
    until: Option<Instant>,
    packing: bool,
    /// It asks for the chapter's list of pages.
    listing: bool,
    /// Set when this goes.
    stop: Stop,
}

impl Drop for Run {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

impl Run {
    /// The next page to fetch. `busy` ones are under way.
    pub fn wants(&self, busy: impl Fn(usize) -> bool) -> Option<usize> {
        let have = self.have.as_ref().filter(|_| !self.packing && !self.pauses())?;
        (0..self.count?).find(|i| !have.contains(i) && !busy(*i))
    }

    fn pauses(&self) -> bool {
        self.until.is_some_and(|t| t > Instant::now())
    }

    pub fn is_packing(&self) -> bool {
        self.packing
    }

    fn is_whole(&self) -> bool {
        self.count.is_some_and(|n| n > 0 && self.have.as_ref().is_some_and(|have| (0..n).all(|i| have.contains(&i))))
    }

    /// Where a page goes.
    pub fn part(&self, index: usize) -> PathBuf {
        self.parts.join(index.to_string())
    }
}

/// As a word for the interface.
pub(crate) fn state(s: DownloadState) -> &'static str {
    match s {
        DownloadState::Waiting => "waiting",
        DownloadState::Failed => "failed",
        DownloadState::There => "there",
    }
}

/// Writes a page so that it is whole or not there.
pub(crate) fn write_part(to: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let new = to.with_extension("new");
    std::fs::write(&new, bytes)?;
    std::fs::rename(&new, to)
}

/// The pages in a folder, and their bytes.
fn parts(folder: &Path) -> (HashSet<usize>, u64) {
    let mut bytes = 0;
    let pages = std::fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|f| {
        let size = f.metadata().ok()?.len();
        let index = f.file_name().to_str()?.parse().ok().filter(|_| size > 0)?;
        bytes += size;
        Some(index)
    });
    (pages.collect(), bytes)
}

/// A list of numbers, or a single one.
pub(crate) fn ids(list: &Value) -> Vec<i64> {
    list.as_array().map_or(std::slice::from_ref(list), Vec::as_slice).iter().filter_map(Value::as_i64).collect()
}

impl Downloads {
    pub fn new(dir: &Path) -> Downloads {
        Downloads { folder: dir.join("downloads"), stuck: None, changes: 0, read: Vec::new(), unknown: Unknown::default() }
    }

    fn parts(&self) -> PathBuf {
        self.folder.join("parts")
    }
}

impl App {
    /// Once, when the app starts.
    pub(crate) fn start_downloads(&mut self) {
        let waiting: HashSet<String> =
            self.library(|l| l.download_queue()).unwrap_or_default().iter().map(|d| d.chapter.to_string()).collect();
        let folder = self.downloads.parts();
        self.pool.run(Stop::default(), move |_| {
            // What was cancelled just before the app ended.
            for old in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                if !old.file_name().to_str().is_some_and(|name| waiting.contains(name)) {
                    let _ = std::fs::remove_dir_all(old.path());
                }
            }
        });
        self.look_for_downloads();
        self.download_on();
    }

    /// Gives the request back when it isn't one of these.
    pub(crate) fn download_request(&mut self, name: &str, reply: Reply, r: &Value) -> Option<Reply> {
        let result = match name {
            "download" => self.queue(r).map(|count| json!({ "count": count })),
            "downloads" => return self.downloads_facts(reply),
            "download_states" => {
                let states = self.library(|l| l.download_states(r["manga"].as_i64().unwrap_or_default()));
                states.map(|all| {
                    let all: serde_json::Map<String, Value> = all.into_iter().map(|(c, s)| (c.to_string(), state(s).into())).collect();
                    json!({ "states": all })
                })
            }
            "cancel_downloads" => self.cancel_downloads(r["chapters"].is_array().then(|| ids(&r["chapters"]))).map(|()| json!({})),
            "retry_downloads" => self.library(|l| l.retry_downloads()).map(|()| {
                self.downloads_changed();
                json!({})
            }),
            "move_downloads" => {
                let (chapters, manga) = (ids(&r["chapters"]), r["manga"].as_i64());
                let which = |d: &Download| Some(d.manga) == manga || chapters.contains(&d.chapter);
                let moved = self.library(|l| l.move_downloads(which, r["to"] != "last"));
                moved.map(|()| self.downloads_in_new_order())
            }
            "sort_downloads" => {
                let by = if r["by"] == "uploaded" { DownloadOrder::Uploaded } else { DownloadOrder::Number };
                self.library(|l| l.sort_downloads(by, r["down"] == true)).map(|()| self.downloads_in_new_order())
            }
            "remove_downloads" if r["unknown"] == true => Ok(json!({ "count": self.remove_unknown_downloads() })),
            "remove_downloads" => self.remove_asked(r).map(|count| json!({ "count": count })),
            _ => return Some(reply),
        };
        reply.end("done", result);
        None
    }

    fn queue(&mut self, r: &Value) -> Result<usize, Fail> {
        let mut chapters = ids(&r["chapters"]);
        for manga in ids(&r["manga"]) {
            chapters.extend(self.unread(manga, r["next"].as_u64().unwrap_or(0) as usize)?);
        }
        let count = self.library(|l| l.queue_downloads(&chapters))?;
        self.downloads_changed();
        Ok(count)
    }

    /// The next unread chapters of a manga that aren't downloaded, each once and not in every translation. 0: all of them.
    fn unread(&mut self, manga: i64, most: usize) -> Result<Vec<i64>, Fail> {
        let flags = self.stored_manga(manga)?.chapter_flags;
        let chapters = in_reading_order(self.library(|l| l.chapters(manga))?, flags);
        let languages = self.languages();
        let from = if most == 0 { None } else { next_chapter(&chapters, &languages).map(|c| c.id) };
        let first = from.or_else(|| chapters.iter().find(|c| languages.fits(c)).or(chapters.iter().find(|c| !c.hidden)).map(|c| c.id));
        let mut at = chapters.iter().position(|c| Some(c.id) == first);
        let mut found = Vec::new();
        while let Some(i) = at.filter(|_| most == 0 || found.len() < most) {
            if !chapters[i].read && chapters[i].download != Some(DownloadState::There) {
                found.push(chapters[i].id);
            }
            at = step(&chapters, i, true, &languages);
        }
        Ok(found)
    }

    fn downloads_facts(&mut self, reply: Reply) -> Option<Reply> {
        let facts = self.library(|l| Ok((l.download_queue()?, l.downloaded_manga()?, l.download_bytes()?))).map(|(queue, mut there, bytes)| {
            there.sort_by_cached_key(|m| titles::sort_key(&m.title));
            let one = |d: &Download| {
                json!({ "chapter": d.chapter, "manga": d.manga, "title": d.title, "name": d.name, "state": state(d.state), "error": d.error })
            };
            let queue: Value = queue.iter().map(one).collect();
            let there: Value =
                there.iter().map(|m| json!({ "manga": m.manga, "title": m.title, "chapters": m.chapters, "bytes": m.bytes })).collect();
            let unknown = &self.downloads.unknown;
            json!({ "queue": queue, "there": there, "unknown": unknown.facts(), "bytes": bytes.max(0) as u64 + unknown.bytes(), "limit": self.room_for_downloads(), "now": self.download_now() })
        });
        reply.end("downloads", facts);
        None
    }

    fn room_for_downloads(&self) -> u64 {
        match self.setting("downloads_megabytes", 0) {
            megabytes @ 1.. => (megabytes as u64).saturating_mul(1 << 20),
            _ => DOWNLOADS,
        }
    }

    fn download_now(&mut self) -> Value {
        let queue = self.library(|l| l.download_queue()).unwrap_or_default();
        let waiting = queue.iter().filter(|d| d.state == DownloadState::Waiting).count();
        let mut now = json!({ "waiting": waiting, "failed": queue.len() - waiting, "paused": self.is_on("downloads_paused"),
            "changes": self.downloads.changes });
        if let Some(run) = &self.loads.download {
            now["chapter"] = run.place.chapter.into();
            now["manga"] = run.manga.into();
            now["done"] = run.have.as_ref().map_or(0, HashSet::len).into();
            now["count"] = run.count.into();
        }
        if let Some(fail) = &self.downloads.stuck {
            now["stuck"] = json!({ "error": fail.code, "detail": fail.detail });
        }
        now
    }

    fn tell_downloads(&mut self) {
        let now = self.download_now();
        self.tell("downloads", now);
    }

    /// The queue or what is there is different: goes on if it can.
    pub(crate) fn downloads_changed(&mut self) {
        self.downloads.changes += 1;
        self.downloads.stuck = None;
        self.start_download();
        self.load_pages();
        self.tell_downloads();
    }

    /// Something else may be different: a setting, or some time has passed.
    pub(crate) fn download_on(&mut self) {
        let before = (self.downloads.stuck.take(), self.loads.download.is_some());
        self.start_download();
        self.load_pages();
        if before != (self.downloads.stuck.clone(), self.loads.download.is_some()) {
            self.tell_downloads();
        }
    }

    /// Another chapter may be the first now. The one being fetched keeps its pages for when its turn comes.
    fn downloads_in_new_order(&mut self) -> Value {
        let first = self.library(|l| l.next_download()).ok().flatten().map(|d| d.chapter);
        if self.loads.download.as_ref().is_some_and(|run| Some(run.place.chapter) != first && !run.packing) {
            self.stop_download();
        }
        self.downloads_changed();
        json!({})
    }

    fn stick(&mut self, fail: Fail) {
        let source = self.loads.download.as_ref().map(|run| run.place.source);
        let detail = source.map_or(log::named(&fail.detail), |s| self.named_of(s, &fail.detail));
        log::line(&format!("downloads stopped: {} {detail}", fail.code));
        self.downloads.stuck = Some(fail);
        self.stop_download();
        self.tell_downloads();
    }

    /// Its pages stay for the next time.
    pub(crate) fn stop_download(&mut self) {
        self.loads.download = None;
    }

    fn start_download(&mut self) {
        if self.is_on("downloads_paused") {
            return self.stop_download();
        }
        while self.loads.download.is_none() && self.downloads.stuck.is_none() {
            let Ok(Some(next)) = self.library(|l| l.next_download()) else { return };
            let found = self.library(|l| l.download_bytes()).and_then(|others| Ok((others.max(0) as u64 + self.downloads.unknown.bytes(), self.stored_chapter(next.chapter)?)));
            let (others, (chapter, manga)) = match found {
                Ok(found) => found,
                Err(fail) => return self.stick(fail),
            };
            if others >= self.room_for_downloads() {
                return self.stick(Fail::new("downloads_full"));
            }
            let source = self.name_in_files(manga.source);
            let mut place_of = self.place(&chapter, &manga);
            place_of.file = None;
            if let Err(fail) = &place_of.package {
                let fail = fail.clone();
                self.download_fails(chapter.id, &fail);
                continue;
            }
            let count = self.list(chapter.id).filter(|l| l.is_new()).map(|l| l.pages.len());
            let run = Run {
                manga: manga.id,
                file: place(&source, &manga, &chapter),
                about: about(&source, &manga, &chapter),
                parts: self.downloads.parts().join(chapter.id.to_string()),
                place: place_of,
                have: None,
                count,
                bytes: 0,
                others,
                tries: 0,
                until: None,
                packing: false,
                listing: false,
                stop: Stop::default(),
            };
            log::line(&format!("downloading a chapter of {}", log::named(run.place.package.as_deref().unwrap_or_default())));
            let (folder, back) = (run.parts.clone(), self.back.clone());
            self.loads.download = Some(run);
            self.pool.run(Stop::default(), move |_| {
                let made = std::fs::create_dir_all(&folder);
                let found = parts(&folder);
                back.run(move |app| match made {
                    Ok(()) => {
                        if let Some(run) = app.loads.download.as_mut().filter(|r| r.place.chapter == chapter.id) {
                            (run.have, run.bytes) = (Some(found.0), found.1);
                        }
                        app.download_goes_on();
                    }
                    Err(e) => app.stick(Fail { code: "storage".into(), detail: e.to_string() }),
                });
            });
        }
    }

    /// A source as its downloads name it.
    pub(crate) fn name_in_files(&mut self, source: i64) -> String {
        let (name, language) = self.library(|l| l.source_name(source)).ok().flatten().unwrap_or_default();
        if language.is_empty() { name } else { format!("{name} ({})", language.to_uppercase()) }
    }

    fn download_fails(&mut self, chapter: i64, fail: &Fail) {
        let source = self.stored_chapter(chapter).map_or(0, |(_, manga)| manga.source);
        log::line(&format!("a chapter was not downloaded: {} {}", fail.code, self.named_of(source, &fail.detail)));
        let error = json!({ "error": fail.code, "detail": fail.detail }).to_string();
        if let Err(fail) = self.library(|l| l.download_failed(chapter, &error)) {
            // Else it would be tried for ever.
            self.downloads.stuck = Some(fail);
        }
        self.downloads.changes += 1;
    }

    /// A page is in its folder.
    pub(crate) fn part_written(&mut self, chapter: i64, index: usize, written: Result<u64, String>) {
        let Some(run) = self.loads.download.as_mut().filter(|r| r.place.chapter == chapter) else { return };
        match written {
            Ok(bytes) => {
                run.bytes += bytes;
                run.tries = 0;
                run.have.get_or_insert_default().insert(index);
                self.download_goes_on();
            }
            Err(e) => self.stick(Fail { code: "storage".into(), detail: e }),
        }
    }

    pub(crate) fn part_failed(&mut self, chapter: i64, fail: &Fail) {
        let Some(run) = self.loads.download.as_mut().filter(|r| r.place.chapter == chapter && fail.code != "cancelled") else { return };
        if fail.code == "offline" {
            self.wake_in(DOWNLOADS_WAIT);
            return self.stick(fail.clone());
        }
        // Several pages fail at once when a site is gone: that is one try.
        if run.pauses() {
            return;
        }
        match DOWNLOAD_AGAIN.get(run.tries) {
            Some(seconds) => {
                let wait = Duration::from_secs(*seconds);
                run.tries += 1;
                run.until = Some(Instant::now() + wait);
                self.wake_in(wait);
            }
            None => {
                self.stop_download();
                self.download_fails(chapter, fail);
                self.start_download();
                self.tell_downloads();
            }
        }
    }

    pub(crate) fn wake_in(&mut self, wait: Duration) {
        let at = Instant::now() + wait;
        self.wake = Some(self.wake.map_or(at, |before| before.min(at)));
    }

    /// Makes the file when every page is there.
    fn download_goes_on(&mut self) {
        let room = self.room_for_downloads();
        let Some(run) = self.loads.download.as_mut() else { return };
        if run.others + run.bytes > room {
            return self.stick(Fail::new("downloads_full"));
        }
        if run.is_whole() && !run.packing {
            run.packing = true;
            let (chapter, pages) = (run.place.chapter, run.count.unwrap_or_default());
            let (folder, file, about, parts) = (self.downloads.folder.clone(), run.file.clone(), run.about.clone(), run.parts.clone());
            let all: Vec<PathBuf> = (0..pages).map(|i| run.part(i)).collect();
            let back = self.back.clone();
            self.pool.run(Stop::default(), move |_| {
                let packed = pack(&all, &about, &folder.join(&file)).map_err(|e| e.to_string());
                if packed.is_ok() {
                    let _ = std::fs::remove_dir_all(parts);
                }
                back.run(move |app| app.download_packed(chapter, file, pages, packed));
            });
        }
        self.tell_downloads();
        self.load_pages();
    }

    /// Asks the source for the list of pages, if that comes next.
    pub(crate) fn list_download(&mut self) {
        let Some(run) = self.loads.download.as_mut() else { return };
        if run.have.is_none() || run.count.is_some() || run.listing || run.pauses() {
            return;
        }
        let Ok(package) = run.place.package.clone() else { return };
        run.listing = true;
        let (place, back) = (run.place.clone(), self.back.clone());
        self.workers.run(&package, run.stop.clone(), move |extension| {
            let pages = extension.map_err(Error::clone).and_then(|e| e.pages(place.source, &place.info)).map_err(Fail::from);
            back.run(move |app| {
                if let Some(run) = app.loads.download.as_mut().filter(|r| r.place.chapter == place.chapter) {
                    run.listing = false;
                }
                match pages {
                    Ok(pages) if pages.is_empty() => app.part_failed(place.chapter, &Fail::new("empty")),
                    Ok(pages) => {
                        app.keep_list(&place, Arc::new(pages), true);
                        app.download_goes_on();
                    }
                    Err(fail) => app.part_failed(place.chapter, &fail),
                }
            });
        });
    }

    fn download_packed(&mut self, chapter: i64, file: String, pages: usize, packed: Result<u64, String>) {
        if self.loads.download.as_ref().is_some_and(|r| r.place.chapter == chapter) {
            self.stop_download();
        }
        match packed {
            Ok(bytes) => match self.library(|l| l.download_done(chapter, &file, bytes as i64, pages as i64)) {
                Ok(true) => {
                    self.downloads.unknown.forget(&HashSet::from([same(&file)]));
                    log::line(&format!("a chapter is downloaded: {pages} pages, {} KB", bytes / 1024));
                }
                // Cancelled while it was written.
                Ok(false) => self.delete_files(vec![file]),
                Err(fail) => return self.stick(fail),
            },
            Err(e) => return self.stick(Fail { code: "storage".into(), detail: e }),
        }
        self.downloads_changed();
    }

    fn cancel_downloads(&mut self, chapters: Option<Vec<i64>>) -> Result<(), Fail> {
        let waiting = self.library(|l| l.download_queue())?;
        let chapters: Option<HashSet<i64>> = chapters.map(|l| l.into_iter().collect());
        let gone: Vec<i64> = waiting.iter().map(|d| d.chapter).filter(|c| chapters.as_ref().is_none_or(|l| l.contains(c))).collect();
        self.library(|l| l.forget_downloads(&gone))?;
        if self.loads.download.as_ref().is_some_and(|r| gone.contains(&r.place.chapter)) {
            self.stop_download();
        }
        let parts = self.downloads.parts();
        // Renamed at once: the same chapter may be asked for again while its old pages are being deleted.
        let old: Vec<PathBuf> = gone
            .iter()
            .filter_map(|c| {
                self.downloads.changes += 1;
                let old = parts.join(format!("old-{c}-{}", self.downloads.changes));
                std::fs::rename(parts.join(c.to_string()), &old).ok().map(|()| old)
            })
            .collect();
        self.pool.run(Stop::default(), move |_| {
            for folder in old {
                let _ = std::fs::remove_dir_all(folder);
            }
        });
        self.downloads_changed();
        Ok(())
    }

    fn remove_asked(&mut self, r: &Value) -> Result<usize, Fail> {
        let mut all = self.library(|l| l.downloads(r["manga"].as_i64()))?;
        if r["chapters"].is_array() {
            let chosen = ids(&r["chapters"]);
            all.retain(|d| chosen.contains(&d.chapter));
        }
        if r["read"] == true {
            all.retain(|d| d.read && !d.bookmark);
        }
        self.remove_downloads(all)
    }

    /// Everything of these manga: on the card, and in the queue.
    pub(crate) fn drop_downloads(&mut self, manga: &[i64]) -> Result<(), Fail> {
        let manga: HashSet<i64> = manga.iter().copied().collect();
        let theirs = |d: &Download| manga.contains(&d.manga);
        let waiting: Vec<i64> = self.library(|l| l.download_queue())?.iter().filter(|d| theirs(d)).map(|d| d.chapter).collect();
        if !waiting.is_empty() {
            self.cancel_downloads(Some(waiting))?;
        }
        let there: Vec<Download> = self.library(|l| l.downloads(None))?.into_iter().filter(theirs).collect();
        if there.is_empty() { Ok(()) } else { self.remove_downloads(there).map(drop) }
    }

    fn remove_downloads(&mut self, which: Vec<Download>) -> Result<usize, Fail> {
        let gone: Vec<i64> = which.iter().map(|d| d.chapter).collect();
        self.library(|l| l.forget_downloads(&gone))?;
        self.delete_files(which.into_iter().map(|d| d.file).collect());
        self.downloads_changed();
        Ok(gone.len())
    }

    pub(crate) fn delete_files(&self, files: Vec<String>) {
        let folder = self.downloads.folder.clone();
        self.pool.run(Stop::default(), move |_| files.iter().filter(|f| !f.is_empty()).for_each(|f| remove(&folder, f)));
    }

    /// Where a downloaded chapter is.
    pub(crate) fn downloaded_file(&mut self, chapter: i64) -> Option<PathBuf> {
        let there = self.library(|l| l.download(chapter)).ok()??;
        (there.state == DownloadState::There).then(|| self.downloads.folder.join(there.file))
    }

    /// The user removed the file from the card.
    pub(crate) fn download_is_gone(&mut self, chapter: i64) {
        log::line("a downloaded chapter's file is gone");
        if self.library(|l| l.forget_downloads(&[chapter])).is_ok() {
            self.downloads_changed();
        }
    }

    /// What the settings want when a chapter is being read: the next ones on the card, and this one removed once it is read.
    pub(crate) fn download_while_reading(&mut self, chapter: i64, finished: bool) -> Result<(), Fail> {
        let keep = self.setting("downloads_keep_read", 0).max(0) as usize;
        let left: Vec<i64> = self.downloads.read.extract_if(.., |c| *c != chapter).collect();
        self.remove_read(left)?;
        if keep > 0 {
            // Back at one that was to go: now it is the last one read.
            self.downloads.read.clear();
        }
        if finished && self.is_on("downloads_remove_read") {
            let gone = self.chapter_before(chapter, keep)?;
            self.downloads.read.extend(gone.filter(|c| !self.downloads.read.contains(c)));
        }
        let ahead = self.setting("downloads_ahead", 0).max(0) as usize;
        if ahead == 0 {
            return Ok(());
        }
        let (now, manga) = self.stored_chapter(chapter)?;
        if manga.favorite_at.is_none() || manga.source == SOURCE {
            return Ok(());
        }
        let chapters: Vec<Chapter> = in_reading_order(self.library(|l| l.chapters(manga.id))?, manga.chapter_flags);
        let languages = self.languages();
        let mut at = chapters.iter().position(|c| c.id == now.id);
        let mut wanted = Vec::new();
        for _ in 0..ahead {
            at = at.and_then(|i| step(&chapters, i, true, &languages));
            wanted.extend(at.map(|i| &chapters[i]).filter(|c| c.download.is_none() && !c.read).map(|c| c.id));
        }
        if !wanted.is_empty() {
            self.library(|l| l.queue_downloads(&wanted))?;
            self.downloads_changed();
        }
        Ok(())
    }

    /// The chapter so many before this one, as someone reads them: each once, however many translations there are.
    fn chapter_before(&mut self, chapter: i64, count: usize) -> Result<Option<i64>, Fail> {
        if count == 0 {
            return Ok(Some(chapter));
        }
        let (_, manga) = self.stored_chapter(chapter)?;
        let chapters = in_reading_order(self.library(|l| l.chapters(manga.id))?, manga.chapter_flags);
        let languages = self.languages();
        let mut at = chapters.iter().position(|c| c.id == chapter);
        for _ in 0..count {
            at = at.and_then(|i| step(&chapters, i, false, &languages));
        }
        Ok(at.map(|i| chapters[i].id))
    }

    /// Without those of manga whose downloads are never to go by themselves.
    fn unprotected(&mut self, mut which: Vec<Download>) -> Result<Vec<Download>, Fail> {
        let manga = self.wanted("downloads_remove", which.iter().map(|d| d.manga).collect())?;
        which.retain(|d| manga.contains(&d.manga));
        Ok(which)
    }

    /// What the settings want for chapters that an update of the library found.
    pub(crate) fn download_new(&mut self, manga: i64, new: &[i64]) -> Result<(), Fail> {
        if new.is_empty() || !self.is_on("downloads_new") {
            return Ok(());
        }
        let manga = self.stored_manga(manga)?;
        // It may have left the library since the update began.
        if manga.favorite_at.is_none() || self.wanted("downloads_new", HashSet::from([manga.id]))?.is_empty() {
            return Ok(());
        }
        let chapters = in_reading_order(self.library(|l| l.chapters(manga.id))?, manga.chapter_flags);
        let wanted = worth_downloading(&chapters, new, &self.languages(), self.is_on("downloads_new_unread"));
        if !wanted.is_empty() {
            self.library(|l| l.queue_downloads(&wanted))?;
            self.downloads_changed();
        }
        Ok(())
    }

    /// The user marked these chapters, or all of these manga, as read.
    pub(crate) fn marked_as_read(&mut self, chapters: &[i64], manga: &[i64]) -> Result<(), Fail> {
        if !self.is_on("downloads_remove_marked") {
            return Ok(());
        }
        let mut there = self.library(|l| l.downloads(None))?;
        there.retain(|d| d.read && !d.bookmark && (chapters.contains(&d.chapter) || manga.contains(&d.manga)));
        let there = self.unprotected(there)?;
        if there.is_empty() { Ok(()) } else { self.remove_downloads(there).map(drop) }
    }

    /// The reader was closed.
    pub(crate) fn reading_ended(&mut self) -> Result<(), Fail> {
        let left = std::mem::take(&mut self.downloads.read);
        self.remove_read(left)
    }

    fn remove_read(&mut self, chapters: Vec<i64>) -> Result<(), Fail> {
        let mut gone = Vec::new();
        for chapter in chapters {
            gone.extend(self.library(|l| l.download(chapter))?.filter(|d| d.state == DownloadState::There && d.read && !d.bookmark));
        }
        let gone = self.unprotected(gone)?;
        if gone.is_empty() { Ok(()) } else { self.remove_downloads(gone).map(drop) }
    }
}

/// Puts a page that was fetched where it is wanted: with the others that were read, and to the chapter being downloaded.
pub(crate) fn keep_page(bytes: &[u8], cache: Option<(&Cache, &str)>, part: Option<&Path>) -> Option<Result<u64, String>> {
    if let Some((cache, key)) = cache {
        if let Err(e) = cache.put(key, bytes) {
            log::line(&format!("an image was not kept: {e}"));
        }
    }
    part.map(|to| write_part(to, bytes).map(|()| bytes.len() as u64).map_err(|e| e.to_string()))
}
