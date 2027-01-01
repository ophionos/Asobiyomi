//! Chapters on the card: fetching, reading without the site, and removing them.

mod app;
use app::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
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
    app.ok("move_downloads", json!({ "chapters": [ids[3]], "to": "first" }));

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
fn the_queue_is_sorted_and_what_was_fetched_stays() {
    let (app, chapter) = opened("sorted", PILL);
    let manga = manga_of(&app, &chapter);
    app.ok("clear_cache", json!({}));
    app.slow(100);
    app.ok("download", json!({ "manga": manga, "next": 3 }));
    let d = until(&app, "half", |d| d["now"]["done"].as_u64().is_some_and(|n| n > 15));
    let ids = |d: &Value| d["queue"].as_array().unwrap().iter().map(|q| q["chapter"].clone()).collect::<Vec<_>>();
    let before = ids(&d);
    app.asked();
    app.ok("sort_downloads", json!({ "by": "number", "down": true }));
    let turned: Vec<Value> = before.iter().rev().cloned().collect();
    let d = until(&app, "the other one", |d| d["now"]["chapter"] == turned[0]);
    assert_eq!(ids(&d), turned);
    let app = app.restart();
    assert_eq!(ids(&app.ok("downloads", json!({}))), turned, "the same after a restart");
    app.ok("move_downloads", json!({ "chapters": [turned[0]], "to": "last" }));
    app.ok("move_downloads", json!({ "chapters": [before[0]], "to": "first" }));
    let d = until(&app, "back at the first", |d| d["now"]["chapter"] == before[0] && d["now"]["done"].as_u64() > Some(0));
    assert!(d["now"]["done"].as_u64().unwrap() > 15, "{d}");
    assert_eq!(ids(&d), [before[0].clone(), before[1].clone(), before[2].clone()]);
    app.slow(0);
    assert_eq!(until(&app, "done", idle)["there"][0]["chapters"], 3);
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

/// The first chapters of a manga in the library, all on the card.
fn with_downloads(name: &str, count: usize) -> (App, Value, Vec<Value>) {
    let (app, chapter) = opened(name, PILL);
    let manga = manga_of(&app, &chapter);
    app.ok("favorite", json!({ "manga": manga, "on": true }));
    app.ok("download", json!({ "manga": manga, "next": count }));
    until(&app, "done", idle);
    let mut all = vec![chapter];
    while all.len() < count {
        all.push(app.ok("pages", json!({ "chapter": all[all.len() - 1] }))["next"]["id"].clone());
    }
    (app, manga, all)
}

/// Which of these are on the card, by their place.
fn there(app: &App, manga: &Value, chapters: &[Value]) -> Vec<usize> {
    let states = app.ok("download_states", json!({ "manga": manga }))["states"].clone();
    (0..chapters.len()).filter(|i| states[chapters[*i].to_string()] == "there").collect()
}

#[test]
fn the_last_few_that_were_read_stay() {
    let (app, manga, all) = with_downloads("keep-read", 7);
    app.ok("set", json!({ "values": { "downloads_remove_read": true, "downloads_keep_read": 3 } }));
    app.ok("bookmark", json!({ "chapters": [all[1]], "on": true }));
    let read = |which: &[usize]| {
        for &i in which {
            app.ok("progress", json!({ "chapter": all[i], "page": 1, "finished": false, "seconds": 1 }));
            app.ok("progress", json!({ "chapter": all[i], "page": 39, "finished": true, "seconds": 1 }));
        }
        app.ok("reading_ended", json!({}));
        there(&app, &manga, &all)
    };
    assert_eq!(read(&[0, 1, 2]), [0, 1, 2, 3, 4, 5, 6], "only three were read");
    assert_eq!(read(&[3]), [1, 2, 3, 4, 5, 6]);
    assert_eq!(read(&[4]), [1, 2, 3, 4, 5, 6], "the one with a bookmark stays");
    assert_eq!(read(&[3, 2]), [1, 2, 3, 4, 5, 6], "reading back takes nothing that lies ahead");
    // Whoever leafs back to the one that was to go still needs it.
    assert_eq!(read(&[5, 2]), [1, 2, 3, 4, 5, 6]);
    assert_eq!(read(&[5]), [1, 3, 4, 5, 6]);
    // One that wasn't read never goes.
    app.ok("read", json!({ "chapters": [all[3]], "on": false }));
    assert_eq!(read(&[6]), [1, 3, 4, 5, 6]);
}

#[test]
fn downloads_in_protected_categories_stay() {
    let (app, manga, all) = with_downloads("protected", 4);
    let add = |name: &str| app.ok("add_category", json!({ "name": name }))["category"].clone();
    let (protected, other) = (add("Protected"), add("Other"));
    app.ok("set", json!({ "values": { "downloads_remove_read": true, "downloads_remove_marked": true, "downloads_remove_not": [protected] } }));
    let finish = |chapter: &Value| {
        app.ok("progress", json!({ "chapter": chapter, "page": 39, "finished": true, "seconds": 1 }));
        app.ok("reading_ended", json!({}));
    };
    app.ok("categorize", json!({ "manga": [manga], "add": [protected, other] }));
    finish(&all[0]);
    app.ok("read", json!({ "chapters": [all[1]], "on": true }));
    assert_eq!(there(&app, &manga, &all), [0, 1, 2, 3], "one protected category is enough");
    app.ok("categorize", json!({ "manga": [manga], "remove": [protected] }));
    finish(&all[0]);
    app.ok("read", json!({ "chapters": [all[1]], "on": true }));
    assert_eq!(there(&app, &manga, &all), [2, 3]);
    // "Default": those in none.
    app.ok("set", json!({ "values": { "downloads_remove_not": [0] } }));
    app.ok("categorize", json!({ "manga": [manga], "remove": [other] }));
    app.ok("read", json!({ "chapters": [all[2]], "on": true }));
    assert_eq!(there(&app, &manga, &all), [2, 3]);
    // By hand they still go.
    assert_eq!(app.ok("remove_downloads", json!({ "manga": manga, "read": true }))["count"], 1);
}

#[test]
fn only_what_is_downloaded() {
    let (app, manga, all) = with_downloads("downloaded-only", 4);
    app.ok("remove_downloads", json!({ "chapters": [all[1]] }));
    let shown = |flags: i64| {
        let m = app.ok("flags", json!({ "manga": manga, "chapters": flags }));
        (m["chapters"].as_array().unwrap().len(), m["next"]["id"].clone(), m["total"].as_i64().unwrap() > 4)
    };
    let beside = |i: usize| {
        let p = app.ok("pages", json!({ "chapter": all[i] }));
        (p["previous"]["id"].clone(), p["next"]["id"].clone())
    };
    assert_eq!(beside(0).1, all[1]);
    app.ok("set", json!({ "values": { "downloaded_only": true } }));
    assert_eq!(shown(0), (3, all[0].clone(), true));
    assert_eq!(shown(0x10), (3, all[0].clone(), true), "also where only the others were shown");
    shown(0);
    // The reader passes over what isn't there, also if it doesn't keep to the filters.
    for skip in [true, false] {
        app.ok("set", json!({ "values": { "skip_hidden": skip } }));
        assert_eq!((beside(0).1, beside(2).0, beside(3).1), (all[2].clone(), all[0].clone(), Value::Null));
    }
    // One that isn't there can still be opened, and the next one comes after it.
    assert_eq!(beside(1), (all[0].clone(), all[2].clone()));
    app.ok("read", json!({ "chapters": [all[0]], "on": true }));
    assert_eq!(shown(0).1, all[2]);
    app.ok("set", json!({ "values": { "downloaded_only": false } }));
    let (count, next, _) = shown(0);
    assert!(count > 4 && next == all[1]);
}

/// Updates the library, as if the newest had not been there the last time.
fn updated(app: App) -> (App, Value) {
    let app = app.restart_after(|dir| {
        let db = asobi_db::connect(&dir.join("library.db").to_string_lossy(), asobi_db::vfs::NAME).unwrap();
        db.execute("DELETE FROM chapter WHERE remote_order < 2", []).unwrap();
    });
    app.ok("update_library", json!({}));
    let started = Instant::now();
    while app.ok("update", json!({}))["running"] == true {
        assert!(started.elapsed() < Duration::from_secs(60));
        std::thread::sleep(Duration::from_millis(20));
    }
    let new = app.ok("update", json!({}))["new"].clone();
    (app, new)
}

/// The same, and it finds two chapters.
fn update(app: App) -> App {
    let (app, new) = updated(app);
    assert_eq!(new, 2);
    app
}

#[test]
fn what_an_update_finds_is_downloaded_only_of_some_categories() {
    let (mut app, chapter) = opened("found-in-categories", PILL);
    let manga = manga_of(&app, &chapter);
    app.ok("favorite", json!({ "manga": manga, "on": true }));
    let add = |name: &str| app.ok("add_category", json!({ "name": name }))["category"].clone();
    let (wanted, unwanted) = (add("Wanted"), add("Unwanted"));
    app.ok("set", json!({ "values": { "downloads_new": true, "downloads_paused": true, "downloads_new_only": [wanted], "downloads_new_not": [unwanted] } }));
    let both = [wanted.clone(), unwanted.clone()];
    for (inside, waiting) in [(vec![], 0), (vec![&wanted], 2), (vec![&unwanted], 0), (vec![&wanted, &unwanted], 0)] {
        app.ok("categorize", json!({ "manga": [manga], "remove": both }));
        app.ok("categorize", json!({ "manga": [manga], "add": inside }));
        app = update(app);
        assert_eq!(app.ok("downloads", json!({}))["now"]["waiting"], waiting, "in {inside:?}");
        app.ok("cancel_downloads", json!({}));
    }
    // "Default": those in none.
    app.ok("set", json!({ "values": { "downloads_new_only": [0], "downloads_new_not": [] } }));
    app.ok("categorize", json!({ "manga": [manga], "remove": both }));
    let app = update(app);
    assert_eq!(app.ok("downloads", json!({}))["now"]["waiting"], 2);
}

#[test]
fn what_a_hidden_group_made_is_neither_new_nor_downloaded() {
    let (app, chapter) = opened("found-hidden", DEX);
    let manga = manga_of(&app, &chapter);
    app.ok("favorite", json!({ "manga": manga, "on": true }));
    app.ok("set", json!({ "values": { "downloads_new": true, "downloads_paused": true } }));
    let groups = app.ok("manga", json!({ "id": manga }))["groups"].clone();
    let names: Vec<Value> = groups.as_array().unwrap().iter().map(|g| g["name"].clone()).collect();
    let hidden = app.ok("hide_groups", json!({ "manga": manga, "groups": names }))["hidden"].as_i64().unwrap();
    assert!(hidden > 2);
    let (app, new) = updated(app);
    assert_eq!((&new, &app.ok("downloads", json!({}))["now"]["waiting"]), (&json!(0), &json!(0)));
    assert_eq!(app.ok("new_chapters", json!({}))["new_chapters"], json!([]));
    assert_eq!(app.ok("manga", json!({ "id": manga }))["hidden"], hidden, "they came all the same");
    // Shown again, the next ones count, though no chapter was shown before.
    app.ok("hide_groups", json!({ "manga": manga, "groups": [] }));
    assert_eq!(app.ok("new_chapters", json!({}))["new_chapters"].as_array().unwrap().len(), 2);
    assert_eq!(app.ok("downloads", json!({}))["now"]["waiting"], 0);
    update(app);
}

#[test]
fn what_an_update_finds_is_downloaded_if_wanted() {
    let (app, chapter) = opened("found", PILL);
    let manga = manga_of(&app, &chapter);
    app.ok("favorite", json!({ "manga": manga, "on": true }));
    app.ok("download", json!({ "manga": manga, "next": 1 }));
    let one = until(&app, "done", idle)["bytes"].as_u64().unwrap();
    let app = update(app);
    assert!(idle(&app.ok("downloads", json!({}))), "not unless the user wants it");

    // Room for one and a half: nothing that is there goes, and the rest waits.
    let most = (one * 3 / 2) >> 20;
    assert!(most << 20 >= one, "{one}");
    app.ok("set", json!({ "values": { "downloads_new": true, "downloads_megabytes": most } }));
    let app = update(app);
    let d = until(&app, "full", |d| d["now"]["stuck"]["error"] == "downloads_full");
    assert_eq!((&d["there"][0]["chapters"], &d["now"]["waiting"]), (&json!(1), &json!(2)), "{d}");
    let found: Vec<Value> = app.ok("new_chapters", json!({}))["new_chapters"].as_array().unwrap().iter().map(|c| c["chapter"].clone()).collect();
    assert_eq!([&d["queue"][1]["chapter"], &d["queue"][0]["chapter"]], [&found[0], &found[1]], "the older one first");
    app.ok("set", json!({ "values": { "downloads_megabytes": 5000 } }));
    assert_eq!(until(&app, "done", idle)["there"][0]["chapters"], 3);

    // Marked as read by hand: only if the user wants it, and none with a bookmark.
    app.ok("read", json!({ "chapters": [chapter], "on": true }));
    assert_eq!(app.ok("downloads", json!({}))["there"][0]["chapters"], 3);
    app.ok("set", json!({ "values": { "downloads_remove_marked": true } }));
    app.ok("bookmark", json!({ "chapters": [found[0]], "on": true }));
    app.ok("read", json!({ "chapters": found, "on": false }));
    assert_eq!(app.ok("downloads", json!({}))["there"][0]["chapters"], 3);
    app.ok("read", json!({ "chapters": found, "on": true }));
    assert_eq!(app.ok("downloads", json!({}))["there"][0]["chapters"], 2);
    // Also when the whole manga is marked. Only the one with a bookmark is left.
    app.ok("read", json!({ "manga": [manga], "on": true }));
    assert_eq!(app.ok("downloads", json!({}))["there"][0]["chapters"], 1);

    // The manga leaves the library: its downloads stay, or go with what waits.
    app.ok("set", json!({ "values": { "downloads_paused": true } }));
    app.ok("read", json!({ "chapters": found, "on": false }));
    app.ok("download", json!({ "chapters": found }));
    assert_eq!(app.ok("manga", json!({ "id": manga }))["downloads"], 2);
    app.ok("favorite", json!({ "manga": manga, "on": false }));
    let d = app.ok("downloads", json!({}));
    assert_eq!((&d["there"][0]["chapters"], &d["now"]["waiting"]), (&json!(1), &json!(1)));
    app.ok("favorite", json!({ "manga": manga, "on": false, "downloads": true }));
    let d = app.ok("downloads", json!({}));
    assert_eq!((&d["there"], &d["queue"]), (&json!([]), &json!([])));
    let app = app.restart();
    assert!(files(&app).is_empty(), "{:?}", files(&app));
}

/// The app starts with a new library, as after the old one was lost. What is on the card stays.
fn without_library(app: App, change: impl FnOnce(&Path)) -> App {
    app.restart_after(|dir| {
        for f in std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()) {
            if f.file_name().unwrap().to_str().unwrap().starts_with("library.db") {
                std::fs::remove_file(f).unwrap();
            }
        }
        std::fs::write(dir.join("test-sites/asked"), "").unwrap();
        change(dir);
    })
}

/// The last event, after those that tell how far it is.
fn finished(app: &App, request: Value) -> Value {
    let id = app.core.request(&request.to_string());
    loop {
        let e = app.wait(id);
        if e["event"] != "progress" {
            assert_eq!(e["event"], "done", "{e}");
            return e;
        }
    }
}

/// Downloads two chapters with the same name, and makes a backup. Gives the last page of both and the backup's name.
fn two_of_one_name(name: &str) -> (App, [Vec<u8>; 2], Value) {
    let (app, chapter) = opened(name, PILL);
    let manga = manga_of(&app, &chapter);
    app.ok("favorite", json!({ "manga": manga, "on": true }));
    let app = app.restart_after(|dir| {
        let db = asobi_db::connect(&dir.join("library.db").to_string_lossy(), asobi_db::vfs::NAME).unwrap();
        db.execute("UPDATE chapter SET remote_name = 'The same', remote_scanlators = ''", []).unwrap();
    });
    app.ok("download", json!({ "manga": manga, "next": 2 }));
    until(&app, "done", idle);
    let next = app.ok("pages", json!({ "chapter": chapter }))["next"]["id"].clone();
    let pages = [&chapter, &next].map(|c| {
        app.ok("pages", json!({ "chapter": c }));
        app.image(json!({ "kind": "page", "chapter": c, "index": 11 }))
    });
    let backup = finished(&app, json!({ "request": "make_backup" }))["file"].clone();
    (app, pages, backup)
}

#[test]
fn downloads_are_found_again_after_a_restore() {
    let (app, pages, backup) = two_of_one_name("found-again");
    let bytes = app.ok("downloads", json!({}))["bytes"].clone();
    // Nothing but the files: no extension, no kept pages, no network. The folder has another name, as if the manga's title had changed.
    let app = without_library(app, |dir| {
        std::fs::write(dir.join("test-sites/offline"), "").unwrap();
        std::fs::remove_dir_all(dir.join("cache")).unwrap();
        let source = std::fs::read_dir(dir.join("downloads")).unwrap().map(|f| f.unwrap().path()).find(|f| !f.ends_with("parts")).unwrap();
        let manga = std::fs::read_dir(&source).unwrap().next().unwrap().unwrap().path();
        let old = source.join("An old title");
        std::fs::rename(manga, &old).unwrap();
        // What isn't a whole chapter of ours: cut off, unfinished, and from elsewhere.
        let one = std::fs::read(std::fs::read_dir(&old).unwrap().next().unwrap().unwrap().path()).unwrap();
        std::fs::write(old.join("damaged.cbz"), &one[..one.len() / 2]).unwrap();
        std::fs::write(old.join("unfinished.new"), &one).unwrap();
        std::fs::write(old.join("empty.cbz"), "").unwrap();
        std::fs::create_dir_all(dir.join("downloads/parts/7")).unwrap();
        std::fs::write(source.join("note.txt"), "mine").unwrap();
    });
    let d = until(&app, "looked through", |d| d["unknown"]["chapters"] == 2);
    assert_eq!((&d["there"], &d["unknown"]["bytes"], &d["bytes"]), (&json!([]), &bytes, &bytes), "they take space all the same");
    finished(&app, json!({ "request": "restore", "file": backup }));
    let d = until(&app, "linked", |d| d["unknown"]["chapters"] == 0);
    assert_eq!((&d["there"][0]["chapters"], &d["bytes"]), (&json!(2), &bytes));

    let library = app.ok("library", json!({ "downloaded": true }));
    let manga = app.ok("manga", json!({ "id": library["library"][0]["id"] }));
    let first = manga["next"]["id"].clone();
    let next = app.ok("pages", json!({ "chapter": first }))["next"]["id"].clone();
    for (chapter, page) in [first, next].iter().zip(&pages) {
        assert_eq!(app.ok("pages", json!({ "chapter": chapter }))["count"], 40);
        assert!(app.image(json!({ "kind": "page", "chapter": chapter, "index": 11 })) == *page, "each has its own file");
    }
    assert_eq!(app.asked(), Vec::<String>::new());
    assert_eq!(files(&app).len(), 6, "nothing was deleted: {:?}", files(&app));
    // It is written down, and not found a second time.
    let app = app.restart();
    std::thread::sleep(Duration::from_millis(300));
    let d = app.ok("downloads", json!({}));
    assert_eq!((&d["there"][0]["chapters"], &d["unknown"]["chapters"], &d["bytes"]), (&json!(2), &json!(0), &bytes));
}

#[test]
fn downloads_are_found_again_when_their_manga_is_opened() {
    let (app, _, _) = two_of_one_name("found-later");
    let app = without_library(app, |_| ());
    let d = until(&app, "looked through", |d| d["unknown"]["chapters"] == 2);
    app.ok("add_store", json!({ "url": ADDRESS }));
    assert_eq!(app.install(PILL)["event"], "done");
    let source = app.from_extensions()[0]["id"].clone();
    let all = app.ok("browse", json!({ "source": source, "list": "popular" }))["manga"].clone();
    assert_eq!(app.ok("downloads", json!({}))["unknown"]["chapters"], 2, "a title alone is not enough");

    // They count: with no room left, nothing more is fetched.
    let most = d["bytes"].as_u64().unwrap() >> 20;
    app.ok("set", json!({ "values": { "downloads_megabytes": most } }));
    let manga = app.ok("manga", json!({ "id": all[0]["id"], "refresh": true }));
    let d = app.ok("downloads", json!({}));
    assert_eq!((&d["there"][0]["chapters"], &d["unknown"]["chapters"]), (&json!(2), &json!(0)), "{d}");
    assert_eq!(app.ok("pages", json!({ "chapter": manga["next"]["id"] }))["next"]["download"], "there");

    // The same again, and now they are to go. What else is in the folder stays.
    let app = without_library(app, |dir| std::fs::write(dir.join("downloads/mine.cbz"), "mine").unwrap());
    until(&app, "looked through", |d| d["unknown"]["chapters"] == 2);
    assert_eq!(app.ok("remove_downloads", json!({}))["count"], 0, "only if asked by name");
    assert_eq!(app.ok("remove_downloads", json!({ "unknown": true }))["count"], 2);
    assert_eq!(app.ok("downloads", json!({}))["bytes"], 0);
    let app = app.restart();
    assert_eq!(files(&app), [app.dir.join("downloads/mine.cbz")]);
}
