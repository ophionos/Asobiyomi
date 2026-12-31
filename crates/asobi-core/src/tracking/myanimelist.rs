//! MyAnimeList: its API v2 (myanimelist.net/apiconfig/references/api/v2). A login is renewed as long as it is used once a month.

use super::{day, from_day, whole, Ask, Entry, Found};
use crate::Fail;
use asobi_db::now_ms;
use serde_json::{json, Value};

const API: &str = "https://api.myanimelist.net/v2";
const LOGIN: &str = "https://myanimelist.net/v1/oauth2";
/// Which app asks. It is no secret, and this kind of app has none.
const APP: &str = "5e5a7324abf284867d9015b948d71811";
/// Nobody answers there: the browser shows an error, and its address has the code.
const BACK: &str = "http%3A%2F%2Flocalhost%2Foauth";
const FORM: &str = "application/x-www-form-urlencoded";
/// By our numbers. The sixth is "reading" with a mark.
const STATUSES: [&str; 5] = ["reading", "completed", "on_hold", "dropped", "plan_to_read"];
const FIELDS: &str = "title,main_picture,media_type,num_chapters,start_date";

/// `secret` proves afterwards that the one who takes the code is the one who asked for it.
pub(super) fn login(secret: &str) -> String {
    format!("{LOGIN}/authorize?response_type=code&client_id={APP}&code_challenge={secret}&code_challenge_method=plain&redirect_uri={BACK}")
}

pub(super) fn enter(http: &mut Ask, code: &str, secret: &str) -> Result<Value, Fail> {
    // Only what can be in a code: it comes from outside.
    if code.is_empty() || !code.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~%".contains(&b)) {
        return Err(Fail::new("login_ended"));
    }
    tokens(http, &format!("grant_type=authorization_code&code={code}&code_verifier={secret}&redirect_uri={BACK}"))
}

pub(super) fn renew(http: &mut Ask, refresh: &str) -> Result<Value, Fail> {
    tokens(http, &format!("grant_type=refresh_token&refresh_token={refresh}"))
}

fn tokens(http: &mut Ask, how: &str) -> Result<Value, Fail> {
    let answer = http.json("POST", &format!("{LOGIN}/token"), FORM, Some(format!("client_id={APP}&{how}"))).map_err(|fail| {
        let refused = fail.code == "http" && fail.detail == "400";
        if refused { Fail::new("login_ended") } else { fail }
    })?;
    match (answer["access_token"].as_str(), answer["refresh_token"].as_str()) {
        // Renewed after half of its time, so that the other half is left to do it.
        (Some(token), Some(refresh)) => {
            Ok(json!({ "token": token, "refresh": refresh, "until": now_ms() + whole(&answer["expires_in"]) * 1000 / 2 }))
        }
        _ => Err(Fail::new("login_ended")),
    }
}

pub(super) fn user(http: &mut Ask) -> Result<String, Fail> {
    let me = http.json("GET", &format!("{API}/users/@me"), FORM, None)?;
    me["name"].as_str().map(String::from).ok_or_else(|| Fail::new("login_ended"))
}

fn found(m: &Value) -> Found {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let id = whole(&m["id"]);
    Found {
        id,
        title: text(&m["title"]),
        cover: text(&m["main_picture"]["medium"]),
        kind: text(&m["media_type"]),
        year: m["start_date"].as_str().and_then(|d| d.get(..4)).and_then(|y| y.parse().ok()).unwrap_or(0),
        chapters: whole(&m["num_chapters"]),
        url: format!("https://myanimelist.net/manga/{id}"),
    }
}

/// "2026-12-31". Of some, only the year or the month is known: these count as unknown.
fn date(v: &Value) -> i64 {
    let parts: Vec<i64> = v.as_str().unwrap_or_default().split('-').filter_map(|p| p.parse().ok()).collect();
    if let [year, month, day] = parts[..] { from_day(year, month, day) } else { 0 }
}

pub(super) fn find(http: &mut Ask, words: &str) -> Result<Vec<Found>, Fail> {
    // The site refuses longer ones.
    let words: String = words.chars().take(64).collect();
    let words: String = words.bytes().map(|b| if b.is_ascii_alphanumeric() { char::from(b).into() } else { format!("%{b:02X}") }).collect();
    let answer = http.json("GET", &format!("{API}/manga?q={words}&limit=30&nsfw=true&fields={FIELDS}"), FORM, None)?;
    let all = answer["data"].as_array().into_iter().flatten().map(|one| found(&one["node"]));
    Ok(all.filter(|f| !f.kind.contains("novel")).collect())
}

pub(super) fn entry(http: &mut Ask, id: i64) -> Result<(Found, Option<Entry>), Fail> {
    let m = http.json("GET", &format!("{API}/manga/{id}?fields={FIELDS},my_list_status%7Bstart_date,finish_date%7D"), FORM, None)?;
    let e = &m["my_list_status"];
    let status = STATUSES.iter().position(|s| e["status"] == *s).map_or(1, |i| i as i64 + 1);
    let entry = e.is_object().then(|| Entry {
        id,
        status: if e["is_rereading"] == true { 6 } else { status },
        read: whole(&e["num_chapters_read"]) as f64,
        score: whole(&e["score"]) * 10,
        started_at: date(&e["start_date"]),
        finished_at: date(&e["finish_date"]),
        private: false,
    });
    Ok((found(&m), entry))
}

pub(super) fn save(http: &mut Ask, id: i64, e: &Entry) -> Result<i64, Fail> {
    let again = e.status == 6;
    // Who reads something again has completed it before.
    let status = if again { "completed" } else { STATUSES[(e.status.clamp(1, 5) - 1) as usize] };
    let mut form = format!("status={status}&is_rereading={again}&num_chapters_read={}&score={}", e.read.floor() as i64, (e.score + 5) / 10);
    for (name, at) in [("start_date", e.started_at), ("finish_date", e.finished_at)] {
        if at != 0 {
            let (year, month, day) = day(at);
            form += &format!("&{name}={year}-{month:02}-{day:02}");
        }
    }
    http.json("PATCH", &format!("{API}/manga/{id}/my_list_status"), FORM, Some(form)).map(|_| id)
}

pub(super) fn remove(http: &mut Ask, id: i64) -> Result<(), Fail> {
    http.json("DELETE", &format!("{API}/manga/{id}/my_list_status"), FORM, None).map(drop)
}
