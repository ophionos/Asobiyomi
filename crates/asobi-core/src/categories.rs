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
//! Errors of their own: `name_missing`, and `name_taken` when another category has that name.
//!
//! `library` (reading.rs) and `update_library` (updates.rs) take a `category`; 0 there means the manga in none.

use crate::app::App;
use crate::downloads::ids;
use crate::{Fail, Reply};
use asobi_db::LibraryEntry;
use serde_json::{json, Value};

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
                .and_then(|name| self.library(|l| l.add_category(&name, 0)))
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

    /// The library, or only what is in the `category` a request names.
    pub(crate) fn library_of(&mut self, r: &Value) -> Result<Vec<LibraryEntry>, Fail> {
        let mut all = self.library(|l| l.library())?;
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
}
