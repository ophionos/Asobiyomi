//! The categories the user sorts the library into.
//!
//! | Request | Events |
//! |---|---|
//! | `categories`, perhaps with `manga` (ids) | `categories`: a list of `id`, `name`, `count`, in the user's order; `none`: how many manga are in no category. With `manga`, each has `chosen`: how many of these are in it |
//! | `add_category` with `name` | `done` with `category`: its id |
//! | `rename_category` with `category`, `name` | `done` |
//! | `move_category` with `category`, `to`: its new place, the first is 0 | `done` |
//! | `remove_category` with `category`: its manga stay in the library | `done` |
//! | `categorize` with `manga` (ids), and `add` and `remove`: ids of categories | `done` |
//!
//! With the setting `category_sort`, a new one starts with the order of the library (sorting.rs).
//!
//! Errors of their own: `name_missing`, and `name_taken` when another category has that name.
//!
//! `library` (reading.rs) and `update_library` (updates.rs) take a `category`; 0 there means the manga in none. `library` with `tab`
//! instead shows one of the library's tabs: that one, or the first if it has gone. Its answer has `tab`, and `tabs`: a list of `id`,
//! `name` (not for 0) and `count`, how many manga fit the search and the filters. Manga in no category come first, only if there are
//! any. Without categories there are no tabs, and all manga are shown.
//!
//! The settings `update_only` and `update_not`, lists of ids, say which categories an update of the whole library asks for: those, or
//! all if it names none; and never what is in one of the others. 0 again means the manga in none. A category that was removed
//! doesn't count. `downloads_new_only` and `downloads_new_not` say the same for downloading what an update finds,
//! and `downloads_remove_not` which ones keep their downloads when others are deleted by themselves.

use crate::app::App;
use crate::downloads::ids;
use crate::{Fail, Reply};
use asobi_db::LibraryEntry;
use serde_json::{json, Value};
use std::collections::HashSet;

fn there(found: bool) -> Result<Value, Fail> {
    if found { Ok(json!({})) } else { Err(Fail::new("not_found")) }
}

impl App {
    /// Gives the request back when it isn't one of these.
    pub(crate) fn category_request(&mut self, name: &str, reply: Reply, r: &Value) -> Option<Reply> {
        let id = r["category"].as_i64().unwrap_or_default();
        let result = match name {
            "categories" => {
                let facts = self.categories_facts(&ids(&r["manga"]));
                reply.end("categories", facts);
                return None;
            }
            "add_category" => (self.free_name(r, None))
                .and_then(|name| {
                    let flags = if self.is_on("category_sort") { self.or_librarys_order(0) } else { 0 };
                    self.library(|l| l.add_category(&name, flags))
                })
                .map(|id| json!({ "category": id })),
            "rename_category" => {
                self.free_name(r, Some(id)).and_then(|name| self.library(|l| l.rename_category(id, &name))).and_then(there)
            }
            "move_category" => match r["to"].as_u64() {
                Some(to) => self.library(|l| l.move_category(id, to as usize)).and_then(there),
                None => Err(Fail::new("bad_request")),
            },
            "remove_category" => self.library(|l| l.remove_category(id)).and_then(there),
            "categorize" => {
                self.library(|l| l.categorize(&ids(&r["manga"]), &ids(&r["add"]), &ids(&r["remove"]))).map(|()| json!({}))
            }
            _ => return Some(reply),
        };
        reply.end("done", result);
        None
    }

    fn categories_facts(&mut self, manga: &[i64]) -> Result<Value, Fail> {
        let (all, none) = self.library(|l| Ok((l.categories()?, l.uncategorized()?)))?;
        let mut list = Vec::with_capacity(all.len());
        for c in all {
            let mut facts = json!({ "id": c.id, "name": c.name, "count": c.manga });
            if !manga.is_empty() {
                let inside = self.library(|l| l.categorized(Some(c.id)))?;
                facts["chosen"] = manga.iter().filter(|m| inside.contains(m)).count().into();
            }
            list.push(facts);
        }
        Ok(json!({ "categories": list, "none": none }))
    }

    /// The name a request gives, if no category but `own` has it.
    fn free_name(&mut self, r: &Value, own: Option<i64>) -> Result<String, Fail> {
        let name = r["name"].as_str().unwrap_or_default().trim();
        if name.is_empty() {
            return Err(Fail::new("name_missing"));
        }
        match self.library(|l| l.category_named(name))? {
            Some(other) if Some(other) != own => Err(Fail::new("name_taken")),
            _ => Ok(name.into()),
        }
    }

    /// The library, or only what is in the `category` and from the `source` a request names.
    pub(crate) fn library_of(&mut self, r: &Value) -> Result<Vec<LibraryEntry>, Fail> {
        let mut all = self.library(|l| l.library())?;
        if let Some(source) = r["source"].as_i64() {
            all.retain(|e| e.manga.source == source);
        }
        match r["category"].as_i64() {
            None => {}
            Some(0) => {
                let sorted = self.library(|l| l.categorized(None))?;
                all.retain(|e| !sorted.contains(&e.manga.id));
            }
            Some(id) => {
                let inside = self.library(|l| l.categorized(Some(id)))?;
                all.retain(|e| inside.contains(&e.manga.id));
            }
        }
        Ok(all)
    }

    /// Leaves only the manga of the tab a request names. `all`: those that fit the search and the filters.
    pub(crate) fn only_tab(&mut self, r: &Value, all: &mut Vec<LibraryEntry>) -> Result<Value, Fail> {
        let Some(wish) = r["tab"].as_i64() else { return Ok(json!({})) };
        let (categories, none) = self.library(|l| Ok((l.categories()?, l.uncategorized()?)))?;
        if categories.is_empty() {
            return Ok(json!({ "tab": 0, "tabs": [] }));
        }
        let mut tabs = Vec::with_capacity(categories.len() + 1);
        if none > 0 {
            let sorted = self.library(|l| l.categorized(None))?;
            let ids: HashSet<i64> = all.iter().map(|e| e.manga.id).filter(|id| !sorted.contains(id)).collect();
            tabs.push((json!({ "id": 0, "count": ids.len() }), 0, ids));
        }
        for c in categories {
            let inside = self.library(|l| l.categorized(Some(c.id)))?;
            let ids: HashSet<i64> = all.iter().map(|e| e.manga.id).filter(|id| inside.contains(id)).collect();
            tabs.push((json!({ "id": c.id, "name": c.name, "count": ids.len() }), c.id, ids));
        }
        let open = tabs.iter().position(|(_, id, _)| *id == wish).unwrap_or(0);
        all.retain(|e| tabs[open].2.contains(&e.manga.id));
        let tab = tabs[open].1;
        Ok(json!({ "tab": tab, "tabs": tabs.into_iter().map(|(facts, _, _)| facts).collect::<Value>() }))
    }

    /// What an update asks for: one category, or the library without what the settings leave out.
    pub(crate) fn to_update(&mut self, r: &Value) -> Result<Vec<LibraryEntry>, Fail> {
        let mut all = self.library_of(r)?;
        if !r["category"].is_i64() {
            let wanted = self.wanted("update", all.iter().map(|e| e.manga.id).collect())?;
            all.retain(|e| wanted.contains(&e.manga.id));
        }
        Ok(all)
    }

    /// Those of these manga that the settings `{what}_only` and `{what}_not` want.
    pub(crate) fn wanted(&mut self, what: &str, mut manga: HashSet<i64>) -> Result<HashSet<i64>, Fail> {
        let there: Vec<i64> = self.library(|l| l.categories())?.iter().map(|c| c.id).collect();
        let named = |end: &str| -> Vec<i64> {
            let named = ids(&self.settings["values"][format!("{what}_{end}")]);
            named.into_iter().filter(|id| *id == 0 && !there.is_empty() || there.contains(id)).collect()
        };
        let (only, not) = (named("only"), named("not"));
        if only.is_empty() && not.is_empty() {
            return Ok(manga);
        }
        let sorted = self.library(|l| l.categorized(None))?;
        let mut inside = |categories: &[i64]| -> Result<HashSet<i64>, Fail> {
            let mut found = HashSet::new();
            for &id in categories {
                match id {
                    0 => found.extend(manga.difference(&sorted)),
                    _ => found.extend(self.library(|l| l.categorized(Some(id)))?),
                }
            }
            Ok(found)
        };
        let (wanted, unwanted) = (inside(&only)?, inside(&not)?);
        manga.retain(|id| (only.is_empty() || wanted.contains(id)) && !unwanted.contains(id));
        Ok(manga)
    }
}
