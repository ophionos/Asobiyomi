//! The app takes a newer release of itself, from an invented GitHub.

mod app;
use app::*;
use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;

fn release(dir: &Path, version: &str) {
    let tool = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/make-release.py");
    assert!(Command::new("python3").arg(tool).arg(dir.join("test-sites")).arg(version).status().unwrap().success());
}

fn content(app: &App, name: &str) -> Option<String> {
    std::fs::read(app.dir.join("test-sites").join(name)).ok().map(|c| String::from_utf8_lossy(&c[0x80..0x90]).trim_end_matches('\0').into())
}

#[test]
fn an_update_from_the_question_to_the_next_start() {
    let app = App::new("own-file");
    let looked = app.ok("look_for_app", json!({}));
    assert_eq!((&looked["new"], &looked["ready"]), (&Value::Null, &Value::Null), "there is no release");
    assert_eq!(app.error("fetch_app", json!({})), "no_own_file");

    let app = app.restart_after(|dir| release(dir, "99.1.0"));
    assert_eq!(app.error("fetch_app", json!({})), "not_found", "nobody looked yet");
    let new = app.ok("look_for_app", json!({}))["new"].clone();
    assert_eq!(new["version"], "99.1.0");
    assert!(new["notes"].as_str().unwrap().contains("invented"));

    // Too little space is said before anything is fetched.
    app.asked();
    std::fs::write(app.dir.join("test-sites/asked"), "").unwrap();
    std::fs::write(app.dir.join("test-sites/free"), "1000").unwrap();
    let full = app.ask("fetch_app", json!({}));
    assert_eq!((&full["error"], full["detail"].as_str().unwrap().parse::<u64>().unwrap() > 1000), (&json!("no_space"), true));
    assert_eq!(app.asked(), Vec::<String>::new());
    std::fs::write(app.dir.join("test-sites/free"), "1000000000").unwrap();

    // Cancelled: nothing is left.
    app.slow(1000);
    let id = app.core.request(r#"{"request":"fetch_app"}"#);
    std::thread::sleep(std::time::Duration::from_millis(1300));
    app.core.cancel(id);
    app.slow(200);

    let id = app.core.request(r#"{"request":"fetch_app"}"#);
    let mut parts = Vec::new();
    let ready = loop {
        let Some(e) = app.core.next_event() else { std::thread::sleep(std::time::Duration::from_millis(1)); continue };
        let e: Value = serde_json::from_str(&e).unwrap();
        if e["id"] == id {
            if e["event"] != "part" { break e }
            parts.push(e["done"].as_u64().unwrap());
        }
    };
    assert_eq!((&ready["event"], &ready["version"]), (&json!("ready"), &json!("99.1.0")), "{ready}");
    assert!(parts.len() > 1 && parts.is_sorted(), "{parts:?}");
    assert_eq!(content(&app, "asobiyomi.nro").unwrap(), "this one", "not while it runs");
    assert_eq!(app.ok("look_for_app", json!({}))["ready"], "99.1.0");

    let app = app.restart();
    assert_eq!(content(&app, "asobiyomi.nro").unwrap(), "99.1.0");
    assert_eq!(content(&app, "asobiyomi-before-update.nro").unwrap(), "this one");
    assert_eq!(content(&app, "asobiyomi.nro.new"), None);
}

#[test]
fn a_damaged_release_changes_nothing() {
    let app = App::new("own-file-damaged");
    let app = app.restart_after(|dir| {
        release(dir, "99.1.0");
        let zip = dir.join("test-sites/release/asobiyomi-99.1.0.zip");
        let mut bytes = std::fs::read(&zip).unwrap();
        *bytes.last_mut().unwrap() ^= 1;
        std::fs::write(&zip, bytes).unwrap();
    });
    app.ok("look_for_app", json!({}));
    assert_eq!(app.error("fetch_app", json!({})), "damaged_download");
    let app = app.restart();
    assert_eq!(content(&app, "asobiyomi.nro").unwrap(), "this one");
    assert_eq!(content(&app, "asobiyomi-before-update.nro"), None);
}
