//! Asking for new chapters of the whole library.

mod app;
use app::*;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

/// Two hundred manga of the of the four test extensions, without their chapters yet.
fn library(name: &str) -> App {
    let app = App::new(name);
    app.ok("add_store", json!({ "url": ADDRESS }));
    for package in [DEX, PILL, SUSHI, JUMP] {
        assert_eq!(app.install(package)["event"], "done");
    }
    let sources = app.ok("sources", json!({}))["sources"].clone();
    for package in [DEX, PILL, SUSHI, JUMP] {
        let source = sources.as_array().unwrap().iter().find(|s| s["package"] == package && (s["language"] == "en" || package == JUMP)).unwrap();
        let mut ids: Vec<Value> = Vec::new();
        for (list, page) in [("popular", 1), ("latest", 1), ("popular", 2), ("popular", 3), ("latest", 2), ("search", 1)] {
            let list = app.ask("browse", json!({ "source": source["id"], "list": list, "query": "title", "page": page }));
            ids.extend(list["manga"].as_array().into_iter().flatten().map(|m| m["id"].clone()).filter(|id| !ids.contains(id)).collect::<Vec<_>>());
        }
        eprintln!("{package}: {} manga", ids.len());
        ids.iter().take(100).for_each(|id| drop(app.ok("favorite", json!({ "manga": id, "on": true }))));
    }
    app
}

/// Until the update has ended.
fn updated(app: &App) -> Value {
    let started = Instant::now();
    loop {
        let u = app.ok("update", json!({}));
        if u["running"] == false {
            return u;
        }
        assert!(started.elapsed() < Duration::from_secs(120), "{u}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn new(app: &App) -> Vec<Value> {
    let (mut all, mut before) = (Vec::new(), Value::Null);
    loop {
        let part = app.ok("new_chapters", json!({ "before": before }));
        all.extend(part["new_chapters"].as_array().unwrap().clone());
        if part["more"] != true {
            return all;
        }
        before = all.last().unwrap().clone();
    }
}

/// As if the newest `count` chapters of each manga had not been there the last time.
fn forget_newest(dir: &std::path::Path, count: usize) {
    let db = asobi_db::connect(&dir.join("library.db").to_string_lossy(), asobi_db::vfs::NAME).unwrap();
    db.execute("DELETE FROM chapter WHERE remote_order < ?1", [count as i64]).unwrap();
}

#[test]
fn two_hundred_manga_are_updated_and_a_broken_site_stops_nobody() {
    let app = library("update");
    let total = app.ok("library", json!({}))["total"].as_u64().unwrap();
    assert!(total >= 200, "{total}");
    app.ok("set", json!({ "values": { "update_finished": true } }));
    assert_eq!(app.ok("update_library", json!({}))["total"], total);
    let first = updated(&app);
    assert_eq!((&first["done"], &first["failed"], &first["new"]), (&json!(total), &json!(0), &json!(0)), "{first}");
    assert!(new(&app).is_empty(), "the first time all of them are new");

    let app = app.restart_after(|dir| forget_newest(dir, 2));
    app.ok("update_library", json!({}));
    let second = updated(&app);
    assert_eq!((&second["new"], &second["failed"]), (&json!(total * 2), &json!(0)), "{second}");
    let list = new(&app);
    let mut ids: Vec<i64> = list.iter().map(|c| c["chapter"].as_i64().unwrap()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!((ids.len(), list.len() as u64), (list.len(), total * 2), "each once");
    assert!(list.windows(2).all(|w| w[0]["at"].as_i64() >= w[1]["at"].as_i64()));

    // The number on the tab: what came since the list was seen, also after a restart.
    let count = |app: &App| app.ok("counts", json!({}))["new"].clone();
    assert_eq!(count(&app), total * 2);
    app.ok("new_seen", json!({ "at": list[9]["at"] }));
    assert!((1..total * 2).contains(&count(&app).as_u64().unwrap()), "those found later still count");
    app.ok("new_seen", json!({ "at": app.ok("new_chapters", json!({}))["newest"] }));
    let app = app.restart();
    assert_eq!(count(&app), 0);

    // Filters: all of those that are on must fit.
    let only = |names: Value| {
        let list = app.ok("new_chapters", json!({ "only": names }))["new_chapters"].clone();
        list.as_array().unwrap().iter().map(|c| c["chapter"].clone()).collect::<Vec<_>>()
    };
    let oldest: Vec<Value> = list.iter().rev().take(3).map(|c| c["chapter"].clone()).collect();
    app.ok("bookmark", json!({ "chapters": oldest[..2], "on": true }));
    app.ok("read", json!({ "chapters": oldest[..1], "on": true }));
    app.ok("progress", json!({ "chapter": oldest[1], "page": 2, "finished": false, "seconds": 1 }));
    app.ok("progress", json!({ "chapter": oldest[2], "page": 2, "finished": false, "seconds": 1 }));
    // Newest first.
    assert_eq!(only(json!(["bookmarked"])), [oldest[1].clone(), oldest[0].clone()]);
    assert_eq!(only(json!(["bookmarked", "unread"])), oldest[1..2]);
    assert_eq!(only(json!(["started"])), [oldest[2].clone(), oldest[1].clone()]);
    assert!(only(json!(["downloaded"])).is_empty() && !only(json!(["unread"])).contains(&oldest[0]));

    // One site is gone. The others go on, and it isn't asked sixty times.
    let app = app.restart_after(|dir| {
        forget_newest(dir, 1);
        std::fs::write(dir.join("test-sites/answers.json"), json!([["mangapill", "error:timeout: too slow"]]).to_string()).unwrap();
        std::fs::write(dir.join("test-sites/asked"), "").unwrap();
    });
    app.ok("update_library", json!({}));
    let third = updated(&app);
    assert_eq!((&third["failed"], &third["new"]), (&json!(60), &json!(total - 60)), "{third}");
    assert!(third["failures"].as_array().unwrap().iter().all(|f| f["error"] == "timeout"));
    assert_eq!(app.asked().iter().filter(|a| a.contains("mangapill")).count(), 3);
    app.ok("forget_new", json!({}));
    assert!(new(&app).is_empty());

    // Without a network it says so once.
    std::fs::write(app.dir.join("test-sites/offline"), "").unwrap();
    app.ok("update_library", json!({}));
    let last = updated(&app);
    assert_eq!((&last["stuck"]["error"], last["failed"].as_u64().unwrap()), (&json!("offline"), 0), "{last}");
}

#[test]
fn a_page_waits_for_one_question_at_most() {
    let app = library("update-reading");
    let library = app.ok("library", json!({}))["library"].clone();
    let of_pill = |m: &&Value| app.ok("manga", json!({ "id": m["id"] }))["source_name"] == "MangaPill";
    let manga = library.as_array().unwrap().iter().find(of_pill).unwrap();
    let chapter = app.ok("manga", json!({ "id": manga["id"], "refresh": true }))["next"]["id"].clone();
    app.slow(300);
    app.ok("update_library", json!({}));
    std::thread::sleep(Duration::from_millis(500));
    for index in 0..3 {
        let started = Instant::now();
        if index == 0 {
            app.ok("pages", json!({ "chapter": chapter }));
        }
        app.image(json!({ "kind": "page", "chapter": chapter, "index": index }));
        // The question that runs, the chapter's list, the picture, and once more the question before finishing it.
        assert!(started.elapsed() < Duration::from_millis(1600), "{:?}", started.elapsed());
    }
    assert_eq!(app.ok("update", json!({}))["running"], true);
    app.ok("stop_update", json!({}));
    assert_eq!(app.ok("update", json!({}))["running"], false);
    app.ok("stop_update", json!({}));
}
