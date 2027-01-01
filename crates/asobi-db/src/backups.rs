//! What a backup needs of the library, and how one is restored into it (docs/specs/backups.md).

use crate::proto::Message;
use crate::{Chapter, ChapterInfo, Library, Manga, MangaInfo, Result, Track};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{Map, Value};
use std::collections::HashMap;

/// A manga from a backup.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Restored {
    pub source: i64,
    pub info: MangaInfo,
    /// 0: in the library, but nobody knows since when.
    pub favorite_at: Option<i64>,
    pub reader_flags: i64,
    /// What earlier versions made of the same backup: they copied the number without translating it.
    pub reader_flags_as_copied: Option<i64>,
    pub chapter_flags: i64,
    pub initialized: bool,
    /// Ids of ours. None of them: it stays in those it is in.
    pub categories: Vec<i64>,
    pub chapters: Vec<RestoredChapter>,
    /// The address of a chapter, when it was read last, and for how long.
    pub history: Vec<(String, i64, i64)>,
    /// Its links at tracking services. `manga` in them doesn't count.
    pub tracks: Vec<Track>,
    pub hidden_groups: Vec<String>,
    pub notes: String,
    pub leftovers: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RestoredChapter {
    pub info: ChapterInfo,
    pub order: i64,
    pub read: bool,
    pub bookmark: bool,
    pub last_page: i64,
    pub date_fetch: i64,
    pub leftovers: Vec<u8>,
}

/// A manga with all that belongs into a backup.
#[derive(Clone, Debug, PartialEq)]
pub struct Whole {
    pub manga: Manga,
    pub chapters: Vec<Chapter>,
    /// As in [`Restored`].
    pub history: Vec<(String, i64, i64)>,
    pub categories: Vec<i64>,
    pub tracks: Vec<Track>,
    pub hidden_groups: Vec<String>,
    pub leftovers: Vec<u8>,
    /// By the chapter's id.
    pub chapter_leftovers: HashMap<i64, Vec<u8>>,
}

/// Both together. Where they differ, ours counts.
fn memos(ours: Option<String>, theirs: &Option<String>) -> Option<String> {
    let (Some(ours), Some(theirs)) = (&ours, theirs) else { return ours.or_else(|| theirs.clone()) };
    let read = |t: &str| serde_json::from_str::<Map<String, Value>>(t).ok();
    let (Some(mine), Some(mut all)) = (read(ours), read(theirs)) else { return Some(ours.clone()) };
    if all.keys().all(|k| mine.contains_key(k)) {
        return Some(ours.clone());
    }
    all.extend(mine);
    Some(Value::Object(all).to_string())
}

fn earlier(ours: Option<i64>, theirs: Option<i64>) -> Option<i64> {
    let known = [ours, theirs].into_iter().flatten().filter(|t| *t > 0).min();
    known.or(ours).or(theirs)
}

/// For a step to a version that knows one more field of a manga in a backup: `take` gets each manga that has it among its leftovers.
pub(crate) fn take_from_leftovers(db: &Connection, field: u64, take: impl Fn(i64, &Message) -> Result<()>) -> Result<()> {
    let all: Vec<(i64, Vec<u8>)> =
        db.prepare("SELECT manga_id, bytes FROM manga_leftovers")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_>>()?;
    for (manga, bytes) in all {
        let Some(m) = Message::read(&bytes) else { continue };
        let rest = m.without(&[field]);
        if rest.len() == bytes.len() {
            continue;
        }
        take(manga, &m)?;
        if rest.is_empty() {
            db.execute("DELETE FROM manga_leftovers WHERE manga_id = ?1", [manga])?;
        } else {
            db.execute("UPDATE manga_leftovers SET bytes = ?2 WHERE manga_id = ?1", params![manga, rest])?;
        }
    }
    Ok(())
}

/// The manga's id, and whether it is new here.
fn restore_manga(db: &Connection, r: &Restored) -> Result<(i64, bool)> {
    let m = &r.info;
    let ours = db
        .prepare_cached(
            "SELECT id, user_favorite_at, state_initialized, remote_memo, user_reader_flags, user_chapter_flags FROM manga
             WHERE source_id = ?1 AND remote_url = ?2",
        )?
        .query_row(params![r.source, m.url], |o| {
            Ok((o.get::<_, i64>(0)?, o.get::<_, Option<i64>>(1)?, o.get::<_, bool>(2)?, o.get::<_, Option<String>>(3)?, o.get::<_, i64>(4)?,
                o.get::<_, i64>(5)?))
        })
        .optional()?;
    let Some((id, favorite_at, initialized, memo, reader_flags, chapter_flags)) = ours else {
        db.prepare_cached(
            "INSERT INTO manga (source_id, remote_url, remote_title, remote_author, remote_artist, remote_description, remote_genre,
                remote_status, remote_cover, remote_update_strategy, remote_memo, user_favorite_at, user_reader_flags,
                user_chapter_flags, state_initialized)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        )?
        .execute(params![
            r.source, m.url, m.title, m.author, m.artist, m.description, m.genre, m.status, m.cover, m.update_strategy, m.memo, r.favorite_at,
            r.reader_flags, r.chapter_flags, r.initialized
        ])?;
        return Ok((db.last_insert_rowid(), true));
    };
    if r.initialized && !initialized {
        db.prepare_cached(
            "UPDATE manga SET remote_title = ?2, remote_author = ?3, remote_artist = ?4, remote_description = ?5, remote_genre = ?6,
                remote_status = ?7, remote_cover = ?8, remote_update_strategy = ?9, state_initialized = 1 WHERE id = ?1",
        )?
        .execute(params![id, m.title, m.author, m.artist, m.description, m.genre, m.status, m.cover, m.update_strategy])?;
    }
    // One that was only seen in a list has no choices of the user yet, except those that were made.
    let flags = |ours: i64, theirs: i64| if favorite_at.is_none() && ours == 0 { theirs } else { ours };
    // Up to 3 it can as well be the user's choice. Above, it would be a page size that says by chance the same as Mihon's number.
    let wrong = reader_flags > 3 && r.reader_flags_as_copied == Some(reader_flags);
    db.prepare_cached("UPDATE manga SET user_favorite_at = ?2, remote_memo = ?3, user_reader_flags = ?4, user_chapter_flags = ?5 WHERE id = ?1")?
        .execute(params![
            id,
            earlier(favorite_at, r.favorite_at),
            memos(memo, &m.memo),
            if wrong { r.reader_flags } else { flags(reader_flags, r.reader_flags) },
            flags(chapter_flags, r.chapter_flags)
        ])?;
    Ok((id, false))
}

fn restore_chapters(db: &Connection, manga: i64, all: &[RestoredChapter]) -> Result<()> {
    let mut get = db.prepare_cached(
        "SELECT id, user_read, user_bookmark, user_last_page_read, remote_memo FROM chapter WHERE manga_id = ?1 AND remote_url = ?2",
    )?;
    let mut add = db.prepare_cached(
        "INSERT INTO chapter (manga_id, remote_url, remote_name, remote_scanlators, remote_number, remote_date_upload, remote_order,
            remote_memo, user_read, user_bookmark, user_last_page_read, state_date_fetch) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
    )?;
    let mut change = db.prepare_cached(
        "UPDATE chapter SET user_read = ?2, user_bookmark = ?3, user_last_page_read = ?4, remote_memo = ?5 WHERE id = ?1",
    )?;
    let mut keep = db.prepare_cached("INSERT OR IGNORE INTO chapter_leftovers VALUES (?1, ?2)")?;
    // One that is in the backup twice is found here the second time, so the same rule joins them.
    for c in all {
        let i = &c.info;
        let ours = get
            .query_row(params![manga, i.url], |o| {
                Ok((o.get::<_, i64>(0)?, (o.get::<_, bool>(1)?, o.get::<_, bool>(2)?, o.get::<_, i64>(3)?, o.get::<_, Option<String>>(4)?)))
            })
            .optional()?;
        let id = match ours {
            None => {
                add.execute(params![
                    manga, i.url, i.name, i.scanlators, i.number, i.date_upload, c.order, i.memo, c.read, c.bookmark, c.last_page, c.date_fetch
                ])?;
                db.last_insert_rowid()
            }
            Some((id, old)) => {
                let new = (old.0 || c.read, old.1 || c.bookmark, old.2.max(c.last_page), memos(old.3.clone(), &i.memo));
                if new != old {
                    change.execute(params![id, new.0, new.1, new.2, new.3])?;
                }
                id
            }
        };
        if !c.leftovers.is_empty() {
            keep.execute(params![id, c.leftovers])?;
        }
    }
    Ok(())
}

fn restore_history(db: &Connection, manga: i64, all: &[(String, i64, i64)]) -> Result<()> {
    // A chapter that was in a library twice has two entries: read as late as either, and for as long as both.
    let mut joined: HashMap<&str, (i64, i64)> = HashMap::new();
    for (url, at, duration) in all.iter().filter(|(_, at, _)| *at > 0) {
        let entry = joined.entry(url).or_default();
        *entry = (entry.0.max(*at), entry.1.saturating_add((*duration).max(0)));
    }
    let mut save = db.prepare_cached(
        "INSERT INTO history (manga_id, chapter_id, read_at, read_duration)
         SELECT manga_id, id, ?3, ?4 FROM chapter WHERE manga_id = ?1 AND remote_url = ?2
         ON CONFLICT (chapter_id) DO UPDATE SET read_at = max(read_at, excluded.read_at),
            read_duration = max(read_duration, excluded.read_duration)",
    )?;
    for (url, (at, duration)) in joined {
        save.execute(params![manga, url, at, duration])?;
    }
    Ok(())
}

/// A link of ours stays. If it is the same manga there, what was read further counts.
fn restore_tracks(db: &Connection, manga: i64, all: &[Track]) -> Result<()> {
    for t in all {
        match crate::tracking::track_of(db, manga, t.service)? {
            None => crate::tracking::save(db, &Track { manga, ..t.clone() })?,
            Some(ours) if ours.remote == t.remote && t.read > ours.read => crate::tracking::save(db, &Track { read: t.read, ..ours })?,
            Some(_) => (),
        }
    }
    Ok(())
}

impl Library {
    /// Adds manga from a backup to what is here, all of them or none. Nothing is taken away. How many were not here before.
    pub fn restore(&mut self, all: &[Restored]) -> Result<usize> {
        let change = self.db.transaction()?;
        let mut added = 0;
        for r in all {
            let (id, new) = restore_manga(&change, r)?;
            added += usize::from(new);
            if !r.categories.is_empty() {
                change.prepare_cached("DELETE FROM manga_category WHERE manga_id = ?1")?.execute([id])?;
                for c in &r.categories {
                    change
                        .prepare_cached("INSERT OR IGNORE INTO manga_category SELECT ?1, id FROM category WHERE id = ?2")?
                        .execute([id, *c])?;
                }
            }
            restore_chapters(&change, id, &r.chapters)?;
            restore_history(&change, id, &r.history)?;
            restore_tracks(&change, id, &r.tracks)?;
            crate::groups::hide(&change, id, &r.hidden_groups)?;
            crate::personal::add_notes(&change, id, &r.notes)?;
            if !r.leftovers.is_empty() {
                change.prepare_cached("INSERT OR IGNORE INTO manga_leftovers VALUES (?1, ?2)")?.execute(params![id, r.leftovers])?;
            }
        }
        change.commit()?;
        Ok(added)
    }

    /// The name of a source, unless we have one.
    pub fn add_source_name(&self, id: i64, name: &str, language: &str) -> Result<()> {
        self.db.prepare_cached("INSERT OR IGNORE INTO source VALUES (?1, ?2, ?3)")?.execute(params![id, name, language]).map(drop)
    }

    /// The manga that belong into a backup: the library, and those outside it that were read or have hidden groups or notes.
    pub fn to_back_up(&self) -> Result<Vec<i64>> {
        self.db
            .prepare_cached(
                "SELECT id FROM manga WHERE user_favorite_at IS NOT NULL OR state_unread < state_chapters OR user_notes <> ''
                    OR id IN (SELECT manga_id FROM history) OR id IN (SELECT manga_id FROM hidden_group) ORDER BY id",
            )?
            .query_map([], |r| r.get(0))?
            .collect()
    }

    /// `None` if it is gone.
    pub fn whole(&self, id: i64) -> Result<Option<Whole>> {
        let Some(manga) = self.manga(id)? else { return Ok(None) };
        let history = self
            .db
            .prepare_cached(
                "SELECT c.remote_url, h.read_at, h.read_duration FROM history h JOIN chapter c ON c.id = h.chapter_id
                 WHERE h.manga_id = ?1 ORDER BY h.read_at, h.id",
            )?
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<Result<_>>()?;
        let leftovers = self
            .db
            .prepare_cached("SELECT bytes FROM manga_leftovers WHERE manga_id = ?1")?
            .query_row([id], |r| r.get(0))
            .optional()?
            .unwrap_or_default();
        let chapter_leftovers = self
            .db
            .prepare_cached("SELECT l.chapter_id, l.bytes FROM chapter c JOIN chapter_leftovers l ON l.chapter_id = c.id WHERE c.manga_id = ?1")?
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_>>()?;
        Ok(Some(Whole {
            chapters: self.chapters(id)?,
            categories: self.categories_of(id)?,
            tracks: self.tracks(id)?,
            hidden_groups: self.hidden_groups(id)?,
            manga,
            history,
            leftovers,
            chapter_leftovers,
        }))
    }

    /// What a backup had besides manga and we don't use.
    pub fn backup_leftovers(&self) -> Result<Vec<u8>> {
        Ok(self.db.query_row("SELECT bytes FROM backup_leftovers", [], |r| r.get(0)).optional()?.unwrap_or_default())
    }

    pub fn keep_backup_leftovers(&self, bytes: &[u8]) -> Result<()> {
        self.db.execute("INSERT OR REPLACE INTO backup_leftovers VALUES (1, ?1)", [bytes]).map(drop)
    }
}
