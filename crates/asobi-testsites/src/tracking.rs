//! An invented AniList with one user, whose list is a file: `{"103": {"status": "CURRENT", "progress": 5, ...}}`.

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
pub fn answer(url: &str, token: &str, body: &[u8], list: &Path) -> Option<(u16, String)> {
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
            "startedAt": v["from"], "completedAt": v["to"] });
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
