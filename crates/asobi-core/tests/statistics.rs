//! How much was read.

mod app;
use app::*;
use asobi_db::Library;
use asobi_testsites::tracking::TOKEN;
use serde_json::{json, Value};

fn numbers(app: &App) -> Value {
    let mut all = app.ok("statistics", json!({}));
    for own in ["id", "event", "last"] {
        all.as_object_mut().unwrap().remove(own);
    }
    all
}

#[test]
fn an_empty_library_has_zeros() {
    let app = App::new("statistics-empty");
    assert_eq!(numbers(&app), json!({ "manga": 0, "completed": 0, "milliseconds": 0, "updated": 0, "started": 0, "local": 0,
        "chapters": 0, "read": 0, "downloaded": 0, "tracked": 0, "score": null, "services": 0 }));
}

#[test]
fn what_was_read_is_counted() {
    let (app, _) = opened("statistics", DEX);
    let source = app.ok("sources", json!({}))["sources"].as_array().unwrap().iter().find(|s| s["language"] == "en").unwrap()["id"].clone();
    let found = app.ok("browse", json!({ "source": source, "list": "popular" }))["manga"].clone();
    let manga: Vec<i64> = (0..4).map(|n| found[n]["id"].as_i64().unwrap()).collect();
    let chapters: Vec<Vec<Value>> = manga.iter().map(|id| {
        let all = app.ok("manga", json!({ "id": id, "refresh": true }))["chapters"].clone();
        all.as_array().unwrap().iter().map(|c| c["id"].clone()).collect()
    }).collect();
    let all: usize = chapters[..3].iter().map(Vec::len).sum();
    let read = |chapter: &Value, finished: bool, seconds: f64| {
        app.ok("progress", json!({ "chapter": chapter, "page": 3, "finished": finished, "seconds": seconds }));
    };
    // The fourth isn't in the library: only the time counts.
    for id in &manga[..3] {
        app.ok("favorite", json!({ "manga": id, "on": true }));
    }
    read(&chapters[0][0], true, 60.0);
    read(&chapters[0][1], false, 5.9);
    read(&chapters[0][1], false, 5.9);
    read(&chapters[3][0], true, 3600.0);
    app.ok("read", json!({ "chapters": chapters[1], "on": true }));
    let first = numbers(&app);
    assert_eq!(first, json!({ "manga": 3, "completed": 0, "milliseconds": 3_671_800, "updated": 3, "started": 2, "local": 0,
        "chapters": all, "read": 1 + chapters[1].len(), "downloaded": 0, "tracked": 0, "score": null, "services": 0 }));

    // Nobody hears of this.
    app.ok("incognito", json!({ "on": true }));
    read(&chapters[2][0], true, 500.0);
    app.ok("incognito", json!({ "on": false }));
    assert_eq!(numbers(&app), first);

    // Two of them have ended, but only one of those was read to the end. Both are left out of an update, if the settings say so.
    let app = app.restart_after(|dir| {
        let (library, _) = Library::open(&dir.join("library.db")).unwrap();
        for id in &manga[1..3] {
            let mut info = library.manga(*id).unwrap().unwrap().info;
            info.status = 2;
            library.set_details(*id, &info).unwrap();
        }
    });
    app.ok("set", json!({ "values": { "update_finished": false } }));
    let now = numbers(&app);
    assert_eq!((&now["completed"], &now["updated"]), (&json!(1), &json!(1)));
    app.ok("set", json!({ "values": { "update_finished": true } }));
    assert_eq!(numbers(&app)["updated"], 3);

    // One without a score doesn't pull the others down.
    app.ok("track_login", json!({ "service": "anilist", "token": TOKEN }));
    for (n, score) in [(0, 80), (1, 70), (2, 0)] {
        app.ok("track", json!({ "manga": manga[n], "service": "anilist", "id": 101 + n }));
        app.ok("track_set", json!({ "manga": manga[n], "service": "anilist", "score": score }));
    }
    let now = numbers(&app);
    assert_eq!((&now["tracked"], &now["score"], &now["services"]), (&json!(3), &json!(75.0), &json!(1)));
    app.ok("track_logout", json!({ "service": "anilist" }));
    assert_eq!(numbers(&app)["tracked"], 0);

    // The time goes with the history, what was read stays.
    app.ok("forget", json!({ "manga": manga[3] }));
    assert_eq!(numbers(&app)["milliseconds"], 71_800);
    app.ok("forget", json!({}));
    let now = numbers(&app);
    assert_eq!((&now["milliseconds"], &now["read"]), (&json!(0), &first["read"]));
}
