//! An invented AniList, MyAnimeList and MangaUpdates with one user, whose lists are files: `{"103": {"status": "CURRENT", "progress": 5, ...}}`.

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
    // The Switch can't put a file in the place of another. Nobody else looks at it there.
    if std::fs::rename(&new, list).is_err() {
        std::fs::remove_file(list).unwrap();
        std::fs::rename(new, list).unwrap();
    }
}

/// Status and body. A `list` that says `{"busy": true}` answers that it was asked too often.
pub fn answer(method: &str, url: &str, token: &str, body: &[u8], list: &Path) -> Option<(u16, String)> {
    if url.contains("myanimelist.net/") {
        return Some(myanimelist(method, url, token, &String::from_utf8_lossy(body), &list.with_file_name("mal.json")));
    }
    if let Some(path) = url.strip_prefix("https://api.mangaupdates.com/v1/") {
        return Some(mangaupdates(method, path, token, body, &list.with_file_name("mu.json")));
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

/// The name and the password that MangaUpdates accepts.
pub const NAME: &str = "Reader";
pub const PASSWORD: &str = " invented password";

/// `list` has the number of a list, a chapter and a volume for each manga, and `ratings` what it was given. `changes` says what was changed, in
/// order. While `quick` is true, every change is refused as too quick (and `refused` is true), and while `expired` is, every token.
fn mangaupdates(method: &str, path: &str, token: &str, body: &[u8], list: &Path) -> (u16, String) {
    let mut known: Value = std::fs::read(list).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| json!({}));
    let wrong = |status: u16| (status, json!({ "status": "exception", "reason": "", "context": {} }).to_string());
    let asked: Value = serde_json::from_slice(body).unwrap_or_default();
    if (method, path) == ("PUT", "account/login") {
        if asked != json!({ "username": NAME, "password": PASSWORD }) {
            return wrong(401);
        }
        known["expired"] = false.into();
        put(list, &known);
        return (200, json!({ "status": "success", "reason": "", "context": { "session_token": TOKEN, "uid": 1 } }).to_string());
    }
    let record = |id: i64| {
        json!({ "series_id": id, "title": format!("Manga &quot;{}&quot;", id % 1000), "url": format!("https://www.mangaupdates.com/series/{id}"),
            "image": { "url": { "original": "https://cdn.example/cover.jpg", "thumb": null } }, "type": "Manhwa", "year": "2003", "latest_chapter": 90 })
    };
    const IDS: std::ops::RangeInclusive<i64> = 70_000_000_301..=70_000_000_305;
    let parts: Vec<&str> = path.split('/').collect();
    let id = parts.iter().find_map(|part| part.parse::<i64>().ok());
    // What everyone may see.
    match (method, parts.as_slice(), id) {
        ("POST", ["series", "search"], _) => {
            return (200, json!({ "results": IDS.map(|id| json!({ "record": record(id) })).collect::<Vec<_>>() }).to_string());
        }
        ("GET", ["series", _], Some(id)) => return if IDS.contains(&id) { (200, record(id).to_string()) } else { wrong(404) },
        _ => {}
    }
    if token != format!("Bearer {TOKEN}") || known["expired"] == true {
        return wrong(401);
    }
    if method != "GET" && known["quick"] == true {
        known["refused"] = true.into();
        put(list, &known);
        return wrong(412);
    }
    let first = &asked[0];
    let (changed, key) = (first["series"]["id"].as_i64().or(first.as_i64()).or(id).unwrap_or_default().to_string(), id.unwrap_or_default().to_string());
    let there = known["list"][&changed].is_object();
    let said = match (method, parts.as_slice()) {
        ("GET", ["account", "profile"]) => json!({ "user_id": 1, "username": NAME }),
        ("GET", ["lists", "series", _]) => match &known["list"][&key] {
            // Seen at the real one, without a login. Its description says 404.
            Value::Null => json!({}),
            one => json!({ "series": { "id": id }, "list_id": one["list"], "status": { "volume": one["volume"], "chapter": one["chapter"] } }),
        },
        ("GET", ["series", _, "rating"]) => match &known["ratings"][&key] {
            Value::Null => return wrong(404),
            rating => json!({ "rating": rating }),
        },
        ("POST", ["lists", "series"]) if !there => {
            known["list"][&changed] = json!({ "list": first["list_id"], "volume": 1, "chapter": first["status"]["chapter"] });
            json!({ "status": "success" })
        }
        ("POST", ["lists", "series", "update"]) if there => {
            known["list"][&changed]["list"] = first["list_id"].clone();
            known["list"][&changed]["chapter"] = first["status"]["chapter"].clone();
            json!({ "status": "success" })
        }
        ("POST", ["lists", "series", "delete"]) if there => {
            known["list"][&changed] = Value::Null;
            json!({ "status": "success" })
        }
        ("PUT", ["series", _, "rating"]) if asked["rating"].as_f64().is_some_and(|r| (0.1..=10.0).contains(&r)) => {
            known["ratings"][&changed] = asked["rating"].clone();
            json!({ "status": "success" })
        }
        ("DELETE", ["series", _, "rating"]) => {
            known["ratings"][&changed] = Value::Null;
            json!({ "status": "success" })
        }
        _ => return wrong(400),
    };
    if method != "GET" {
        let mut all = known["changes"].as_array().cloned().unwrap_or_default();
        all.push(format!("{method} {path}").into());
        known["changes"] = all.into();
        put(list, &known);
    }
    (200, said.to_string())
}
