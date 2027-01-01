//! The categories the user sorts the library into.

use crate::{Library, Result};
use rusqlite::{params, OptionalExtension};
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq)]
pub struct Category {
    pub id: i64,
    pub name: String,
    /// Mihon's numbers for how it is sorted, and others that we only keep for backups. 0: no order of its own.
    pub flags: i64,
    /// How many manga of the library are in it.
    pub manga: i64,
}

impl Library {
    /// In the user's order.
    pub fn categories(&self) -> Result<Vec<Category>> {
        self.db
            .prepare_cached(
                "SELECT id, name, flags, (SELECT count(*) FROM manga_category mc JOIN manga m ON m.id = mc.manga_id
                    WHERE mc.category_id = category.id AND m.user_favorite_at IS NOT NULL)
                 FROM category ORDER BY place, id",
            )?
            .query_map([], |r| Ok(Category { id: r.get(0)?, name: r.get(1)?, flags: r.get(2)?, manga: r.get(3)? }))?
            .collect()
    }

    /// How many manga of the library are in no category.
    pub fn uncategorized(&self) -> Result<i64> {
        self.db.query_row(
            "SELECT count(*) FROM manga WHERE user_favorite_at IS NOT NULL AND id NOT IN (SELECT manga_id FROM manga_category)",
            [],
            |r| r.get(0),
        )
    }

    /// The category with exactly this name.
    pub fn category_named(&self, name: &str) -> Result<Option<i64>> {
        self.db.query_row("SELECT id FROM category WHERE name = ?1", [name], |r| r.get(0)).optional()
    }

    /// Adds one at the end.
    pub fn add_category(&self, name: &str, flags: i64) -> Result<i64> {
        self.db.execute(
            "INSERT INTO category (name, place, flags) SELECT ?1, coalesce(max(place), -1) + 1, ?2 FROM category",
            params![name, flags],
        )?;
        Ok(self.db.last_insert_rowid())
    }

    /// False if there is no such category.
    pub fn rename_category(&self, id: i64, name: &str) -> Result<bool> {
        Ok(self.db.execute("UPDATE category SET name = ?2 WHERE id = ?1", params![id, name])? == 1)
    }

    /// False if there is no such category.
    pub fn set_category_flags(&self, id: i64, flags: i64) -> Result<bool> {
        Ok(self.db.execute("UPDATE category SET flags = ?2 WHERE id = ?1", [id, flags])? == 1)
    }

    /// Its manga stay in the library. False if there is no such category.
    pub fn remove_category(&self, id: i64) -> Result<bool> {
        Ok(self.db.execute("DELETE FROM category WHERE id = ?1", [id])? == 1)
    }

    /// Puts one at another place; the first is 0, and too far means the end. False if there is no such category.
    pub fn move_category(&mut self, id: i64, to: usize) -> Result<bool> {
        let mut order: Vec<i64> = self.categories()?.into_iter().map(|c| c.id).collect();
        let Some(from) = order.iter().position(|c| *c == id) else { return Ok(false) };
        order.remove(from);
        order.insert(to.min(order.len()), id);
        let change = self.db.transaction()?;
        for (place, id) in order.iter().enumerate() {
            change.prepare_cached("UPDATE category SET place = ?2 WHERE id = ?1")?.execute([*id, place as i64])?;
        }
        change.commit()?;
        Ok(true)
    }

    /// Puts each of these manga into the categories `add` and takes it out of `remove`; its others stay. Numbers that don't exist
    /// are passed over.
    pub fn categorize(&mut self, manga: &[i64], add: &[i64], remove: &[i64]) -> Result<()> {
        let change = self.db.transaction()?;
        {
            let mut out = change.prepare_cached("DELETE FROM manga_category WHERE manga_id = ?1 AND category_id = ?2")?;
            let mut into = change.prepare_cached(
                "INSERT OR IGNORE INTO manga_category SELECT m.id, c.id FROM manga m, category c WHERE m.id = ?1 AND c.id = ?2",
            )?;
            for m in manga {
                for c in remove {
                    out.execute([m, c])?;
                }
                for c in add {
                    into.execute([m, c])?;
                }
            }
        }
        change.commit()
    }

    /// The categories of a manga, in the user's order.
    pub fn categories_of(&self, manga: i64) -> Result<Vec<i64>> {
        self.db
            .prepare_cached(
                "SELECT c.id FROM manga_category mc JOIN category c ON c.id = mc.category_id WHERE mc.manga_id = ?1 ORDER BY c.place, c.id",
            )?
            .query_map([manga], |r| r.get(0))?
            .collect()
    }

    /// The manga in a category, or for `None` those in any.
    pub fn categorized(&self, category: Option<i64>) -> Result<HashSet<i64>> {
        self.db
            .prepare_cached("SELECT manga_id FROM manga_category WHERE ?1 IS NULL OR category_id = ?1")?
            .query_map([category], |r| r.get(0))?
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::*;

    #[test]
    fn a_library_of_every_earlier_version_gets_categories() {
        for version in 1..MIGRATIONS.len() {
            let dir = std::env::temp_dir().join(format!("asobi-db-categories-{}-{version}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join("library.db");
            let (old, _) = Library::open_with(&path, &MIGRATIONS[..version]).unwrap();
            old.db.execute("INSERT INTO manga (source_id, remote_url, remote_title, user_favorite_at) VALUES (1, '/a', 'A', 5)", []).unwrap();
            drop(old);
            let (mut l, opened) = Library::open(&path).unwrap();
            assert_eq!(opened, Opened::Normally);
            assert_eq!((l.categories().unwrap(), l.uncategorized().unwrap()), (vec![], 1));
            let c = l.add_category("Later", 0).unwrap();
            l.categorize(&[1], &[c], &[]).unwrap();
            assert_eq!(l.uncategorized().unwrap(), 0);
            // A manga that is deleted leaves nothing behind.
            l.db.execute("DELETE FROM manga", []).unwrap();
            assert!(l.categorized(None).unwrap().is_empty());
            drop(l);
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }
}
