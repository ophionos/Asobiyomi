//! Requests for the reader's own files (local.rs): the same ones as for other sources, with the source's number 0. Reading the card
//! takes a while, so it happens on a thread of the pool. Nothing is kept: the files are on the card already.

use crate::app::App;
use crate::local::{self, Opened, SOURCE};
use crate::pool::Pool;
use crate::reading::{chapter_for_source, for_source, picture, send_manga};
use crate::kept_lists::send_list;
use crate::limits::LOCAL_OPEN;
use crate::network::{MakeHost, Stop};
use crate::{lock, log, Fail, Reply};
use asobi_db::{Manga, MangaInfo};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// A manga's details and chapters, as an extension would give them.
pub(crate) type Found = (asobi_engine::Manga, Vec<asobi_engine::Chapter>);

/// Gives each chapter that is opened a number.
static OPENED: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone)]
pub(crate) struct Local {
    folder: PathBuf,
    /// The chapters being read, by address, the last one used at the end. One page is read at a time, as the card would do anyway.
    open: Arc<Mutex<Vec<(String, Opened)>>>,
    /// Files that couldn't be opened and why, by manga, since the app started.
    unreadable: Arc<Mutex<HashMap<i64, Vec<(String, String)>>>>,
    /// Pages that had to be unpacked (packed.rs), a folder for each chapter that is open.
    unpacked: PathBuf,
    /// One thread for the pages. On the way to one in the middle of a packed file it can be busy for long, and covers shouldn't wait for it.
    reader: Pool,
}

/// In words that fit a file.
fn gone(fail: Fail) -> Fail {
    if fail.code == "not_found" { Fail::new("file_gone") } else { fail }
}

impl Local {
    pub fn new(dir: &Path, host: &MakeHost) -> Local {
        let folder = dir.join("local");
        // So that the reader finds it.
        if let Err(e) = std::fs::create_dir_all(&folder) {
            log::line(&format!("no folder for local files: {e}"));
        }
        let (unpacked, reader) = (dir.join("cache/unpacked"), Pool::new(host, 1));
        // Left when the app ended in the reader.
        let old = unpacked.clone();
        reader.run(Stop::default(), move |_| drop(std::fs::remove_dir_all(old)));
        Local { folder, open: Arc::default(), unreadable: Arc::default(), unpacked, reader }
    }

    /// For the list of sources.
    pub fn as_source(&self) -> Value {
        json!({ "id": SOURCE, "name": "", "language": "", "latest": false, "configurable": false, "adult": false, "package": "",
            "local": true, "empty": !local::any(&self.folder) })
    }

    pub fn unreadable(&self, manga: i64) -> Vec<Value> {
        let all = lock(&self.unreadable);
        all.get(&manga).into_iter().flatten().map(|(name, why)| json!({ "name": name, "why": why })).collect()
    }

    /// What the card has of a manga.
    pub fn look(&self, m: &Manga) -> Result<Found, Fail> {
        let info = local::details(&self.folder, &m.info.url).map_err(gone)?;
        let found = local::chapters(&self.folder, &m.info.url, &info.title).map_err(gone)?;
        lock(&self.unreadable).insert(m.id, found.unreadable);
        Ok((for_source(&info), found.chapters.iter().map(chapter_for_source).collect()))
    }

    fn with<T>(&self, chapter: &str, fresh: bool, what: impl FnOnce(&mut Opened) -> Result<T, Fail>) -> Result<T, Fail> {
        let mut open = lock(&self.open);
        let at = open.iter().position(|(address, _)| address == chapter);
        let own_folder = || self.unpacked.join(OPENED.fetch_add(1, Ordering::Relaxed).to_string());
        let known = at.map(|at| open.remove(at).1).filter(|_| !fresh);
        let mut opened = known.map_or_else(|| Opened::new(&self.folder, chapter, Some(own_folder())), Ok).map_err(gone)?;
        // After an error it isn't kept: the file may have been replaced. Who only stopped waiting may want another page of it.
        let result = what(&mut opened).map_err(gone);
        if result.as_ref().is_err_and(|e| e.code != "cancelled") {
            return result;
        }
        if open.len() >= LOCAL_OPEN {
            open.remove(0);
        }
        open.push((chapter.into(), opened));
        result
    }

    /// Nobody reads any more. An open file can't be replaced on the console.
    pub fn close(&self) {
        let open = self.open.clone();
        self.reader.run(Stop::default(), move |_| lock(&open).clear());
    }

    /// The app ends.
    pub fn end(&self) {
        self.close();
        self.reader.close();
    }
}

impl App {
    /// All of them at once. A search also finds authors and genres of those that were opened before.
    pub(crate) fn browse_local(&mut self, reply: Reply, r: &Value) {
        let query = r["query"].as_str().unwrap_or_default().trim().to_lowercase();
        let (parts, first) = (r["parts"] == true, r["page"].as_u64().unwrap_or(1) <= 1);
        let (folder, back) = (self.local.folder.clone(), self.back.clone());
        self.pool.run(reply.stop.clone(), move |_| {
            let names = if first { local::manga(&folder) } else { Ok(Vec::new()) };
            back.run(move |app| match names.and_then(|names| app.local_list(&names, &query)) {
                Ok(rows) => send_list(&reply, &rows, false, parts),
                Err(fail) => reply.fail(&fail),
            });
        });
    }

    fn local_list(&mut self, names: &[String], query: &str) -> Result<Vec<asobi_db::Listed>, Fail> {
        let info = |name: &String| MangaInfo { url: name.clone(), title: name.clone(), update_strategy: "ALWAYS_UPDATE".into(), ..Default::default() };
        let list: Vec<MangaInfo> = names.iter().map(info).collect();
        self.library(|l| {
            let mut rows = l.remember(SOURCE, &list)?;
            if !query.is_empty() {
                let mut fits = Vec::with_capacity(rows.len());
                for row in &rows {
                    let info = l.manga(row.id)?.map(|m| m.info).unwrap_or_default();
                    let texts = [&info.url, &info.title, &info.author, &info.artist, &info.genre];
                    fits.push(texts.iter().any(|t| t.to_lowercase().contains(query)));
                }
                let mut fits = fits.into_iter();
                rows.retain(|_| fits.next().unwrap_or_default());
            }
            Ok(rows)
        })
    }

    pub(crate) fn refresh_local(&mut self, reply: Reply, manga: Manga, parts: bool) {
        let (local, back) = (self.local.clone(), self.back.clone());
        self.pool.run(reply.stop.clone(), move |_| {
            let started = std::time::Instant::now();
            let found = local.look(&manga);
            let took = started.elapsed().as_millis();
            back.run(move |app| {
                let facts = found.and_then(|(details, chapters)| {
                    log::line(&format!("a manga on the card, {} chapters: {took} ms", chapters.len()));
                    app.take_update(&manga, details, chapters)?;
                    app.manga_facts(manga.id)
                });
                send_manga(&reply, facts, parts);
            });
        });
    }

    /// `facts`: the answer, except how many pages there are.
    pub(crate) fn local_pages(&mut self, reply: Reply, chapter: String, mut facts: Value) {
        let local = self.local.clone();
        self.local.reader.run(reply.stop.clone(), move |_| match local.with(&chapter, true, |c| Ok(c.names().len())) {
            Ok(0) => reply.error("no_pages"),
            Ok(count) => {
                facts["count"] = count.into();
                reply.send("pages", facts);
            }
            Err(fail) => reply.fail(&fail),
        });
    }

    pub(crate) fn local_page(&mut self, reply: Reply, chapter: String, index: usize, fresh: bool) {
        let local = self.local.clone();
        self.local.reader.run(reply.stop.clone(), move |_| match local.with(&chapter, fresh, |c| c.page(index)).and_then(picture) {
            Ok(bytes) => reply.data("image", bytes),
            Err(fail) => {
                log::line(&format!("page {} of a file on the card: {}", index + 1, fail.code));
                reply.fail(&fail);
            }
        });
    }

    pub(crate) fn local_cover(&mut self, reply: Reply, manga: String) {
        let folder = self.local.folder.clone();
        self.pool.run(reply.stop.clone(), move |_| match local::cover(&folder, &manga).map_err(gone).and_then(picture) {
            Ok(bytes) => reply.data("image", bytes),
            Err(fail) => reply.fail(&fail),
        });
    }
}
