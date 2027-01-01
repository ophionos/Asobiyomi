//! An invented AniList and MyAnimeList with one user, whose lists are files: `{"103": {"status": "CURRENT", "progress": 5, ...}}`.

use serde_json::{json, Value};
use std::path::Path;

/// The login that is accepted. Every other one has ended.
pub const TOKEN: &str = "invented-token";

fn media(id: i64, list: &Value) -> Value {
    let entry = &list[id.to_string()];
    json!({ "id": id, "title": { "userPreferred": format!("Listed manga {id}") }, "coverImage": { "large": "https://cdn.example/cover.jpg" },
        "format": "MANGA", "status": "RELEASING", "chapters": if id % 2 == 0 { json!(500) } else { Value::Null },
        "siteUrl": format!("https://anilist.co/manga/{id}"), "startDate": { "year": 2000 + id % 20 }, "mediaListEntry": entry })
}

/// Replaces the list in one step: the app and a test look at it at the same time.
pub fn put(list: &Path, known: &Value) {
    let new = list.with_extension("new");
    std::fs::write(&new, known.to_string()).unwrap();
    std::fs::rename(new, list).unwrap();
}

/// Status and body. A `list` that says `{"busy": true}` answers that it was asked too often.
pub fn answer(method: &str, url: &str, token: &str, body: &[u8], list: &Path) -> Option<(u16, String)> {
    if url.contains("myanimelist.net/") {
        return Some(myanimelist(method, url, token, &String::from_utf8_lossy(body), &list.with_file_name("mal.json")));
    }
    if !url.starts_with("https://graphql.anilist.co") {
        return None;
    }
    let mut known: Value = std::fs::read(list).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| json!({}));
    let wrong = |status: u16, message: &str| Some((status, json!({ "data": null, "errors": [{ "message": message, "status": status }] }).to_string()));
    if known["busy"] == true {
        return wrong(429, "Too Many Requests.");
    }
    if token != format!("Bearer {TOKEN}") {
        return wrong(400, "Invalid token");
    }
    let asked: Value = serde_json::from_slice(body).unwrap_or_default();
    let (query, v) = (asked["query"].as_str().unwrap_or_default(), &asked["variables"]);
    let id = v["id"].as_i64().unwrap_or_default();
    let data = if query.contains("Viewer") {
        json!({ "Viewer": { "id": 1, "name": "Reader" } })
    } else if query.contains("Page(") {
        json!({ "Page": { "media": (101..=105).map(|id| media(id, &known)).collect::<Vec<_>>() } })
    } else if query.contains("SaveMediaListEntry") {
        known[id.to_string()] = json!({ "id": id + 1000, "status": v["status"], "progress": v["progress"], "score": v["score"],
            "startedAt": v["from"], "completedAt": v["to"], "private": v["private"] });
        put(list, &known);
        json!({ "SaveMediaListEntry": { "id": id + 1000 } })
    } else if query.contains("DeleteMediaListEntry") {
        known.as_object_mut()?.remove(&(id - 1000).to_string());
        put(list, &known);
        json!({ "DeleteMediaListEntry": { "deleted": true } })
    } else if (101..=105).contains(&id) {
        json!({ "Media": media(id, &known) })
    } else {
        return wrong(404, "Not Found.");
    };
    Some((200, json!({ "data": data }).to_string()))
}

/// The code that the login's page hands out.
pub const CODE: &str = "invented-code";

/// `login` in the file counts how often it was renewed. Only the newest token is good, and none while `expired` is true.
fn myanimelist(method: &str, url: &str, token: &str, body: &str, list: &Path) -> (u16, String) {
    let mut known: Value = std::fs::read(list).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| json!({ "login": 1 }));
    let wrong = |status: u16, error: &str| (status, json!({ "error": error, "message": "" }).to_string());
    let form = |name: &str| body.split('&').find_map(|part| part.strip_prefix(name)?.strip_prefix('=')).unwrap_or_default();
    let login = known["login"].as_i64().unwrap_or(1);
    if url == "https://myanimelist.net/v1/oauth2/token" {
        let good = match form("grant_type") {
            "authorization_code" => form("code") == CODE && (43..=128).contains(&form("code_verifier").len()),
            _ => form("refresh_token") == format!("refresh-{login}"),
        };
        if !good || form("client_id").is_empty() {
            return wrong(400, "invalid_grant");
        }
        known["login"] = (login + 1).into();
        known["expired"] = false.into();
        put(list, &known);
        let new = json!({ "token_type": "Bearer", "expires_in": 3600, "access_token": format!("{TOKEN}-{}", login + 1),
            "refresh_token": format!("refresh-{}", login + 1) });
        return (200, new.to_string());
    }
    if token != format!("Bearer {TOKEN}-{login}") || known["expired"] == true {
        return wrong(401, "invalid_token");
    }
    let path = url.strip_prefix("https://api.myanimelist.net/v2/").unwrap_or_default();
    let (path, _) = path.split_once('?').unwrap_or((path, ""));
    let media = |id: i64| {
        json!({ "id": id, "title": format!("Known manga {id}"), "main_picture": { "medium": "https://cdn.example/cover.jpg" },
            "media_type": if id == 203 { "light_novel" } else { "manga" }, "num_chapters": if id % 2 == 0 { 500 } else { 0 }, "start_date": "2001-05",
            "my_list_status": known["list"][id.to_string()] })
    };
    let parts: Vec<&str> = path.split('/').collect();
    let id = parts.get(1).and_then(|id| id.parse::<i64>().ok()).filter(|id| (201..=205).contains(id));
    let said = match (method, parts.as_slice(), id) {
        ("GET", ["users", "@me"], _) => json!({ "id": 1, "name": "Reader" }),
        ("GET", ["manga"], _) => json!({ "data": (201..=205).map(|id| json!({ "node": media(id) })).collect::<Vec<_>>() }),
        ("GET", ["manga", _], Some(id)) => media(id),
        ("PATCH", ["manga", _, "my_list_status"], Some(id)) => {
            let entry = json!({ "status": form("status"), "is_rereading": form("is_rereading") == "true", "score": form("score").parse::<i64>().unwrap_or(0),
                "num_chapters_read": form("num_chapters_read").parse::<i64>().unwrap_or(0), "start_date": form("start_date"), "finish_date": form("finish_date") });
            known["list"][id.to_string()] = entry.clone();
            put(list, &known);
            entry
        }
        ("DELETE", ["manga", _, "my_list_status"], Some(id)) if known["list"][id.to_string()].is_object() => {
            known["list"][id.to_string()] = Value::Null;
            put(list, &known);
            json!([])
        }
        _ => return wrong(404, "not_found"),
    };
    (200, said.to_string())
}
