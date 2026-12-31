//! Backups that the app makes by itself, and which older ones it deletes.

mod app;
use app::*;
use asobi_core::backup::*;
use serde_json::{json, Value};
use std::path::Path;
use std::time::{Duration, Instant};

const HOUR: i64 = 60 * 60 * 1000;

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
}

fn backup(manga: usize, chapters: usize) -> Vec<u8> {
    let mut to = Writer::new(Vec::new());
    for n in 0..manga {
        let chapters = (0..chapters).map(|c| Chapter { url: format!("/c/{c}"), name: format!("{c}"), ..Default::default() }).collect();
        let m = Manga { source: 7, url: format!("/{n}"), title: format!("Title {n}"), favorite_at: Some(5), chapters, ..Default::default() };
        to.manga(&m).unwrap();
    }
    to.finish(&Others::default()).unwrap()
}

fn files(dir: &Path) -> Vec<String> {
    let mut all: Vec<String> =
        std::fs::read_dir(dir.join("backups")).map_or(Vec::new(), |d| d.map(|f| f.unwrap().file_name().into_string().unwrap()).collect());
    all.sort();
    all
}

fn stored(dir: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(dir.join("settings.json")).unwrap_or_default()).unwrap_or_default()
}

fn change(dir: &Path, how: impl FnOnce(&mut Value)) {
    let mut all = stored(dir);
    how(&mut all);
    std::fs::write(dir.join("settings.json"), all.to_string()).unwrap();
}

/// An app that has a library and looks every few milliseconds, but makes none yet.
fn with_library(name: &str, manga: usize, chapters: usize) -> App {
    let app = App::new(name);
    app.ok("set", json!({ "values": { "backup_hours": 0 } }));
    std::fs::create_dir_all(app.dir.join("backups")).unwrap();
    std::fs::write(app.dir.join("backups/mine.tachibk"), backup(manga, chapters)).unwrap();
    let id = app.core.request(&json!({ "request": "restore", "file": "mine.tachibk" }).to_string());
    while app.wait(id)["event"] == "progress" {}
    app.restart_after(|dir| std::fs::write(dir.join("test-sites/backup-look"), "20").unwrap())
}

/// Waits until one is made that is newer than `before`.
fn next(app: &App, before: i64) -> i64 {
    let started = Instant::now();
    loop {
        let at = app.ok("automatic_backups", json!({}))["at"].as_i64().unwrap();
        if at > before {
            return at;
        }
        assert!(started.elapsed() < Duration::from_secs(30), "none was made");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Long enough for several looks.
fn a_while() {
    std::thread::sleep(Duration::from_millis(400));
}

#[test]
fn the_last_four_are_kept_and_nobody_elses_are_touched() {
    let mut app = with_library("auto-four", 3, 2);
    // Brought from another console: it is named like ours, and older than all.
    let brought = "asobiyomi_auto_2020-01-01_00-00.tachibk";
    std::fs::write(app.dir.join("backups").join(brought), "x").unwrap();
    a_while();
    assert_eq!(files(&app.dir), [brought, "mine.tachibk"], "none while it is off");
    app.ok("set", json!({ "values": { "backup_hours": 12 } }));
    next(&app, 0);
    let first = stored(&app.dir)["backups"]["made"][0].as_str().unwrap().to_string();
    let bytes = std::fs::read(app.dir.join("backups").join(&first)).unwrap();
    assert_eq!(summary(bytes.as_slice()).unwrap().0, 3);

    // Not yet time for another, also after a restart.
    a_while();
    app = app.restart_after(|dir| change(dir, |s| s["backups"]["at"] = (now() - 11 * HOUR).into()));
    a_while();
    assert_eq!(files(&app.dir).len(), 3);

    for n in 2..=5 {
        // Not further: the first name is free again in the same minute. The third time by a clock that was set back.
        let at = if n == 3 { now() + 900 * HOUR } else { now() - 13 * HOUR };
        app = app.restart_after(|dir| change(dir, |s| s["backups"]["at"] = at.into()));
        let started = Instant::now();
        while stored(&app.dir)["backups"]["at"] == at {
            assert!(started.elapsed() < Duration::from_secs(30), "none was made");
            std::thread::sleep(Duration::from_millis(5));
        }
        app.ok("settings", json!({}));
        assert_eq!(files(&app.dir).len(), 2 + n.min(4), "{:?}", files(&app.dir));
        assert_eq!(app.dir.join("backups").join(&first).exists(), n < 5);
    }
    let all = files(&app.dir);
    assert!(all.contains(&brought.to_string()) && all.contains(&"mine.tachibk".to_string()));

    // A reset of the settings doesn't forget which are ours. One that the user deleted is no trouble.
    app.ok("reset_settings", json!({}));
    let made = stored(&app.dir)["backups"]["made"].as_array().unwrap().clone();
    assert_eq!(made.len(), 4);
    assert_eq!(app.ok("settings", json!({}))["settings"], json!({}));
}

#[test]
fn an_empty_library_is_left_alone() {
    let app = App::new("auto-empty").restart_after(|dir| std::fs::write(dir.join("test-sites/backup-look"), "20").unwrap());
    a_while();
    assert!(!app.dir.join("backups").exists());
    assert_eq!(app.ok("automatic_backups", json!({}))["at"], 0);
}

#[test]
fn after_a_damaged_library_the_older_ones_stay() {
    let app = with_library("auto-damaged", 2, 1);
    app.ok("set", json!({ "values": { "backup_hours": 12 } }));
    next(&app, 0);
    let app = app.restart_after(|dir| {
        std::fs::write(dir.join("library.db"), vec![7; 9000]).unwrap();
        let _ = std::fs::remove_file(dir.join("library.db-wal"));
    });
    assert_eq!(app.ok("ping", json!({}))["library"], "put_aside");
    assert_eq!(stored(&app.dir)["backups"]["made"], json!([]));
    assert_eq!(files(&app.dir).len(), 2);
}

#[test]
fn a_failure_is_told_and_tried_again() {
    let app = with_library("auto-fails", 2, 1);
    // A file where the folder should be.
    std::fs::remove_dir_all(app.dir.join("backups")).unwrap();
    std::fs::write(app.dir.join("backups"), "").unwrap();
    app.ok("set", json!({ "values": { "backup_hours": 12 } }));
    a_while();
    let facts = app.ok("automatic_backups", json!({}));
    assert_eq!((&facts["at"], &facts["error"]), (&json!(0), &json!("storage")));
    std::fs::remove_file(app.dir.join("backups")).unwrap();
    next(&app, 0);
    assert_eq!(app.ok("automatic_backups", json!({}))["error"], Value::Null);
}

#[test]
fn closing_in_the_middle_leaves_nothing_unfinished() {
    let app = with_library("auto-closed", 1500, 100);
    app.ok("set", json!({ "values": { "backup_hours": 12 } }));
    let started = Instant::now();
    while !app.dir.join("backups/asobiyomi.new").exists() {
        assert!(started.elapsed() < Duration::from_secs(30), "none was begun");
        std::thread::sleep(Duration::from_millis(1));
    }
    // The core answers meanwhile, and the user can't begin another.
    assert_eq!(app.error("make_backup", json!({})), "busy");
    let started = Instant::now();
    let app = app.restart_after(|dir| {
        assert_eq!(files(dir), ["mine.tachibk"]);
        assert_eq!(stored(dir)["backups"], Value::Null);
    });
    assert!(started.elapsed() < Duration::from_secs(5), "closing took {:?}", started.elapsed());
    next(&app, 0);
}
