//! Groups whose chapters the user doesn't want to see, for each manga. Triggers keep `state_hidden` and the counts (v7.sql).

use crate::proto::Message;
use crate::{Library, Result};
use rusqlite::{params, Connection};

/// Where a manga in a backup of Mihon has them.
pub const GROUPS_IN_BACKUP: u64 = 108;

/// Hides more groups of a manga. A chapter without a group can't be hidden, as in Mihon.
pub(crate) fn hide(db: &Connection, manga: i64, groups: &[String]) -> Result<()> {
    let mut add = db.prepare_cached("INSERT OR IGNORE INTO hidden_group VALUES (?1, ?2)")?;
    groups.iter().filter(|g| !g.trim().is_empty()).try_for_each(|g| add.execute(params![manga, g]).map(drop))
}

/// Backups that were restored before we knew these groups left them among what we don't use.
pub(crate) fn take_from_leftovers(db: &Connection) -> Result<()> {
    let all: Vec<(i64, Vec<u8>)> =
        db.prepare("SELECT manga_id, bytes FROM manga_leftovers")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_>>()?;
    for (manga, bytes) in all {
        let Some(m) = Message::read(&bytes) else { continue };
        let groups = m.texts(GROUPS_IN_BACKUP);
        if groups.is_empty() {
            continue;
        }
        hide(db, manga, &groups)?;
        let rest = m.without(&[GROUPS_IN_BACKUP]);
        if rest.is_empty() {
            db.execute("DELETE FROM manga_leftovers WHERE manga_id = ?1", [manga])?;
        } else {
            db.execute("UPDATE manga_leftovers SET bytes = ?2 WHERE manga_id = ?1", params![manga, rest])?;
        }
    }
    Ok(())
}

impl Library {
    /// By name. Also those that have no chapters at the moment.
    pub fn hidden_groups(&self, manga: i64) -> Result<Vec<String>> {
        self.db.prepare_cached("SELECT name FROM hidden_group WHERE manga_id = ?1 ORDER BY name")?.query_map([manga], |r| r.get(0))?.collect()
    }

    /// Hides these and no others.
    pub fn set_hidden_groups(&mut self, manga: i64, groups: &[String]) -> Result<()> {
        let before = self.hidden_groups(manga)?;
        let change = self.db.transaction()?;
        for gone in before.iter().filter(|g| !groups.contains(g)) {
            change.execute("DELETE FROM hidden_group WHERE manga_id = ?1 AND name = ?2", params![manga, gone])?;
        }
        hide(&change, manga, groups)?;
        change.commit()
    }
}
