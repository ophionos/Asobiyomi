//! When a manga's next chapter is likely to come, guessed from the days on which the earlier ones came. A port of Mihon's
//! `ReleaseSchedule.kt` and `ReleasePattern.kt` (Apache-2.0, CREDITS.md). Mihon asks when to look for a chapter, we ask when one is
//! likely: so we say nothing for a manga with too few chapters, or where none has come for long, and a day may be more than 28 days off.
//!
//! | Request | Events |
//! |---|---|
//! | `upcoming` | `upcoming`: a list of `manga`, `title`, `expected` and `last`, a moment of the day of the last chapter; by day |
//!
//! `expected` is a moment in the middle of the day, in milliseconds. The setting `minutes_from_utc` says where days begin.

use crate::app::App;
use crate::network::Stop;
use crate::{Fail, Reply};
use asobi_db::{now_ms, Chapter, Manga};
use serde_json::{json, Value};
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::Ordering;

/// Days since 1970-01-01.
type Day = i64;
const DAY_MS: i64 = 24 * 3600 * 1000;

const MIN_RELEASES: usize = 3;
const FEW_CHAPTERS: usize = 8;
const RECENT_RELEASES: usize = 10;
const PHASE_RELEASES: usize = 5;
/// After so many times the usual wait, it is a break.
const BREAK: i64 = 4;

#[derive(Debug, PartialEq)]
enum Pattern {
    EveryDays { days: i64, on: Day },
    /// Monday is 0.
    Weekdays(Vec<i64>),
    /// Some days in a row, then a pause.
    Batches { every: i64, on: Day, length: i64 },
    /// Days of the month. In a shorter month, its last day.
    DaysOfMonth(Vec<i64>),
    /// `week` is 1 to 4, or 0 for the last one.
    WeekdayOfMonth { week: i64, weekday: i64 },
}

fn weekday(day: Day) -> i64 {
    (day + 3).rem_euclid(7)
}

/// Year, month and day of the month (Howard Hinnant's `civil_from_days`).
fn date(day: Day) -> (i64, i64, i64) {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, doy - (153 * mp + 2) / 5 + 1)
}

/// The first day of a month. `month` may be outside 1 to 12: it is then in another year.
fn month_start(year: i64, month: i64) -> Day {
    let (year, month) = (year + (month - 1).div_euclid(12), (month - 1).rem_euclid(12) + 1);
    let y = if month <= 2 { year - 1 } else { year };
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    let doy = (153 * ((month + 9) % 12) + 2) / 5;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

fn last_of_month(day: Day) -> i64 {
    let (year, month, _) = date(day);
    month_start(year, month + 1) - month_start(year, month)
}

impl Pattern {
    /// Of a pattern by months, its days in one of them.
    fn in_month(&self, year: i64, month: i64) -> Vec<Day> {
        let start = month_start(year, month);
        let end = month_start(year, month + 1) - 1;
        let mut days = match self {
            Pattern::DaysOfMonth(days) => days.iter().map(|d| (start + d - 1).min(end)).collect(),
            Pattern::WeekdayOfMonth { week: 0, weekday: w } => vec![end - (weekday(end) - w).rem_euclid(7)],
            Pattern::WeekdayOfMonth { week, weekday: w } => vec![start + (w - weekday(start)).rem_euclid(7) + (week - 1) * 7],
            _ => Vec::new(),
        };
        days.sort_unstable();
        days.dedup();
        days
    }

    /// The first expected day after this one.
    fn after(&self, day: Day) -> Day {
        match self {
            Pattern::EveryDays { days, on } => day + days - (day - on).rem_euclid(*days),
            Pattern::Weekdays(days) => (day + 1..=day + 7).find(|&d| days.contains(&weekday(d))).unwrap_or(day + 7),
            Pattern::Batches { every, on, length } => {
                let offset = (day - on).rem_euclid(*every);
                day + if offset + 1 < *length { 1 } else { every - offset }
            }
            _ => {
                let (year, month, _) = date(day);
                (0..3).flat_map(|m| self.in_month(year, month + m)).find(|&d| d > day).unwrap_or(day + 31)
            }
        }
    }

    /// The last expected day before this one.
    fn before(&self, day: Day) -> Day {
        match self {
            Pattern::EveryDays { days, on } => day - (day - on - 1).rem_euclid(*days) - 1,
            Pattern::Weekdays(days) => (day - 7..day).rev().find(|&d| days.contains(&weekday(d))).unwrap_or(day - 7),
            Pattern::Batches { every, on, length } => {
                let offset = (day - 1 - on).rem_euclid(*every);
                day - 1 - (offset - length + 1).max(0)
            }
            _ => {
                let (year, month, _) = date(day);
                (0..3).flat_map(|m| self.in_month(year, month - m).into_iter().rev()).find(|&d| d < day).unwrap_or(day - 31)
            }
        }
    }

    /// The expected day that a chapter on this one stands for. Halfway between two it counts as late.
    fn nearest(&self, day: Day) -> Day {
        if let Pattern::Weekdays(_) = self {
            // They are close together, so a chapter between them is more likely an extra.
            return day;
        }
        let (before, after) = (self.before(day + 1), self.after(day - 1));
        if day - before <= after - day { before } else { after }
    }
}

fn median(mut numbers: Vec<i64>) -> i64 {
    numbers.sort_unstable();
    numbers[(numbers.len() - 1) / 2]
}

/// Whether so many are most of them.
fn most(count: usize, of: usize) -> bool {
    count * 5 >= of * 4
}

/// What most of them share, if there is such a thing.
fn most_common(all: impl Iterator<Item = i64>) -> Option<i64> {
    let mut counts = BTreeMap::new();
    let mut total = 0;
    for one in all {
        *counts.entry(one).or_insert(0usize) += 1;
        total += 1;
    }
    counts.into_iter().max_by_key(|c| c.1).filter(|c| most(c.1, total)).map(|c| c.0)
}

/// Looks for more than a number of days between chapters. `days` are the recent ones, both newest first.
fn detect(days: &[Day], history: &[Day], gap: i64) -> Option<Pattern> {
    if days.len() < 4 {
        return None;
    }
    // Batches first: their days can look like some weekdays, or like once a month.
    batches(history).or_else(|| match gap {
        26..=35 => monthly(days),
        12..=18 => twice_a_month(days),
        _ => weekdays(days, gap),
    })
}

fn monthly(days: &[Day]) -> Option<Pattern> {
    let of_month: Vec<i64> = days.iter().map(|&d| date(d).2).collect();
    let (first, last) = (*of_month.iter().min()?, *of_month.iter().max()?);
    if last - first <= 3 {
        return Some(Pattern::DaysOfMonth(vec![median(of_month)]));
    }
    // The last day of a month is one from the 28th to the 31st.
    if first >= 28 {
        return Some(Pattern::DaysOfMonth(vec![31]));
    }
    let weekday = most_common(days.iter().map(|&d| weekday(d)))?;
    // Not every month has a fifth week.
    if let Some(week) = most_common(of_month.iter().map(|d| (d - 1) / 7 + 1)).filter(|w| *w < 5) {
        return Some(Pattern::WeekdayOfMonth { week, weekday });
    }
    let in_last_week = days.iter().filter(|&&d| date(d).2 + 7 > last_of_month(d)).count();
    most(in_last_week, days.len()).then_some(Pattern::WeekdayOfMonth { week: 0, weekday })
}

fn twice_a_month(days: &[Day]) -> Option<Pattern> {
    let mut of_month: Vec<i64> = days.iter().map(|&d| date(d).2).collect();
    of_month.sort_unstable();
    // The widest gap parts them. Of several, the first.
    let split = (1..of_month.len()).rev().max_by_key(|&i| of_month[i] - of_month[i - 1])?;
    let halves = [&of_month[..split], &of_month[split..]];
    let close = halves.iter().all(|h| h.len() >= 2 && h[h.len() - 1] - h[0] <= 3);
    close.then(|| Pattern::DaysOfMonth(halves.iter().map(|h| median(h.to_vec())).collect()))
}

fn weekdays(days: &[Day], gap: i64) -> Option<Pattern> {
    let mut counts: Vec<(i64, usize)> = Vec::new();
    for &day in days {
        match counts.iter_mut().find(|c| c.0 == weekday(day)) {
            Some(c) => c.1 += 1,
            None => counts.push((weekday(day), 1)),
        }
    }
    counts.sort_by_key(|c| std::cmp::Reverse(c.1));
    let (mut chosen, mut covered) = (Vec::new(), 0);
    for (day, count) in counts {
        if most(covered, days.len()) {
            break;
        }
        chosen.push(day);
        covered += count;
    }
    // One weekday is once a week, and more than three is no pattern.
    let fits = (2..=3).contains(&chosen.len()) && gap <= 7 / chosen.len() as i64 + 1;
    fits.then_some(Pattern::Weekdays(chosen))
}

/// Runs of chapters a day or two apart that begin at a steady pace. Most of them are longer than a day.
fn batches(history: &[Day]) -> Option<Pattern> {
    let mut runs: Vec<(Day, Day)> = Vec::new();
    for &day in history.iter().take(40).rev() {
        match runs.last_mut() {
            Some(run) if day - run.1 <= 2 => run.1 = day,
            _ => runs.push((day, day)),
        }
    }
    let recent = &runs[runs.len().saturating_sub(6)..];
    if recent.len() < 3 || recent.iter().filter(|r| r.1 > r.0).count() * 2 < recent.len() {
        return None;
    }
    let gaps: Vec<i64> = recent.windows(2).map(|r| r[1].0 - r[0].0).collect();
    let every = median(gaps.clone());
    let length = median(recent.iter().map(|r| r.1 - r.0 + 1).collect());
    let steady = every >= length * 2 && gaps.iter().all(|g| (g - every).abs() <= every / 4);
    steady.then(|| Pattern::Batches { every, on: recent[recent.len() - 1].0, length })
}

#[derive(Debug)]
struct Schedule {
    interval: i64,
    last: Day,
    pattern: Pattern,
    /// So many days after the expected one a chapter may still come.
    late: i64,
    /// How long earlier breaks were. The next one, such as between two seasons, may be as long.
    breaks: Vec<i64>,
}

impl Schedule {
    /// `uploaded` and `found` hold one moment for each chapter, 0 if nobody knows. None with too few days to tell.
    fn new(uploaded: &[i64], found: &[i64], today: Day, shift: i64) -> Option<Schedule> {
        let days = |moments: &[i64]| {
            let mut days: Vec<Day> = moments.iter().filter(|m| **m > 0).map(|m| (m + shift).div_euclid(DAY_MS)).collect();
            // Some sources date chapters ahead.
            days.retain(|d| *d <= today + 1);
            days.sort_unstable_by(|a, b| b.cmp(a));
            days.dedup();
            Some(days).filter(|d| d.len() >= MIN_RELEASES)
        };
        let history = days(uploaded).or_else(|| days(found))?;
        let recent = &history[..history.len().min(if uploaded.len() <= FEW_CHAPTERS { MIN_RELEASES } else { RECENT_RELEASES })];
        let gaps: Vec<i64> = recent.windows(2).map(|d| d[0] - d[1]).collect();
        let gap = median(gaps.clone());
        let found = detect(recent, &history, gap);
        let interval = if let Some(Pattern::Batches { every, .. }) = found { every } else { gap };
        let pattern = found.unwrap_or_else(|| Pattern::EveryDays { days: interval, on: in_step(recent, interval) });
        Some(Schedule {
            interval,
            last: history[0],
            pattern,
            late: (gaps.iter().max().unwrap_or(&0) - interval).clamp(0, interval / 2),
            breaks: history.windows(2).map(|d| d[0] - d[1]).filter(|g| *g > interval * BREAK).collect(),
        })
    }

    /// Whether the earliest day for a chapter after the last one is later than tomorrow. Not [`Schedule::next`]: once a day has passed without
    /// one, that is the day after it.
    fn is_early(&self, today: Day) -> bool {
        self.pattern.after(self.last) > today + 1
    }

    /// The day of the next chapter, today or later. None when they stopped coming.
    fn next(&self, today: Day) -> Option<Day> {
        let since = today - self.last;
        let ends_now = |b: &i64| (b - self.interval..=b + self.interval).contains(&since);
        if since > self.interval * BREAK && !self.breaks.iter().any(ends_now) {
            return self.breaks.iter().map(|b| self.last + b - self.interval).filter(|d| *d > today).min();
        }
        let mut due = self.pattern.after(self.pattern.nearest(self.last));
        if (due..=due + self.late).contains(&today) {
            return Some(today);
        }
        while due < today {
            due = self.pattern.after(due);
        }
        Some(due)
    }
}

/// The day that most others are in step with, so that a single early or late one changes nothing. If they aren't, the newest.
fn in_step(days: &[Day], interval: i64) -> Day {
    let days = &days[..days.len().min(PHASE_RELEASES)];
    let off = |a: Day, b: Day| { let o = (b - a).rem_euclid(interval); o.min(interval - o) };
    let best = days.iter().copied().min_by_key(|a| days.iter().map(|b| off(*a, *b)).sum::<i64>()).unwrap_or(days[0]);
    if days.iter().filter(|d| off(best, **d) == 0).count() * 5 >= days.len() * 3 { best } else { days[0] }
}

/// Completed, cancelled or on hiatus: nobody waits for a chapter on a certain day. Nor for
/// the reader's own files: their dates say when they were copied.
fn goes_on(m: &Manga) -> bool {
    m.source != asobi_db::LOCAL && !matches!(m.info.status, 2 | 5 | 6)
}

/// And what day it is today. Chapters by hidden groups say nothing: nobody waits for the next one.
fn schedule(m: &Manga, chapters: &[Chapter], now: i64, shift: i64) -> Option<(Schedule, Day)> {
    if !goes_on(m) {
        return None;
    }
    let today = (now + shift).div_euclid(DAY_MS);
    let shown = || chapters.iter().filter(|c| !c.hidden);
    let uploaded: Vec<i64> = shown().map(|c| c.info.date_upload).collect();
    let found: Vec<i64> = shown().map(|c| c.date_fetch).collect();
    Some((Schedule::new(&uploaded, &found, today, shift)?, today))
}

/// A moment of the expected day, and one of the day of the last chapter.
fn moments(m: &Manga, chapters: &[Chapter], now: i64, shift: i64) -> Option<(i64, i64)> {
    let (schedule, today) = schedule(m, chapters, now, shift)?;
    let noon = |day: Day| day * DAY_MS + DAY_MS / 2 - shift;
    Some((noon(schedule.next(today)?), noon(schedule.last)))
}

struct Gathering {
    left: VecDeque<Manga>,
    found: Vec<(i64, String, Value)>,
    now: i64,
}

impl App {
    pub(crate) fn shift(&self) -> i64 {
        self.settings["values"]["minutes_from_utc"].as_i64().unwrap_or(0).clamp(-24 * 60, 24 * 60) * 60 * 1000
    }

    pub(crate) fn expected(&self, m: &Manga, chapters: &[Chapter]) -> Option<i64> {
        moments(m, chapters, now_ms(), self.shift()).map(|m| m.0)
    }

    /// Whether it is too early for another chapter. Not if nobody can tell.
    pub(crate) fn is_early(&self, m: &Manga, chapters: &[Chapter]) -> bool {
        schedule(m, chapters, now_ms(), self.shift()).is_some_and(|(schedule, today)| schedule.is_early(today))
    }

    /// Gives the request back when it isn't one of these.
    pub(crate) fn expected_request(&mut self, name: &str, reply: Reply) -> Option<Reply> {
        if name != "upcoming" {
            return Some(reply);
        }
        match self.library(|l| l.library()) {
            Ok(all) => {
                let left = all.into_iter().map(|e| e.manga).filter(goes_on).collect();
                self.gather(Gathering { left, found: Vec::new(), now: now_ms() }, reply);
            }
            Err(fail) => reply.fail(&fail),
        }
        None
    }

    /// Some manga at a time: a large library has 100,000 chapters and more, and others want answers in between.
    fn gather(&mut self, mut g: Gathering, reply: Reply) {
        let stopped = |stop: &Stop| stop.load(Ordering::Relaxed);
        if stopped(&reply.stop) {
            return;
        }
        let shift = self.shift();
        for _ in 0..20 {
            let Some(m) = g.left.pop_front() else { break };
            let chapters: Result<Vec<Chapter>, Fail> = self.library(|l| l.chapters(m.id));
            match chapters {
                Ok(chapters) => {
                    if let Some((expected, last)) = moments(&m, &chapters, g.now, shift) {
                        let facts = json!({ "manga": m.id, "title": m.info.title, "expected": expected, "last": last });
                        g.found.push((expected, crate::titles::sort_key(&m.info.title), facts));
                    }
                }
                Err(fail) => return reply.fail(&fail),
            }
        }
        if !g.left.is_empty() {
            return self.back.clone().run(move |app| app.gather(g, reply));
        }
        g.found.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        let list: Vec<Value> = g.found.into_iter().map(|f| f.2).collect();
        reply.send("upcoming", json!({ "upcoming": list }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "2020-01-31"
    fn day(text: &str) -> Day {
        let n: Vec<i64> = text.split('-').map(|n| n.parse().unwrap()).collect();
        month_start(n[0], n[1]) + n[2] - 1
    }
    fn every(days: i64, from: &str, to: &str) -> Vec<Day> {
        (day(from)..=day(to)).step_by(days as usize).collect()
    }
    fn days(all: &[&str]) -> Vec<Day> {
        all.iter().map(|d| day(d)).collect()
    }
    /// With two chapters on each day, so that a few days are enough for a pattern.
    fn next(today: &str, days: &[Day]) -> Option<String> {
        let moments: Vec<i64> = days.iter().flat_map(|d| [d * DAY_MS + DAY_MS / 2; 2]).collect();
        let (y, m, d) = date(Schedule::new(&moments, &[], day(today), 0)?.next(day(today))?);
        Some(format!("{y}-{m:02}-{d:02}"))
    }
    fn is(found: Option<String>, expected: &str) {
        assert_eq!(found.as_deref(), Some(expected));
    }

    #[test]
    fn days_and_dates() {
        assert_eq!((date(0), date(-1), date(11_016)), ((1970, 1, 1), (1969, 12, 31), (2000, 2, 29)));
        for d in (-200_000..200_000).step_by(17) {
            let (y, m, n) = date(d);
            assert_eq!(month_start(y, m) + n - 1, d);
        }
        assert_eq!((weekday(0), weekday(day("2020-01-06"))), (3, 0));
        assert_eq!((month_start(2020, 13), month_start(2020, 0)), (day("2021-01-01"), day("2019-12-01")));
        assert_eq!((last_of_month(day("2020-02-03")), last_of_month(day("2021-02-03"))), (29, 28));
    }

    #[test]
    fn too_early_for_another() {
        let early = |today: &str, days: &[Day]| {
            let moments: Vec<i64> = days.iter().flat_map(|d| [d * DAY_MS + DAY_MS / 2; 2]).collect();
            Schedule::new(&moments, &[], day(today), 0).is_some_and(|s| s.is_early(day(today)))
        };
        // The next one is likely on 2020-01-01.
        let weekly = every(7, "2019-10-02", "2019-12-25");
        for (today, expected) in [("2019-12-25", true), ("2019-12-30", true), ("2019-12-31", false), ("2020-01-01", false)] {
            assert_eq!(early(today, &weekly), expected, "{today}");
        }
        for late in ["2020-01-02", "2020-01-05", "2020-06-01"] {
            assert!(!early(late, &weekly), "{late}: that day has passed, and the chapter may be there");
        }
        assert!(!early("2019-12-25", &weekly[11..]), "too few to tell");
    }

    // Mostly Mihon's own examples (FetchIntervalTest.kt).
    #[test]
    fn once_a_week() {
        let weekly = every(7, "2019-10-02", "2019-12-25");
        is(next("2019-12-26", &weekly), "2020-01-01");
        is(next("2020-01-01", &weekly), "2020-01-01");
        is(next("2020-01-02", &weekly), "2020-01-08");
        // A day too early changes nothing, and neither does one that is dated ahead.
        is(next("2020-01-01", &[weekly.clone(), days(&["2019-12-31"])].concat()), "2020-01-08");
        is(next("2020-01-01", &[weekly, days(&["2020-06-01"])].concat()), "2020-01-01");
        let twice: Vec<Day> = every(1, "2019-12-02", "2020-01-20").into_iter().filter(|d| [0, 3].contains(&weekday(*d))).collect();
        is(next("2020-01-21", &twice), "2020-01-23");
    }

    #[test]
    fn once_a_month() {
        is(next("2020-01-20", &days(&["2019-09-15", "2019-10-15", "2019-11-14", "2019-12-15", "2020-01-16"])), "2020-02-15");
        is(next("2020-02-05", &days(&["2019-09-30", "2019-10-31", "2019-11-30", "2019-12-31", "2020-01-31"])), "2020-02-29");
        is(next("2020-01-10", &days(&["2019-09-07", "2019-10-05", "2019-11-02", "2019-12-07", "2020-01-04"])), "2020-02-01");
        is(next("2020-02-03", &days(&["2019-09-27", "2019-10-25", "2019-11-29", "2019-12-27", "2020-01-31"])), "2020-02-28");
        let two = ["2019-10-01", "2019-10-15", "2019-11-01", "2019-11-16", "2019-12-01", "2019-12-15", "2020-01-01", "2020-01-15"];
        is(next("2020-01-20", &days(&two)), "2020-02-01");
        // Four times a year.
        is(next("2020-01-05", &every(91, "2019-01-01", "2020-01-01")), "2020-03-31");
    }

    #[test]
    fn irregular_ones_and_breaks() {
        let mut at = day("2019-10-18");
        let mut late = vec![at];
        for gap in [6, 5, 8, 6, 5, 6, 8, 6, 5] {
            at += gap;
            late.push(at);
        }
        is(next("2019-12-20", &late), "2019-12-20");
        // Three days in a row, every three weeks.
        let batches: Vec<Day> = every(21, "2019-09-02", "2019-12-16").iter().flat_map(|d| [*d, d + 1, d + 2]).collect();
        is(next("2019-12-19", &batches), "2020-01-06");
        // A season, a break of 98 days, and another season.
        let seasons = [every(7, "2019-01-02", "2019-03-27"), every(7, "2019-07-03", "2019-09-25")].concat();
        is(next("2019-11-10", &seasons), "2019-12-25");
        is(next("2019-12-26", &seasons), "2020-01-01");
        // Nothing has come for long, and never did before.
        assert_eq!(next("2020-03-01", &every(7, "2019-09-11", "2019-10-02")), None);
    }

    #[test]
    fn too_little_to_tell() {
        assert_eq!(next("2020-01-05", &[]), None);
        assert_eq!(next("2020-01-05", &days(&["2020-01-01", "2020-01-02"])), None);
        // No dates from the source: the days on which we found them.
        let found: Vec<i64> = every(7, "2019-10-02", "2019-12-25").iter().map(|d| d * DAY_MS).collect();
        let schedule = Schedule::new(&vec![0; found.len()], &found, day("2019-12-26"), 0).unwrap();
        assert_eq!((schedule.interval, schedule.next(day("2019-12-26"))), (7, Some(day("2020-01-01"))));
        assert!(Schedule::new(&[0; 9], &[found[0]; 9], day("2019-12-26"), 0).is_none(), "all of them found on one day");
        // Eight in the evening there is the next day in Japan.
        let evening: Vec<i64> = every(7, "2019-10-02", "2019-12-25").iter().map(|d| d * DAY_MS + 20 * 3600 * 1000).collect();
        assert_eq!(Schedule::new(&evening, &[], day("2019-12-27"), 9 * 3600 * 1000).unwrap().last, day("2019-12-26"));
    }
}
