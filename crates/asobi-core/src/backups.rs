//! Making and restoring backups: between the file (backup.rs) and the library (docs/specs/backups.md).
//!
//! | Request | Events |
//! |---|---|
//! | `backups` | `backups`: the files in the folder `backups`, newest first: a list of `file`, `bytes`, `at`; `folder` |
//! | `look_in_backup` with `file` | `backup`: how many `manga`; the names of `categories` and of `missing` sources; `app_settings`: it has Mihon's own, which a restore throws away |
//! | `restore` with `file` | `progress` with `done`, `total`; then `done` with `manga`, `added`: how many of them were not here before, `failed`: titles, and `missing`, `app_settings` as above |
//! | `make_backup` | `progress`; then `done` with `file`, `manga` |
//!
//! Errors of their own: `not_a_backup`, `old_backup`. `busy`: only one is made or restored at a time.
//!
//! Files are read and written on a thread of the pool, the library on the core's thread, a part at a time. A restore that is cancelled
//! or fails keeps the parts that were done; restoring again does the rest and changes nothing else.

use crate::app::{App, Back};
use crate::backup::{self, summary, Others, Reader, Setting, SourceSettings, Writer};
use crate::limits::{RESTORE_CHAPTERS, RESTORE_MANGA};
use crate::network::Stop;
use crate::{log, reading_mode, sorting, tracking, Fail, Reply};
use asobi_db::{now_ms, LOCAL, ChapterInfo, MangaInfo, Restored, RestoredChapter, Whole};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::Duration;

const ENDINGS: &[&str] = &[".tachibk", ".proto.gz"];
/// How the names of those begin that are made here.
const OURS: &str = "asobiyomi";
/// The name of one that is not finished.
const UNFINISHED: &str = ".new";
const ONLY_ONCE: &str = "ONLY_FETCH_ONCE";
/// The name of the file that a source keeps its settings in, before its id.
const FILE: &str = "source_";

fn storage(e: std::io::Error) -> Fail {
    log::line(&format!("FAILED backup: {e}"));
    Fail::new("storage")
}

/// Has something done on the core's thread and waits for it.
fn ask<T: Send + 'static>(back: &Back, stop: &Stop, what: impl FnOnce(&mut App) -> Result<T, Fail> + Send + 'static) -> Result<T, Fail> {
    let (to, from) = channel();
    let stopped = stop.clone();
    back.run(move |app| {
        if !stopped.load(Ordering::Relaxed) {
            let _ = to.send(what(app));
        }
    });
    loop {
        match from.recv_timeout(Duration::from_millis(50)) {
            Ok(result) => return result,
            // The core stops all requests before it waits for this thread.
            Err(RecvTimeoutError::Timeout) if !stop.load(Ordering::Relaxed) => {}
            Err(_) => return Err(Fail::new("cancelled")),
        }
    }
}

/// `old`: the file is ours, from before reading modes were translated.
fn restored(m: backup::Manga, old: bool, categories: &HashMap<i64, i64>) -> Restored {
    Restored {
        source: m.source,
        info: MangaInfo {
            url: m.url,
            title: m.title,
            author: m.author,
            artist: m.artist,
            description: m.description,
            genre: m.genres.join(", "),
            status: m.status,
            cover: m.cover,
            update_strategy: if m.fetch_once { ONLY_ONCE } else { "ALWAYS_UPDATE" }.into(),
            memo: m.memo,
        },
        favorite_at: m.favorite_at,
        reader_flags: if old { m.reader_flags } else { reading_mode::from_mihon(m.reader_flags) },
        reader_flags_as_copied: (!old).then_some(m.reader_flags),
        chapter_flags: m.chapter_flags,
        initialized: m.initialized,
        categories: m.categories.iter().filter_map(|order| categories.get(order).copied()).collect(),
        chapters: m
            .chapters
            .into_iter()
            .map(|c| RestoredChapter {
                info: ChapterInfo {
                    url: c.url,
                    name: c.name,
                    scanlators: c.scanlators,
                    number: c.number,
                    date_upload: c.uploaded_at,
                    memo: c.memo,
                },
                order: c.order,
                read: c.read,
                bookmark: c.bookmark,
                last_page: c.last_page,
                date_fetch: c.fetched_at,
                leftovers: c.rest,
            })
            .collect(),
        history: m.history.into_iter().map(|h| (h.url, h.read_at, h.duration)).collect(),
        tracks: m.links.iter().filter_map(tracking::from_backup).collect(),
        hidden_groups: m.hidden_groups,
        notes: m.notes,
        leftovers: m.rest,
    }
}

/// `orders`: the place of each category.
fn to_write(w: Whole, orders: &HashMap<i64, i64>) -> backup::Manga {
    let (m, mut rest) = (w.manga, w.chapter_leftovers);
    backup::Manga {
        source: m.source,
        url: m.info.url,
        title: m.info.title,
        artist: m.info.artist,
        author: m.info.author,
        description: m.info.description,
        genres: m.info.genre.split(',').map(str::trim).filter(|g| !g.is_empty()).map(String::from).collect(),
        status: m.info.status,
        cover: m.info.cover,
        favorite_at: m.favorite_at,
        reader_flags: reading_mode::to_mihon(m.reader_flags),
        chapter_flags: m.chapter_flags,
        fetch_once: m.info.update_strategy == ONLY_ONCE,
        initialized: m.initialized,
        memo: m.info.memo,
        categories: w.categories.iter().filter_map(|id| orders.get(id).copied()).collect(),
        chapters: w
            .chapters
            .into_iter()
            .map(|c| backup::Chapter {
                url: c.info.url,
                name: c.info.name,
                scanlators: c.info.scanlators,
                read: c.read,
                bookmark: c.bookmark,
                last_page: c.last_page,
                fetched_at: c.date_fetch,
                uploaded_at: c.info.date_upload,
                number: c.info.number,
                order: c.order,
                memo: c.info.memo,
                rest: rest.remove(&c.id).unwrap_or_default(),
            })
            .collect(),
        hidden_groups: w.hidden_groups,
        notes: m.notes,
        history: w.history.into_iter().map(|(url, read_at, duration)| backup::History { url, read_at, duration }).collect(),
        rest: backup::without_links(&w.leftovers, &w.tracks.iter().map(|t| t.service).collect::<Vec<_>>()),
        links: w.tracks.iter().filter_map(tracking::to_backup).collect(),
    }
}

/// Such as `2026-12-31_16-40`, in UTC: the console's own time zone isn't known here.
fn stamp(ms: i64) -> String {
    let minutes = ms.div_euclid(60_000);
    let (days, minute) = (minutes.div_euclid(1440), minutes.rem_euclid(1440));
    // Years that begin in March, in eras of 400: the day that some years have is the last one then.
    let days = days + 719_468;
    let (era, day) = (days.div_euclid(146_097), days.rem_euclid(146_097));
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let (day, month) = (day - (153 * month + 2) / 5 + 1, if month < 10 { month + 3 } else { month - 9 });
    let year = year + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}_{:02}-{:02}", minute / 60, minute % 60)
}

impl App {
    /// Gives the request back when it isn't one of these.
    pub(crate) fn backup_request(&mut self, name: &str, reply: Reply, r: &Value) -> Option<Reply> {
        let folder = self.dir.join("backups");
        match name {
            "backups" => {
                let list = found(&folder).map(|l| json!({ "backups": l, "folder": "backups" }));
                reply.end("backups", list);
            }
            "look_in_backup" => self.with_backup("backup", reply, &folder, r, |reply, back, path| {
                look(back, &reply.stop, path).map(|(count, others, missing)| {
                    let categories: Vec<&String> = others.categories.iter().map(|c| &c.name).collect();
                    json!({ "manga": count, "categories": categories, "missing": missing, "app_settings": !others.app_settings.is_empty() })
                })
            }),
            "restore" => self.with_backup("done", reply, &folder, r, |reply, back, path| {
                let result = restore(reply, back, path);
                // Also after a part of it.
                back.run(App::link_all_downloads);
                log::line(&match &result {
                    Ok(facts) => format!("a backup was restored: {} manga, {} new", facts["manga"], facts["added"]),
                    Err(fail) => format!("a backup was not restored to its end: {}", fail.code),
                });
                result
            }),
            "make_backup" => {
                if std::sync::Arc::strong_count(&self.backup) > 1 {
                    reply.error("busy");
                    return None;
                }
                let (busy, back) = (self.backup.clone(), self.back.clone());
                self.pool.run(reply.stop.clone(), move |_| {
                    let progress = |done, total| reply.send("progress", json!({ "done": done, "total": total }));
                    let result = make(&reply.stop, &progress, &back, &folder, OURS);
                    drop(busy);
                    reply.end("done", result);
                });
            }
            _ => return Some(reply),
        }
        None
    }

    /// Does something with the file that a request names, on a thread of the pool.
    fn with_backup(
        &mut self,
        event: &'static str,
        reply: Reply,
        folder: &Path,
        r: &Value,
        what: impl FnOnce(&Reply, &Back, &Path) -> Result<Value, Fail> + Send + 'static,
    ) {
        if std::sync::Arc::strong_count(&self.backup) > 1 {
            return reply.error("busy");
        }
        let file = r["file"].as_str().unwrap_or_default().to_string();
        let (busy, back, folder) = (self.backup.clone(), self.back.clone(), folder.to_path_buf());
        self.pool.run(reply.stop.clone(), move |_| {
            // Only what the list has, so that no name leads out of the folder.
            let there = names(&folder).is_ok_and(|n| n.contains(&file));
            let result = if there { what(&reply, &back, &folder.join(file)) } else { Err(Fail::new("not_found")) };
            // Before the answer, or the next request could find it busy.
            drop(busy);
            reply.end(event, result);
        });
    }

    /// Ours by its name, or a new one at the end. Gives the id for each place in the backup.
    fn restore_categories(&mut self, all: &[backup::Category], mihons: bool) -> Result<HashMap<i64, i64>, Fail> {
        let mut sorted: Vec<&backup::Category> = all.iter().filter(|c| !c.name.is_empty()).collect();
        sorted.sort_by_key(|c| c.order);
        self.library(|l| {
            let mut ids = HashMap::new();
            for c in sorted {
                let id = match l.category_named(&c.name)? {
                    Some(id) => id,
                    None => l.add_category(&c.name, if mihons { sorting::from_mihon(c.flags) } else { c.flags })?,
                };
                ids.insert(c.order, id);
            }
            Ok(ids)
        })
    }

    /// Everything of a backup but its manga and categories.
    fn restore_others(&mut self, others: Others) -> Result<(), Fail> {
        let kept = self.library(|l| l.backup_leftovers())?;
        let mut kept = Others::from_bytes(&kept).unwrap_or_default();
        let known: HashSet<String> = kept.source_settings.iter().map(|s| s.key.clone()).collect();
        // Not `app_settings`: they are Mihon's, and can hold passwords.
        // Of those with an extension here, the backup's count, as in Mihon. The others wait for theirs (`use_kept_settings`).
        let (now, later): (Vec<_>, Vec<_>) = others.source_settings.into_iter().partition(|s| self.source_of(s).is_some());
        self.use_settings(&now)?;
        kept.source_settings.extend(later.into_iter().filter(|s| !known.contains(&s.key)));
        if kept.rest.is_empty() {
            kept.rest = others.rest;
        }
        let kept = kept.to_bytes();
        self.library(|l| {
            for s in others.sources.iter().filter(|s| !s.name.is_empty()) {
                l.add_source_name(s.id, &s.name, &s.language)?;
            }
            for store in others.stores.iter().filter(|s| !s.index_url.is_empty() && !s.signing_key.is_empty()) {
                let known = l.stores()?;
                if !known.iter().any(|k| k.index_url == store.index_url || k.signing_key == store.signing_key) {
                    l.save_store(store)?;
                }
            }
            if kept.is_empty() { Ok(()) } else { l.keep_backup_leftovers(&kept) }
        })
    }

    /// The source that these are for, if its extension is installed.
    fn source_of(&self, s: &SourceSettings) -> Option<&crate::extensions::Source> {
        self.sources.get(&s.key.strip_prefix(FILE)?.parse().ok()?)
    }

    /// Writes settings from a backup down for their extensions, which are opened anew with them.
    fn use_settings(&mut self, all: &[SourceSettings]) -> Result<(), Fail> {
        let mut packages: HashMap<String, Vec<&SourceSettings>> = HashMap::new();
        for s in all {
            if let Some(source) = self.source_of(s) {
                packages.entry(source.package.clone()).or_default().push(s);
            }
        }
        for mut e in self.library(|l| l.extensions())? {
            let Some(settings) = packages.get(&e.package) else { continue };
            let before = std::mem::take(&mut e.preferences);
            e.preferences = with_settings(&before, settings);
            if e.preferences != before {
                self.library(|l| l.save_preferences(&e.package, &e.preferences))?;
                self.know(&e);
            }
        }
        Ok(())
    }

    /// An extension was just installed: what a backup had for its sources is used now.
    pub(crate) fn use_kept_settings(&mut self) -> Result<(), Fail> {
        let kept = self.library(|l| l.backup_leftovers())?;
        let mut kept = Others::from_bytes(&kept).unwrap_or_default();
        let (now, later): (Vec<_>, Vec<_>) = std::mem::take(&mut kept.source_settings).into_iter().partition(|s| self.source_of(s).is_some());
        if now.is_empty() {
            return Ok(());
        }
        self.use_settings(&now)?;
        kept.source_settings = later;
        let kept = kept.to_bytes();
        self.library(|l| l.keep_backup_leftovers(&kept))
    }

    /// The categories with their places, and everything else that a backup has besides manga.
    fn others_to_write(&mut self) -> Result<Others, Fail> {
        let (categories, stores, kept) = self.library(|l| Ok((l.categories()?, l.stores()?, l.backup_leftovers()?)))?;
        let mut others = Others::from_bytes(&kept).unwrap_or_default();
        // Those of an installed extension come from here.
        others.source_settings.retain(|s| self.source_of(s).is_none());
        for e in self.library(|l| l.extensions())? {
            let mut files = files_of(&e.preferences);
            files.sort_keys();
            for (key, values) in files {
                let values: Vec<_> = values.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), setting(v)?))).collect();
                let one = SourceSettings { key, values };
                // Extensions can have other files. Mihon backs up only the one of each source.
                if self.source_of(&one).is_some() && !one.values.is_empty() {
                    others.source_settings.push(one);
                }
            }
        }
        others.categories = (categories.into_iter().zip(0..))
            .map(|(c, order)| backup::Category { name: c.name, order, id: c.id, flags: self.or_librarys_order(c.flags) })
            .collect();
        others.stores = stores;
        Ok(others)
    }
}

/// An extension's settings as they are stored: `{"source_1": {"key": value}}`.
fn files_of(preferences: &str) -> serde_json::Map<String, Value> {
    serde_json::from_str(preferences).unwrap_or_default()
}

/// From how the engine keeps it. A number without its kind is from before the kind was kept: nobody knows it, and an extension in Mihon
/// fails with the wrong one.
fn setting(v: &Value) -> Option<Setting> {
    Some(match v {
        Value::Bool(on) => Setting::Switch(*on),
        Value::String(text) => Setting::Text(text.clone()),
        Value::Array(all) => Setting::Texts(all.iter().filter_map(|t| t.as_str().map(String::from)).collect()),
        Value::Object(number) => {
            let (kind, n) = number.iter().next()?;
            match kind.as_str() {
                "int" => Setting::Int(n.as_i64()? as i32),
                "long" => Setting::Long(n.as_i64()?),
                "float" => Setting::Float(n.as_f64()? as f32),
                _ => return None,
            }
        }
        _ => return None,
    })
}

fn setting_to_keep(s: &Setting) -> Value {
    match s {
        Setting::Switch(on) => json!(on),
        Setting::Text(text) => json!(text),
        Setting::Texts(all) => json!(all),
        Setting::Int(n) => json!({ "int": n }),
        Setting::Long(n) => json!({ "long": n }),
        Setting::Float(n) => json!({ "float": n }),
    }
}

/// The backup's win, unless the extension keeps another kind of value under that name now, as another version of it may.
fn with_settings(preferences: &str, settings: &[&SourceSettings]) -> String {
    let same_kind = |a: &Value, b: &Value| {
        let number = |v: &Value| v.as_object().and_then(|o| o.keys().next().cloned());
        std::mem::discriminant(a) == std::mem::discriminant(b) && number(a) == number(b) || a.is_number() && b.is_object()
    };
    let mut files = files_of(preferences);
    for s in settings {
        let file = files.entry(s.key.clone()).or_insert_with(|| json!({}));
        for (key, value) in &s.values {
            let value = setting_to_keep(value);
            if file.get(key).is_none_or(|old| same_kind(old, &value)) {
                file[key] = value;
            }
        }
    }
    Value::Object(files).to_string()
}

fn names(folder: &Path) -> std::io::Result<Vec<String>> {
    let files = match std::fs::read_dir(folder) {
        Ok(files) => files,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let names = files.filter_map(|f| f.ok()?.file_name().into_string().ok());
    Ok(names.filter(|n| !n.starts_with('.') && ENDINGS.iter().any(|e| n.ends_with(e))).collect())
}

fn found(folder: &Path) -> Result<Vec<Value>, Fail> {
    let mut all = Vec::new();
    for name in names(folder).map_err(storage)? {
        let Ok(about) = std::fs::metadata(folder.join(&name)) else { continue };
        let at = about.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64);
        all.push((at, name, about.len()));
    }
    all.sort();
    Ok(all.into_iter().rev().map(|(at, name, bytes)| json!({ "file": name, "bytes": bytes, "at": at })).collect())
}

/// Reads all of it, so that a damaged one changes nothing. Also the names of sources that aren't installed.
fn look(back: &Back, stop: &Stop, path: &Path) -> Result<(usize, Others, Vec<String>), Fail> {
    let (count, others) = summary(File::open(path).map_err(storage)?)?;
    let sources = others.sources.clone();
    let missing = ask(back, stop, move |app| {
        let missing = sources.into_iter().filter(|s| s.id != LOCAL && !app.sources.contains_key(&s.id));
        Ok(missing.map(|s| if s.name.is_empty() { s.id.to_string() } else { s.name }).collect())
    })?;
    Ok((count, others, missing))
}

fn restore(reply: &Reply, back: &Back, path: &Path) -> Result<Value, Fail> {
    let (total, mut others, missing) = look(back, &reply.stop, path)?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let old = name.starts_with(OURS) && !others.translated;
    let mihons = !old && !others.translated;
    let app_settings = !std::mem::take(&mut others.app_settings).is_empty();
    let ids = ask(back, &reply.stop, move |app| {
        let ids = app.restore_categories(&others.categories, mihons)?;
        app.restore_others(others)?;
        Ok(ids)
    })?;
    let mut reader = Reader::new(File::open(path).map_err(storage)?)?;
    let (mut done, mut added, mut failed) = (0, 0, Vec::new());
    loop {
        let (mut part, mut chapters) = (Vec::new(), 0);
        while part.len() < RESTORE_MANGA && chapters < RESTORE_CHAPTERS {
            let Some(manga) = reader.next_manga()? else { break };
            chapters += manga.chapters.len();
            part.push(restored(manga, old, &ids));
        }
        if part.is_empty() {
            break;
        }
        done += part.len();
        let (new, not) = ask(back, &reply.stop, move |app| restore_part(app, &part))?;
        added += new;
        failed.extend(not);
        reply.send("progress", json!({ "done": done, "total": total }));
    }
    Ok(json!({ "manga": done, "added": added, "failed": failed, "missing": missing, "app_settings": app_settings }))
}

/// How many are new, and the titles of those that failed. Fails if all of them do: then it is the card, and not the manga.
fn restore_part(app: &mut App, part: &[Restored]) -> Result<(usize, Vec<String>), Fail> {
    if let Ok(added) = app.library(|l| l.restore(part)) {
        return Ok((added, Vec::new()));
    }
    let (mut added, mut failed, mut last) = (0, Vec::new(), None);
    for one in part {
        match app.library(|l| l.restore(std::slice::from_ref(one))) {
            Ok(n) => added += n,
            Err(fail) => {
                failed.push(one.info.title.clone());
                last = Some(fail);
            }
        }
    }
    match last {
        Some(fail) if failed.len() == part.len() => Err(fail),
        _ => Ok((added, failed)),
    }
}

/// How many manga are done, and of how many.
type Progress<'a> = &'a dyn Fn(usize, usize);

/// `start`: how its name begins.
pub(crate) fn make(stop: &Stop, progress: Progress, back: &Back, folder: &Path, start: &str) -> Result<Value, Fail> {
    std::fs::create_dir_all(folder).map_err(storage)?;
    let name = format!("{start}_{}", stamp(now_ms()));
    let free = (1..).map(|n| if n == 1 { format!("{name}.tachibk") } else { format!("{name}-{n}.tachibk") });
    let file = free.into_iter().find(|f| !folder.join(f).exists()).unwrap_or_default();
    // Always the same one, so that nothing is left behind for long if the app dies.
    let new = folder.join(format!("{OURS}{UNFINISHED}"));
    let result = write(stop, progress, back, &new).and_then(|count| {
        std::fs::rename(&new, folder.join(&file)).map_err(storage)?;
        Ok(count)
    });
    if result.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    let count = result?;
    log::line(&format!("a backup was made: {count} manga"));
    Ok(json!({ "file": file, "manga": count }))
}

fn write(stop: &Stop, progress: Progress, back: &Back, to: &PathBuf) -> Result<usize, Fail> {
    let (ids, mut others) = ask(back, stop, |app| Ok((app.library(|l| l.to_back_up())?, app.others_to_write()?)))?;
    let orders: HashMap<i64, i64> = others.categories.iter().map(|c| (c.id, c.order)).collect();
    let mut writer = Writer::new(File::create(to).map_err(storage)?);
    let (mut count, mut sources) = (0, HashSet::new());
    let total = ids.len();
    for (n, id) in ids.into_iter().enumerate() {
        if n % 50 == 0 {
            progress(n, total);
        }
        if let Some(whole) = ask(back, stop, move |app| app.library(|l| l.whole(id)))? {
            sources.insert(whole.manga.source);
            writer.manga(&to_write(whole, &orders)).map_err(storage)?;
            count += 1;
        }
    }
    others.sources = ask(back, stop, move |app| {
        let mut all = Vec::new();
        for id in sources {
            let (name, language) = app.library(|l| l.source_name(id))?.unwrap_or_default();
            all.push(backup::Source { id, name, language });
        }
        all.sort_by_key(|s| s.id);
        Ok(all)
    })?;
    others.translated = true;
    writer.finish(&others).and_then(|file| file.sync_all()).map_err(storage)?;
    // Read back from the card: better to hear of it now than on the day it is needed.
    match summary(File::open(to).map_err(storage)?) {
        Ok((found, _)) if found == count => Ok(count),
        _ => {
            log::line("FAILED backup: what was written reads differently");
            Err(Fail::new("storage"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::stamp;

    #[test]
    fn dates_in_names() {
        assert_eq!(stamp(0), "1970-01-01_00-00");
        assert_eq!(stamp(1_709_251_199_999), "2024-02-29_23-59");
        assert_eq!(stamp(1_709_251_200_000), "2024-03-01_00-00");
        assert_eq!(stamp(1_798_735_200_000), "2026-12-31_16-40");
        assert_eq!(stamp(4_107_542_400_000), "2100-03-01_00-00");
    }
}
