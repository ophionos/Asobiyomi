//! AniList: one address, and questions in GraphQL (docs.anilist.co).

use super::{day, from_day, whole, Ask, Entry, Found};
use crate::Fail;
use serde_json::{json, Value};

const ADDRESS: &str = "https://graphql.anilist.co";
/// By our numbers, which are Mihon's for this service.
const STATUSES: [&str; 6] = ["CURRENT", "COMPLETED", "PAUSED", "DROPPED", "PLANNING", "REPEATING"];
const MEDIA: &str = "id title { userPreferred } coverImage { large } format status chapters siteUrl startDate { year }";

fn ask(http: &mut Ask, query: &str, variables: Value) -> Result<Value, Fail> {
    let body = json!({ "query": query, "variables": variables }).to_string();
    let mut answer = http.json("POST", ADDRESS, "application/json", Some(body))?;
    Ok(answer["data"].take())
}

fn found(m: &Value) -> Found {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    Found {
        id: whole(&m["id"]),
        title: text(&m["title"]["userPreferred"]),
        cover: text(&m["coverImage"]["large"]),
        kind: text(&m["format"]).to_lowercase(),
        year: whole(&m["startDate"]["year"]),
        chapters: whole(&m["chapters"]),
        url: text(&m["siteUrl"]),
    }
}

fn date(d: &Value) -> i64 {
    match (d["year"].as_i64(), d["month"].as_i64(), d["day"].as_i64()) {
        (Some(year), Some(month), Some(day)) => from_day(year, month, day),
        _ => 0,
    }
}

fn fuzzy(ms: i64) -> Value {
    if ms == 0 {
        return json!({ "year": null, "month": null, "day": null });
    }
    let (year, month, day) = day(ms);
    json!({ "year": year, "month": month, "day": day })
}

pub(super) fn user(http: &mut Ask) -> Result<String, Fail> {
    let data = ask(http, "query { Viewer { id name } }", json!({}))?;
    match data["Viewer"]["name"].as_str() {
        Some(name) => Ok(name.into()),
        None => Err(Fail::new("login_ended")),
    }
}

pub(super) fn find(http: &mut Ask, words: &str) -> Result<Vec<Found>, Fail> {
    let query = format!(
        "query ($words: String) {{ Page(perPage: 30) {{ media(search: $words, type: MANGA, format_not_in: [NOVEL]) {{ {MEDIA} }} }} }}"
    );
    let data = ask(http, &query, json!({ "words": words }))?;
    Ok(data["Page"]["media"].as_array().into_iter().flatten().map(found).collect())
}

pub(super) fn entry(http: &mut Ask, id: i64) -> Result<(Found, Option<Entry>), Fail> {
    let query = format!(
        "query ($id: Int) {{ Media(id: $id, type: MANGA) {{ {MEDIA} mediaListEntry {{ id status progress private score(format: POINT_100) \
         startedAt {{ year month day }} completedAt {{ year month day }} }} }} }}"
    );
    let data = ask(http, &query, json!({ "id": id }))?;
    let (media, e) = (&data["Media"], &data["Media"]["mediaListEntry"]);
    if media.is_null() {
        return Err(Fail::new("not_found"));
    }
    let entry = e.is_object().then(|| Entry {
        id: whole(&e["id"]),
        status: STATUSES.iter().position(|s| e["status"] == *s).map_or(1, |i| i as i64 + 1),
        read: e["progress"].as_f64().unwrap_or(0.0),
        score: whole(&e["score"]),
        started_at: date(&e["startedAt"]),
        finished_at: date(&e["completedAt"]),
        private: e["private"] == true,
    });
    Ok((found(media), entry))
}

/// Adds the manga to the list, or changes what the list says about it. The entry's number.
pub(super) fn save(http: &mut Ask, id: i64, e: &Entry) -> Result<i64, Fail> {
    let query = "mutation ($id: Int, $status: MediaListStatus, $progress: Int, $score: Int, $from: FuzzyDateInput, $to: FuzzyDateInput, $private: Boolean) { \
        SaveMediaListEntry(mediaId: $id, status: $status, progress: $progress, scoreRaw: $score, startedAt: $from, completedAt: $to, private: $private) { id } }";
    let status = STATUSES[(e.status.clamp(1, 6) - 1) as usize];
    let data = ask(http, query, json!({ "id": id, "status": status, "progress": e.read.floor() as i64, "score": e.score,
        "from": fuzzy(e.started_at), "to": fuzzy(e.finished_at), "private": e.private }))?;
    Ok(whole(&data["SaveMediaListEntry"]["id"]))
}

pub(super) fn remove(http: &mut Ask, entry: i64) -> Result<(), Fail> {
    ask(http, "mutation ($id: Int) { DeleteMediaListEntry(id: $id) { deleted } }", json!({ "id": entry })).map(drop)
}
