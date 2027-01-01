//! What the library's manga are at tracking services, and what those don't know yet.

use crate::{Library, Result};
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pending {
    #[default]
    Nothing,
    /// A chapter was read. The service may be ahead: then it is right.
    Read,
    /// The user chose this. It counts whatever the service has.
    Chosen,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub manga: i64,
    pub service: i64,
    pub remote: i64,
    pub entry: i64,
    pub title: String,
    pub url: String,
    pub total: i64,
    pub status: i64,
    pub read: f64,
    pub score: i64,
    pub started_at: i64,
    pub finished_at: i64,
    pub private: bool,
    pub pending: Pending,
}

const TRACK: &str = "SELECT manga_id, service, remote_id, remote_entry, remote_title, remote_url, remote_total, user_status, user_read, user_score,
    user_started_at, user_finished_at, state_pending, remote_private FROM manga_track";

fn track(r: &Row) -> Result<Track> {
    Ok(Track {
        manga: r.get(0)?,
        service: r.get(1)?,
        remote: r.get(2)?,
        entry: r.get(3)?,
        title: r.get(4)?,
        url: r.get(5)?,
        total: r.get(6)?,
        status: r.get(7)?,
        read: r.get(8)?,
        score: r.get(9)?,
        started_at: r.get(10)?,
        finished_at: r.get(11)?,
        pending: match r.get(12)? {
            0 => Pending::Nothing,
            1 => Pending::Read,
            _ => Pending::Chosen,
        },
        private: r.get(13)?,
    })
}

pub(crate) fn track_of(db: &Connection, manga: i64, service: i64) -> Result<Option<Track>> {
    db.prepare_cached(&format!("{TRACK} WHERE manga_id = ?1 AND service = ?2"))?.query_row([manga, service], track).optional()
}

pub(crate) fn save(db: &Connection, t: &Track) -> Result<()> {
    db
        .prepare_cached(
            "INSERT INTO manga_track (manga_id, service, remote_id, remote_entry, remote_title, remote_url, remote_total, user_status,
                user_read, user_score, user_started_at, user_finished_at, state_pending, remote_private)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
             ON CONFLICT (manga_id, service) DO UPDATE SET remote_id = excluded.remote_id, remote_entry = excluded.remote_entry,
                remote_title = excluded.remote_title, remote_url = excluded.remote_url, remote_total = excluded.remote_total,
                user_status = excluded.user_status, user_read = excluded.user_read, user_score = excluded.user_score,
                user_started_at = excluded.user_started_at, user_finished_at = excluded.user_finished_at,
                state_pending = excluded.state_pending, remote_private = excluded.remote_private",
        )?
        .execute(params![
            t.manga, t.service, t.remote, t.entry, t.title, t.url, t.total, t.status, t.read, t.score, t.started_at, t.finished_at,
            t.pending as i64, t.private
        ])
        .map(drop)
}

impl Library {
    pub fn tracks(&self, manga: i64) -> Result<Vec<Track>> {
        self.db.prepare_cached(&format!("{TRACK} WHERE manga_id = ?1 ORDER BY service"))?.query_map([manga], track)?.collect()
    }

    pub fn track(&self, manga: i64, service: i64) -> Result<Option<Track>> {
        track_of(&self.db, manga, service)
    }

    /// Of each manga in the library: the services where it is linked, and its score there, of 100. 0: none.
    pub fn scores(&self) -> Result<HashMap<i64, Vec<(i64, i64)>>> {
        let mut all: HashMap<i64, Vec<(i64, i64)>> = HashMap::new();
        let mut get = self.db.prepare_cached(
            "SELECT t.manga_id, t.service, t.user_score FROM manga_track t JOIN manga m ON m.id = t.manga_id WHERE m.user_favorite_at IS NOT NULL",
        )?;
        for one in get.query_map([], |r| Ok((r.get::<_, i64>(0)?, (r.get(1)?, r.get(2)?))))? {
            let (manga, link) = one?;
            all.entry(manga).or_default().push(link);
        }
        Ok(all)
    }

    /// What a service wasn't told yet, the oldest link first.
    pub fn tracks_pending(&self) -> Result<Vec<Track>> {
        self.db.prepare_cached(&format!("{TRACK} WHERE state_pending <> 0 ORDER BY id"))?.query_map([], track)?.collect()
    }

    /// Links a manga, or changes its link. One for each service.
    pub fn save_track(&self, t: &Track) -> Result<()> {
        save(&self.db, t)
    }

    pub fn remove_track(&self, manga: i64, service: i64) -> Result<()> {
        self.db.execute("DELETE FROM manga_track WHERE manga_id = ?1 AND service = ?2", [manga, service]).map(drop)
    }

    /// How far these chapters go that were read, or for none of them, the whole manga: from the first number that was read, up to one
    /// that wasn't. Who read 1 to 5 and looked into 100 is at 5.
    pub fn read_up_to(&self, manga: i64, chapters: &[i64]) -> Result<f64> {
        // A number counts as read if one of its versions was. What a hidden group made and nobody read is no gap.
        let mut all = self.db.prepare_cached(
            "SELECT id, remote_number, max(user_read) OVER (PARTITION BY remote_number), user_read FROM chapter
             WHERE manga_id = ?1 AND remote_number >= 0 AND (user_read OR NOT state_hidden) ORDER BY remote_number",
        )?;
        let (mut up_to, mut begun) = (0.0, false);
        for c in all.query_map([manga], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?, r.get::<_, bool>(2)?, r.get::<_, bool>(3)?)))? {
            let (id, number, read, this) = c?;
            if !chapters.is_empty() {
                if this && chapters.contains(&id) {
                    up_to = number;
                }
            } else if read {
                (up_to, begun) = (number, true);
            } else if begun {
                break;
            }
        }
        Ok(up_to)
    }
}
