//! MangaUpdates: its API v1 (api.mangaupdates.com). Each user has lists, and a manga is in one of them. Its rules want credit, answers that
//! are kept, and room between requests: one change in five seconds (docs/specs/tracking.md).

use super::{whole, Ask, Entry, Found, COMPLETED, DROPPED, ON_HOLD, PLANNED, READING};
use crate::local::plain_text;
use crate::Fail;
use serde_json::{json, Value};

pub(super) const API: &str = "https://api.mangaupdates.com/v1";
/// Its rules ask for a way to reach the app's makers.
pub(super) const AGENT: &str = concat!("Asobiyomi/", env!("CARGO_PKG_VERSION"), " (+https://github.com/ophionos/Asobiyomi)");
const JSON: &str = "application/json";
/// Its own lists by their number there. Lists that the user made have higher ones.
pub(super) const LISTS: [i64; 5] = [READING, PLANNED, COMPLETED, DROPPED, ON_HOLD];

/// A name and a password become a token. The password isn't kept: when the token ends, it is asked for again.
pub(super) fn enter(http: &mut Ask, name: &str, password: &str) -> Result<Value, Fail> {
    if name.is_empty() || password.is_empty() {
        return Err(Fail::new("login_ended"));
    }
    let body = json!({ "username": name, "password": password }).to_string();
    let answer = http.json("PUT", &format!("{API}/account/login"), JSON, Some(body)).map_err(|fail| {
        let refused = fail.code == "http" && matches!(fail.detail.as_str(), "400" | "403");
        if refused { Fail::new("login_ended") } else { fail }
    })?;
    let token = answer["context"]["session_token"].as_str().ok_or_else(|| Fail::new("login_ended"))?;
    Ok(json!({ "token": token }))
}

pub(super) fn user(http: &mut Ask) -> Result<String, Fail> {
    let me = http.json("GET", &format!("{API}/account/profile"), JSON, None)?;
    me["username"].as_str().map(String::from).ok_or_else(|| Fail::new("login_ended"))
}

fn found(m: &Value) -> Found {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let image = &m["image"]["url"];
    let kind = text(&m["type"]);
    Found {
        id: whole(&m["series_id"]),
        title: plain_text(&text(&m["title"])),
        cover: text(if image["thumb"].is_string() { &image["thumb"] } else { &image["original"] }),
        // Others are names of countries.
        kind: if matches!(kind.as_str(), "Manga" | "Manhwa" | "Manhua" | "Doujinshi") { kind.to_lowercase() } else { kind },
        year: text(&m["year"]).get(..4).and_then(|y| y.parse().ok()).unwrap_or(0),
        // It knows the newest chapter, not how many there will be.
        chapters: 0,
        url: text(&m["url"]),
    }
}

pub(super) fn find(http: &mut Ask, words: &str) -> Result<Vec<Found>, Fail> {
    let body = json!({ "search": words, "filter_types": ["drama cd", "novel"] }).to_string();
    let answer = http.json("POST", &format!("{API}/series/search"), JSON, Some(body))?;
    Ok(answer["results"].as_array().into_iter().flatten().map(|one| found(&one["record"])).collect())
}

/// `None`: the site doesn't have it.
fn perhaps(answer: Result<Value, Fail>) -> Result<Option<Value>, Fail> {
    match answer {
        Ok(answer) => Ok(Some(answer)),
        Err(fail) if fail.code == "not_found" => Ok(None),
        Err(fail) => Err(fail),
    }
}

/// The number of the list that the manga is in, and the chapter. Not listed is 404 in its description, but asked without a login it answered 200 and `{}`.
fn listed(http: &mut Ask, id: i64) -> Result<Option<(i64, i64)>, Fail> {
    let item = perhaps(http.json("GET", &format!("{API}/lists/series/{id}"), JSON, None))?;
    Ok(item.filter(|item| item["list_id"].is_number()).map(|item| (whole(&item["list_id"]), whole(&item["status"]["chapter"]))))
}

/// Of 100. 0: none.
fn rating(http: &mut Ask, id: i64) -> Result<i64, Fail> {
    let rating = perhaps(http.json("GET", &format!("{API}/series/{id}/rating"), JSON, None))?;
    Ok(rating.and_then(|r| r["rating"].as_f64()).map_or(0, |r| (r * 10.0).round() as i64))
}

pub(super) fn entry(http: &mut Ask, id: i64) -> Result<(Found, Option<Entry>), Fail> {
    let found = found(&http.json("GET", &format!("{API}/series/{id}"), JSON, None)?);
    let Some((list, chapter)) = listed(http, id)? else { return Ok((found, None)) };
    let entry = Entry {
        id,
        status: usize::try_from(list).ok().and_then(|list| LISTS.get(list)).copied().unwrap_or(READING),
        read: chapter as f64,
        score: rating(http, id)?,
        // It doesn't keep them.
        started_at: 0,
        finished_at: 0,
        private: false,
    };
    Ok((found, Some(entry)))
}

/// Sends only what is different there. So a second try goes on where the first one was refused for being too quick.
pub(super) fn save(http: &mut Ask, id: i64, e: &Entry) -> Result<i64, Fail> {
    let list = LISTS.iter().position(|status| *status == e.status).unwrap_or(0) as i64;
    let chapter = e.read.floor() as i64;
    let there = listed(http, id)?;
    let list = match there {
        // In a list that the user made, it stays there while it is being read.
        Some((own, _)) if list == 0 && own >= LISTS.len() as i64 => own,
        _ => list,
    };
    if there != Some((list, chapter)) {
        let body = json!([{ "series": { "id": id }, "list_id": list, "status": { "chapter": chapter } }]).to_string();
        let how = if there.is_some() { "/update" } else { "" };
        http.json("POST", &format!("{API}/lists/series{how}"), JSON, Some(body))?;
    }
    if rating(http, id)? != e.score {
        let address = format!("{API}/series/{id}/rating");
        match e.score {
            0 => http.json("DELETE", &address, JSON, None)?,
            score => http.json("PUT", &address, JSON, Some(json!({ "rating": score as f64 / 10.0 }).to_string()))?,
        };
    }
    Ok(id)
}

pub(super) fn remove(http: &mut Ask, id: i64) -> Result<(), Fail> {
    http.json("POST", &format!("{API}/lists/series/delete"), JSON, Some(json!([id]).to_string())).map(drop)
}
