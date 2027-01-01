//! The order of the library: one for all, or another one for each category.
//!
//! | Request | Events |
//! |---|---|
//! | `sort_category` with `category`, `sort`, `down`: as in `library` | `done` |
//! | `sort_categories`: each category that has no order of its own yet gets that of the library (`library_sort` and `library_down` in the settings) | `done` |
//!
//! `library` with `tab` and `each` shows that tab in its category's own order, if it has one. `sort` and `down` in its answer say which
//! order that was. Manga in no category have none of their own: Mihon's category for them isn't in a backup either.
//!
//! An order is stored as Mihon's numbers, in the category's `flags`, so that a backup fits. 0 means by title, from Z to A, for Mihon, but is
//! also what every category had before there was a choice. So 0 is "none of its own" here, and Z to A has a bit that Mihon leaves alone.

use crate::app::App;
use crate::{reading::shuffled, titles, Fail, Reply};
use asobi_db::LibraryEntry;
use serde_json::{json, Value};
use std::cmp::Reverse;

/// What Mihon calls them: `LibrarySort.Type`.
const SORTS: &[(&str, i64)] = &[
    ("title", 0x00),
    ("read", 0x04),
    ("checked", 0x08),
    ("unread", 0x0C),
    ("chapters", 0x10),
    ("latest", 0x14),
    ("found", 0x18),
    ("added", 0x1C),
    ("score", 0x20),
    ("random", 0x3C),
];
const SORT: i64 = 0x3C;
const ASCENDING: i64 = 0x40;
/// Ours. Only set where nothing else would be.
const CHOSEN: i64 = 0x100;

/// Mihon counts from the smallest up. We begin with the newest or the most, except for titles.
fn ascending(sort: &str, down: bool) -> bool {
    (sort == "title") != down
}

fn with_order(flags: i64, sort: &str, down: bool) -> i64 {
    let number = SORTS.iter().find(|(name, _)| *name == sort).map_or(0, |(_, number)| *number);
    let flags = flags & !(SORT | ASCENDING | CHOSEN) | number | if ascending(sort, down) { ASCENDING } else { 0 };
    if flags == 0 { CHOSEN } else { flags }
}

/// `None`: the category has none of its own.
fn order_of(flags: i64) -> Option<(&'static str, bool)> {
    if flags == 0 {
        return None;
    }
    // One that we don't have is by title, as in Mihon.
    let sort = SORTS.iter().find(|(_, number)| *number == flags & SORT).map_or("title", |(name, _)| *name);
    Some((sort, ascending(sort, false) != (flags & ASCENDING != 0)))
}

/// What a backup by Mihon says about a category.
pub(crate) fn from_mihon(flags: i64) -> i64 {
    if flags == 0 { CHOSEN } else { flags }
}

/// Of all services that have one.
pub(crate) fn mean_score(links: &[(i64, i64)]) -> Option<f64> {
    let scores: Vec<i64> = links.iter().map(|(_, score)| *score).filter(|score| *score > 0).collect();
    (!scores.is_empty()).then(|| scores.iter().sum::<i64>() as f64 / scores.len() as f64)
}

fn wish(r: &Value) -> Result<(&str, bool), Fail> {
    match r["sort"].as_str() {
        Some(sort) if SORTS.iter().any(|(name, _)| *name == sort) => Ok((sort, r["down"] == true)),
        _ => Err(Fail::new("bad_request")),
    }
}

impl App {
    /// Gives the request back when it isn't one of these.
    pub(crate) fn sorting_request(&mut self, name: &str, reply: Reply, r: &Value) -> Option<Reply> {
        let result = match name {
            "sort_category" => wish(r).and_then(|(sort, down)| {
                let id = r["category"].as_i64().unwrap_or_default();
                let all = self.library(|l| l.categories())?;
                let c = all.iter().find(|c| c.id == id).ok_or_else(|| Fail::new("not_found"))?;
                self.library(|l| l.set_category_flags(id, with_order(c.flags, sort, down)))
            }),
            "sort_categories" => {
                let flags = self.or_librarys_order(0);
                self.library(|l| {
                    for c in l.categories()?.iter().filter(|c| c.flags == 0) {
                        l.set_category_flags(c.id, flags)?;
                    }
                    Ok(true)
                })
            }
            _ => return Some(reply),
        };
        reply.end("done", result.map(|_| json!({})));
        None
    }

    /// The flags of a category, or if it has no order of its own, those for the order of the whole library.
    pub(crate) fn or_librarys_order(&self, flags: i64) -> i64 {
        let values = &self.settings["values"];
        if flags != 0 { flags } else { with_order(0, values["library_sort"].as_str().unwrap_or("title"), values["library_down"] == true) }
    }

    /// Sorts what a request for the library shows. `tab`: the category that is open. Which order it was.
    pub(crate) fn sort_library(&mut self, r: &Value, tab: Option<i64>, all: &mut [LibraryEntry]) -> Result<(String, bool), Fail> {
        let own = match tab.filter(|id| r["each"] == true && *id != 0) {
            Some(id) => self.library(|l| l.categories())?.iter().find(|c| c.id == id).and_then(|c| order_of(c.flags)),
            None => None,
        };
        let (sort, down) = own.or(wish(r).ok()).unwrap_or(("title", r["down"] == true));
        match sort {
            "added" => all.sort_by_key(|e| Reverse(e.manga.favorite_at)),
            "read" => all.sort_by_key(|e| Reverse(e.last_read_at)),
            "checked" => all.sort_by_key(|e| Reverse(e.manga.asked_at)),
            "unread" => all.sort_by_key(|e| Reverse(e.manga.unread)),
            "chapters" => all.sort_by_key(|e| Reverse(e.manga.chapters)),
            "latest" | "found" => {
                let times = self.library(|l| l.latest_chapters())?;
                all.sort_by_key(|e| {
                    let (latest, found) = times.get(&e.manga.id).copied().unwrap_or_default();
                    Reverse(if sort == "latest" { latest } else { found })
                });
            }
            "random" => {
                let seed = r["seed"].as_i64().unwrap_or_default();
                all.sort_by_cached_key(|e| shuffled(e.manga.id, seed));
            }
            _ => all.sort_by_cached_key(|e| titles::sort_key(&e.manga.info.title)),
        }
        if down {
            all.reverse();
        }
        if sort == "score" {
            // Turned around too, those without one come last.
            let scores = self.library(|l| l.scores())?;
            let of = |e: &LibraryEntry| scores.get(&e.manga.id).and_then(|links| mean_score(links));
            all.sort_by(|a, b| match (of(a), of(b)) {
                (Some(a), Some(b)) if down => a.total_cmp(&b),
                (Some(a), Some(b)) => b.total_cmp(&a),
                (a, b) => b.is_some().cmp(&a.is_some()),
            });
        }
        Ok((sort.into(), down))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mihons_numbers() {
        // As Mihon writes them: by title from A to Z, the newest first, the fewest chapters first.
        for (order, flags) in [(("title", false), 0x40), (("added", false), 0x1C), (("unread", true), 0x4C)] {
            assert_eq!((order_of(flags), with_order(0, order.0, order.1)), (Some(order), flags));
        }
        for (sort, _) in SORTS {
            for down in [false, true] {
                assert_eq!(order_of(with_order(0, sort, down)), Some((*sort, down)));
            }
        }
        assert_eq!((order_of(0), order_of(from_mihon(0))), (None, Some(("title", true))));
        // Other bits stay, and ours goes when it isn't needed any more.
        assert_eq!((with_order(0x203, "read", false), with_order(CHOSEN, "title", false)), (0x207, 0x40));
    }
}
