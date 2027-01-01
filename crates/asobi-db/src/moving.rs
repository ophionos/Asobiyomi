//! Moving a manga to another source: what the user did with its chapters goes to the chapters of another one.

use crate::{now_ms, Chapter, Library, Result};
use rusqlite::{params, OptionalExtension};
use std::collections::BTreeMap;

/// What one chapter of the new source gets from those of the old one.
#[derive(Clone, Debug, PartialEq)]
pub struct Carried {
    pub chapter: i64,
    pub read: bool,
    pub bookmark: bool,
    /// The same chapter at the old source: several if several groups made it, none if it isn't there.
    pub from: Vec<i64>,
    /// Of several with this number, the one that gets the page and the history.
    pub first: bool,
}

/// Sources agree on numbers, seldom on names. Without a number the name is all there is.
fn same(a: &Chapter, b: &Chapter) -> bool {
    if a.info.number >= 0.0 || b.info.number >= 0.0 {
        a.info.number == b.info.number
    } else {
        a.info.name.trim().to_lowercase() == b.info.name.trim().to_lowercase()
    }
}

/// Compares two lists of chapters. `prefers`: of several versions of a chapter, those that the user would read.
///
/// A number that the old source didn't have counts as read when it lies between chapters that were read, such as 10.5, or 10 where
/// the old one had 10.1 and 10.2. After the last one that was read, nothing does.
pub fn carried(old: &[Chapter], new: &[Chapter], prefers: impl Fn(&Chapter) -> bool) -> Vec<Carried> {
    // In thousandths, which can be sorted.
    let key = |c: &Chapter| (c.info.number * 1000.0).round() as i64;
    let (mut read, mut groups) = (BTreeMap::new(), BTreeMap::<_, Vec<&Chapter>>::new());
    for c in old.iter().filter(|c| c.info.number >= 0.0) {
        *read.entry(key(c)).or_insert(false) |= c.read;
        groups.entry(key(c)).or_default().push(c);
    }
    let nameless: Vec<&Chapter> = old.iter().filter(|c| c.info.number < 0.0).collect();
    // The best version of each: one that is shown, that the user would read, and by the same people if there is one.
    let mut best = BTreeMap::new();
    let mut all: Vec<Carried> = (new.iter().enumerate())
        .map(|(i, c)| {
            let known = c.info.number >= 0.0;
            let candidates = if known { groups.get(&key(c)).map_or(&[][..], Vec::as_slice) } else { &nameless };
            let from: Vec<&&Chapter> = candidates.iter().filter(|o| same(o, c)).collect();
            let between = known && from.is_empty() && {
                let before = read.range(..key(c)).next_back().is_none_or(|(_, read)| *read);
                before && read.range(key(c)..).next().is_some_and(|(_, read)| *read)
            };
            if let Some(first) = from.first() {
                let rank = (c.hidden, !prefers(c), from.iter().all(|o| o.info.scanlators != c.info.scanlators), i);
                best.entry(first.id).and_modify(|b| *b = rank.min(*b)).or_insert(rank);
            }
            Carried {
                chapter: c.id,
                read: between || from.iter().any(|o| o.read),
                bookmark: from.iter().any(|o| o.bookmark),
                from: from.iter().map(|o| o.id).collect(),
                first: false,
            }
        })
        .collect();
    for (_, _, _, i) in best.into_values() {
        all[i].first = true;
    }
    all
}

impl Library {
    /// Gives a manga what the user did with another one, and puts it into the library. That one leaves it, unless `both` stay. It keeps
    /// its chapters and what was read of them, so moving it back loses nothing. All or nothing.
    pub fn move_manga(&mut self, from: i64, to: i64, both: bool, prefers: impl Fn(&Chapter) -> bool) -> Result<Vec<Carried>> {
        let groups = self.hidden_groups(from)?;
        let mut new = self.chapters(to)?;
        new.iter_mut().for_each(|c| c.hidden |= groups.contains(&c.info.scanlators));
        let all = carried(&self.chapters(from)?, &new, prefers);
        let change = self.db.transaction()?;
        {
            // Bookmarks and what was read already stay as well. Such a chapter is no news.
            let mut give = change.prepare_cached(
                "UPDATE chapter SET user_read = user_read OR ?2, user_bookmark = user_bookmark OR ?3,
                    user_last_page_read = iif(user_read OR ?2, 0, user_last_page_read), state_new_at = 0 WHERE id = ?1",
            )?;
            let mut found = change.prepare_cached(
                "UPDATE chapter SET state_date_fetch = min(state_date_fetch, (SELECT state_date_fetch FROM chapter WHERE id = ?2)) WHERE id = ?1",
            )?;
            let mut page = change.prepare_cached(
                "UPDATE chapter SET user_last_page_read = max(user_last_page_read,
                    (SELECT user_last_page_read FROM chapter WHERE id = ?2)) WHERE id = ?1 AND NOT user_read",
            )?;
            let mut history = change.prepare_cached(
                "INSERT INTO history (manga_id, chapter_id, read_at, read_duration)
                 SELECT ?3, ?1, read_at, read_duration FROM history WHERE chapter_id = ?2
                 ON CONFLICT (chapter_id) DO UPDATE SET read_at = max(read_at, excluded.read_at),
                    read_duration = max(read_duration, excluded.read_duration)",
            )?;
            let mut forget = change.prepare_cached("DELETE FROM history WHERE chapter_id = ?1")?;
            let mut place = change.prepare_cached("SELECT id FROM history WHERE chapter_id = ?1")?;
            let mut read = Vec::new();
            for c in all.iter().filter(|c| c.read || c.bookmark || !c.from.is_empty()) {
                give.execute(params![c.chapter, c.read, c.bookmark])?;
                for old in &c.from {
                    found.execute([c.chapter, *old])?;
                    if c.first {
                        page.execute([c.chapter, *old])?;
                        let place: Option<i64> = place.query_row([old], |r| r.get(0)).optional()?;
                        read.extend(place.map(|place| (place, c.chapter, *old)));
                    }
                }
            }
            // In the order they were read: of two at the same time, the history takes the one written down last.
            read.sort();
            for (_, chapter, old) in read {
                history.execute([chapter, old, to])?;
            }
            // Or it would be in the history twice.
            for old in all.iter().filter(|c| c.first && !both).flat_map(|c| &c.from) {
                forget.execute([old])?;
            }
            // Before it is in the library: that tells whose notes count.
            crate::personal::carry(&change, from, to)?;
            change.execute(
                "UPDATE manga SET user_favorite_at = coalesce(user_favorite_at, iif(?3, NULL, old.added), ?4),
                    user_reader_flags = old.reader, user_chapter_flags = old.chapters
                 FROM (SELECT user_favorite_at AS added, user_reader_flags AS reader, user_chapter_flags AS chapters FROM manga WHERE id = ?1) old
                 WHERE id = ?2",
                params![from, to, both, now_ms()],
            )?;
            change.execute("INSERT OR IGNORE INTO manga_category SELECT ?2, category_id FROM manga_category WHERE manga_id = ?1", [from, to])?;
            crate::groups::hide(&change, to, &groups)?;
            // Among them what a tracking service knows it as.
            change.execute("INSERT OR IGNORE INTO manga_leftovers SELECT ?2, bytes FROM manga_leftovers WHERE manga_id = ?1", [from, to])?;
            // The user's list goes on with the new one.
            let link = if both {
                "INSERT OR IGNORE INTO manga_track (manga_id, service, remote_id, remote_entry, remote_title, remote_url, remote_total, user_status,
                    user_read, user_score, user_started_at, user_finished_at, state_pending, remote_private)
                 SELECT ?2, service, remote_id, remote_entry, remote_title, remote_url, remote_total, user_status, user_read, user_score,
                    user_started_at, user_finished_at, state_pending, remote_private FROM manga_track WHERE manga_id = ?1"
            } else {
                "UPDATE OR IGNORE manga_track SET manga_id = ?2 WHERE manga_id = ?1"
            };
            change.execute(link, [from, to])?;
            if !both {
                change.execute("UPDATE manga SET user_favorite_at = NULL WHERE id = ?1", [from])?;
            }
        }
        change.commit()?;
        Ok(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ChapterInfo;

    fn list(all: &[(f64, bool)]) -> Vec<Chapter> {
        let one = |(id, (number, read)): (usize, &(f64, bool))| Chapter {
            id: id as i64,
            manga: 1,
            info: ChapterInfo { url: id.to_string(), name: format!(" Part {id}"), scanlators: String::new(), number: *number, date_upload: 0, memo: None },
            order: 0,
            read: *read,
            bookmark: false,
            last_page: 0,
            date_fetch: 0,
            download: None,
            hidden: false,
        };
        all.iter().enumerate().map(one).collect()
    }

    #[test]
    fn what_counts_as_read_at_the_new_source() {
        let read = |old: &[(f64, bool)], new: &[f64]| -> Vec<f64> {
            let new = list(&new.iter().map(|n| (*n, false)).collect::<Vec<_>>());
            let all = carried(&list(old), &new, |_| true);
            all.iter().zip(&new).filter(|(c, _)| c.read).map(|(_, c)| c.info.number).collect()
        };
        let old = [(1.0, true), (2.0, true), (3.0, false), (4.0, true)];
        assert_eq!(read(&old, &[0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 4.5, 5.0]), [0.5, 1.0, 1.5, 2.0, 4.0]);
        assert_eq!(read(&[(9.0, true), (10.1, true), (10.2, true)], &[10.0, 11.0]), [10.0], "one where there were two parts");
        assert_eq!(read(&[(1.0, false), (1.0, true)], &[1.0]), [1.0], "one group's was read");
        assert_eq!(read(&[], &[1.0]), [0.0; 0]);
        // Without a number: by name.
        assert_eq!(read(&[(-1.0, true), (-1.0, false)], &[-1.0, -1.0]), [-1.0]);
    }

    #[test]
    fn one_version_gets_the_page() {
        let mut new = list(&[(1.0, false), (1.0, false), (1.0, false), (2.0, false)]);
        new[2].info.scanlators = "Group".into();
        let mut old = list(&[(1.0, false)]);
        let first = |old: &[Chapter], prefers: &dyn Fn(&Chapter) -> bool| -> Vec<i64> {
            carried(old, &new, prefers).iter().filter(|c| c.first).map(|c| c.chapter).collect()
        };
        assert_eq!(first(&old, &|_| true), [0]);
        assert_eq!(first(&old, &|c| c.id == 1), [1]);
        old[0].info.scanlators = "Group".into();
        assert_eq!(first(&old, &|_| true), [2]);
    }
}
