//! Finding, keeping and reading manga.
//!
//! | Request | Events |
//! |---|---|
//! | `browse` with `source`, `list`: `popular`, `latest` or `search`, `query`, `filters`, `page`; `fresh`: not what is kept (kept_lists.rs) | `manga`: a list of `id`, `title`, `favorite`; `more` |
//! | `filters` with `source` | `filters`: a list to show, change and give back to `browse` |
//! | `manga` with `id`, `refresh`: ask the source | `manga` (below) |
//! | `favorite` with `manga` (one id or several), `on`; when they leave, `downloads`: true deletes what is on the card and in the queue too | `done` |
//! | `flags` with `manga`, and `chapters` or `reader`: Mihon's numbers | `manga` |
//! | `hide_groups` with `manga`, `groups`: the names of all that are to be hidden, the others are shown | `manga` |
//! | `chapter_defaults` with `manga`, `library`: new manga get this one's order and filter, and if wanted those in the library | `done` |
//! | `reset_reading`: no manga is read in a way of its own any more | `done` |
//! | `read` with `chapters` (ids), or `manga` (one id or several) for all their chapters, `on` | `done` |
//! | `bookmark` with `chapters` (ids), `on` | `done` |
//! | `library` with `sort`: `title`, `added`, `read`, `checked` (when its source was asked last), `unread`, `chapters`, `latest` (its latest chapter), `found` (when one was found), `score` (the mean of those at the services; without one last) or `random` with `seed`: the same number gives the same order; `down`, `query` (searching.rs), `local`: what the user calls the source of local files, and perhaps `source`, `category` or `tab` (categories.rs) with `each` (sorting.rs), `downloaded`, `unread`, `started`, `bookmarked`, `completed`, and `tracked_` with the name of a service where someone is logged in (tracking/mod.rs): true for only those, false for only the others | `library`: a list of `id`, `title`, `unread`, `last_read` (a chapter's name, or null), `started`, `downloaded` (how many chapters), `language` (of its source, or null); `total`: how many there are without `query` and the filters; `sort` and `down` as it is sorted; `trackers`: where someone is logged in, each `service` and `name`; `for_sources`: what of `query` a source can be asked for |
//! | `history` with `before`, and perhaps `query`: words in the manga's title | `history`: a list, newest first; `more` |
//! | `forget` with `chapter`, or `manga`, or none for all | `done` |
//! | `pages` with `chapter` | `pages` with `count`, and `chapter`, `previous`, `next`, `manga`, `online`; `skipped` in `chapter` and `next`: how many are missing before it |
//! | `progress` with `chapter`, `page`, `finished`, `seconds` | `done` |
//! | `reading_ended`: the reader was closed | `done` |
//! | `image` with `kind`: `cover` and `manga`; `page`, `chapter` and `index`; `icon` and `package`; or `listed` and `address` (tracking/mod.rs). `fresh`: not from the card | `image` with data |
//! | `ahead` with `chapter`, `from`, `count`: loads pages onto the card, in place of the last such request | `done` |
//!
//! `manga` holds what is stored about it, its `chapters` in the order to show them, and `next`: the chapter to continue with. `missing`:
//! how many chapters the source left out, and `skipped` in a chapter: how many of them before it (missing.rs). Both only where the order
//! goes by number or source, and not with the setting `hide_missing`. `unreadable`: files that can't be opened, each with `name` and `why`, a code. `expected`: a
//! moment of the day on which the next one is likely to come (expected.rs), or null. `old`: a visit should ask the source. `others`: sources from which the library has a manga of the same title.
//!
//! With the setting `downloaded_only`, `chapters`, `next` and `previous` have only what is on the card. Local files always are. `library`
//! doesn't know of it: the interface asks for `downloaded` then, because moving manga must see all of them.
//!
//! `groups`: who made its chapters, each with `name`, `chapters` and `hidden`: the user doesn't want to see them. Their chapters are in no
//! list and no count but `hidden`. `begun`: some chapter was read, hidden or not. `notes`: the user's, and `notes_shown` without the marks
//! that Mihon puts into them. `own_cover`: the user chose its cover (pictures.rs).
//!
//! `incognito`: the manga's extension leaves no trace (incognito.rs). In `pages`, `manga` has it too, and there the mode for the whole app counts as well.
//!
//! With `parts`, long lists of manga (`browse`) and chapters (`manga`, `flags`) come as several events `part`, and what is left in
//! the last one, so that the interface can draw in between.

use crate::following::{next_chapter, step, Languages};
use crate::app::App;
use crate::cache::{key, Cache};
use crate::downloads::ids;
use crate::kept_lists::{send_list, Which};
use crate::limits::{HISTORY, LIST_PART, MANGA_OLD};
use crate::local::SOURCE;
use crate::searching::Search;
use crate::network::{get, spent, Stop};
use crate::page_loads::Place;
use crate::{chapter_names, lock, log, missing, titles, Fail, Reply};
use asobi_db::{now_ms, Chapter, DownloadState, ChapterInfo, LibraryEntry, Manga, MangaInfo, Merged};
use asobi_engine::{Error, Extension, Page};
use serde_json::{json, Value};
use std::cmp::Ordering::Equal;
use std::collections::{hash_map::Entry, HashMap};
use std::sync::Arc;
use std::time::{Duration, Instant};

// Mihon's bits for how chapters are shown, so that a backup fits.
const ASCENDING: i64 = 0x1;
const ONLY_UNREAD: i64 = 0x2;
const ONLY_READ: i64 = 0x4;
const ONLY_DOWNLOADED: i64 = 0x8;
const NOT_DOWNLOADED: i64 = 0x10;
const ONLY_BOOKMARKED: i64 = 0x20;
const NOT_BOOKMARKED: i64 = 0x40;
const SORT_BY: i64 = 0x300;
const BY_NUMBER: i64 = 0x100;
const BY_DATE: i64 = 0x200;
const BY_NAME: i64 = 0x300;
/// All of these. Mihon has other bits, which we keep for it.
const HOW_SHOWN: i64 = 0x37F;

/// What the library can be narrowed down to: only those that fit, or only those that don't.
type Fits = fn(&LibraryEntry) -> bool;
const FILTERS: &[(&str, Fits)] = &[
    // Files on the card are as good as downloaded.
    ("downloaded", |e| e.downloaded > 0 || e.manga.source == SOURCE),
    ("unread", |e| e.manga.unread > 0),
    ("started", started),
    ("bookmarked", |e| e.bookmarked),
    ("completed", |e| e.manga.info.status == COMPLETED),
];
pub(crate) const COMPLETED: i64 = 2;

pub(crate) fn started(e: &LibraryEntry) -> bool {
    e.manga.unread < e.manga.chapters || e.last_read_at.is_some()
}

/// A place among others that looks like chance, and is the same each time for one seed (SplitMix64).
pub(crate) fn shuffled(id: i64, seed: i64) -> u64 {
    let mut x = (id as u64).wrapping_add((seed as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

pub(crate) fn stored(m: asobi_engine::Manga) -> MangaInfo {
    MangaInfo {
        url: m.url,
        title: m.title.trim().into(),
        author: m.author,
        artist: m.artist,
        description: m.description,
        genre: m.genre,
        status: m.status,
        cover: m.cover,
        update_strategy: m.update_strategy,
        memo: m.memo,
    }
}

pub(crate) fn for_source(m: &MangaInfo) -> asobi_engine::Manga {
    let m = m.clone();
    asobi_engine::Manga {
        url: m.url,
        title: m.title,
        author: m.author,
        artist: m.artist,
        description: m.description,
        genre: m.genre,
        status: m.status,
        cover: m.cover,
        update_strategy: m.update_strategy,
        memo: m.memo,
    }
}

fn stored_chapter(c: asobi_engine::Chapter, title: &str) -> ChapterInfo {
    ChapterInfo {
        number: if c.number >= 0.0 { c.number } else { chapter_names::number(&c.name, title) },
        name: chapter_names::short(&c.name, title),
        url: c.url,
        scanlators: c.scanlator,
        date_upload: c.date_upload,
        memo: c.memo,
    }
}

pub(crate) fn chapter_for_source(c: &ChapterInfo) -> asobi_engine::Chapter {
    let c = c.clone();
    asobi_engine::Chapter {
        url: c.url,
        name: c.name,
        scanlator: c.scanlators,
        number: c.number,
        date_upload: c.date_upload,
        memo: c.memo,
    }
}

/// From the first chapter to the newest, whatever the user sorts by. `chapters` come in the source's order: newest first.
pub(crate) fn in_reading_order(mut chapters: Vec<Chapter>, flags: i64) -> Vec<Chapter> {
    chapters.reverse();
    match flags & SORT_BY {
        BY_NUMBER => chapters.sort_by(|a, b| a.info.number.partial_cmp(&b.info.number).unwrap_or(Equal)),
        BY_DATE => chapters.sort_by_key(|c| c.info.date_upload),
        BY_NAME => chapters.sort_by_cached_key(|c| c.info.name.to_lowercase()),
        _ => {}
    }
    chapters
}

fn shown(c: &Chapter, flags: i64) -> bool {
    let there = c.download == Some(DownloadState::There);
    !(flags & ONLY_UNREAD != 0 && c.read
        || flags & ONLY_READ != 0 && !c.read
        || flags & ONLY_DOWNLOADED != 0 && !there
        || flags & NOT_DOWNLOADED != 0 && there
        || flags & ONLY_BOOKMARKED != 0 && !c.bookmark
        || flags & NOT_BOOKMARKED != 0 && c.bookmark)
}

/// Which of the user's filters for chapters mean something here: whether they are downloaded doesn't for files on the card.
/// `downloaded`: the whole app shows only those.
fn filters(m: &Manga, downloaded: bool) -> i64 {
    let others = m.chapter_flags & !(ONLY_DOWNLOADED | NOT_DOWNLOADED);
    match m.source {
        SOURCE => others,
        _ if downloaded => others | ONLY_DOWNLOADED,
        _ => m.chapter_flags,
    }
}

/// What isn't on the card counts as hidden: never the next one, but it still says how far the user is.
fn only_downloaded(chapters: &[Chapter]) -> Vec<Chapter> {
    chapters.iter().map(|c| Chapter { hidden: c.hidden || c.download != Some(DownloadState::There), ..c.clone() }).collect()
}

/// Who made these chapters, by name, and whether the user hid them. Also those who were hidden and have none now.
fn groups(chapters: &[Chapter], hidden: &[String]) -> Value {
    let mut count: HashMap<&str, usize> = hidden.iter().map(|g| (g.as_str(), 0)).collect();
    for c in chapters.iter().filter(|c| !c.info.scanlators.trim().is_empty()) {
        *count.entry(&c.info.scanlators).or_default() += 1;
    }
    let mut all: Vec<_> = count.into_iter().collect();
    all.sort_by_cached_key(|(name, _)| (titles::sort_key(name), name.to_string()));
    all.into_iter().map(|(name, n)| json!({ "name": name, "chapters": n, "hidden": hidden.iter().any(|h| h == name) })).collect()
}

fn genres(m: &Manga) -> Vec<&str> {
    m.info.genre.split(',').map(str::trim).filter(|g| !g.is_empty()).collect()
}

/// A manga's details and chapters. On the extension's thread.
pub(crate) fn ask_for_update(extension: Result<&Extension, &Error>, m: &Manga) -> Result<(asobi_engine::Manga, Vec<asobi_engine::Chapter>), Error> {
    extension.map_err(Error::clone).and_then(|e| e.update(m.source, &for_source(&m.info)))
}

/// Whether a visit should ask the source: when something is missing, or after a day. The console's clock may have been set back.
pub(crate) fn is_old(m: &Manga, now: i64) -> bool {
    let age = now - m.asked_at;
    // Files are looked at each time: there is no site to be spared.
    m.source == SOURCE || !m.initialized || !m.has_chapters() || !(0..MANGA_OLD.as_millis() as i64).contains(&age)
}

/// In parts if the interface can take them: it draws between two of them.
pub(crate) fn send_manga(reply: &Reply, facts: Result<Value, Fail>, parts: bool) {
    let mut facts = match facts {
        Ok(facts) => facts,
        Err(fail) => return reply.fail(&fail),
    };
    let flags = facts["chapter_flags"].clone();
    if let Some(chapters) = facts["chapters"].as_array_mut().filter(|_| parts) {
        let mut all = std::mem::take(chapters).into_iter();
        while all.len() > LIST_PART {
            let part: Vec<Value> = all.by_ref().take(LIST_PART).collect();
            reply.send("part", json!({ "chapters": part, "chapter_flags": flags }));
        }
        *chapters = all.collect();
    }
    reply.send("manga", facts);
}

fn chapter_json(c: &Chapter) -> Value {
    json!({ "id": c.id, "name": c.info.name, "number": c.info.number, "scanlators": c.info.scanlators, "date": c.info.date_upload,
        "read": c.read, "bookmark": c.bookmark, "page": c.last_page, "download": c.download.map(crate::downloads::state) })
}

/// Fetches an image unless the card has it. `find` gets it from elsewhere and gives it to the function it is handed.
fn from_card(app: &App, cache: &Cache, reply: Reply, key: String, fresh: bool, find: impl FnOnce(Reply, Keep) + Send + 'static) {
    let keep = Keep { cache: cache.clone(), key, pool: app.pool.clone() };
    app.pool.run(reply.stop.clone(), move |_| match keep.cache.get(&keep.key).filter(|_| !fresh) {
        Some(bytes) => reply.data("image", bytes),
        None => find(reply, keep),
    });
}

/// How long each step of an answer took, for the log.
struct Steps {
    last: Instant,
    text: String,
}

impl Steps {
    fn start() -> Steps {
        Steps { last: Instant::now(), text: String::new() }
    }
    fn took(&mut self) -> Duration {
        std::mem::replace(&mut self.last, Instant::now()).elapsed()
    }
    fn add(&mut self, what: &str, time: Duration) {
        self.text += &format!(", {what} {} ms", time.as_millis());
    }
    /// Until now it waited for the extension: to be opened, or to finish something else.
    fn extension_starts(&mut self) {
        let time = self.took();
        self.add("waited", time);
    }
    /// On the extension's thread.
    fn extension_done(&mut self) {
        let (time, site, paused) = (self.took(), spent(), asobi_engine::paused());
        self.add(&format!("site ({} requests, {} KB)", site.requests, site.bytes / 1024), site.time);
        // So as not to ask the site too often.
        self.add("pauses", paused);
        self.add("extension", time.saturating_sub(site.time + paused));
    }
    fn library_starts(&mut self) {
        let time = self.took();
        self.add("queue", time);
    }
    fn log(mut self, what: &str) {
        let time = self.took();
        self.add("library", time);
        log::line(&format!("steps of {what}{}", self.text));
    }
}

struct Keep {
    cache: Cache,
    key: String,
    pool: crate::pool::Pool,
}

impl Keep {
    fn end(self, reply: &Reply, result: Result<Vec<u8>, Fail>) {
        let bytes = match result.and_then(picture) {
            Ok(bytes) => bytes,
            Err(fail) => return reply.fail(&fail),
        };
        reply.data("image", bytes.clone());
        // Not on this thread: it may be an extension's, and the card is slow.
        asobi_engine::hand_over(bytes.capacity());
        self.pool.run(Stop::default(), move |_| {
            if let Err(e) = self.cache.put(&self.key, &bytes) {
                log::line(&format!("an image was not kept: {e}"));
            }
        });
    }
}

impl App {
    /// The extension that runs a source, or why there is none.
    pub(crate) fn package_of(&self, source: i64) -> Result<String, Fail> {
        self.sources.get(&source).map(|s| s.package.clone()).ok_or_else(|| Fail::new("not_installed"))
    }

    pub(crate) fn stored_manga(&mut self, id: i64) -> Result<Manga, Fail> {
        self.library(|l| l.manga(id))?.ok_or_else(|| Fail::new("not_found"))
    }

    pub(crate) fn stored_chapter(&mut self, id: i64) -> Result<(Chapter, Manga), Fail> {
        let chapter = self.library(|l| l.chapter(id))?.ok_or_else(|| Fail::new("not_found"))?;
        let manga = self.stored_manga(chapter.manga)?;
        Ok((chapter, manga))
    }

    /// Gives the request back when it isn't one of these.
    pub(crate) fn reading_request(&mut self, name: &str, reply: Reply, r: &Value) -> Option<Reply> {
        let id = |key: &str| r[key].as_i64().unwrap_or_default();
        let done = |result: Result<(), Fail>, reply: &Reply| reply.end("done", result.map(|()| json!({})));
        match name {
            "browse" if id("source") == SOURCE => self.browse_local(reply, r),
            "browse" => self.browse(reply, r),
            "filters" if id("source") == SOURCE => reply.send("filters", json!({ "filters": [] })),
            "filters" => {
                let source = id("source");
                match self.package_of(source) {
                    Err(fail) => reply.fail(&fail),
                    Ok(package) => self.workers.run(&package, reply.stop.clone(), move |e| {
                        let filters = e.map_err(Error::clone).and_then(|e| e.filters(source));
                        reply.end("filters", filters.map(|f| json!({ "filters": f })).map_err(Fail::from));
                    }),
                }
            }
            "manga" if r["refresh"] == true => self.refresh(reply, id("id"), r["parts"] == true),
            "manga" => {
                let facts = self.manga_facts(id("id"));
                send_manga(&reply, facts, r["parts"] == true);
            }
            "favorite" => {
                let (manga, on) = (ids(&r["manga"]), r["on"] == true);
                let gone = if !on && r["downloads"] == true { self.drop_downloads(&manga) } else { Ok(()) };
                done(gone.and_then(|()| self.library(|l| l.set_favorites(&manga, on))), &reply);
            }
            "flags" => {
                let manga = id("manga");
                let result = self.library(|l| {
                    if let Some(flags) = r["chapters"].as_i64() {
                        l.set_chapter_flags(manga, flags)?;
                    }
                    if let Some(flags) = r["reader"].as_i64() {
                        l.set_reader_flags(manga, flags)?;
                    }
                    Ok(())
                });
                let facts = result.and_then(|()| self.manga_facts(manga));
                send_manga(&reply, facts, r["parts"] == true);
            }
            "hide_groups" => {
                let (manga, groups) = (id("manga"), r["groups"].as_array().into_iter().flatten().filter_map(|g| Some(g.as_str()?.to_string())).collect::<Vec<_>>());
                let facts = self.stored_manga(manga).and_then(|_| self.library(|l| l.set_hidden_groups(manga, &groups))).and_then(|()| self.manga_facts(manga));
                send_manga(&reply, facts, r["parts"] == true);
            }
            "chapter_defaults" => {
                let flags = self.stored_manga(id("manga")).map(|m| m.chapter_flags & HOW_SHOWN);
                let set = flags.and_then(|f| self.library(|l| l.set_all_chapter_flags(f, HOW_SHOWN, r["library"] == true)).map(|()| f));
                match set {
                    Ok(flags) => self.set(reply, &json!({ "chapter_flags": flags })),
                    Err(fail) => reply.fail(&fail),
                }
            }
            "reset_reading" => done(self.library(|l| l.reset_reader_flags()), &reply),
            "read" => {
                let (manga, on) = (ids(&r["manga"]), r["on"] == true);
                let chapters = ids(&r["chapters"]);
                let marked = self.library(|l| if manga.is_empty() { l.set_read(&chapters, on) } else { l.set_manga_read(&manga, on) });
                done(marked.and_then(|()| if on { self.track_read(&chapters, &manga).and_then(|()| self.marked_as_read(&chapters, &manga)) } else { Ok(()) }), &reply);
            }
            "bookmark" => done(self.library(|l| l.set_bookmark(&ids(&r["chapters"]), r["on"] == true)), &reply),
            "reading_ended" => {
                self.local.close();
                done(self.reading_ended(), &reply);
            }
            "ahead" => match self.stored_chapter(id("chapter")) {
                // They are on the card.
                Ok((_, manga)) if manga.source == SOURCE => reply.send("done", json!({})),
                Ok((chapter, manga)) => {
                    let place = self.place(&chapter, &manga);
                    self.ahead(reply, place, id("from").max(0) as usize, id("count").max(0) as usize);
                }
                Err(fail) => reply.fail(&fail),
            },
            "library" => {
                let facts = self.library_facts(r);
                reply.end("library", facts);
            }
            "history" => {
                let before = r["before"].as_i64().unwrap_or(i64::MAX);
                let query = r["query"].as_str().unwrap_or_default().trim().to_lowercase();
                let list = self.library(|l| l.history(before, HISTORY, |h| h.title.to_lowercase().contains(&query)));
                reply.end("history", list.map(|list| {
                    let more = list.len() == HISTORY;
                    let list: Value = (list.iter())
                        .map(|h| {
                            json!({ "manga": h.manga, "chapter": h.chapter, "title": h.title, "name": h.chapter_name,
                                "number": h.chapter_number, "page": h.last_page, "read": h.read, "at": h.read_at })
                        })
                        .collect();
                    json!({ "history": list, "more": more })
                }));
            }
            "forget" => {
                let forgotten = self.library(|l| match r["chapter"].as_i64() {
                    Some(chapter) => l.forget_reading(chapter),
                    None => l.forget_history(r["manga"].as_i64()),
                });
                done(forgotten, &reply);
            }
            "pages" => self.pages(reply, id("chapter")),
            // Nothing is downloaded ahead or removed then either.
            "progress" if self.incognito => done(Ok(()), &reply),
            "progress" => {
                // With a fraction: the rest of a second at each save adds up.
                let (page, milliseconds) = (id("page"), (r["seconds"].as_f64().unwrap_or_default() * 1000.0).round() as i64);
                let (chapter, finished) = (id("chapter"), r["finished"] == true);
                match self.stored_chapter(chapter) {
                    Ok((_, manga)) if self.is_incognito(manga.source) => {
                        reply.send("done", json!({}));
                        return None;
                    }
                    _ => {}
                }
                let saved = self.library(|l| l.save_progress(chapter, page, finished, milliseconds));
                let saved = saved.and_then(|()| if finished { self.mark_copies(chapter).and_then(|()| self.track_read(&[chapter], &[])) } else { Ok(()) });
                done(saved.and_then(|()| self.download_while_reading(chapter, finished)), &reply);
            }
            "image" => self.image(reply, r),
            _ => return Some(reply),
        }
        None
    }

    fn browse(&mut self, reply: Reply, r: &Value) {
        let source = r["source"].as_i64().unwrap_or_default();
        let (package, version) = match self.sources.get(&source) {
            Some(s) => (s.package.clone(), s.version.to_string()),
            None => return reply.error("not_installed"),
        };
        let page = r["page"].as_u64().unwrap_or(1).max(1) as u32;
        let parts = r["parts"] == true;
        let list = r["list"].as_str().unwrap_or_default().to_string();
        let (query, filters) = (r["query"].as_str().unwrap_or_default().to_string(), r["filters"].clone());
        let settings = self.workers.preferences(&package);
        let about = ["list", &source.to_string(), &list, &query, &filters.to_string(), &version, &settings];
        let which = Which::new(&about, list == "latest", page as usize);
        let kept = which.clone();
        let ask = move |app: &mut App, reply: Reply| app.ask_for_list(reply, &package, source, (list, query, filters), which, parts);
        if r["fresh"] == true {
            ask(self, reply);
        } else {
            self.kept_list(reply, kept, parts, ask);
        }
    }

    fn ask_for_list(&mut self, reply: Reply, package: &str, source: i64, what: (String, String, Value), which: Which, parts: bool) {
        let (list, query, filters) = what;
        let page = which.page as u32;
        let back = self.back.clone();
        let mut steps = Steps::start();
        self.workers.run(package, reply.stop.clone(), move |extension| {
            steps.extension_starts();
            let found = extension.map_err(Error::clone).and_then(|e| match list.as_str() {
                "latest" => e.latest(source, page),
                "search" => e.search(source, &query, &filters, page),
                _ => e.popular(source, page),
            });
            steps.extension_done();
            let found = match found {
                Ok(found) => found,
                Err(e) => return reply.fail(&e.into()),
            };
            back.run(move |app| {
                steps.library_starts();
                let list: Vec<MangaInfo> = found.manga.into_iter().map(stored).filter(|m| !m.url.is_empty()).collect();
                let rows = app.library(|l| l.remember(source, &list));
                match rows {
                    Ok(rows) => {
                        send_list(&reply, &rows, found.has_next, parts);
                        app.keep_list_page(&which, &rows, found.has_next);
                    }
                    Err(fail) => reply.fail(&fail),
                }
                steps.log(&format!("page {page} of a list, {} manga", list.len()));
            });
        });
    }

    pub(crate) fn languages(&self) -> Languages {
        let chosen = self.settings["values"]["languages"].as_array();
        let chosen: Vec<String> = chosen.into_iter().flatten().filter_map(|l| Some(l.as_str()?.to_string())).collect();
        Languages(if chosen.is_empty() { vec!["en".into()] } else { chosen })
    }

    /// If the user wants that: the same chapter by others is read as well.
    fn mark_copies(&mut self, chapter: i64) -> Result<(), Fail> {
        if !self.is_on("read_copies") {
            return Ok(());
        }
        let (read, manga) = self.stored_chapter(chapter)?;
        let number = read.info.number;
        let same: Vec<i64> = (self.library(|l| l.chapters(manga.id))?.iter())
            .filter(|c| number >= 0.0 && c.info.number == number && !c.read)
            .map(|c| c.id)
            .collect();
        if same.is_empty() { Ok(()) } else { self.library(|l| l.set_read(&same, true)) }
    }

    pub(crate) fn manga_facts(&mut self, id: i64) -> Result<Value, Fail> {
        let m = self.stored_manga(id)?;
        let (source, language) = self.name_of(m.source)?;
        // Where else the library has it from. Only of interest before it is added.
        let mut others = Vec::new();
        if m.favorite_at.is_none() {
            for (_, source) in self.library(|l| l.same_title(id))? {
                others.push(self.name_of(source)?.0);
            }
        }
        let flags = m.chapter_flags;
        let downloads = self.library(|l| l.download_states(id))?.len();
        let mut chapters = in_reading_order(self.library(|l| l.chapters(id))?, flags);
        let groups = groups(&chapters, &self.library(|l| l.hidden_groups(id))?);
        let begun = chapters.iter().any(|c| c.read);
        let downloaded = m.source != SOURCE && self.is_on("downloaded_only");
        let next = |chapters: &[Chapter], languages| next_chapter(chapters, languages).map(|c| json!({ "id": c.id, "name": c.info.name, "page": c.last_page }));
        let next = if downloaded { next(&only_downloaded(&chapters), &self.languages()) } else { next(&chapters, &self.languages()) };
        chapters.retain(|c| !c.hidden);
        let says_missing = matches!(flags & SORT_BY, 0 | BY_NUMBER) && !self.is_on("hide_missing");
        let gaps = if says_missing { missing::before_each(&chapters) } else { vec![0; chapters.len()] };
        let mut list = Vec::with_capacity(chapters.len());
        let mut skipped = 0;
        for (c, gap) in chapters.iter().zip(gaps) {
            // A gap before a hidden chapter is told at the next one.
            skipped += gap;
            if shown(c, filters(&m, downloaded)) {
                let mut c = chapter_json(c);
                c["skipped"] = std::mem::take(&mut skipped).into();
                list.push(c);
            }
        }
        if flags & ASCENDING == 0 {
            list.reverse();
        }
        Ok(json!({ "id": id, "source": m.source, "source_name": source, "language": language,
            "installed": m.source == SOURCE || self.sources.contains_key(&m.source), "unreadable": self.local.unreadable(id), "title": m.info.title, "author": m.info.author,
            "artist": m.info.artist, "description": plain_text(&m.info.description), "genres": genres(&m), "status": m.info.status,
            "favorite": m.favorite_at.is_some(), "complete": m.initialized, "old": is_old(&m, now_ms()), "total": m.chapters, "unread": m.unread,
            "missing": if says_missing { missing::in_all(&chapters) } else { 0 }, "downloads": downloads, "chapter_flags": flags, "reader_flags": m.reader_flags, "chapters": list, "next": next,
            "expected": self.expected(&m, &chapters), "others": others, "groups": groups, "hidden": m.hidden, "begun": begun,
            "notes": m.notes, "notes_shown": plain_text(&m.notes), "own_cover": !m.own_cover.is_empty(),
            "incognito": self.is_incognito(m.source) }))
    }

    /// A source's name and language. Files on the card have none: what they are called is up to the interface.
    pub(crate) fn name_of(&mut self, source: i64) -> Result<(String, String), Fail> {
        if source == SOURCE { Ok(Default::default()) } else { Ok(self.library(|l| l.source_name(source))?.unwrap_or_default()) }
    }

    fn refresh(&mut self, reply: Reply, id: i64, parts: bool) {
        let found = self.stored_manga(id).and_then(|m| {
            if m.source == SOURCE {
                return Ok((String::new(), m));
            }
            Ok((self.package_of(m.source)?, m))
        });
        let (package, manga) = match found {
            Ok(found) => found,
            Err(fail) => return reply.fail(&fail),
        };
        if manga.source == SOURCE {
            return self.refresh_local(reply, manga, parts);
        }
        let back = self.back.clone();
        let mut steps = Steps::start();
        self.workers.run(&package, reply.stop.clone(), move |extension| {
            steps.extension_starts();
            let update = ask_for_update(extension, &manga);
            steps.extension_done();
            let (details, chapters) = match update {
                Ok(update) => update,
                Err(e) => return reply.fail(&e.into()),
            };
            back.run(move |app| {
                steps.library_starts();
                let count = chapters.len();
                let facts = app.take_update(&manga, details, chapters).and_then(|_| app.manga_facts(id));
                send_manga(&reply, facts, parts);
                steps.log(&format!("a manga, {count} chapters"));
            });
        });
    }

    /// Writes down what a source said about a manga.
    pub(crate) fn take_update(&mut self, m: &Manga, details: asobi_engine::Manga, chapters: Vec<asobi_engine::Chapter>) -> Result<Merged, Fail> {
        let details = stored(details);
        let title = if details.title.is_empty() { &m.info.title } else { &details.title };
        let chapters: Vec<_> = chapters.into_iter().map(|c| stored_chapter(c, title)).collect();
        // A new one starts as the user wants all of them, unless a backup brought its own.
        let flags = self.settings["values"]["chapter_flags"].as_i64().filter(|_| !m.initialized && m.chapter_flags == 0);
        let merged = self.library(|l| {
            if let Some(flags) = flags {
                l.set_chapter_flags(m.id, flags & HOW_SHOWN)?;
            }
            l.set_details(m.id, &details)?;
            l.merge_chapters(m.id, &chapters)
        })?;
        self.link_downloads(m.id);
        Ok(merged)
    }

    pub(crate) fn library_facts(&mut self, r: &Value) -> Result<Value, Fail> {
        let mut all = self.library_of(r)?;
        let total = all.len();
        let mut sources = HashMap::new();
        for e in &all {
            if let Entry::Vacant(new) = sources.entry(e.manga.source) {
                new.insert(self.library(|l| l.source_name(e.manga.source))?);
            }
        }
        let search = Search::new(r["query"].as_str().unwrap_or_default());
        if !search.is_empty() {
            let descriptions = if search.needs_descriptions() { self.library(|l| l.descriptions())? } else { HashMap::new() };
            let local = r["local"].as_str().unwrap_or_default();
            all.retain(|e| {
                let (source, language) = match &sources[&e.manga.source] {
                    _ if e.manga.source == SOURCE => (local, ""),
                    Some((name, language)) => (name.as_str(), language.as_str()),
                    None => ("", ""),
                };
                let description = descriptions.get(&e.manga.id).map(String::as_str).unwrap_or_default();
                search.fits(&e.manga, description, source, language)
            });
        }
        for (filter, fits) in FILTERS {
            if let Some(wanted) = r[*filter].as_bool() {
                all.retain(|e| fits(e) == wanted);
            }
        }
        // Nobody could switch such a filter off again after logging out, so it doesn't count then.
        let services = self.tracked_at();
        let wanted = services.iter().filter_map(|(key, _, number)| Some((*number, r[format!("tracked_{key}")].as_bool()?))).collect::<Vec<_>>();
        if !wanted.is_empty() {
            let links = self.library(|l| l.scores())?;
            let linked = |e: &LibraryEntry, service| links.get(&e.manga.id).is_some_and(|all| all.iter().any(|(s, _)| *s == service));
            all.retain(|e| wanted.iter().all(|(service, wanted)| linked(e, *service) == *wanted));
        }
        let tabs = self.only_tab(r, &mut all)?;
        let (sort, down) = self.sort_library(r, tabs["tab"].as_i64(), &mut all)?;
        let list: Value = all
            .iter()
            .map(|e| {
                let language = sources[&e.manga.source].as_ref().map(|(_, language)| language);
                json!({ "id": e.manga.id, "title": e.manga.info.title, "unread": e.manga.unread, "last_read": e.last_read,
                    "started": started(e), "downloaded": e.downloaded, "language": language })
            })
            .collect();
        let mut facts = json!({ "library": list, "total": total, "for_sources": search.for_sources(), "sort": sort, "down": down,
            "trackers": services.iter().map(|(key, name, _)| json!({ "service": key, "name": name })).collect::<Value>() });
        if let (Value::Object(facts), Value::Object(tabs)) = (&mut facts, tabs) {
            facts.extend(tabs);
        }
        Ok(facts)
    }

    fn pages(&mut self, reply: Reply, id: i64) {
        let found = self.stored_chapter(id).and_then(|(c, m)| {
            let whole = in_reading_order(self.library(|l| l.chapters(m.id))?, m.chapter_flags);
            let mut all = whole.clone();
            // As in Mihon: those the filter hides are left out unless the user wants them, and those by hidden groups always.
            // With "downloaded only", what isn't on the card is left out too, whatever the setting for the filter says.
            let (read, hidden) = (self.is_on("skip_read"), self.settings["values"]["skip_hidden"] != false);
            let downloaded = self.is_on("downloaded_only");
            let filter = match filters(&m, downloaded) {
                all if hidden => all,
                all if downloaded => all & ONLY_DOWNLOADED,
                _ => 0,
            };
            all.retain(|c| c.id == id || !(c.hidden || read && c.read || !shown(c, filter)));
            let at = all.iter().position(|c| c.id == id).unwrap_or_default();
            let languages = self.languages();
            let beside = |forward| step(&all, at, forward, &languages).map(|i| &all[i]);
            let place = |c: &Chapter| whole.iter().position(|o| o.id == c.id).unwrap_or_default();
            let by_number = matches!(m.chapter_flags & SORT_BY, 0 | BY_NUMBER);
            let after = |c: &Chapter, before: Option<&Chapter>| {
                let mut json = chapter_json(c);
                let skipped = before.filter(|_| by_number).map(|b| missing::on_the_way(&whole, place(b), place(c), &languages));
                json["skipped"] = skipped.unwrap_or(0).into();
                json
            };
            let (previous, next) = (beside(false), beside(true));
            let facts = json!({ "chapter": after(&c, previous), "previous": previous.map(chapter_json), "next": next.map(|n| after(n, Some(&c))),
                "manga": { "id": m.id, "title": m.info.title, "genres": genres(&m), "reader_flags": m.reader_flags,
                    "incognito": self.leaves_no_trace(m.source) },
                "online": m.source == SOURCE || self.online() });
            Ok((self.library(|l| l.download(id))?, c, m, facts))
        });
        let (download, chapter, manga, mut facts) = match found {
            Ok(found) => found,
            Err(fail) => return reply.fail(&fail),
        };
        if let Some(there) = download.filter(|d| d.state == DownloadState::There) {
            let (file, back) = (self.downloads.folder.join(there.file), self.back.clone());
            return self.pool.run(reply.stop.clone(), move |_| {
                if file.exists() {
                    facts["count"] = there.pages.into();
                    return reply.send("pages", facts);
                }
                back.run(move |app| {
                    app.download_is_gone(id);
                    app.pages(reply, id);
                });
            });
        }
        if manga.source == SOURCE {
            return self.local_pages(reply, chapter.info.url, facts);
        }
        let package = match self.package_of(manga.source) {
            Ok(package) => package,
            Err(fail) => return reply.fail(&fail),
        };
        if let Some(list) = self.list(id) {
            facts["count"] = list.pages.len().into();
            return reply.send("pages", facts);
        }
        let place = self.place(&chapter, &manga);
        let (workers, back, cache) = (self.workers.clone(), self.back.clone(), self.pages_on_card.clone());
        let (key, source, info) = (place.list_key(), place.source, place.info.clone());
        self.pool.run(reply.stop.clone(), move |_| {
            let end = move |reply: Reply, pages: Vec<Page>, new: bool| {
                back.run(move |app| {
                    facts["count"] = pages.len().into();
                    app.keep_list(&place, Arc::new(pages), new);
                    reply.send("pages", facts);
                });
            };
            let kept = cache.get(&key).and_then(|b| serde_json::from_slice::<Vec<Value>>(&b).ok()).filter(|l| !l.is_empty());
            if let Some(list) = kept {
                return end(reply, list.into_iter().map(Page::kept).collect(), false);
            }
            workers.run(&package, reply.stop.clone(), move |extension| {
                match extension.map_err(Error::clone).and_then(|e| e.pages(source, &info)) {
                    Err(e) => reply.fail(&e.into()),
                    Ok(pages) if pages.is_empty() => reply.error("empty"),
                    Ok(pages) => end(reply, pages, true),
                }
            });
        });
    }

    pub(crate) fn image(&mut self, reply: Reply, r: &Value) {
        let fresh = r["fresh"] == true;
        match r["kind"].as_str() {
            Some("cover") => match self.stored_manga(r["manga"].as_i64().unwrap_or_default()) {
                Ok(manga) if !manga.own_cover.is_empty() => self.own_cover(reply, manga, fresh),
                Ok(manga) => self.cover_of_source(reply, manga, fresh),
                Err(fail) => reply.fail(&fail),
            },
            Some("page") => {
                let index = r["index"].as_u64().unwrap_or_default() as usize;
                match self.stored_chapter(r["chapter"].as_i64().unwrap_or_default()) {
                    Ok((chapter, manga)) if manga.source == SOURCE => self.local_page(reply, chapter.info.url, index, fresh),
                    Ok((chapter, manga)) => {
                        let place = self.place(&chapter, &manga);
                        self.page(reply, place, index, fresh);
                    }
                    Err(fail) => reply.fail(&fail),
                }
            }
            Some("listed") => {
                let (address, pool) = (r["address"].as_str().unwrap_or_default().to_string(), self.pool.clone());
                if !address.starts_with("https://") {
                    return reply.error("bad_request");
                }
                from_card(self, &self.covers, reply, key(&["listed", &address]), fresh, move |reply, keep| {
                    pool.run(reply.stop.clone(), move |host| keep.end(&reply, get(host, &address, Vec::new())));
                });
            }
            Some("icon") => {
                let package = r["package"].as_str().unwrap_or_default();
                let mut offers = self.offers.iter().flat_map(|(_, offers)| offers);
                match offers.find(|o| o.package == package && !o.icon.is_empty()) {
                    None => reply.error("not_found"),
                    Some(offer) => {
                        let (address, pool) = (offer.icon.clone(), self.pool.clone());
                        from_card(self, &self.covers, reply, key(&["icon", &address]), fresh, move |reply, keep| {
                            pool.run(reply.stop.clone(), move |host| keep.end(&reply, get(host, &address, Vec::new())));
                        });
                    }
                }
            }
            _ => reply.error("bad_request"),
        }
    }

    pub(crate) fn cover_of_source(&mut self, reply: Reply, m: Manga, fresh: bool) {
        if m.source == SOURCE {
            return self.local_cover(reply, m.info.url);
        }
        let (source, address) = (m.source, m.info.cover);
        if address.is_empty() {
            return reply.error("empty");
        }
        let package = self.package_of(source).ok();
        let (workers, pool, headers) = (self.workers.clone(), self.pool.clone(), self.headers.clone());
        from_card(self, &self.covers, reply, key(&["cover", &address]), fresh, move |reply, keep| {
            let fetch = move |reply: Reply, headers: Vec<(String, String)>| {
                pool.run(reply.stop.clone(), move |host| {
                    let mut headers = headers;
                    if let Some(cookies) = asobi_engine::cookies_for(&address) {
                        headers.push(("Cookie".into(), cookies));
                    }
                    keep.end(&reply, get(host, &address, headers));
                });
            };
            let known = lock(&headers).get(&source).cloned();
            match (known, package) {
                (Some(known), _) => fetch(reply, known),
                (None, None) => fetch(reply, Vec::new()),
                (None, Some(package)) => workers.run(&package, reply.stop.clone(), move |extension| {
                    let found = extension.ok().and_then(|e| e.headers(source).ok());
                    // Only what the extension said: a failure may not last.
                    if let Some(found) = &found {
                        lock(&headers).insert(source, found.clone());
                    }
                    fetch(reply, found.unwrap_or_default());
                }),
            }
        });
    }

    pub(crate) fn place(&mut self, c: &Chapter, m: &Manga) -> Place {
        let package = self.package_of(m.source);
        let settings = package.as_ref().map(|p| self.workers.preferences(p)).unwrap_or_default();
        let there = c.download == Some(DownloadState::There);
        let file = there.then(|| self.downloaded_file(c.id)).flatten();
        Place { file, chapter: c.id, info: Arc::new(chapter_for_source(&c.info)), source: m.source, package, settings }
    }
}

/// What a source sent, if it is a picture.
pub(crate) fn picture(bytes: Vec<u8>) -> Result<Vec<u8>, Fail> {
    if bytes.is_empty() {
        return Err(Fail::new("empty"));
    }
    if let Some(start) = strange_start(&bytes) {
        log::line(&format!("not a picture we know ({} bytes): {start}", bytes.len()));
    }
    // Not kept, or it would come back the next time.
    if is_text(&bytes) { Err(Fail::new("not_a_picture")) } else { Ok(bytes) }
}

/// The first bytes of something that is none of the formats the app shows, for the log.
pub(crate) fn strange_start(bytes: &[u8]) -> Option<String> {
    let at = |i: usize, name: &[u8]| bytes.get(i..).is_some_and(|b| b.starts_with(name));
    let known = at(0, b"\xFF\xD8\xFF") || at(0, b"\x89PNG") || at(0, b"GIF8") || at(8, b"WEBP") || (at(4, b"ftyp") && at(8, b"avi"))
        || at(0, b"\xFF\x0A") || at(4, b"JXL ");
    (!known).then(|| bytes[..bytes.len().min(48)].escape_ascii().to_string())
}

/// A web page or a site's message.
fn is_text(bytes: &[u8]) -> bool {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes).trim_ascii_start();
    let start = bytes[..bytes.len().min(500)].to_ascii_lowercase();
    start.starts_with(b"{") || (start.starts_with(b"<") && start.windows(5).any(|w| w == b"<html"))
}

/// A description without the marks that sites put into it (Markdown, a little HTML), which the screen would show as they are.
fn plain_text(text: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let text = text.replace("\r\n", "\n").replace("<br>", "\n").replace("<br/>", "\n").replace("<br />", "\n");
    for line in text.lines() {
        let line = line.trim();
        let rule = line.len() >= 3 && ["-", "*", "_"].iter().any(|mark| line.replace(mark, "").trim().is_empty());
        let line = if rule { "" } else { line.trim_start_matches('#').trim_start() };
        let line = match line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            Some(rest) => format!("• {rest}"),
            None => line.to_string(),
        };
        let line = links(&line).replace("**", "").replace("__", "");
        // At most one empty line in a row, and none on top.
        if !line.is_empty() || lines.last().is_some_and(|l| !l.is_empty()) {
            lines.push(line);
        }
    }
    lines.join("\n").trim_end().to_string()
}

/// "[text](address)" becomes "text".
fn links(line: &str) -> String {
    let (mut out, mut rest) = (String::new(), line);
    while let Some(open) = rest.find('[') {
        let link = rest[open..].find("](").and_then(|middle| {
            let middle = open + middle;
            Some((middle, middle + rest[middle..].find(')')?))
        });
        // Another "[" before the end: only the inner one can be a link.
        match link {
            Some((middle, end)) if !rest[open + 1..middle].contains('[') => {
                out.push_str(&rest[..open]);
                out.push_str(&rest[open + 1..middle]);
                rest = &rest[end + 1..];
            }
            _ => {
                out.push_str(&rest[..=open]);
                rest = &rest[open + 1..];
            }
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Else an extension would seem to need more and more memory, until its requests end with an error (D37).
    #[test]
    fn sent_pages_no_longer_count() {
        let folder = std::env::temp_dir().join(format!("asobi-sent-{}", std::process::id()));
        let (events, sent) = std::sync::mpsc::channel();
        let host: crate::network::MakeHost = std::sync::Arc::new(|| Box::<crate::network::TestSites>::default());
        let (cache, pool, blobs) = (Cache::new(&folder, 1 << 30), crate::pool::Pool::new(&host, 4), crate::Blobs::default());
        let before = asobi_engine::thread_memory();
        for id in 0..50 {
            let reply = Reply { id, stop: Stop::default(), open: Default::default(), events: events.clone(), blobs: blobs.clone(), taker: Default::default() };
            let mut page = vec![0; 1 << 20];
            page[..4].copy_from_slice(b"\x89PNG");
            Keep { cache: cache.clone(), key: id.to_string(), pool: pool.clone() }.end(&reply, Ok(page));
        }
        assert_eq!((sent.try_iter().count(), crate::lock(&blobs).len()), (50, 50));
        let counted = asobi_engine::thread_memory().saturating_sub(before);
        assert!(counted < 1 << 20, "{counted}");
        pool.close();
        std::fs::remove_dir_all(&folder).unwrap();
    }

    fn chapter(id: i64, number: f64, read: bool, page: i64) -> Chapter {
        let info = ChapterInfo { url: id.to_string(), name: format!("c{id}"), scanlators: String::new(), number, date_upload: -id, memo: None };
        Chapter { id, manga: 1, info, order: id, read, bookmark: false, last_page: page, date_fetch: 0, download: None, hidden: false }
    }

    #[test]
    fn when_a_visit_asks_the_source() {
        const HOUR: i64 = 3600 * 1000;
        let now = 1_000_000 * HOUR;
        let manga = |initialized, chapters, asked_at| Manga { id: 1, source: 1, info: stored(Default::default()), favorite_at: None,
            reader_flags: 0, chapter_flags: 0, initialized, chapters, unread: 0, asked_at, hidden: 0, notes: String::new(), own_cover: String::new() };
        assert!(!is_old(&manga(true, 5, now - 23 * HOUR), now));
        assert!(is_old(&manga(true, 5, now - 25 * HOUR), now));
        assert!(is_old(&manga(true, 0, now), now) && is_old(&manga(false, 5, now), now), "something is missing");
        assert!(is_old(&manga(true, 5, now + HOUR), now), "the clock was set back");
        assert!(is_old(&manga(true, 5, 0), now), "from an earlier version");
    }

    #[test]
    fn what_comes_next() {
        let next = |c: &[Chapter]| next_chapter(c, &Languages(Vec::new())).map(|c| c.id);
        let c = |id, read, page| chapter(id, 0.0, read, page);
        assert_eq!(next(&[c(1, false, 0), c(2, false, 0)]), Some(1));
        assert_eq!(next(&[c(1, true, 0), c(2, false, 0)]), Some(2));
        assert_eq!(next(&[c(1, true, 0), c(2, false, 5), c(3, false, 0)]), Some(2));
        assert_eq!(next(&[c(1, false, 0), c(2, true, 0), c(3, false, 0)]), Some(3), "started in the middle");
        assert_eq!(next(&[c(1, false, 0), c(2, true, 0)]), Some(1), "only an earlier one is left");
        assert_eq!(next(&[c(1, true, 0)]), None);
        assert_eq!(next(&[]), None);
    }

    #[test]
    fn reading_order() {
        let ids = |flags| -> Vec<i64> {
            let source = vec![chapter(3, 1.0, false, 0), chapter(2, 3.0, false, 0), chapter(1, 2.0, false, 0)];
            in_reading_order(source, flags).iter().map(|c| c.id).collect()
        };
        assert_eq!(ids(0), [1, 2, 3], "the source lists the newest first");
        assert_eq!(ids(BY_NUMBER), [3, 1, 2]);
        assert_eq!(ids(BY_DATE), [3, 2, 1]);
        assert_eq!(ids(BY_NAME), [1, 2, 3]);
    }

    #[test]
    fn a_web_page_is_no_picture() {
        assert!(is_text(b"\xEF\xBB\xBF\n<!DOCTYPE html>\n<HTML lang=en>") && is_text(b"{\"error\":1}"));
        assert!(!is_text(b"\xFF\xD8\xFF\xE0") && !is_text(b"<svg xmlns=") && !is_text(b""));
        assert_eq!(strange_start(b"\x00\x00\x00\x1Cftypavif\x00"), None);
        assert_eq!(strange_start(b"RIFF\x00\x00\x00\x00WEBP"), None);
        assert_eq!(strange_start(b"\xFF\x0A\xFA"), None);
        assert_eq!(strange_start(b"\x00\x00\x00\x0CJXL \r\n\x87\n"), None);
        assert_eq!(strange_start(b"BM\x0A"), Some("BM\\n".into()));
    }

    #[test]
    fn filters() {
        let (read, unread) = (chapter(1, 1.0, true, 0), chapter(2, 2.0, false, 0));
        assert!(shown(&read, 0) && shown(&unread, 0));
        assert!(!shown(&read, ONLY_UNREAD) && shown(&unread, ONLY_UNREAD));
        assert!(shown(&read, ONLY_READ) && !shown(&unread, ONLY_READ));
        assert!(!shown(&read, ONLY_BOOKMARKED) && shown(&read, NOT_BOOKMARKED));
        // Several at once: all of them must fit.
        let mut marked = chapter(3, 3.0, false, 0);
        marked.bookmark = true;
        marked.download = Some(DownloadState::There);
        let which = |flags| [&read, &unread, &marked].into_iter().filter(|c| shown(c, flags)).map(|c| c.id).collect::<Vec<_>>();
        assert_eq!(which(ONLY_UNREAD | ONLY_BOOKMARKED | ONLY_DOWNLOADED), [3]);
        assert_eq!(which(ONLY_UNREAD | NOT_BOOKMARKED), [2]);
        assert_eq!(which(NOT_BOOKMARKED | NOT_DOWNLOADED), [1, 2]);
        assert!(which(ONLY_READ | ONLY_BOOKMARKED).is_empty());
    }
    #[test]
    fn a_description_loses_its_marks_but_no_words() {
        let text = "# About\r\n**Bold** and [a site](https://x.example/a) [sic].\n\n\n---\n\n- one\n- two<br>three\n\n";
        assert_eq!(super::plain_text(text), "About\nBold and a site [sic].\n\n• one\n• two\nthree");
        assert_eq!(super::plain_text("5 * 3 [x [y](z) 説明 [open](never"), "5 * 3 [x y 説明 [open](never");
        assert_eq!(super::plain_text(""), "");
    }

    #[test]
    fn a_sites_error_is_not_blamed_on_the_extension() {
        assert_eq!(crate::http_status("uncaught java.lang.Exception: HTTP error 404"), Some("404"));
        assert_eq!(crate::http_status("vm: HTTP 503"), Some("503"));
        assert_eq!(crate::http_status("HTTP error in the log"), None);
        assert_eq!(crate::http_status("HTTP 12 über"), None);
    }
}
