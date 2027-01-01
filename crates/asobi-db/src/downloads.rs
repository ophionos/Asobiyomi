//! Chapters on the card, the queue of those to fetch, and the list of new chapters.

use crate::{now_ms, Library, Result, LOCAL};
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadState {
    Waiting,
    Failed,
    There,
}

impl DownloadState {
    pub(crate) fn from(n: i64) -> DownloadState {
        match n {
            0 => DownloadState::Waiting,
            1 => DownloadState::Failed,
            _ => DownloadState::There,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Download {
    pub chapter: i64,
    pub manga: i64,
    pub title: String,
    pub name: String,
    pub state: DownloadState,
    pub file: String,
    pub bytes: i64,
    pub pages: i64,
    pub error: String,
    pub read: bool,
    pub bookmark: bool,
    /// Negative: nobody knows.
    pub number: f64,
    /// 0: nobody knows.
    pub uploaded: i64,
}

const DOWNLOAD: &str = "SELECT d.chapter_id, c.manga_id, m.remote_title, c.remote_name, d.state, d.file, d.bytes, d.pages, d.error,
    c.user_read, c.user_bookmark, c.remote_number, c.remote_date_upload FROM download d JOIN chapter c ON c.id = d.chapter_id JOIN manga m ON m.id = c.manga_id";

fn download(r: &Row) -> Result<Download> {
    Ok(Download {
        chapter: r.get(0)?,
        manga: r.get(1)?,
        title: r.get(2)?,
        name: r.get(3)?,
        state: DownloadState::from(r.get(4)?),
        file: r.get(5)?,
        bytes: r.get(6)?,
        pages: r.get(7)?,
        error: r.get(8)?,
        read: r.get(9)?,
        bookmark: r.get(10)?,
        number: r.get(11)?,
        uploaded: r.get(12)?,
    })
}

/// A file on the card that belongs to a chapter.
#[derive(Clone, Debug, PartialEq)]
pub struct FoundDownload {
    pub chapter: i64,
    pub file: String,
    pub bytes: i64,
    pub pages: i64,
}

/// A manga with chapters on the card.
#[derive(Clone, Debug, PartialEq)]
pub struct Downloaded {
    pub manga: i64,
    pub title: String,
    pub chapters: i64,
    pub bytes: i64,
}

/// A chapter that appeared since the manga was known.
#[derive(Clone, Debug, PartialEq)]
pub struct NewChapter {
    pub chapter: i64,
    pub manga: i64,
    pub title: String,
    pub name: String,
    pub scanlators: String,
    pub read: bool,
    pub bookmark: bool,
    pub last_page: i64,
    pub at: i64,
    pub download: Option<DownloadState>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadOrder {
    /// By the chapter's number.
    Number,
    /// By when the source got it.
    Uploaded,
}

fn put_in_order<'a>(db: &Connection, queue: impl Iterator<Item = &'a Download>) -> Result<()> {
    let mut put = db.prepare_cached("UPDATE download SET place = ?2 WHERE chapter_id = ?1 AND place <> ?2")?;
    for (place, d) in queue.enumerate() {
        put.execute([d.chapter, place as i64])?;
    }
    Ok(())
}

impl Library {
    /// Puts chapters at the end of the queue. Those that are there or wait already stay as they are; a failed one gets another try.
    /// Files that the reader put on the card are left out.
    pub fn queue_downloads(&mut self, chapters: &[i64]) -> Result<usize> {
        let change = self.db.transaction()?;
        let mut added = 0;
        // Asked once: for each chapter it would take longer the longer the queue is.
        let last: i64 = change.query_row("SELECT coalesce(max(place), 0) FROM download", [], |r| r.get(0))?;
        for id in chapters {
            added += change
                .prepare_cached(
                    "INSERT INTO download (chapter_id, place) SELECT c.id, ?2 FROM chapter c JOIN manga m ON m.id = c.manga_id
                        WHERE c.id = ?1 AND m.source_id <> ?3
                     ON CONFLICT DO UPDATE SET state = 0, error = '', place = excluded.place WHERE state = 1",
                )?
                .execute([*id, last + 1 + added as i64, LOCAL])?;
        }
        change.commit()?;
        Ok(added)
    }

    pub fn download(&self, chapter: i64) -> Result<Option<Download>> {
        self.db.prepare_cached(&format!("{DOWNLOAD} WHERE d.chapter_id = ?1"))?.query_row([chapter], download).optional()
    }

    /// The next one to fetch.
    pub fn next_download(&self) -> Result<Option<Download>> {
        self.db.prepare_cached(&format!("{DOWNLOAD} WHERE d.state = 0 ORDER BY d.place LIMIT 1"))?.query_row([], download).optional()
    }

    /// What waits or failed, in the order of the queue.
    pub fn download_queue(&self) -> Result<Vec<Download>> {
        self.db.prepare_cached(&format!("{DOWNLOAD} WHERE d.state < 2 ORDER BY d.place"))?.query_map([], download)?.collect()
    }

    /// What is on the card, of one manga or of all.
    pub fn downloads(&self, manga: Option<i64>) -> Result<Vec<Download>> {
        self.db
            .prepare_cached(&format!("{DOWNLOAD} WHERE d.state = 2 AND (?1 IS NULL OR c.manga_id = ?1)"))?
            .query_map([manga], download)?
            .collect()
    }

    pub fn downloaded_manga(&self) -> Result<Vec<Downloaded>> {
        self.db
            .prepare_cached(
                "SELECT m.id, m.remote_title, count(*), sum(d.bytes) FROM download d JOIN chapter c ON c.id = d.chapter_id
                 JOIN manga m ON m.id = c.manga_id WHERE d.state = 2 GROUP BY m.id ORDER BY m.remote_title COLLATE NOCASE, m.id",
            )?
            .query_map([], |r| Ok(Downloaded { manga: r.get(0)?, title: r.get(1)?, chapters: r.get(2)?, bytes: r.get(3)? }))?
            .collect()
    }

    pub fn download_states(&self, manga: i64) -> Result<HashMap<i64, DownloadState>> {
        self.db
            .prepare_cached("SELECT d.chapter_id, d.state FROM download d JOIN chapter c ON c.id = d.chapter_id WHERE c.manga_id = ?1")?
            .query_map([manga], |r| Ok((r.get(0)?, DownloadState::from(r.get(1)?))))?
            .collect()
    }

    /// How many bytes they take.
    pub fn download_bytes(&self) -> Result<i64> {
        self.db.query_row("SELECT coalesce(sum(bytes), 0) FROM download WHERE state = 2", [], |r| r.get(0))
    }

    /// False if nobody wants it any more.
    pub fn download_done(&self, chapter: i64, file: &str, bytes: i64, pages: i64) -> Result<bool> {
        self.db
            .execute(
                "UPDATE download SET state = 2, file = ?2, bytes = ?3, pages = ?4, error = '' WHERE chapter_id = ?1",
                params![chapter, file, bytes, pages],
            )
            .map(|n| n > 0)
    }

    /// These are there, also if they waited or failed. One that has a file already keeps it.
    pub fn downloads_found(&mut self, found: &[FoundDownload]) -> Result<()> {
        let change = self.db.transaction()?;
        for f in found {
            change
                .prepare_cached(
                    "INSERT INTO download (chapter_id, state, place, file, bytes, pages) VALUES (?1, 2, 0, ?2, ?3, ?4)
                     ON CONFLICT DO UPDATE SET state = 2, file = excluded.file, bytes = excluded.bytes, pages = excluded.pages, error = ''
                        WHERE state < 2",
                )?
                .execute(params![f.chapter, f.file, f.bytes, f.pages])?;
        }
        change.commit()
    }

    /// Every manga that is stored: its source, and its id.
    pub fn manga_by_source(&self) -> Result<Vec<(i64, i64)>> {
        self.db.prepare_cached("SELECT source_id, id FROM manga")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
    }

    pub fn download_failed(&self, chapter: i64, error: &str) -> Result<()> {
        self.db.execute("UPDATE download SET state = 1, error = ?2 WHERE chapter_id = ?1", params![chapter, error]).map(drop)
    }

    /// Every failed one waits again.
    pub fn retry_downloads(&self) -> Result<()> {
        self.db.execute("UPDATE download SET state = 0, error = '' WHERE state = 1", []).map(drop)
    }

    /// Moves chapters to the front or the end of the queue. Among themselves they stay as they were. A failed one waits again.
    pub fn move_downloads(&mut self, which: impl Fn(&Download) -> bool, first: bool) -> Result<()> {
        let queue = self.download_queue()?;
        let (moved, others): (Vec<_>, Vec<_>) = queue.into_iter().partition(which);
        let change = self.db.transaction()?;
        for d in &moved {
            change.prepare_cached("UPDATE download SET state = 0, error = '' WHERE chapter_id = ?1")?.execute([d.chapter])?;
        }
        let order = if first { moved.iter().chain(&others) } else { others.iter().chain(&moved) };
        put_in_order(&change, order)?;
        change.commit()
    }

    /// Puts the whole queue in order. What has no number or date comes last, and equal ones stay as they were.
    pub fn sort_downloads(&mut self, by: DownloadOrder, down: bool) -> Result<()> {
        let mut queue = self.download_queue()?;
        let key = |d: &Download| match by {
            DownloadOrder::Number => Some(d.number).filter(|n| *n >= 0.0),
            DownloadOrder::Uploaded => Some(d.uploaded as f64).filter(|t| *t > 0.0),
        };
        queue.sort_by(|a, b| match (key(a), key(b)) {
            (Some(a), Some(b)) if down => b.total_cmp(&a),
            (Some(a), Some(b)) => a.total_cmp(&b),
            (a, b) => b.is_some().cmp(&a.is_some()),
        });
        let change = self.db.transaction()?;
        put_in_order(&change, queue.iter())?;
        change.commit()
    }

    /// Forgets them. The files are the caller's.
    pub fn forget_downloads(&mut self, chapters: &[i64]) -> Result<()> {
        let change = self.db.transaction()?;
        for id in chapters {
            change.prepare_cached("DELETE FROM download WHERE chapter_id = ?1")?.execute([id])?;
        }
        change.commit()
    }

    /// New chapters of manga in the library, without those by hidden groups, that `fits` takes, newest first. `before` continues an earlier list: the time and the
    /// chapter of its last.
    pub fn new_chapters(&self, before: (i64, i64), count: usize, fits: impl Fn(&NewChapter) -> bool) -> Result<Vec<NewChapter>> {
        self.db
            .prepare_cached(
                "SELECT c.id, m.id, m.remote_title, c.remote_name, c.remote_scanlators, c.user_read, c.state_new_at,
                    (SELECT d.state FROM download d WHERE d.chapter_id = c.id), c.user_bookmark, c.user_last_page_read
                 FROM chapter c JOIN manga m ON m.id = c.manga_id
                 WHERE c.state_new_at > 0 AND NOT c.state_hidden AND m.user_favorite_at IS NOT NULL AND (c.state_new_at, -c.id) < (?1, -?2)
                 ORDER BY c.state_new_at DESC, c.id",
            )?
            .query_map([before.0, before.1], |r| {
                Ok(NewChapter {
                    chapter: r.get(0)?,
                    manga: r.get(1)?,
                    title: r.get(2)?,
                    name: r.get(3)?,
                    scanlators: r.get(4)?,
                    read: r.get(5)?,
                    at: r.get(6)?,
                    download: r.get::<_, Option<i64>>(7)?.map(DownloadState::from),
                    bookmark: r.get(8)?,
                    last_page: r.get(9)?,
                })
            })?
            .filter(|c| c.as_ref().map_or(true, &fits))
            .take(count)
            .collect()
    }

    /// How many of them were found after `seen` and aren't read.
    pub fn count_new(&self, seen: i64) -> Result<i64> {
        self.db
            .prepare_cached(
                "SELECT count(*) FROM chapter c JOIN manga m ON m.id = c.manga_id
                 WHERE c.state_new_at > max(?1, 0) AND NOT c.state_hidden AND c.user_read = 0 AND m.user_favorite_at IS NOT NULL",
            )?
            .query_row([seen], |r| r.get(0))
    }

    /// When the newest of them was found, or 0.
    pub fn newest_new(&self) -> Result<i64> {
        self.db.prepare_cached("SELECT coalesce(max(state_new_at), 0) FROM chapter WHERE state_new_at > 0 AND NOT state_hidden")?.query_row([], |r| r.get(0))
    }

    /// The list of new chapters starts anew. The chapters stay.
    pub fn forget_new(&self) -> Result<()> {
        self.db.execute("UPDATE chapter SET state_new_at = 0 WHERE state_new_at > 0 AND state_new_at <= ?1", [now_ms()]).map(drop)
    }

    /// Other manga in the library with this title: probably the same from another source.
    pub fn same_title(&self, manga: i64) -> Result<Vec<(i64, i64)>> {
        self.db
            .prepare_cached(
                "SELECT o.id, o.source_id FROM manga m JOIN manga o ON o.id <> m.id AND o.user_favorite_at IS NOT NULL
                    AND o.remote_title = m.remote_title COLLATE NOCASE WHERE m.id = ?1",
            )?
            .query_map([manga], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect()
    }
}
