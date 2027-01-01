//! Reading without leaving a trace.

mod app;
use app::*;
use serde_json::{json, Value};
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

/// The first chapter of an extension's first manga, and the one after it.
fn first_chapters(app: &App, package: &str) -> [Value; 2] {
    let sources = app.ok("sources", json!({}))["sources"].clone();
    let source = sources.as_array().unwrap().iter().find(|s| s["package"] == package && s["language"] == "en").unwrap()["id"].clone();
    let manga = app.ok("browse", json!({ "source": source, "list": "popular" }))["manga"][0]["id"].clone();
    app.ok("favorite", json!({ "manga": manga, "on": true }));
    let first = app.ok("manga", json!({ "id": manga, "refresh": true }))["next"]["id"].clone();
    let next = app.ok("pages", json!({ "chapter": first }))["next"]["id"].clone();
    [first, next]
}

#[test]
fn one_extension_leaves_no_trace_and_the_other_does() {
    let app = App::new("incognito-one");
    asobi_core::log::open(&app.dir.join("log.txt"));
    app.ok("add_store", json!({ "url": ADDRESS }));
    for package in [PILL, DEX] {
        assert_eq!(app.install(package)["event"], "done");
    }
    assert_eq!(app.ok("incognito", json!({ "package": DEX, "on": true }))["extensions"], json!([DEX]));
    // The names that installing wrote down say nothing of reading.
    let app = app.restart_after(|dir| std::fs::write(dir.join("log.txt"), "").unwrap());
    let state = app.ok("incognito", json!({}));
    assert_eq!((&state["on"], &state["extensions"]), (&json!(false), &json!([DEX])), "it stays after a restart");

    app.ok("set", json!({ "values": { "downloads_ahead": 1, "downloads_paused": true } }));
    let (open, hidden) = (first_chapters(&app, PILL), first_chapters(&app, DEX));
    let incognito = |chapter: &Value| app.ok("pages", json!({ "chapter": chapter }))["manga"]["incognito"].clone();
    assert_eq!((incognito(&open[0]), incognito(&hidden[0])), (json!(false), json!(true)));
    let read = |chapters: &[Value; 2]| {
        app.ok("progress", json!({ "chapter": chapters[0], "page": 39, "finished": true, "seconds": 30 }));
        app.ok("progress", json!({ "chapter": chapters[1], "page": 3, "finished": false, "seconds": 30 }));
        app.ok("reading_ended", json!({}));
    };
    let of = |chapter: &Value| app.ok("pages", json!({ "chapter": chapter }))["chapter"].clone();
    let before = [of(&hidden[0]), of(&hidden[1])];
    read(&hidden);
    assert_eq!([of(&hidden[0]), of(&hidden[1])], before);
    assert_eq!(app.ok("history", json!({}))["history"], json!([]));
    assert_eq!(app.ok("downloads", json!({}))["queue"], json!([]));
    read(&open);
    assert_eq!((&of(&open[0])["read"], &of(&open[1])["page"]), (&json!(true), &json!(3)));
    assert_eq!(app.ok("history", json!({}))["history"].as_array().unwrap().len(), 1, "one line for each manga");
    assert_eq!(app.ok("downloads", json!({}))["queue"].as_array().unwrap().len(), 2);
    // A site's words about a chapter that fails.
    std::fs::write(app.dir.join("test-sites/answers.json"), json!([["at-home", "nothing.json"], ["/chapters/", "nothing.json"]]).to_string()).unwrap();
    app.ok("clear_cache", json!({}));
    app.ok("cancel_downloads", json!({}));
    let app = app.restart();
    app.ok("download", json!({ "chapters": [hidden[1]] }));
    app.ok("set", json!({ "values": { "downloads_paused": false } }));
    let started = Instant::now();
    while app.ok("downloads", json!({}))["now"]["failed"] != 1 {
        assert!(started.elapsed() < Duration::from_secs(60), "never failed");
        std::thread::sleep(Duration::from_millis(20));
    }
    let log = std::fs::read_to_string(app.dir.join("log.txt")).unwrap();
    assert!(log.contains(PILL) && log.contains("opened (incognito)") && log.contains("a chapter was not downloaded"), "{log}");
    assert!(!log.to_lowercase().contains("mangadex"), "{log}");

    // Resetting the settings or removing the extension doesn't end it, as its downloads can still be read.
    app.ok("reset_settings", json!({}));
    app.ok("remove_extension", json!({ "package": DEX }));
    let app = app.restart();
    app.ok("progress", json!({ "chapter": hidden[0], "page": 5, "finished": false, "seconds": 30 }));
    assert_eq!(app.ok("history", json!({}))["history"].as_array().unwrap().len(), 1, "one line for each manga");
    // Only switching it off does.
    assert_eq!(app.ok("incognito", json!({ "package": DEX, "on": false }))["extensions"], json!([]));
    app.ok("progress", json!({ "chapter": hidden[0], "page": 5, "finished": false, "seconds": 30 }));
    assert_eq!(app.ok("history", json!({}))["history"].as_array().unwrap().len(), 2);
    asobi_core::log::close();
}
