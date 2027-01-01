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

/// Sets what a manga is like, in SQL.
fn change(dir: &std::path::Path, sql: &str) {
    let db = asobi_db::connect(&dir.join("library.db").to_string_lossy(), asobi_db::vfs::NAME).unwrap();
    db.execute_batch(sql).unwrap();
}

/// Five manga with their chapters, and the ids of them.
fn five(name: &str) -> (App, Vec<i64>) {
    let app = App::new(name);
    app.ok("add_store", json!({ "url": ADDRESS }));
    assert_eq!(app.install(PILL)["event"], "done");
    let source = app.from_extensions()[0]["id"].clone();
    let list = app.ok("browse", json!({ "source": source, "list": "popular" }))["manga"].clone();
    let ids: Vec<i64> = list.as_array().unwrap().iter().take(5).map(|m| m["id"].as_i64().unwrap()).collect();
    for id in &ids {
        app.ok("favorite", json!({ "manga": id, "on": true }));
    }
    app.ok("update_library", json!({}));
    assert_eq!(updated(&app)["done"], 5);
    (app, ids)
}

#[test]
fn settings_say_which_manga_are_skipped() {
    let (app, ids) = five("skipped");
    let (finished, unread, read, weekly, overdue) = (ids[0], ids[1], ids[2], ids[3], ids[4]);
    let day = 24 * 3600 * 1000;
    let now = asobi_db::now_ms();
    // All are read but one; one came every week, last today, another last eight days ago. Nobody can tell about the others.
    // Each time anew, because the site says something else.
    let set_up = |dir: &std::path::Path| {
        change(dir, &format!(
            "UPDATE manga SET remote_status = 1;
             UPDATE manga SET remote_status = 2 WHERE id = {finished};
             UPDATE chapter SET user_read = manga_id <> {unread}, remote_date_upload = 0;
             UPDATE chapter SET remote_date_upload = {now} - {day} * 7 * remote_order WHERE manga_id = {weekly};
             UPDATE chapter SET remote_date_upload = {now} - {day} * (8 + 7 * remote_order) WHERE manga_id = {overdue};
             UPDATE manga SET state_unread = (SELECT count(*) FROM chapter c WHERE c.manga_id = manga.id AND NOT c.user_read);"
        ));
    };
    let mut kept = Some(app);
    let mut skipped = |on: &[&str]| {
        let app = kept.take().unwrap().restart_after(set_up);
        let mut values = json!({ "update_finished": true, "update_skip_unread": false, "update_skip_unstarted": false, "update_skip_early": false });
        for name in on {
            values[name] = (*name != "update_finished").into();
        }
        app.ok("set", json!({ "values": values }));
        let started = app.ok("update_library", json!({}));
        let end = updated(&app);
        assert_eq!((&end["skipped"], &end["total"]), (&started["skipped"], &started["total"]), "{end}");
        assert_eq!(started["total"].as_u64().unwrap() + started["skipped"].as_u64().unwrap(), 5);
        kept = Some(app);
        started["skipped"].as_u64().unwrap()
    };
    assert_eq!(skipped(&[]), 0);
    assert_eq!(skipped(&["update_finished"]), 1);
    assert_eq!(skipped(&["update_skip_unread"]), 1);
    assert_eq!(skipped(&["update_skip_unstarted"]), 1, "the unread one");
    assert_eq!(skipped(&["update_skip_early"]), 1, "not the one whose day has passed, nor those without a guess");
    let all = ["update_finished", "update_skip_unread", "update_skip_unstarted", "update_skip_early"];
    assert_eq!(skipped(&all), 3);
    let app = kept.unwrap().restart_after(set_up);
    // One that was begun and isn't finished is started.
    let chapter = app.ok("manga", json!({ "id": unread }))["next"]["id"].clone();
    app.ok("progress", json!({ "chapter": chapter, "page": 1, "finished": false, "seconds": 1 }));
    app.ok("set", json!({ "values": { "update_finished": true, "update_skip_unread": false, "update_skip_early": false } }));
    assert_eq!(app.ok("update_library", json!({}))["skipped"], 0);
    updated(&app);

    // In one category too, and "Refresh" on a manga's page never skips.
    let c = app.ok("add_category", json!({ "name": "C" }))["category"].clone();
    app.ok("categorize", json!({ "manga": [weekly, read], "add": [c] }));
    let app = app.restart_after(set_up);
    app.ok("set", json!({ "values": { "update_skip_unstarted": false, "update_skip_early": true } }));
    let one = app.ok("update_library", json!({ "category": c }));
    assert_eq!((&one["total"], &one["skipped"]), (&json!(1), &json!(1)));
    updated(&app);
    app.asked();
    app.ok("manga", json!({ "id": weekly, "refresh": true }));
    assert!(!app.asked().is_empty());

    // Without chapters there is nothing to go by.
    let app = app.restart_after(|dir| change(dir, "DELETE FROM chapter; UPDATE manga SET state_chapters = 0, state_unread = 0, remote_status = 2"));
    app.ok("set", json!({ "values": { "update_finished": false, "update_skip_unread": true, "update_skip_unstarted": true } }));
    assert_eq!(app.ok("update_library", json!({}))["total"], 5);
}

const HOUR: i64 = 3600 * 1000;

fn last_check(dir: &std::path::Path) -> i64 {
    let all: Value = serde_json::from_slice(&std::fs::read(dir.join("settings.json")).unwrap()).unwrap();
    all["updates"]["at"].as_i64().unwrap_or_default()
}

/// Waits for one that is newer than `before`.
fn next_check(app: &App, before: i64) {
    let started = Instant::now();
    while last_check(&app.dir) <= before {
        assert!(started.elapsed() < Duration::from_secs(30), "none came");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_app_checks_by_itself_when_the_last_time_is_long_ago() {
    let (app, _) = five("by-itself");
    let first = last_check(&app.dir);
    assert!(first > 0, "one that the user started counts");
    let pretend = |app: App, at: i64, offline: bool| {
        app.restart_after(|dir| {
            let mut all: Value = serde_json::from_slice(&std::fs::read(dir.join("settings.json")).unwrap()).unwrap();
            all["updates"]["at"] = at.into();
            std::fs::write(dir.join("settings.json"), all.to_string()).unwrap();
            std::fs::write(dir.join("test-sites/update-look"), "20").unwrap();
            std::fs::write(dir.join("test-sites/asked"), "").unwrap();
            let _ = std::fs::remove_file(dir.join("test-sites/offline"));
            if offline {
                std::fs::write(dir.join("test-sites/offline"), "").unwrap();
            }
        })
    };
    let a_while = || std::thread::sleep(Duration::from_millis(400));

    // Never, unless it was chosen.
    let app = pretend(app, 1, false);
    a_while();
    assert_eq!((last_check(&app.dir), app.asked().len()), (1, 0));
    // While the app is open, without a restart. Then not again.
    app.ok("set", json!({ "values": { "update_hours": 12 } }));
    next_check(&app, 1);
    assert_eq!(updated(&app)["by_itself"], true);
    assert!(!app.asked().is_empty());
    a_while();
    assert!(app.asked().is_empty());

    // Not yet due, and a clock that was set back.
    let now = asobi_db::now_ms();
    let app = pretend(app, now - 11 * HOUR, false);
    a_while();
    assert_eq!(last_check(&app.dir), now - 11 * HOUR);
    let app = pretend(app, now + 1000 * HOUR, false);
    let started = Instant::now();
    while last_check(&app.dir) > now + HOUR {
        assert!(started.elapsed() < Duration::from_secs(30));
        std::thread::sleep(Duration::from_millis(5));
    }

    // Without a network it waits, and says nothing.
    let app = pretend(app, 1, true);
    a_while();
    assert!(app.ok("update", json!({}))["stuck"].is_null());
    assert_eq!(last_check(&app.dir), 1);
    std::fs::remove_file(app.dir.join("test-sites/offline")).unwrap();
    next_check(&app, 1);

    // One that the user stops, of one category, or that nobody answered doesn't count, and isn't started again at once.
    let app = pretend(app, 1, false);
    app.slow(200);
    let started = Instant::now();
    while app.ok("update", json!({}))["running"] == false {
        assert!(started.elapsed() < Duration::from_secs(30));
    }
    assert_eq!(app.ok("update_library", json!({}))["already"], true, "only one at a time");
    app.ok("stop_update", json!({}));
    a_while();
    assert_eq!((&app.ok("update", json!({}))["running"], last_check(&app.dir)), (&json!(false), 1));
    app.slow(0);
    app.ok("update_library", json!({ "category": 0 }));
    updated(&app);
    assert_eq!(last_check(&app.dir), 1);
    std::fs::write(app.dir.join("test-sites/answers.json"), json!([["mangapill", "error:timeout: too slow"]]).to_string()).unwrap();
    app.ok("update_library", json!({}));
    assert_eq!(updated(&app)["failed"], 5);
    assert_eq!(last_check(&app.dir), 1);
}
