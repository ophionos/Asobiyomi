//! Finding, for many manga at once, the same one at other sources (docs/decisions/2027-01-01-which-match.md).
//!
//! | Request | Events |
//! |---|---|
//! | `find_matches` with `manga`: ids, and `sources`: where to look, the best first | for each manga, in any order, `progress` with `manga`, `failed`: how many sources did not answer, and `match`: null, or what `compared` (moving.rs) has, with `id`, the new manga, and `unsure`: null, or why the user should look at it first. Then `done` |
//!
//! `unsure` is `title`: it has another one; `author`: it has another one; `several`: the source has more than one of this title; or `library`: it
//! is in the library already. Without a network it all ends in the error `offline`.

use crate::app::App;
use crate::limits::{MATCHES_AT_ONCE, SAME_TITLE, SITE_IS_GONE};
use crate::local::SOURCE;
use crate::reading::{ask_for_update, is_old, stored};
use crate::updates::site_is_gone;
use crate::{lock, log, Fail, Reply};
use asobi_db::{now_ms, Listed, Manga, MangaInfo};
use asobi_engine::Error;
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

/// Titles that are less alike than this have nothing to do with each other.
const ALIKE: f64 = 0.75;
/// A shorter title is part of too many others.
const LONG_ENOUGH: usize = 5;

#[derive(Default)]
struct Progress {
    left: VecDeque<i64>,
    working: usize,
    ended: bool,
    /// Failures of each site, one after the other.
    in_a_row: HashMap<i64, usize>,
}

/// One request.
struct Run {
    reply: Reply,
    sources: Vec<i64>,
    progress: Mutex<Progress>,
}

/// One manga, on its way from source to source.
struct Hunt {
    run: Arc<Run>,
    old: Manga,
    /// The next of the sources.
    next: usize,
    failed: usize,
    best: Option<Match>,
    /// At the source that it is at now: those to ask about, and what was found out.
    ask: VecDeque<Listed>,
    here: Vec<Match>,
}

struct Match {
    unsure: Option<&'static str>,
    same_author: bool,
    /// Chapters that were read and aren't there, and the highest number.
    lost: i64,
    last: f64,
    facts: Value,
}

impl Match {
    fn is_better_than(&self, other: &Match) -> bool {
        let rank = |m: &Match| (m.unsure.is_none(), -m.lost);
        rank(self) > rank(other) || rank(self) == rank(other) && self.last > other.last
    }
}

/// A letter without its accent, as far as titles in Latin letters have them.
fn plain(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ę' => 'e',
        'ì' | 'í' | 'î' | 'ï' | 'ī' => 'i',
        'ñ' | 'ń' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ō' | 'ø' => 'o',
        'š' | 'ś' => 's',
        'ù' | 'ú' | 'û' | 'ü' | 'ū' => 'u',
        'ý' | 'ÿ' => 'y',
        'ž' | 'ź' | 'ż' => 'z',
        c => c,
    }
}

/// The words of a title, without capitals, accents and punctuation.
fn words(title: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    for c in title.replace('&', " and ").to_lowercase().chars().map(plain) {
        // "Don't" is one word.
        if c.is_alphanumeric() {
            words.last_mut().unwrap().push(c);
        } else if !matches!(c, '\'' | '’') && !words.last().unwrap().is_empty() {
            words.push(String::new());
        }
    }
    words.retain(|w| !w.is_empty());
    words
}

/// 1: the same title, perhaps written in another way. 0: another one.
fn alike(a: &str, b: &str) -> f64 {
    let (a_words, b_words) = (words(a), words(b));
    let (a_key, b_key): (Vec<char>, Vec<char>) = (a_words.concat().chars().collect(), b_words.concat().chars().collect());
    if a_key.is_empty() || b_key.is_empty() {
        // Only signs, such as "!?".
        return if a.trim() == b.trim() { 1.0 } else { 0.0 };
    }
    if a_key == b_key {
        return 1.0;
    }
    // Part 2 is never part 3. Without a number in one of them, it may still be meant.
    let numbers = |words: &[String]| -> Vec<String> { words.iter().filter(|w| w.chars().all(|c| c.is_ascii_digit())).cloned().collect() };
    let (a_numbers, b_numbers) = (numbers(&a_words), numbers(&b_words));
    if !a_numbers.is_empty() && !b_numbers.is_empty() && a_numbers != b_numbers {
        return 0.0;
    }
    // How many letters have to change.
    let mut row: Vec<usize> = (0..=b_key.len()).collect();
    for (i, x) in a_key.iter().enumerate() {
        let mut before = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b_key.iter().enumerate() {
            let changed = before + usize::from(x != y);
            before = row[j + 1];
            row[j + 1] = changed.min(before + 1).min(row[j] + 1);
        }
    }
    let close = 1.0 - row[b_key.len()] as f64 / a_key.len().max(b_key.len()) as f64;
    // One has a subtitle that the other leaves out.
    let (short, long) = if a_words.len() < b_words.len() { (&a_words, &b_words) } else { (&b_words, &a_words) };
    let inside = long.starts_with(short) && short.concat().chars().count() >= LONG_ENOUGH;
    // Never 1: that means the same.
    close.max(if inside { ALIKE } else { 0.0 }).min(0.99)
}

/// Those of a source's answer that may be this one: all of the same title, or else the one that is most alike.
fn candidates(title: &str, found: Vec<Listed>) -> Vec<Listed> {
    let mut all: Vec<(f64, Listed)> = found.into_iter().map(|m| (alike(title, &m.title), m)).filter(|(a, _)| *a >= ALIKE).collect();
    // Stable: what the source names first stays first.
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let most = if all.first().is_some_and(|(a, _)| *a == 1.0) { SAME_TITLE } else { 1 };
    let least = all.first().map_or(1.0, |(a, _)| *a);
    all.into_iter().take_while(|(a, _)| *a == least).take(most).map(|(_, m)| m).collect()
}

/// Whether two manga have an author in common, or None when nobody can tell: one of them has none, or another alphabet.
fn same_author(a: &MangaInfo, b: &MangaInfo) -> Option<bool> {
    let names = |m: &MangaInfo| -> Vec<String> {
        words(&format!("{} {}", m.author, m.artist)).into_iter().filter(|w| w.chars().count() > 1 && w != "unknown" && w != "updating").collect()
    };
    let (a, b) = (names(a), names(b));
    if a.iter().any(|name| b.contains(name)) {
        return Some(true);
    }
    let latin = |names: &[String]| names.iter().any(|n| n.chars().all(|c| c.is_ascii_alphanumeric()));
    (latin(&a) && latin(&b)).then_some(false)
}

impl App {
    /// Gives the request back when it isn't this one.
    pub(crate) fn matching_request(&mut self, name: &str, reply: Reply, r: &Value) -> Option<Reply> {
        if name != "find_matches" {
            return Some(reply);
        }
        let sources: Vec<i64> = crate::downloads::ids(&r["sources"]).into_iter().filter(|s| *s != SOURCE).collect();
        let left: VecDeque<i64> = crate::downloads::ids(&r["manga"]).into();
        log::line(&format!("looking for {} manga in {} sources", left.len(), sources.len()));
        let progress = Mutex::new(Progress { left, working: MATCHES_AT_ONCE, ..Default::default() });
        let run = Arc::new(Run { reply, sources, progress });
        for _ in 0..MATCHES_AT_ONCE {
            self.match_next(run.clone());
        }
        None
    }

    fn match_next(&mut self, run: Arc<Run>) {
        let next = {
            let mut progress = lock(&run.progress);
            let next = progress.left.pop_front().filter(|_| !progress.ended);
            if next.is_none() {
                progress.working -= 1;
                if progress.working == 0 && !progress.ended {
                    run.reply.send("done", json!({}));
                }
            }
            next
        };
        let Some(id) = next else { return };
        match self.stored_manga(id) {
            Ok(old) => self.match_at_next_source(Hunt { run, old, next: 0, failed: 0, best: None, ask: VecDeque::new(), here: Vec::new() }),
            Err(_) => self.match_ends(run, id, None, 0),
        }
    }

    fn match_ends(&mut self, run: Arc<Run>, id: i64, found: Option<Match>, failed: usize) {
        if run.reply.cancelled() || lock(&run.progress).ended {
            return;
        }
        run.reply.send("progress", json!({ "manga": id, "match": found.map(|m| m.facts), "failed": failed }));
        // By way of the queue, so that others get their turn.
        self.back.run(move |app| app.match_next(run));
    }

    fn match_at_next_source(&mut self, mut hunt: Hunt) {
        loop {
            let Some(source) = hunt.run.sources.get(hunt.next).copied() else {
                return self.match_ends(hunt.run, hunt.old.id, hunt.best, hunt.failed);
            };
            hunt.next += 1;
            if source == hunt.old.source {
                continue;
            }
            let gone = lock(&hunt.run.progress).in_a_row.get(&source).is_some_and(|n| *n >= SITE_IS_GONE);
            let package = match self.package_of(source) {
                Ok(package) if !gone => package,
                _ => {
                    hunt.failed += 1;
                    continue;
                }
            };
            let (back, stop, title) = (self.back.clone(), hunt.run.reply.stop.clone(), hunt.old.info.title.clone());
            return self.workers.run(&package, stop, move |extension| {
                let found = extension.map_err(Error::clone).and_then(|e| {
                    let found = e.search(source, &title, &Value::Null, 1)?;
                    // Some sites find nothing when there are signs in it.
                    let simple = words(&title).join(" ");
                    if found.manga.is_empty() && !simple.is_empty() && simple != title.to_lowercase() {
                        return e.search(source, &simple, &Value::Null, 1);
                    }
                    Ok(found)
                });
                back.run(move |app| {
                    let found = found.map_err(Fail::from).and_then(|found| {
                        let list: Vec<MangaInfo> = found.manga.into_iter().map(stored).filter(|m| !m.url.is_empty()).collect();
                        app.library(|l| l.remember(source, &list))
                    });
                    match found {
                        Ok(found) => {
                            lock(&hunt.run.progress).in_a_row.remove(&source);
                            hunt.ask = candidates(&hunt.old.info.title, found).into();
                            app.match_ask(hunt, source);
                        }
                        Err(fail) => app.match_failed(hunt, source, &fail),
                    }
                });
            });
        }
    }

    fn match_failed(&mut self, mut hunt: Hunt, source: i64, fail: &Fail) {
        {
            let mut progress = lock(&hunt.run.progress);
            if progress.ended {
                return;
            }
            if fail.code == "offline" {
                progress.ended = true;
                return hunt.run.reply.fail(fail);
            }
            if site_is_gone(&fail.code) {
                *progress.in_a_row.entry(source).or_default() += 1;
            }
        }
        hunt.failed += 1;
        hunt.ask.clear();
        self.match_here(hunt);
    }

    /// Asks for the chapters of the next one that may be it.
    fn match_ask(&mut self, mut hunt: Hunt, source: i64) {
        let Some(listed) = hunt.ask.pop_front() else { return self.match_here(hunt) };
        let asked = self.stored_manga(listed.id).and_then(|new| Ok((new, self.package_of(source)?)));
        let (new, package) = match asked {
            Ok(asked) => asked,
            Err(fail) => return self.match_failed(hunt, source, &fail),
        };
        if !is_old(&new, now_ms()) {
            self.match_found(&mut hunt, &listed);
            return self.match_ask(hunt, source);
        }
        let back = self.back.clone();
        self.workers.run(&package, hunt.run.reply.stop.clone(), move |extension| {
            let answer = ask_for_update(extension, &new);
            back.run(move |app| match answer.map_err(Fail::from).and_then(|(details, chapters)| app.take_update(&new, details, chapters)) {
                Ok(_) => {
                    app.match_found(&mut hunt, &listed);
                    app.match_ask(hunt, source);
                }
                Err(fail) => app.match_failed(hunt, source, &fail),
            });
        });
    }

    /// Notes what is known about one of them. Without chapters it is of no use.
    fn match_found(&mut self, hunt: &mut Hunt, listed: &Listed) {
        let old = &hunt.old;
        let (Ok(new), Ok(mut facts)) = (self.stored_manga(listed.id), self.compared(old.id, listed.id)) else { return };
        let author = same_author(&old.info, &new.info);
        let unsure = if alike(&old.info.title, &listed.title) < 1.0 {
            Some("title")
        } else if author == Some(false) {
            Some("author")
        } else {
            listed.favorite.then_some("library")
        };
        facts["id"] = listed.id.into();
        // As the source lists it: that is what was compared.
        facts["to"]["title"] = listed.title.clone().into();
        let (lost, last) = (facts["lost"].as_i64().unwrap_or_default(), facts["to"]["last"].as_f64().unwrap_or(-1.0));
        hunt.here.push(Match { unsure, same_author: author == Some(true), lost, last, facts });
    }

    /// All that this source has is known.
    fn match_here(&mut self, mut hunt: Hunt) {
        let mut here = std::mem::take(&mut hunt.here);
        // Two different manga may have the same title. Only the author tells them apart.
        if here.len() > 1 {
            if here.iter().filter(|m| m.same_author).count() == 1 {
                here.retain(|m| m.same_author);
            } else {
                here.iter_mut().filter(|m| m.unsure.is_none()).for_each(|m| m.unsure = Some("several"));
            }
        }
        for mut found in here {
            found.facts["unsure"] = found.unsure.into();
            if hunt.best.as_ref().is_none_or(|best| found.is_better_than(best)) {
                hunt.best = Some(found);
            }
        }
        // Good enough: nobody asks the other sources for nothing.
        let enough = hunt.best.as_ref().is_some_and(|m| {
            m.unsure.is_none() && m.lost == 0 && m.last >= m.facts["from"]["last"].as_f64().unwrap_or(-1.0)
        });
        if enough {
            return self.match_ends(hunt.run, hunt.old.id, hunt.best, hunt.failed);
        }
        self.match_at_next_source(hunt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_title_in_another_spelling() {
        for (a, b) in [("Title 1", "title-1"), ("Café & Bar!", "Cafe and Bar"), ("Don't Look", "Dont look"), ("Shōjo: The End", "Shojo – the End"), ("漫画", "漫画"), ("!?", "!?")] {
            assert_eq!(alike(a, b), 1.0, "{a} {b}");
        }
        // Alike, but someone should look.
        for (a, b) in [("The Long Road", "The Long Roads"), ("Long Road", "Long Road: Another Day"), ("Long Road", "Long Road 2"), ("Long Road I", "Long Road II")] {
            assert!((ALIKE..1.0).contains(&alike(a, b)), "{a} {b}: {}", alike(a, b));
        }
        for (a, b) in [("Road", "Road to the North"), ("Title 1", "Another"), ("Long Road 1", "Long Road 2"), ("漫画", "作品"), ("!?", "??"), ("", "Title")] {
            assert!(alike(a, b) < ALIKE, "{a} {b}: {}", alike(a, b));
        }
    }

    #[test]
    fn those_of_the_same_title_or_else_one() {
        let pick = |title: &str, found: &[&str]| -> Vec<i64> {
            let list = found.iter().enumerate().map(|(i, t)| Listed { id: i as i64, title: t.to_string(), favorite: false }).collect();
            candidates(title, list).iter().map(|m| m.id).collect()
        };
        assert_eq!(pick("Long Road", &["Long Roads", "Other", "long road", "Long Road!"]), [2, 3]);
        assert_eq!(pick("Long Road", &["Other", "Long Roads", "Long Roads"]), [1]);
        assert_eq!(pick("Long Road", &["Other"]), [0; 0]);
        // Even if it is all that the source found.
        assert_eq!(pick("Long Road", &[]), [0; 0]);
    }

    #[test]
    fn authors_tell_manga_apart() {
        let by = |author: &str| MangaInfo { author: author.into(), ..Default::default() };
        let same = |a: &str, b: &str| same_author(&by(a), &by(b));
        assert_eq!(same("Mori Hana", "Hana MORI"), Some(true));
        assert_eq!(same("Mori Hana", "Ito Ken"), Some(false));
        assert_eq!(same("Mori Hana", ""), None);
        assert_eq!(same("Mori Hana", "森花"), None);
        assert_eq!(same("Mori Hana", "Unknown"), None);
    }
}
