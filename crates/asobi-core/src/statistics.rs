//! How much was read, and of what.
//!
//! | Request | Events |
//! |---|---|
//! | `statistics` | `statistics` with the numbers below |
//!
//! Everything but `milliseconds` is about the manga in the library: `manga`, `completed` (the series has ended and nothing is unread), `updated` (an
//! update looks for their chapters, by the settings of now), `started`, `local`; `chapters`, `read`, `downloaded`; `tracked`, `score` (of 100, or
//! null) and `services`, for the services with a login. `milliseconds` is the reading time of the whole history, so what is removed from there is
//! gone from here too.

use crate::app::App;
use crate::reading::{started, COMPLETED};
use crate::sorting::mean_score;
use crate::{local, Fail, Reply};
use serde_json::{json, Value};

impl App {
    /// Gives the request back when it isn't this one.
    pub(crate) fn statistics_request(&mut self, name: &str, reply: Reply) -> Option<Reply> {
        if name != "statistics" {
            return Some(reply);
        }
        reply.end("statistics", self.statistics());
        None
    }

    fn statistics(&mut self) -> Result<Value, Fail> {
        let all = self.library(|l| l.library())?;
        let (milliseconds, links) = self.library(|l| Ok((l.reading_time()?, l.scores()?)))?;
        let updated = self.to_update(&Value::Null)?;
        let skip = self.skipped();
        let updated = updated.iter().filter(|e| !e.manga.never_changes() && !skip(e)).count();

        let services: Vec<i64> = self.tracked_at().iter().map(|(_, _, number)| *number).collect();
        let links = links.into_values().map(|of_one| of_one.into_iter().filter(|(service, _)| services.contains(service)).collect::<Vec<_>>());
        let links: Vec<_> = links.filter(|of_one| !of_one.is_empty()).collect();
        // Each manga counts once, at however many services it is.
        let scores: Vec<f64> = links.iter().filter_map(|of_one| mean_score(of_one)).collect();
        let score = (!scores.is_empty()).then(|| scores.iter().sum::<f64>() / scores.len() as f64);

        let count = |fits: &dyn Fn(&asobi_db::LibraryEntry) -> bool| all.iter().filter(|e| fits(e)).count();
        let sum = |of: &dyn Fn(&asobi_db::LibraryEntry) -> i64| all.iter().map(of).sum::<i64>();
        Ok(json!({
            "manga": all.len(),
            "completed": count(&|e| e.manga.info.status == COMPLETED && e.manga.chapters > 0 && e.manga.unread == 0),
            "milliseconds": milliseconds,
            "updated": updated,
            "started": count(&started),
            "local": count(&|e| e.manga.source == local::SOURCE),
            "chapters": sum(&|e| e.manga.chapters),
            "read": sum(&|e| e.manga.chapters - e.manga.unread),
            "downloaded": sum(&|e| e.downloaded),
            "tracked": links.len(),
            "score": score,
            "services": services.len(),
        }))
    }
}
