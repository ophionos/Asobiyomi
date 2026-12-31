//! Chapters on the card: fetching, reading without the site, and removing them.

mod app;
use app::*;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Asks until it is so.
fn until(app: &App, what: &str, is: impl Fn(&Value) -> bool) -> Value {
    let started = Instant::now();
    loop {
        let d = app.ok("downloads", json!({}));
        if is(&d) {
            return d;
        }
        assert!(started.elapsed() < Duration::from_secs(60), "never {what}: {d}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn idle(d: &Value) -> bool {
    d["queue"] == json!([])
}

fn files(app: &App) -> Vec<PathBuf> {
    fn all(folder: &std::path::Path, found: &mut Vec<PathBuf>) {
        for f in std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path()) {
            if f.is_dir() { all(&f, found) } else { found.push(f) }
        }
    }
    let mut found = Vec::new();
    all(&app.dir.join("downloads"), &mut found);
    found
}

fn offline(app: &App, on: bool) {
    let file = app.dir.join("test-sites/offline");
    if on { std::fs::write(file, "").unwrap() } else { std::fs::remove_file(file).unwrap() }
}

fn manga_of(app: &App, chapter: &Value) -> Value {
    app.ok("pages", json!({ "chapter": chapter }))["manga"]["id"].clone()
}

#[test]
fn a_download_that_was_cut_off_goes_on() {
    let (app, chapter) = opened("cut-off", PILL);
    app.ok("clear_cache", json!({}));
    app.slow(150);
    assert_eq!(app.ok("download", json!({ "chapters": [chapter] }))["count"], 1);
    until(&app, "half", |d| d["now"]["done"].as_u64().is_some_and(|n| n > 10));
    assert!(files(&app).iter().all(|f| f.extension().is_none_or(|e| e != "cbz")), "not before it is whole");
    let app = app.restart_after(|dir| std::fs::write(dir.join("test-sites/asked"), "").unwrap());
    app.slow(0);
    let d = until(&app, "done", idle);
    assert_eq!((&d["there"][0]["chapters"], d["bytes"].as_u64().unwrap() > 0), (&json!(1), true));
    let asked = app.asked().len();
    assert!(asked < 31, "{asked} requests: what was there is not fetched again");
    let files = files(&app);
    assert_eq!(files.len(), 1, "{files:?}");
    let mut zip = zip::ZipArchive::new(std::fs::File::open(&files[0]).unwrap()).unwrap();
    assert_eq!(zip.len(), 41, "40 pages, and what it is");
    for i in 0..zip.len() {
        std::io::copy(&mut zip.by_index(i).unwrap(), &mut std::io::sink()).unwrap();
    }
}

#[test]
fn downloaded_chapters_need_no_site_and_no_extension() {
    let (app, chapter) = opened("no-site", DEX);
    let manga = manga_of(&app, &chapter);
    app.ok("favorite", json!({ "manga": manga, "on": true }));
    let page = app.image(json!({ "kind": "page", "chapter": chapter, "index": 7 }));
    assert!(app.ok("download", json!({ "manga": manga, "next": 2 }))["count"].as_u64().unwrap() == 2);
    until(&app, "done", idle);
    app.ok("clear_cache", json!({}));
    offline(&app, true);
    let app = app.restart();
    app.ok("remove_extension", json!({ "package": DEX }));
    let library = app.ok("library", json!({ "downloaded": true }));
    assert_eq!(library["library"][0]["id"], manga);
    let pages = app.ok("pages", json!({ "chapter": chapter }));
    assert_eq!((&pages["count"], &pages["online"], &pages["next"]["download"]), (&json!(40), &json!(false), &json!("there")));
    app.ok("ahead", json!({ "chapter": chapter, "from": 0, "count": 5 }));
    for index in [7, 0, 39] {
        let one = app.image(json!({ "kind": "page", "chapter": chapter, "index": index }));
        assert!(index != 7 || one == page);
    }
    app.ok("progress", json!({ "chapter": chapter, "page": 39, "finished": true, "seconds": 3 }));
    let next = app.ok("manga", json!({ "id": manga }))["next"]["id"].clone();
    assert_eq!(next, pages["next"]["id"]);
    let after = app.ok("pages", json!({ "chapter": next }))["next"].clone();
    assert!(after["download"].is_null());
    assert_eq!(app.error("pages", json!({ "chapter": after["id"] })), "not_installed");

    // Someone took the file off the card.
    files(&app).iter().for_each(|f| std::fs::remove_file(f).unwrap());
    assert_eq!(app.error("pages", json!({ "chapter": chapter })), "not_installed");
    assert_eq!(app.ok("downloads", json!({}))["there"][0]["chapters"], 1, "only the one that was missed");
}

#[test]
fn a_full_card_stops_downloads_and_deletes_nothing() {
    let (app, chapter) = opened("full", PILL);
    let manga = manga_of(&app, &chapter);
    app.ok("download", json!({ "manga": manga, "next": 1 }));
    let one = until(&app, "done", idle)["bytes"].as_u64().unwrap();
    let most = one * 5 / 2 / (1 << 20);
    app.ok("set", json!({ "values": { "downloads_megabytes": most } }));
    app.ok("download", json!({ "manga": manga, "next": 4 }));
    let d = until(&app, "full", |d| d["now"]["stuck"]["error"] == "downloads_full");
    assert!(d["bytes"].as_u64().unwrap() <= most << 20, "{d}");
    let (there, waiting) = (d["there"][0]["chapters"].as_u64().unwrap(), d["now"]["waiting"].as_u64().unwrap());
    assert_eq!((there, waiting), (2, 3), "{d}");
    // It says so again after a restart, and doesn't fetch the third one again and again.
    let app = app.restart_after(|dir| std::fs::write(dir.join("test-sites/asked"), "").unwrap());
    until(&app, "still full", |d| d["now"]["stuck"]["error"] == "downloads_full" && d["there"][0]["chapters"] == 2);
    assert_eq!(app.asked().len(), 0);
    app.ok("set", json!({ "values": { "downloads_megabytes": 5000 } }));
    let d = until(&app, "done", idle);
    assert_eq!(d["there"][0]["chapters"], there + waiting);
    assert!(d["now"]["stuck"].is_null());
}

#[test]
fn the_queue_can_be_paused_changed_and_tried_again() {
    let (app, chapter) = opened("queue", PILL);
    let manga = manga_of(&app, &chapter);
    app.ok("clear_cache", json!({}));
    app.ok("set", json!({ "values": { "downloads_paused": true } }));
    app.ok("download", json!({ "manga": manga, "next": 4 }));
    let d = app.ok("downloads", json!({}));
    let ids: Vec<Value> = d["queue"].as_array().unwrap().iter().map(|q| q["chapter"].clone()).collect();
    assert_eq!((ids.len(), &ids[0], &d["now"]["chapter"]), (4, &chapter, &Value::Null));
    let app = app.restart();
    assert_eq!(app.ok("downloads", json!({}))["now"]["waiting"], 4);
    app.ok("cancel_downloads", json!({ "chapters": [ids[0]] }));
    app.ok("download_first", json!({ "chapter": ids[3] }));

    // Without a network it waits; when it is back, it goes on.
    offline(&app, true);
    app.ok("set", json!({ "values": { "downloads_paused": false } }));
    let d = until(&app, "stuck", |d| d["now"]["stuck"]["error"] == "offline");
    assert_eq!((&d["queue"][0]["chapter"], &d["now"]["failed"]), (&ids[3], &json!(0)));
    offline(&app, false);

    // A site that has no pages: that chapter fails, and says why.
    let answers = app.dir.join("test-sites/answers.json");
    std::fs::write(&answers, json!([["/chapters/", "nothing.json"]]).to_string()).unwrap();
    app.ok("retry_downloads", json!({}));
    let d = until(&app, "failed", |d| d["now"]["failed"] == 3);
    assert_eq!(serde_json::from_str::<Value>(d["queue"][0]["error"].as_str().unwrap()).unwrap()["error"], "http", "{d}");
    std::fs::remove_file(&answers).unwrap();
    app.ok("retry_downloads", json!({}));
    let d = until(&app, "done", idle);
    assert_eq!(d["there"][0]["chapters"], 3);

    // Only those that were read, without the ones with a bookmark.
    app.ok("read", json!({ "chapters": [ids[1], ids[2]], "on": true }));
    app.ok("bookmark", json!({ "chapters": [ids[1]], "on": true }));
    assert_eq!(app.ok("remove_downloads", json!({ "manga": manga, "read": true }))["count"], 1);
    assert_eq!(app.ok("remove_downloads", json!({}))["count"], 2);
    let app = app.restart();
    assert!(files(&app).is_empty(), "{:?}", files(&app));
}

#[test]
fn a_page_being_read_goes_before_downloads() {
    let (app, chapter) = opened("first", PILL);
    let manga = manga_of(&app, &chapter);
    let other = app.ok("pages", json!({ "chapter": chapter }))["next"]["id"].clone();
    app.ok("clear_cache", json!({}));
    app.slow(200);
    app.ok("download", json!({ "manga": manga, "next": 1 }));
    until(&app, "running", |d| d["now"]["done"].as_u64().is_some_and(|n| n > 2));
    let started = Instant::now();
    app.ok("pages", json!({ "chapter": other }));
    app.image(json!({ "kind": "page", "chapter": other, "index": 0 }));
    assert!(started.elapsed() < Duration::from_millis(1000), "{:?}", started.elapsed());
    assert!(!idle(&app.ok("downloads", json!({}))));
}

#[test]
fn chapters_come_and_go_while_reading() {
    let (app, chapter) = opened("while-reading", PILL);
    let manga = manga_of(&app, &chapter);
    app.ok("favorite", json!({ "manga": manga, "on": true }));
    app.ok("set", json!({ "values": { "downloads_ahead": 2, "downloads_remove_read": true } }));
    let read = |chapter: &Value, finished: bool| {
        app.ok("progress", json!({ "chapter": chapter, "page": 1, "finished": finished, "seconds": 1 }));
    };
    read(&chapter, false);
    until(&app, "two", |d| idle(d) && d["there"][0]["chapters"] == 2);
    let next = app.ok("pages", json!({ "chapter": chapter }))["next"]["id"].clone();
    read(&next, false);
    until(&app, "three", |d| idle(d) && d["there"][0]["chapters"] == 3);
    read(&next, true);
    assert_eq!(app.ok("pages", json!({ "chapter": next }))["chapter"]["download"], "there", "someone may leaf back");
    app.ok("reading_ended", json!({}));
    assert!(app.ok("pages", json!({ "chapter": next }))["chapter"]["download"].is_null());
}
