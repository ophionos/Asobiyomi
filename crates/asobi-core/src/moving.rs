//! Moving a manga of the library to another source. crates/asobi-db/src/moving.rs says what goes along.
//!
//! | Request | Events |
//! |---|---|
//! | `compare` with `from`, `to`: asks the new source for its chapters if they aren't known | `compared` with `from` and `to`, each with `title`, `source_name`, `language`, `chapters`, `last` (the highest number, or null) and `downloads`; `read`: how many chapters of the new one will be marked as read, `lost`: how many that were read aren't there |
//! | `library_sources` | `library_sources` with `sources`: where the library has its manga from, a list of `id`, `name`, `language`, `installed` and `count`, those that aren't installed first |
//! | `move` with `from`, `to`, and perhaps `both`: the old one stays in the library, `downloads`: what is on the card and in the queue of the old one is deleted | `done` |
//! | `move_all` with `moves`: a list of `[from, to]`, and the rest as for `move`. One that fails doesn't stop the others | `done` with `failed`: a list of `manga`, `title`, `error` |
//!
//! `library` (reading.rs) takes a `source`. `compare` and `move` end in `empty` when the new source has no chapters.

use crate::app::App;
use crate::local::SOURCE;
use crate::reading::{ask_for_update, is_old};
use crate::{log, titles, Fail, Reply};
use asobi_db::{carried, now_ms};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};

impl App {
    /// Gives the request back when it isn't one of these.
    pub(crate) fn moving_request(&mut self, name: &str, reply: Reply, r: &Value) -> Option<Reply> {
        let id = |key: &str| r[key].as_i64().unwrap_or_default();
        let (from, to) = (id("from"), id("to"));
        match name {
            "compare" | "move" if from == to => reply.error("bad_request"),
            "library_sources" => {
                let facts = self.library_sources();
                reply.end("library_sources", facts);
            }
            "compare" => self.compare(reply, from, to),
            "move" => {
                let moved = self.move_manga(from, to, r["both"] == true, r["downloads"] == true);
                reply.end("done", moved.map(|()| json!({})));
            }
            "move_all" => {
                let pair = |m: &Value| Some((m[0].as_i64()?, m[1].as_i64()?));
                let moves = r["moves"].as_array().into_iter().flatten().filter_map(pair).collect();
                self.move_next(reply, moves, r["both"] == true, r["downloads"] == true, Vec::new());
            }
            _ => return Some(reply),
        }
        None
    }

    fn library_sources(&mut self) -> Result<Value, Fail> {
        let mut counts = HashMap::<i64, usize>::new();
        for e in self.library(|l| l.library())? {
            *counts.entry(e.manga.source).or_default() += 1;
        }
        let mut all = Vec::with_capacity(counts.len());
        for (id, count) in counts {
            // Without a name there is still its number.
            let (name, language) = match self.library(|l| l.source_name(id))? {
                _ if id == SOURCE => self.name_of(id)?,
                known => known.unwrap_or_else(|| (id.to_string(), String::new())),
            };
            all.push((id == SOURCE || self.sources.contains_key(&id), titles::sort_key(&name), language, id, name, count));
        }
        all.sort();
        let all: Value = (all.into_iter())
            .map(|(installed, _, language, id, name, count)| json!({ "id": id, "name": name, "language": language, "installed": installed, "count": count }))
            .collect();
        Ok(json!({ "sources": all }))
    }

    fn compare(&mut self, reply: Reply, from: i64, to: i64) {
        let manga = match self.stored_manga(to) {
            Ok(manga) => manga,
            Err(fail) => return reply.fail(&fail),
        };
        if !is_old(&manga, now_ms()) {
            let facts = self.compared(from, to);
            return reply.end("compared", facts);
        }
        if manga.source == SOURCE {
            let (local, back) = (self.local.clone(), self.back.clone());
            return self.pool.run(reply.stop.clone(), move |_| {
                let found = local.look(&manga);
                back.run(move |app| {
                    let facts = found.and_then(|(details, chapters)| app.take_update(&manga, details, chapters)).and_then(|_| app.compared(from, to));
                    reply.end("compared", facts);
                });
            });
        }
        let package = match self.package_of(manga.source) {
            Ok(package) => package,
            Err(fail) => return reply.fail(&fail),
        };
        let back = self.back.clone();
        self.workers.run(&package, reply.stop.clone(), move |extension| match ask_for_update(extension, &manga) {
            Err(e) => reply.fail(&e.into()),
            Ok((details, chapters)) => back.run(move |app| {
                let facts = app.take_update(&manga, details, chapters).and_then(|_| app.compared(from, to));
                reply.end("compared", facts);
            }),
        });
    }

    pub(crate) fn compared(&mut self, from: i64, to: i64) -> Result<Value, Fail> {
        let (old, new) = self.library(|l| Ok((l.chapters(from)?, l.chapters(to)?)))?;
        if new.is_empty() {
            return Err(Fail::new("empty"));
        }
        let all = carried(&old, &new, |_| true);
        let found: HashSet<i64> = all.iter().flat_map(|c| &c.from).copied().collect();
        let mut facts = json!({
            "read": all.iter().zip(&new).filter(|(c, n)| c.read && !n.read).count(),
            "lost": old.iter().filter(|c| c.read && !found.contains(&c.id)).count(),
        });
        // The groups hidden here will be hidden there too.
        let groups = self.library(|l| l.hidden_groups(from))?;
        for (side, id, chapters) in [("from", from, &old), ("to", to, &new)] {
            let manga = self.stored_manga(id)?;
            let (source, language) = self.name_of(manga.source)?;
            let chapters: Vec<_> = chapters.iter().filter(|c| !c.hidden && !groups.contains(&c.info.scanlators)).collect();
            let last = chapters.iter().map(|c| c.info.number).filter(|n| *n >= 0.0).reduce(f64::max);
            facts[side] = json!({ "title": manga.info.title, "source_name": source, "language": language,
                "chapters": chapters.len(), "last": last, "downloads": self.library(|l| l.download_states(id))?.len() });
        }
        Ok(facts)
    }

    /// One after the other, so that the core answers others in between.
    fn move_next(&mut self, reply: Reply, mut moves: VecDeque<(i64, i64)>, both: bool, downloads: bool, mut failed: Vec<Value>) {
        if reply.cancelled() {
            return;
        }
        let Some((from, to)) = moves.pop_front() else {
            return reply.send("done", json!({ "failed": failed }));
        };
        let moved = if from == to { Err(Fail::new("bad_request")) } else { self.move_manga(from, to, both, downloads) };
        if let Err(fail) = moved {
            let title = self.stored_manga(from).map(|m| m.info.title).unwrap_or_default();
            failed.push(json!({ "manga": from, "title": title, "error": fail.code }));
        }
        self.back.run(move |app| app.move_next(reply, moves, both, downloads, failed));
    }

    fn move_manga(&mut self, from: i64, to: i64, both: bool, downloads: bool) -> Result<(), Fail> {
        self.stored_manga(from)?;
        let before = self.stored_manga(to)?;
        if !before.has_chapters() {
            return Err(Fail::new("empty"));
        }
        let languages = self.languages();
        let all = self.library(|l| l.move_manga(from, to, both, |c| languages.fits(c)))?;
        let count = |fits: fn(&asobi_db::Carried) -> bool| all.iter().filter(|c| fits(c)).count();
        log::line(&format!("a manga was moved: {} chapters, {} known, {} read", all.len(), count(|c| !c.from.is_empty()), count(|c| c.read)));
        self.drop_own_cover(before.own_cover);
        if downloads { self.drop_downloads(&[from]) } else { Ok(()) }
    }
}
