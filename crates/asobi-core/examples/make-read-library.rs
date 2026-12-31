//! What the screens' scripts 01-first-steps and 02-reading leave, made in a moment and without the interface, so that the other scripts
//! don't wait for them (tools/test-screens.sh): `make-read-library build/screens/store build/screens/prepared`.
//! tools/check-prepared.py compares it with what the two scripts really left.

use asobi_core::{Core, Platform};
use serde_json::{json, Value};
use std::path::Path;
use std::time::{Duration, Instant};

/// The last event of a request.
fn ask(core: &Core, name: &str, mut facts: Value) -> Value {
    facts["request"] = name.into();
    let (id, started) = (core.request(&facts.to_string()), Instant::now());
    loop {
        while let Some(event) = core.next_event() {
            let event: Value = serde_json::from_str(&event).unwrap();
            if event["id"] == id && event["event"] != "progress" {
                assert_ne!(event["event"], "error", "{name}: {event}");
                return event;
            }
        }
        assert!(started.elapsed() < Duration::from_secs(60), "{name}: no event came");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for path in std::fs::read_dir(from).unwrap().map(|f| f.unwrap().path()) {
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() { copy(&path, &target) } else { std::fs::copy(&path, &target).map(drop).unwrap() }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (store, out) = (Path::new(&args[1]), Path::new(&args[2]));
    let (first, second) = (out.join("01-first-steps"), out.join("02-reading"));
    copy(store, &first.join("test-sites"));

    // 01-first-steps: a store, its first extension, and the first manga of it in the library.
    let core = Core::start(&first, Platform::default()).unwrap();
    let address = "https://store.example/repo.json";
    ask(&core, "add_store", json!({ "url": address }));
    ask(&core, "install", json!({ "package": "eu.kanade.tachiyomi.extension.all.mangadex", "store": address }));
    let sources = ask(&core, "sources", json!({}));
    let source = sources["sources"].as_array().unwrap().iter().find(|s| s["language"] == "all").unwrap()["id"].clone();
    ask(&core, "set", json!({ "values": { "languages": ["all", "en"], "last_source": source } }));
    let list = ask(&core, "browse", json!({ "source": source, "list": "popular", "page": 1 }));
    for manga in list["manga"].as_array().unwrap() {
        ask(&core, "image", json!({ "kind": "cover", "manga": manga["id"] }));
    }
    let manga = list["manga"][0]["id"].clone();
    ask(&core, "manga", json!({ "id": manga, "refresh": true }));
    ask(&core, "favorite", json!({ "manga": manga, "on": true }));
    drop(core);
    copy(&first, &second);

    // 02-reading: the 15th chapter read to its end, and the one after it as a strip up to its last page but one.
    let core = Core::start(&second, Platform::default()).unwrap();
    let chapters = ask(&core, "manga", json!({ "id": manga }))["chapters"].clone();
    for (index, page, finished) in [(14, 39, true), (13, 38, false)] {
        let chapter = &chapters[index]["id"];
        let count = ask(&core, "pages", json!({ "chapter": chapter }))["count"].as_u64().unwrap();
        for index in 0..count {
            ask(&core, "image", json!({ "kind": "page", "chapter": chapter, "index": index }));
        }
        ask(&core, "progress", json!({ "chapter": chapter, "page": page, "finished": finished, "seconds": 10 }));
        // History goes by the time of day, in milliseconds.
        std::thread::sleep(Duration::from_millis(5));
    }
    ask(&core, "flags", json!({ "manga": manga, "reader": 3 }));
    ask(&core, "set", json!({ "values": { "reader_told": true, "reader_orientation": 0, "reader_last_portrait": 1 } }));
}
