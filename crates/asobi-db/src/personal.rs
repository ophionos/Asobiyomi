//! What makes a manga someone's own: notes, and a cover they chose (v8.sql).

use crate::proto::Message;
use crate::{Library, Result};
use rusqlite::{params, Connection};

/// Where a manga in a backup of Mihon has them.
pub const NOTES_IN_BACKUP: u64 = 110;

/// Notes from a backup. Ours win.
pub(crate) fn add_notes(db: &Connection, manga: i64, notes: &str) -> Result<()> {
    db.prepare_cached("UPDATE manga SET user_notes = ?2 WHERE id = ?1 AND user_notes = '' AND ?2 <> ''")?.execute(params![manga, notes]).map(drop)
}

/// Backups that were restored before we knew notes left them among what we don't use.
pub(crate) fn notes_from_leftovers(db: &Connection) -> Result<()> {
    crate::backups::take_from_leftovers(db, NOTES_IN_BACKUP, |manga, m: &Message| add_notes(db, manga, &m.text(NOTES_IN_BACKUP)))
}

/// For a manga that goes on at another source. What was written there before stays too, if that one was in the library; otherwise it is what
/// an earlier move left. A cover can only be one of the two.
pub(crate) fn carry(db: &Connection, from: i64, to: i64) -> Result<()> {
    db.execute(
        "UPDATE manga SET
            user_notes = CASE WHEN old.notes IN ('', user_notes) THEN user_notes
                WHEN user_notes = '' OR user_favorite_at IS NULL THEN old.notes
                ELSE old.notes || char(10, 10) || user_notes END,
            user_cover = iif(old.cover <> '' AND (user_cover = '' OR user_favorite_at IS NULL), old.cover, user_cover)
         FROM (SELECT user_notes AS notes, user_cover AS cover FROM manga WHERE id = ?1) old WHERE id = ?2",
        [from, to],
    )
    .map(drop)
}

impl Library {
    /// Empty: none.
    pub fn set_notes(&self, manga: i64, notes: &str) -> Result<()> {
        self.db.execute("UPDATE manga SET user_notes = ?2 WHERE id = ?1", params![manga, notes]).map(drop)
    }

    /// A file's name. Empty: the source's cover.
    pub fn set_own_cover(&self, manga: i64, file: &str) -> Result<()> {
        self.db.execute("UPDATE manga SET user_cover = ?2 WHERE id = ?1", params![manga, file]).map(drop)
    }

    /// Whether a manga has this file as its cover. After a move, two have the same.
    pub fn uses_cover(&self, file: &str) -> Result<bool> {
        self.db.query_row("SELECT EXISTS (SELECT 1 FROM manga WHERE user_cover = ?1)", [file], |r| r.get(0))
    }
}
