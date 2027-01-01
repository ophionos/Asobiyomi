//! How many chapters a source left out, by Mihon's rules (its MissingChapters.kt): only whole numbers count, and a chapter whose number
//! nobody knows says nothing. Counted over all chapters, also those that the user's filter hides: these aren't missing.

use crate::following::{usable, Languages};
use asobi_db::Chapter;

fn between(before: f64, after: f64) -> i64 {
    (after.floor() as i64).saturating_sub(before.floor() as i64).saturating_sub(1).max(0)
}

fn known(c: &Chapter) -> Option<f64> {
    (c.info.number >= 0.0).then_some(c.info.number)
}

/// Before each chapter, how many are missing. `chapters` are in reading order. The first one is expected to be 1, or 0.
/// Where the numbers go back, as in a second season, nothing is missing.
pub(crate) fn before_each(chapters: &[Chapter]) -> Vec<i64> {
    let mut last = 0.0;
    let one = |c: &Chapter| known(c).map_or(0, |number| between(std::mem::replace(&mut last, number), number));
    chapters.iter().map(one).collect()
}

/// In the whole manga. Each number counts once, however many translations or seasons have it.
pub(crate) fn in_all(chapters: &[Chapter]) -> i64 {
    let mut numbers: Vec<i64> = chapters.iter().filter_map(known).map(|n| n.floor() as i64).collect();
    numbers.sort_unstable();
    numbers.dedup();
    let mut last = 0;
    numbers.into_iter().map(|n| (n - std::mem::replace(&mut last, n) - 1).max(0)).sum()
}

/// What a reader misses who goes from one chapter to a later one. Those in between that they chose to skip are there; those in a
/// language they don't read are not.
pub(crate) fn on_the_way(chapters: &[Chapter], from: usize, to: usize, languages: &Languages) -> i64 {
    let Some(mut last) = chapters[..=from].iter().rev().find_map(known) else { return 0 };
    let way = (from + 1..=to).filter(|&i| i == to || usable(&chapters[i], &chapters[from], languages));
    way.filter_map(|i| known(&chapters[i])).map(|number| between(std::mem::replace(&mut last, number), number)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use asobi_db::ChapterInfo;

    fn list(chapters: &[(f64, &str)]) -> Vec<Chapter> {
        let one = |(i, (number, by)): (usize, &(f64, &str))| {
            let info = ChapterInfo {
                url: i.to_string(), name: String::new(), scanlators: by.to_string(), number: *number, date_upload: 0, memo: None,
            };
            let id = i as i64;
            Chapter { id, manga: 1, info, order: id, read: false, bookmark: false, last_page: 0, date_fetch: 0, download: None, hidden: false }
        };
        chapters.iter().enumerate().map(one).collect()
    }
    fn numbers(numbers: &[f64]) -> Vec<Chapter> {
        list(&numbers.iter().map(|&n| (n, "")).collect::<Vec<_>>())
    }
    fn english() -> Languages {
        Languages(vec!["all".into(), "en".into()])
    }

    #[test]
    fn a_gap() {
        let all = numbers(&[1.0, 2.0, 12.0, 15.0]);
        assert_eq!(before_each(&all), [0, 0, 9, 2]);
        assert_eq!(in_all(&all), 11);
        assert_eq!(on_the_way(&all, 2, 3, &english()), 2);
        assert_eq!(on_the_way(&all, 0, 1, &english()), 0);
        assert_eq!(before_each(&numbers(&[5.0, 6.0])), [4, 0], "the start is missing");
        assert_eq!(before_each(&numbers(&[0.0, 1.0])), [0, 0]);
        assert_eq!((before_each(&[]), in_all(&[])), (vec![], 0));
    }

    #[test]
    fn parts_and_unknown_numbers() {
        assert_eq!(before_each(&numbers(&[1.0, 1.5, 2.0, 2.1, 4.5, 5.0])), [0, 0, 0, 0, 1, 0]);
        // Mihon's own examples.
        assert_eq!(in_all(&numbers(&[1.0, 1.0, 1.1, 1.5, 1.6, 1.99])), 0);
        assert_eq!(in_all(&numbers(&[-1.0, 1.0, 2.0, 2.2, 4.0, 6.0, 10.0, 11.0])), 5);
        assert_eq!(in_all(&numbers(&[-1.0, -1.0])), 0);
        // An extra between two chapters hides no gap.
        let all = numbers(&[-1.0, 1.0, -1.0, 4.0]);
        assert_eq!(before_each(&all), [0, 0, 0, 2]);
        assert_eq!((on_the_way(&all, 1, 2, &english()), on_the_way(&all, 2, 3, &english())), (0, 2));
        assert_eq!(on_the_way(&all, 0, 1, &english()), 0);
    }

    #[test]
    fn translations() {
        let all = list(&[(1.0, "[en] A"), (1.0, "[fr] B"), (2.0, "[fr] B"), (3.0, "[fr] B"), (3.0, "[en] A"), (3.0, "[en] C")]);
        assert_eq!((before_each(&all), in_all(&all)), (vec![0; 6], 0));
        assert_eq!(on_the_way(&all, 0, 4, &english()), 1, "the second isn't in English");
        assert_eq!(on_the_way(&all, 1, 3, &english()), 0, "someone who reads the French ones");
    }

    #[test]
    fn a_second_season_and_skipped_chapters() {
        let all = numbers(&[1.0, 2.0, 3.0, 1.0, 2.0, 4.0]);
        assert_eq!(before_each(&all), [0, 0, 0, 0, 0, 1]);
        assert_eq!(in_all(&all), 0, "each number once, as in Mihon");
        assert_eq!(on_the_way(&all, 2, 3, &english()), 0);
        assert_eq!(on_the_way(&all, 0, 2, &english()), 0, "the second was only skipped");
    }
}
