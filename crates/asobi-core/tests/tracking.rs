//! What is read here goes into the user's list at a tracking service.

mod app;
use app::*;
use asobi_testsites::tracking::{put, TOKEN};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

/// The user's list at the invented AniList.
fn list(app: &App) -> Value {
    std::fs::read(app.dir.join("test-sites/list.json")).map_or(json!({}), |b| serde_json::from_slice(&b).unwrap())
}

fn until(app: &App, what: &str, fits: impl Fn(&App) -> bool) {
    let started = Instant::now();
    while !fits(app) {
        assert!(started.elapsed() < Duration::from_secs(10), "{what}: {}", list(app));
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn waiting(app: &App) -> i64 {
    app.ok("trackers", json!({}))["trackers"][0]["waiting"].as_i64().unwrap()
}

#[test]
fn what_is_read_goes_into_the_list() {
    let (app, _) = opened("tracking", DEX);
    let manga = app.ok("browse", json!({ "source": app.ok("sources", json!({}))["sources"].as_array().unwrap().iter()
        .find(|s| s["language"] == "en").unwrap()["id"], "list": "popular" }))["manga"][0]["id"].clone();
    // From the first to the newest: chapter 1 is `chapters[0]`.
    let mut chapters: Vec<Value> = app.ok("manga", json!({ "id": manga }))["chapters"].as_array().unwrap().iter().map(|c| c["id"].clone()).collect();
    chapters.reverse();
    let one = |facts: Value| {
        let mut all = json!({ "manga": manga, "service": "anilist" });
        all.as_object_mut().unwrap().extend(facts.as_object().unwrap().clone());
        all
    };
    let read = |app: &App, n: usize| drop(app.ok("progress", json!({ "chapter": chapters[n - 1], "page": 39, "finished": true, "seconds": 1 })));
    let there = |app: &App, id: &str| list(app)[id]["progress"].as_i64();

    assert_eq!(app.error("track_find", json!({ "service": "anilist", "query": "x" })), "not_logged_in");
    assert_eq!(app.error("track_find", json!({ "service": "other", "query": "x" })), "bad_request");
    assert_eq!(app.error("track_login", json!({ "service": "anilist", "token": "wrong" })), "login_ended");
    assert_eq!(app.ok("track_login", json!({ "service": "anilist", "token": format!(" {TOKEN}\n") }))["user"], "Reader");
    let found = app.ok("track_find", json!({ "service": "anilist", "query": "x" }))["found"].clone();
    assert_eq!((found.as_array().unwrap().len(), &found[0]["title"]), (5, &json!("Listed manga 101")));
    assert_eq!(app.error("track", one(json!({ "id": 999 }))), "not_found");

    // Not in the list yet: it is added with what was read here.
    read(&app, 2);
    let t = app.ok("track", one(json!({ "id": 102 })))["tracks"][0].clone();
    assert_eq!((&t["status"], &t["read"], &t["total"]), (&json!("reading"), &json!(2.0), &json!(500)));
    until(&app, "added", |a| there(a, "102") == Some(2));
    assert_eq!(list(&app)["102"]["status"], "CURRENT");
    assert!(list(&app)["102"]["startedAt"]["year"].as_i64() > Some(2025));

    // Reading on. An older one changes nothing.
    read(&app, 4);
    until(&app, "read on", |a| there(a, "102") == Some(4));
    read(&app, 3);
    app.ok("read", json!({ "chapters": [chapters[0]], "on": true }));
    assert_eq!((waiting(&app), there(&app, "102")), (0, Some(4)));
    // In incognito mode nobody hears of it.
    app.ok("incognito", json!({ "on": true }));
    read(&app, 9);
    app.ok("read", json!({ "chapters": [chapters[8]], "on": true }));
    app.ok("incognito", json!({ "on": false }));
    assert_eq!(waiting(&app), 0);

    // Read further on the site, and given a score there: neither is lost.
    let mut there_now = list(&app);
    there_now["102"]["progress"] = 7.into();
    there_now["102"]["score"] = 80.into();
    put(&app.dir.join("test-sites/list.json"), &there_now);
    read(&app, 6);
    until(&app, "taken over", |a| waiting(a) == 0);
    let t = app.ok("tracks", json!({ "manga": manga }))["tracks"][0].clone();
    assert_eq!((&t["read"], &t["score"], there(&app, "102")), (&json!(7.0), &json!(80), Some(7)));

    // Without a network it waits, also over a restart.
    std::fs::write(app.dir.join("test-sites/offline"), "").unwrap();
    read(&app, 8);
    until(&app, "waits", |a| waiting(a) == 1);
    std::thread::sleep(Duration::from_millis(100));
    let app = app.restart_after(|dir| std::fs::remove_file(dir.join("test-sites/offline")).unwrap());
    until(&app, "told later", |a| there(a, "102") == Some(8) && waiting(a) == 0);
    assert_eq!(list(&app)["102"]["score"], 80);

    // By hand, also backwards.
    app.ok("track_set", one(json!({ "read": 5, "score": 60, "status": "on_hold" })));
    until(&app, "set by hand", |a| there(a, "102") == Some(5));
    assert_eq!((&list(&app)["102"]["status"], &list(&app)["102"]["score"]), (&json!("PAUSED"), &json!(60)));
    app.ok("track_set", one(json!({ "status": "completed" })));
    until(&app, "completed", |a| there(a, "102") == Some(500));
    assert_eq!(app.error("track_set", one(json!({ "status": "lost" }))), "bad_request");

    // Another entry that is ahead: it stays as it is, and is asked again on request.
    put(&app.dir.join("test-sites/list.json"), &json!({ "103": { "id": 1103, "status": "CURRENT", "progress": 90, "score": 0 } }));
    let t = app.ok("track", one(json!({ "id": 103 })))["tracks"].clone();
    assert_eq!((t.as_array().unwrap().len(), &t[0]["read"], &t[0]["waiting"]), (1, &json!(90.0), &json!(false)));
    put(&app.dir.join("test-sites/list.json"), &json!({ "103": { "id": 1103, "status": "DROPPED", "progress": 91, "score": 0 } }));
    let t = app.ok("tracks", json!({ "manga": manga, "refresh": true }))["tracks"][0].clone();
    assert_eq!((&t["read"], &t["status"]), (&json!(91.0), &json!("dropped")));

    // Asked too often: it waits.
    put(&app.dir.join("test-sites/list.json"), &json!({ "busy": true }));
    read(&app, 95);
    until(&app, "busy", |a| waiting(a) == 1);
    put(&app.dir.join("test-sites/list.json"), &json!({ "103": { "id": 1103, "status": "CURRENT", "progress": 91, "score": 0 } }));
    let app = app.restart();
    until(&app, "no longer busy", |a| there(a, "103") == Some(95));

    // Out of the list, and out of the account.
    assert_eq!(app.ok("untrack", one(json!({ "there": true })))["tracks"], json!([]));
    assert_eq!(list(&app), json!({}));
    app.ok("track", one(json!({ "id": 101 })));
    until(&app, "linked again", |a| waiting(a) == 0);
    app.ok("track_logout", json!({ "service": "anilist" }));
    read(&app, 100);
    assert_eq!((waiting(&app), &app.ok("trackers", json!({}))["trackers"][0]["user"]), (1, &Value::Null));
    // The service ends a login: that is said, and the next one goes on.
    let app = app.restart_after(|dir| {
        std::fs::write(dir.join("accounts.json"), json!({ "anilist": { "token": "old", "user": "Reader" } }).to_string()).unwrap();
    });
    until(&app, "ended", |a| a.ok("trackers", json!({}))["trackers"][0]["ended"] == true);
    app.ok("track_login", json!({ "service": "anilist", "token": TOKEN }));
    until(&app, "logged in again", |a| there(a, "101") == Some(100));

    let log = std::fs::read_to_string(app.dir.join("log.txt")).unwrap_or_default();
    assert!(!log.contains(TOKEN), "a login is in the log");
}
