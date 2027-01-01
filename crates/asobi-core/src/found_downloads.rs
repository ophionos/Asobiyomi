//! Downloaded chapters that the library doesn't know: after a new start, a restored backup or a damaged library the files are still on
//! the card (docs/decisions/2027-01-01-downloads-found-on-the-card.md).
//!
//! At each start the folders are listed on a thread of the pool, and only files that the library doesn't know are opened. What a file says
//! about itself, the source and the chapter's address, finds its chapter: now, or when a manga's chapters arrive, a backup was restored
//! or an extension was installed. Until then it is kept here, and counts as used space.

use crate::app::App;
use crate::chapter_file::{origin, Origin};
use crate::network::Stop;
use crate::{log, Fail};
use asobi_db::{DownloadState, FoundDownload};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

/// The core's thread looks for chapters no longer than this before it answers others.
const A_MOMENT: Duration = Duration::from_millis(10);

struct Found {
    file: String,
    bytes: u64,
    pages: usize,
}

/// Files whose chapter isn't known, by the source's name and the chapter's address. Two manga can have the same chapter.
#[derive(Default)]
pub(crate) struct Unknown {
    files: HashMap<String, HashMap<String, Vec<Found>>>,
    /// Set when the app ends.
    pub stop: Stop,
}

impl Unknown {
    fn all(&self) -> impl Iterator<Item = &Found> {
        self.files.values().flat_map(HashMap::values).flatten()
    }

    pub fn bytes(&self) -> u64 {
        self.all().map(|f| f.bytes).sum()
    }

    pub fn facts(&self) -> Value {
        json!({ "chapters": self.all().count(), "bytes": self.bytes() })
    }

    pub fn take_all(&mut self) -> Vec<String> {
        std::mem::take(&mut self.files).into_values().flat_map(HashMap::into_values).flatten().map(|f| f.file).collect()
    }

    fn add(&mut self, from: Origin, found: Found) {
        self.files.entry(from.source).or_default().entry(from.address).or_default().push(found);
    }

    /// Those that are linked to a chapter, or were written anew.
    pub fn forget(&mut self, files: &HashSet<String>) {
        if self.files.is_empty() {
            return;
        }
        self.files.retain(|_, chapters| {
            chapters.retain(|_, found| {
                found.retain(|f| !files.contains(&same(&f.file)));
                !found.is_empty()
            });
            !chapters.is_empty()
        });
    }
}

/// For the card, "A" and "a" are the same name.
pub(crate) fn same(file: &str) -> String {
    file.to_lowercase()
}

/// What lies two folders deep, such as `source/manga/chapter.cbz`. Fails if a folder can't be read.
pub(crate) fn files(folder: &Path, stop: &Stop) -> std::io::Result<Vec<String>> {
    let names = |folder: &Path| -> std::io::Result<Vec<String>> {
        let mut names = Vec::new();
        for entry in std::fs::read_dir(folder)? {
            names.extend(entry?.file_name().into_string().ok().filter(|n| !n.starts_with('.')));
        }
        Ok(names)
    };
    let mut all = Vec::new();
    for source in names(folder)?.into_iter().filter(|n| n != "parts" && folder.join(n).is_dir()) {
        for manga in names(&folder.join(&source))? {
            let inside = folder.join(&source).join(&manga);
            if stop.load(Relaxed) {
                return Ok(Vec::new());
            }
            if inside.is_dir() {
                all.extend(names(&inside)?.into_iter().filter(|n| n.ends_with(".cbz")).map(|n| format!("{source}/{manga}/{n}")));
            }
        }
    }
    Ok(all)
}

impl App {
    /// Once, when the app starts.
    pub(crate) fn look_for_downloads(&mut self) {
        let Ok(known) = self.library(|l| l.downloads(None)) else { return };
        let (folder, stop, back) = (self.downloads.folder.clone(), self.downloads.unknown.stop.clone(), self.back.clone());
        self.pool.run(stop.clone(), move |_| {
            let started = Instant::now();
            let on_card = match files(&folder, &stop) {
                Ok(files) => files,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
                Err(e) => return log::line(&format!("FAILED looking for downloads: {e}")),
            };
            let known: HashSet<String> = known.iter().map(|d| same(&d.file)).collect();
            let (count, mut found, mut others) = (on_card.len(), Vec::new(), 0);
            for file in on_card.into_iter().filter(|f| !known.contains(&same(f))) {
                if stop.load(Relaxed) {
                    return;
                }
                match origin(&folder.join(&file)) {
                    Some((from, bytes, pages)) => found.push((from, Found { file, bytes, pages })),
                    None => others += 1,
                }
            }
            log::line(&format!("{count} files among the downloads, {} unknown to the library, {others} not ours or damaged, {} ms",
                found.len(), started.elapsed().as_millis()));
            if !found.is_empty() {
                back.run(move |app| app.downloads_found(found));
            }
        });
    }

    fn downloads_found(&mut self, found: Vec<(Origin, Found)>) {
        found.into_iter().for_each(|(from, one)| self.downloads.unknown.add(from, one));
        // Some may have been downloaded meanwhile.
        let Ok(known) = self.library(|l| l.downloads(None)) else { return };
        self.downloads.unknown.forget(&known.iter().map(|d| same(&d.file)).collect());
        self.downloads_changed();
        self.link_all_downloads();
    }

    /// Chapters of any manga may have come, or a source got its name.
    pub(crate) fn link_all_downloads(&mut self) {
        if self.downloads.unknown.files.is_empty() {
            return;
        }
        let Ok(mut all) = self.library(|l| l.manga_by_source()) else { return };
        let mut wanted = HashMap::new();
        all.retain(|(source, _)| *wanted.entry(*source).or_insert_with(|| self.has_unknown(*source)));
        self.link_next(all.into_iter().map(|(_, manga)| manga).collect());
    }

    fn has_unknown(&mut self, source: i64) -> bool {
        let name = self.name_in_files(source);
        self.downloads.unknown.files.contains_key(&name)
    }

    /// A part of them, and the rest after what else waits for this thread.
    fn link_next(&mut self, mut manga: Vec<i64>) {
        let (until, mut linked) = (Instant::now() + A_MOMENT, 0);
        while let Some(next) = manga.pop() {
            match self.link_files(next) {
                Ok(count) => linked += count,
                // It was written to the log. The next start tries again.
                Err(_) => manga.clear(),
            }
            if Instant::now() > until {
                break;
            }
        }
        if linked > 0 {
            self.downloads_changed();
        }
        if !manga.is_empty() && !self.downloads.unknown.files.is_empty() && !self.downloads.unknown.stop.load(Relaxed) {
            self.back.run(move |app| app.link_next(manga));
        }
    }

    /// The chapters of this manga are known now.
    pub(crate) fn link_downloads(&mut self, manga: i64) {
        if !self.downloads.unknown.files.is_empty() && self.link_files(manga).is_ok_and(|count| count > 0) {
            self.downloads_changed();
        }
    }

    fn link_files(&mut self, manga: i64) -> Result<usize, Fail> {
        let source = self.stored_manga(manga)?.source;
        if !self.has_unknown(source) {
            return Ok(0);
        }
        let (name, chapters) = (self.name_in_files(source), self.library(|l| l.chapters(manga))?);
        let Some(files) = self.downloads.unknown.files.get(&name) else { return Ok(0) };
        let found: Vec<FoundDownload> = (chapters.iter())
            .filter(|c| c.download != Some(DownloadState::There))
            .filter_map(|c| {
                let f = files.get(c.info.url.trim())?.last()?;
                Some(FoundDownload { chapter: c.id, file: f.file.clone(), bytes: f.bytes as i64, pages: f.pages as i64 })
            })
            // The file of one that is being written now is about to be replaced.
            .filter(|f| !self.loads.download.as_ref().is_some_and(|run| run.place.chapter == f.chapter && run.is_packing()))
            .collect();
        if found.is_empty() {
            return Ok(0);
        }
        self.library(|l| l.downloads_found(&found))?;
        self.downloads.unknown.forget(&found.iter().map(|f| same(&f.file)).collect());
        if self.loads.download.as_ref().is_some_and(|run| found.iter().any(|f| f.chapter == run.place.chapter)) {
            self.stop_download();
        }
        log::line(&format!("{} downloaded chapters were found on the card", found.len()));
        Ok(found.len())
    }

    /// Files whose chapter isn't known, if the user wants them gone.
    pub(crate) fn remove_unknown_downloads(&mut self) -> usize {
        let files = self.downloads.unknown.take_all();
        let count = files.len();
        self.delete_files(files);
        self.downloads_changed();
        count
    }
}
