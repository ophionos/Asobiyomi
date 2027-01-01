//! Which chapter comes next. Sites list a chapter once for each translation and each group; a reader wants it once, in a language
//! they read, and from the same people as before if they made it (D32). The language is a tag in front of the group: "[en] Group".

use asobi_db::{Chapter, DownloadState};

/// The languages the user chose, for sources in several languages.
pub(crate) struct Languages(pub(crate) Vec<String>);

impl Languages {
    fn has(&self, language: &str) -> bool {
        let base = language.split(['-', '_']).next().unwrap_or_default();
        self.0.iter().any(|l| l == language || l == base)
    }

    /// Shown, and in a language the user reads, or in no known one.
    pub(crate) fn fits(&self, c: &Chapter) -> bool {
        !c.hidden && language(c).is_none_or(|l| self.has(l))
    }
}

fn language(c: &Chapter) -> Option<&str> {
    let (tag, _) = c.info.scanlators.strip_prefix('[')?.split_once(']')?;
    let known = (2..=7).contains(&tag.len()) && tag.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-' || b == b'_');
    (known && tag.bytes().take(2).all(|b| b.is_ascii_lowercase())).then_some(tag)
}

/// The same chapter by others. By the same people it is a second part.
fn copies(a: &Chapter, b: &Chapter) -> bool {
    a.info.number >= 0.0 && a.info.number == b.info.number && a.info.scanlators != b.info.scanlators
}

/// Whether someone who reads `from` can read this one, and wants to.
pub(crate) fn usable(c: &Chapter, from: &Chapter, languages: &Languages) -> bool {
    !c.hidden && (language(c) == language(from) || languages.fits(c))
}

/// The one after `at`, or before it. `chapters` are in reading order.
pub(crate) fn step(chapters: &[Chapter], at: usize, forward: bool, languages: &Languages) -> Option<usize> {
    let from = &chapters[at];
    let ahead: Vec<usize> = if forward { (at + 1..chapters.len()).collect() } else { (0..at).rev().collect() };
    let usable = |c: &Chapter| usable(c, from, languages);
    // Only copies right beside it: a second season may count from 1 again.
    let mut ahead = ahead.into_iter().skip_while(|&i| copies(from, &chapters[i])).skip_while(|&i| !usable(&chapters[i])).peekable();
    let first = *ahead.peek()?;
    let same = ahead.take_while(|&i| i == first || copies(&chapters[first], &chapters[i])).filter(|&i| usable(&chapters[i]));
    // The first of the best.
    same.min_by_key(|&i| {
        let c = &chapters[i];
        // One that is on the card opens at once, and without a network.
        (c.download != Some(DownloadState::There), c.info.scanlators != from.info.scanlators, language(c) != language(from))
    })
}

/// The chapter to continue with: the one last opened if it isn't finished, else the first unread one after what was read last, else
/// an earlier one that was left out. What a hidden group made is never next, but what was read of it still says how far the user is.
pub(crate) fn next_chapter<'a>(chapters: &'a [Chapter], languages: &Languages) -> Option<&'a Chapter> {
    let Some(last) = chapters.iter().rposition(|c| c.read || c.last_page > 0) else {
        return chapters.iter().find(|c| languages.fits(c)).or(chapters.iter().find(|c| !c.hidden));
    };
    let mut at = last;
    while chapters[at].read {
        match step(chapters, at, true, languages) {
            Some(next) => at = next,
            None => {
                let read = |c: &Chapter| chapters.iter().any(|r| r.read && copies(r, c));
                let usable = |c: &Chapter| usable(c, &chapters[last], languages);
                return chapters[..last].iter().find(|c| !c.read && usable(c) && !read(c));
            }
        }
    }
    let begun = &chapters[at];
    if !begun.hidden {
        return Some(begun);
    }
    // Begun, and then its group was hidden: the same chapter by others, or the one after it.
    let same = chapters.iter().find(|c| copies(begun, c) && usable(c, begun, languages) && !c.read);
    same.or_else(|| step(chapters, at, true, languages).map(|i| &chapters[i]))
}

/// Which of the `new` chapters to download, in reading order: each once, however many translations there are (D32), and none that is
/// downloaded or waits already as another copy. `unread`: also none whose number was read before.
pub(crate) fn worth_downloading(chapters: &[Chapter], new: &[i64], languages: &Languages, unread: bool) -> Vec<i64> {
    // Whoever reads a manga in another language goes on in that one.
    let last = chapters.iter().rfind(|c| c.read || c.last_page > 0);
    let usable = |c: &Chapter| !c.hidden && (languages.fits(c) || last.is_some_and(|l| language(l) == language(c)));
    let was_read = |c: &Chapter| c.info.number >= 0.0 && chapters.iter().any(|r| r.read && r.info.number == c.info.number);
    let mut found = Vec::new();
    let mut at = 0;
    while at < chapters.len() {
        let same = chapters[at..].iter().enumerate().take_while(|(i, c)| *i == 0 || copies(&chapters[at], c)).count();
        let same = &chapters[at..at + same];
        at += same.len();
        // What a hidden group made doesn't stand for the others.
        if same.iter().any(|c| c.download.is_some() && !c.hidden) || unread && was_read(&same[0]) {
            continue;
        }
        let best = same.iter().filter(|c| new.contains(&c.id) && !c.read && usable(c)).min_by_key(|c| {
            last.map(|l| (l.info.scanlators != c.info.scanlators, language(l) != language(c)))
        });
        found.extend(best.map(|c| c.id));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use asobi_db::ChapterInfo;

    fn list(chapters: &[(f64, &str, bool)]) -> Vec<Chapter> {
        let one = |(i, (number, by, read)): (usize, &(f64, &str, bool))| {
            let info = ChapterInfo {
                url: i.to_string(), name: String::new(), scanlators: by.to_string(), number: *number, date_upload: 0, memo: None,
            };
            Chapter { id: i as i64, manga: 1, info, order: i as i64, read: *read, bookmark: false, last_page: 0, date_fetch: 0, download: None, hidden: false }
        };
        chapters.iter().enumerate().map(one).collect()
    }
    fn english() -> Languages {
        Languages(vec!["all".into(), "en".into()])
    }
    fn next(chapters: &[(f64, &str, bool)]) -> Option<i64> {
        next_chapter(&list(chapters), &english()).map(|c| c.id)
    }

    #[test]
    fn a_translated_chapter_comes_once() {
        let all = list(&[(132.0, "[uk] P", false), (1.0, "[id] T", false), (1.0, "[en] A", false), (1.0, "[en] B", false),
            (2.0, "[id] T", false), (2.0, "[en] B", false), (2.0, "[en] A", false), (3.0, "[uk] P", false), (4.0, "[en] C", false)]);
        let go = |at, forward| step(&all, at, forward, &english());
        assert_eq!(next_chapter(&all, &english()).map(|c| c.id), Some(2), "the first in English");
        assert_eq!(go(2, true), Some(6), "the same group");
        assert_eq!(go(3, true), Some(5), "the same group");
        assert_eq!(go(6, true), Some(8), "none in English");
        assert_eq!(go(8, false), Some(6), "back over the one that is missing");
        assert_eq!(go(5, false), Some(3));
        assert_eq!(go(8, true), None);
        assert_eq!(go(1, true), Some(4), "opened in another language, it stays there");
    }

    #[test]
    fn parts_and_seasons_are_not_copies() {
        let all = list(&[(1.0, "A", false), (1.0, "A", false), (2.0, "", false), (1.0, "B", false), (-1.0, "C", false), (-1.0, "D", false)]);
        for at in 0..5 {
            assert_eq!(step(&all, at, true, &english()), Some(at + 1));
        }
    }

    #[test]
    fn a_downloaded_one_comes_first() {
        let mut all = list(&[(1.0, "[en] A", false), (2.0, "[en] A", false), (2.0, "[en] B", false), (3.0, "[en] A", false)]);
        assert_eq!(step(&all, 0, true, &english()), Some(1));
        all[2].download = Some(DownloadState::Waiting);
        assert_eq!(step(&all, 0, true, &english()), Some(1));
        all[2].download = Some(DownloadState::There);
        assert_eq!(step(&all, 0, true, &english()), Some(2));
    }

    #[test]
    fn a_new_chapter_is_downloaded_once() {
        let mut all = list(&[(1.0, "[en] B", true), (2.0, "[uk] P", false), (2.0, "[en] A", false), (2.0, "[en] B", false), (3.0, "[uk] P", false),
            (4.0, "[en] A", false), (4.0, "[en] C", false), (1.0, "[en] A", false)]);
        let new = |all: &[Chapter], new: &[i64], unread| worth_downloading(all, new, &english(), unread);
        assert_eq!(new(&all, &[1, 2, 3, 4, 5, 6], false), [3, 5], "from the same group if it can, and none in Ukrainian");
        assert_eq!(new(&all, &[1, 2, 5], false), [2, 5]);
        assert_eq!((new(&all, &[7], false), new(&all, &[7], true)), (vec![7], vec![]), "number 1 was read");
        all[5].download = Some(DownloadState::Waiting);
        assert_eq!(new(&all, &[3, 6], false), [3], "another copy waits already");
        all[4].last_page = 5;
        all[5].download = None;
        assert_eq!(new(&all, &[4], false), [4], "read in Ukrainian, it goes on so");
        assert_eq!(new(&all, &[], false), Vec::<i64>::new());
    }

    #[test]
    fn hidden_groups_are_passed_over() {
        let hide = |chapters: &[(f64, &str, bool)], group: &str| {
            let mut all = list(chapters);
            all.iter_mut().for_each(|c| c.hidden = c.info.scanlators == group);
            all
        };
        let id = |all: &[Chapter]| next_chapter(all, &english()).map(|c| c.id);
        let mut all = hide(&[(1.0, "Bad", true), (1.0, "Good", false), (2.0, "Bad", false), (2.0, "Good", false), (3.0, "Bad", false), (4.0, "Good", false)], "Bad");
        assert_eq!(id(&all), Some(3), "chapter 1 was read, whoever made it");
        assert_eq!((step(&all, 3, true, &english()), step(&all, 3, false, &english())), (Some(5), Some(1)));
        // Begun in the version that is hidden now.
        all[2].last_page = 5;
        assert_eq!(id(&all), Some(3));
        all[4].last_page = 5;
        assert_eq!(id(&all), Some(5), "nobody else made 3");
        assert_eq!(id(&hide(&[(1.0, "Bad", false), (2.0, "[uk] P", false)], "Bad")), Some(1), "better in another language than hidden");
        assert_eq!(id(&hide(&[(1.0, "Bad", false)], "Bad")), None);
        // What is there of a hidden group is no reason against the other version.
        all[2].download = Some(DownloadState::There);
        assert_eq!(worth_downloading(&all, &[3], &english(), false), [3]);
        assert_eq!(worth_downloading(&all, &[2, 4], &english(), false), Vec::<i64>::new());
    }

    #[test]
    fn where_to_continue() {
        assert_eq!(next(&[(1.0, "[en] A", true), (1.0, "[en] B", false), (2.0, "[en] B", false)]), Some(2));
        assert_eq!(next(&[(1.0, "[en] A", true), (1.0, "[id] B", false)]), None, "all read");
        assert_eq!(next(&[(1.0, "A", false), (2.0, "A", true)]), Some(0), "only an earlier one is left");
        assert_eq!(next(&[(1.0, "[fr] A", false), (2.0, "[fr] A", false)]), Some(0), "nothing in a chosen language");
        assert_eq!(next(&[(1.0, "[Solo] A", false)]), Some(0), "not a language");
        assert_eq!(next(&[]), None);
    }
}
