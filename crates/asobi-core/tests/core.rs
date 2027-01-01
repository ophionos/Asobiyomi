use asobi_core::{ffi::*, Core, Platform};
use serde_json::Value;
use std::ffi::{CStr, CString};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// An empty folder of its own for each test.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("asobi-core-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("extensions")).unwrap();
    dir
}

fn next(core: &Core) -> Value {
    let started = Instant::now();
    loop {
        if let Some(e) = core.next_event() {
            return serde_json::from_str(&e).unwrap();
        }
        assert!(started.elapsed() < Duration::from_secs(60), "no event came");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn add_extension(dir: &std::path::Path, name: &str) {
    let file = format!("tachiyomi-{name}.apk");
    let from = format!("{}/../../fixtures/{file}", env!("CARGO_MANIFEST_DIR"));
    std::fs::copy(&from, dir.join("extensions").join(&file))
        .unwrap_or_else(|e| panic!("{from}: {e}. Run tools/fetch-fixtures.sh first"));
}

#[test]
fn ping_and_bad_requests() {
    let core = Core::start(&folder("ping"), Platform::default()).unwrap();
    let id = core.request(r#"{"request":"ping"}"#);
    let e = next(&core);
    assert_eq!((e["id"].as_u64(), e["event"].as_str()), (Some(id), Some("pong")));
    assert_eq!(e["version"], asobi_core::VERSION);
    for (text, code) in [
        ("not json", "bad_request"),
        ("{}", "bad_request"),
        (r#"{"request":"dance"}"#, "unknown_request"),
        (r#"{"request":"diagnostics","test":"?"}"#, "bad_request"),
    ] {
        let id = core.request(text);
        let e = next(&core);
        assert_eq!((e["id"].as_u64(), e["error"].as_str()), (Some(id), Some(code)), "{text}");
    }
    assert!(core.next_event().is_none());
}

#[test]
fn little_memory_is_told() {
    for (total, little) in [(0, false), (260 << 20, true), (3200 << 20, false)] {
        let memory_total: fn() -> usize = match total >> 20 {
            0 => || 0,
            260 => || 260 << 20,
            _ => || 3200 << 20,
        };
        let core = Core::start(&folder("memory"), Platform { memory_total, ..Platform::default() }).unwrap();
        core.request(r#"{"request":"ping"}"#);
        assert_eq!(next(&core)["little_memory"], little, "{total}");
    }
}

#[test]
fn a_long_test_blocks_nothing_and_can_be_cancelled() {
    let dir = folder("cancel");
    add_extension(&dir, "ja.shonenjumpplus-v1.6.3");
    let core = Core::start(&dir, Platform::default()).unwrap();
    let long = core.request(r#"{"request":"diagnostics","test":"endurance"}"#);
    assert_eq!(next(&core)["event"], "line");
    let ping = core.request(r#"{"request":"ping"}"#);
    let second = core.request(r#"{"request":"diagnostics","test":"offline"}"#);
    core.cancel(long);
    let mut ends = std::collections::HashMap::new();
    while ends.len() < 3 {
        let e = next(&core);
        if e["event"] != "line" {
            let how = e["error"].as_str().or(e["event"].as_str()).unwrap().to_string();
            ends.insert(e["id"].as_u64().unwrap(), how);
        }
    }
    assert_eq!([&ends[&long], &ends[&ping], &ends[&second]], ["cancelled", "pong", "busy"]);
}

#[test]
fn closing_stops_a_running_test() {
    let dir = folder("close");
    add_extension(&dir, "ja.shonenjumpplus-v1.6.3");
    let core = Core::start(&dir, Platform::default()).unwrap();
    core.request(r#"{"request":"diagnostics","test":"endurance"}"#);
    assert_eq!(next(&core)["event"], "line");
    let started = Instant::now();
    drop(core);
    assert!(started.elapsed() < Duration::from_secs(5), "closing took {:?}", started.elapsed());
}

#[test]
fn the_offline_test_passes_for_a_real_extension() {
    let dir = folder("offline");
    add_extension(&dir, "en.mangasushi-v1.6.72");
    std::fs::write(dir.join("autorun"), "").unwrap();
    let core = Core::start(&dir, Platform::default()).unwrap();
    let e = next(&core);
    assert_eq!((e["id"].as_u64(), e["event"].as_str(), e["run"].as_str()), (Some(0), Some("autorun"), Some("tests")));
    core.request(r#"{"request":"diagnostics","test":"offline"}"#);
    loop {
        let e = next(&core);
        if e["event"] != "line" {
            assert_eq!((e["event"].as_str(), e["ok"].as_bool()), (Some("done"), Some(true)));
            break;
        }
    }
    assert_eq!(std::fs::read_dir(dir.join("out")).unwrap().count(), 1);
}

#[test]
fn the_live_test_leaves_out_what_the_user_has_not_allowed() {
    let dir = folder("live");
    add_extension(&dir, "en.mangasushi-v1.6.72");
    let core = Core::start(&dir, Platform::default()).unwrap();
    core.request(r#"{"request":"diagnostics","test":"live"}"#);
    let mut lines = Vec::new();
    loop {
        let e = next(&core);
        if e["event"] != "line" {
            assert_eq!((e["event"].as_str(), e["ok"].as_bool()), (Some("done"), Some(false)));
            break;
        }
        lines.push(e["text"].as_str().unwrap().to_string());
    }
    assert!(lines[0].starts_with("not allowed yet: ") && !lines.iter().any(|l| l.starts_with("==")), "{lines:?}");
}

#[test]
fn twenty_starts_through_the_c_interface() {
    let dir = folder("ffi");
    let path = CString::new(dir.to_str().unwrap()).unwrap();
    let ping = CString::new(r#"{"request":"ping"}"#).unwrap();
    for _ in 0..20 {
        unsafe {
            assert_eq!(asobi_request(ping.as_ptr()), 0, "not started yet");
            assert_eq!(asobi_start(path.as_ptr()), 1);
            assert_eq!(asobi_request(ping.as_ptr()), 1);
            let started = Instant::now();
            let event = loop {
                let e = asobi_next_event();
                if !e.is_null() {
                    break e;
                }
                assert!(started.elapsed() < Duration::from_secs(10));
            };
            assert!(CStr::from_ptr(event).to_str().unwrap().contains("pong"));
            asobi_free_event(event);
            asobi_stop();
            asobi_stop();
        }
    }
    let log = std::fs::read_to_string(dir.join("log.txt")).unwrap();
    assert_eq!(log.matches("ping answered").count(), 20, "{log}");
    assert_eq!(log.matches("core stopped").count(), 20, "{log}");
}

#[test]
fn the_benchmarks_run_and_name_nothing() {
    let dir = folder("measure");
    add_extension(&dir, "en.mangasushi-v1.6.72");
    let files = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../app/resources/benchmark");
    let mine = dir.join("local/A Secret Title");
    std::fs::create_dir_all(&mine).unwrap();
    std::fs::copy(files.join("pages.7z"), mine.join("A Secret Chapter.cb7")).unwrap();
    std::fs::write(mine.join("Another Secret.cbr"), "no RAR").unwrap();
    let core = Core::start(&dir, Platform::default()).unwrap();
    asobi_core::log::line("screen manga: A Secret Title");
    core.request(&serde_json::json!({ "request": "diagnostics", "test": "measure", "files": files, "every": true }).to_string());
    let mut lines = Vec::new();
    let done = loop {
        let e = next(&core);
        if e["event"] != "line" {
            break e;
        }
        lines.push(e["text"].as_str().unwrap().to_string());
    };
    let all = lines.join("\n");
    println!("{all}");
    assert_eq!((done["event"].as_str(), done["ok"].as_bool()), (Some("done"), Some(true)), "{all}");
    for part in ["card, 64 MB", "ms at most, without waiting", "list of 1000", "one excluded", "rar, first page", "7z, first page", "cbz, first page",
        "your library, 0 manga", "your cb7 of 0 MB, 6 pages", "your cbr of 0 MB, can't be opened", "an extension of"] {
        assert!(all.contains(part), "{part} is missing in:\n{all}");
    }
    assert!(!all.contains("Secret") && !all.to_lowercase().contains("mangasushi"), "{all}");
    assert!(!dir.join("out/benchmark").exists(), "it cleans up");

    core.request(&serde_json::json!({ "request": "report", "name": "2027-01-01-0100/../x", "lines": lines }).to_string());
    let e = next(&core);
    assert_eq!(e["file"], "benchmark-2027-01-01-0100.txt");
    assert!(e["codes"].as_array().unwrap().iter().all(|c| !c.as_array().unwrap().is_empty()), "each part fits into a code");
    assert_eq!(std::fs::read_to_string(dir.join("benchmark-2027-01-01-0100.txt")).unwrap(), all + "\n");
}
