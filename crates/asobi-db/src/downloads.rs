//! Chapters on the card, the queue of those to fetch, and the list of new chapters.

use crate::{now_ms, Library, Result, LOCAL};
use rusqlite::{params, OptionalExtension, Row};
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
}

const DOWNLOAD: &str = "SELECT d.chapter_id, c.manga_id, m.remote_title, c.remote_name, d.state, d.file, d.bytes, d.pages, d.error,
    c.user_read, c.user_bookmark FROM download d JOIN chapter c ON c.id = d.chapter_id JOIN manga m ON m.id = c.manga_id";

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
    })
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

    pub fn download_failed(&self, chapter: i64, error: &str) -> Result<()> {
        self.db.execute("UPDATE download SET state = 1, error = ?2 WHERE chapter_id = ?1", params![chapter, error]).map(drop)
    }

    /// Every failed one waits again.
    pub fn retry_downloads(&self) -> Result<()> {
        self.db.execute("UPDATE download SET state = 0, error = '' WHERE state = 1", []).map(drop)
    }

    /// To the front of the queue.
    pub fn download_first(&self, chapter: i64) -> Result<()> {
        self.db
            .execute(
                "UPDATE download SET place = (SELECT min(place) FROM download) - 1, state = 0, error = '' WHERE chapter_id = ?1 AND state < 2",
                [chapter],
            )
            .map(drop)
    }

    /// Forgets them. The files are the caller's.
    pub fn forget_downloads(&mut self, chapters: &[i64]) -> Result<()> {
        let change = self.db.transaction()?;
        for id in chapters {
            change.prepare_cached("DELETE FROM download WHERE chapter_id = ?1")?.execute([id])?;
        }
        change.commit()
    }

    /// New chapters of manga in the library that `fits` takes, newest first. `before` continues an earlier list: the time and the
    /// chapter of its last.
    pub fn new_chapters(&self, before: (i64, i64), count: usize, fits: impl Fn(&NewChapter) -> bool) -> Result<Vec<NewChapter>> {
        self.db
            .prepare_cached(
                "SELECT c.id, m.id, m.remote_title, c.remote_name, c.remote_scanlators, c.user_read, c.state_new_at,
                    (SELECT d.state FROM download d WHERE d.chapter_id = c.id), c.user_bookmark, c.user_last_page_read
                 FROM chapter c JOIN manga m ON m.id = c.manga_id
                 WHERE c.state_new_at > 0 AND m.user_favorite_at IS NOT NULL AND (c.state_new_at, -c.id) < (?1, -?2)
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
                 WHERE c.state_new_at > max(?1, 0) AND c.user_read = 0 AND m.user_favorite_at IS NOT NULL",
            )?
            .query_row([seen], |r| r.get(0))
    }

    /// When the newest of them was found, or 0.
    pub fn newest_new(&self) -> Result<i64> {
        self.db.prepare_cached("SELECT coalesce(max(state_new_at), 0) FROM chapter WHERE state_new_at > 0")?.query_row([], |r| r.get(0))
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
