//! Reading without leaving a trace.

mod app;
use app::*;
use serde_json::json;
use std::time::{Duration, Instant};

#[test]
fn nothing_that_is_read_is_remembered() {
    let (app, chapter) = opened("incognito", PILL);
    let pages = app.ok("pages", json!({ "chapter": chapter }));
    let (manga, next) = (pages["manga"]["id"].clone(), pages["next"]["id"].clone());
    app.ok("favorite", json!({ "manga": manga, "on": true }));
    app.ok("set", json!({ "values": { "downloads_ahead": 2, "downloads_remove_read": true, "read_copies": true } }));
    app.ok("download", json!({ "chapters": [chapter] }));
    let started = Instant::now();
    while app.ok("downloads", json!({}))["queue"] != json!([]) {
        assert!(started.elapsed() < Duration::from_secs(60), "never downloaded");
        std::thread::sleep(Duration::from_millis(20));
    }
    let facts = |app: &App| {
        let mut manga = app.ok("manga", json!({ "id": manga }));
        manga["id"] = json!(null); // the request's
        let mut downloads = app.ok("downloads", json!({}));
        downloads["id"] = json!(null);
        (manga, downloads, app.ok("history", json!({}))["history"].clone())
    };
    let before = facts(&app);
    assert_eq!(before.2, json!([]));

    assert_eq!(app.ok("incognito", json!({}))["on"], false);
    assert_eq!(app.ok("incognito", json!({ "on": true }))["on"], true);
    app.ok("progress", json!({ "chapter": chapter, "page": 7, "finished": false, "seconds": 30 }));
    app.ok("progress", json!({ "chapter": chapter, "page": 39, "finished": true, "seconds": 30 }));
    app.ok("progress", json!({ "chapter": next, "page": 3, "finished": false, "seconds": 30 }));
    app.ok("reading_ended", json!({}));
    assert_eq!(facts(&app), before);
    // What the user marks by hand still counts.
    app.ok("read", json!({ "chapters": [next], "on": true }));
    assert_ne!(facts(&app).0, before.0);
    app.ok("read", json!({ "chapters": [next], "on": false }));

    // It ends with the app. The same reading then leaves all of its traces.
    let app = app.restart();
    assert_eq!(app.ok("incognito", json!({}))["on"], false);
    app.ok("progress", json!({ "chapter": chapter, "page": 39, "finished": true, "seconds": 30 }));
    app.ok("reading_ended", json!({}));
    let after = facts(&app);
    assert_eq!(after.2.as_array().unwrap().len(), 1);
    assert!(after.0 != before.0 && after.1 != before.1);
}
