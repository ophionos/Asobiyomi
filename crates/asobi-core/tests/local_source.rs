//! The reader's own files through the core's requests, as the interface asks for them. No extension and no network.

mod app;

use app::App;
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;

const PNG: &[u8] = b"\x89PNG page ";

fn page(name: &str) -> Vec<u8> {
    [PNG, name.as_bytes()].concat()
}

fn zip(to: &Path, pages: &[&str]) {
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    let mut zip = zip::ZipWriter::new(std::fs::File::create(to).unwrap());
    for name in pages {
        zip.start_file(format!("{name}.png"), zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(&page(name)).unwrap();
    }
    zip.finish().unwrap();
}

/// A manga of two zips, a folder, and a file that isn't what it says.
fn with_files(name: &str) -> App {
    let app = App::new(name);
    std::fs::write(app.dir.join("test-sites/offline"), "").unwrap();
    let manga = app.dir.join("local/My manga");
    zip(&manga.join("Chapter 1.cbz"), &["a1", "a2", "a10"]);
    zip(&manga.join("Chapter 2.cbz"), &["b1"]);
    std::fs::create_dir_all(manga.join("Chapter 3")).unwrap();
    std::fs::write(manga.join("Chapter 3/c1.png"), page("c1")).unwrap();
    std::fs::write(manga.join("Chapter 4.cbr"), b"Rar!\x1a\x07\x01\x00").unwrap();
    std::fs::write(manga.join("ComicInfo.xml"), "<ComicInfo><Writer>Some Author</Writer><Genre>Comedy</Genre></ComicInfo>").unwrap();
    zip(&app.dir.join("local/Another/1.cbz"), &["x"]);
    app
}

fn list(app: &App, query: &str) -> Vec<Value> {
    let name = if query.is_empty() { "popular" } else { "search" };
    let found = app.ok("browse", json!({ "source": 0, "list": name, "query": query, "page": 1 }));
    assert_eq!(found["more"], false);
    found["manga"].as_array().unwrap().clone()
}

fn chapters(facts: &Value) -> Vec<&str> {
    facts["chapters"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect()
}

fn bytes(app: &App, facts: Value) -> Vec<u8> {
    app.image(facts)
}

#[test]
fn a_source_without_an_extension() {
    let app = App::new("local-empty");
    let sources = app.ok("sources", json!({}));
    let own = sources["sources"].as_array().unwrap().last().unwrap();
    assert_eq!((&own["id"], &own["local"], &own["empty"]), (&json!(0), &json!(true), &json!(true)));
    assert!(app.dir.join("local").is_dir(), "the reader finds the folder");
    assert!(list(&app, "").is_empty());
    assert_eq!(app.ok("filters", json!({ "source": 0 }))["filters"], json!([]));

    zip(&app.dir.join("local/New/1.cbz"), &["1"]);
    assert_eq!(app.ok("sources", json!({}))["sources"][0]["empty"], false);
    assert_eq!(list(&app, "").len(), 1);
}

#[test]
fn from_the_card_to_the_reader() {
    let app = with_files("local-read");
    let all = list(&app, "");
    assert_eq!(all.iter().map(|m| m["title"].as_str().unwrap()).collect::<Vec<_>>(), ["Another", "My manga"]);
    let id = &all[1]["id"];
    assert_eq!(app.ok("manga", json!({ "id": id }))["old"], true, "each visit looks at the files");
    let facts = app.ok("manga", json!({ "id": id, "refresh": true }));
    assert_eq!(chapters(&facts), ["Chapter 3", "Chapter 2", "Chapter 1"]);
    assert_eq!((&facts["unreadable"], &facts["installed"], &facts["source_name"]), (&json!([{ "name": "Chapter 4.cbr", "why": "unreadable_file" }]), &json!(true), &json!("")));
    assert_eq!((&facts["author"], &facts["old"]), (&json!("Some Author"), &json!(true)));
    assert_eq!(bytes(&app, json!({ "kind": "cover", "manga": id })), page("a1"));

    // By name, and by what its file said when it was opened.
    for query in ["my MAN", "some author", "comedy"] {
        assert_eq!(list(&app, query).len(), 1, "{query}");
    }
    assert!(list(&app, "nothing like it").is_empty());

    let first = facts["next"]["id"].clone();
    let pages = app.ok("pages", json!({ "chapter": first }));
    assert_eq!((&pages["count"], &pages["online"], &pages["next"]["name"]), (&json!(3), &json!(true), &json!("Chapter 2")));
    for (index, name) in ["a1", "a2", "a10"].iter().enumerate() {
        assert_eq!(bytes(&app, json!({ "kind": "page", "chapter": first, "index": index })), page(name));
    }
    app.ok("ahead", json!({ "chapter": first, "from": 0, "count": 5 }));
    app.ok("progress", json!({ "chapter": first, "page": 2, "finished": true, "seconds": 1 }));
    let folder = facts["chapters"][0]["id"].clone();
    app.ok("pages", json!({ "chapter": folder }));
    assert_eq!(bytes(&app, json!({ "kind": "page", "chapter": folder, "index": 0 })), page("c1"));
    app.ok("reading_ended", json!({}));
    assert_eq!(app.ok("manga", json!({ "id": id }))["unread"], 2);
    // Nothing was copied, and no site was asked.
    let kept = std::fs::read_dir(app.dir.join("cache/pages")).map_or(0, |f| f.count());
    assert_eq!((kept, app.asked().len()), (0, 0));
}

/// Pages of a solid file are kept while it is open, and only then.
#[test]
fn a_packed_chapter() {
    let app = with_files("local-packed");
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../asobi-archive/tests/files/solid.rar");
    std::fs::copy(file, app.dir.join("local/Another/2.cbr")).unwrap();
    let id = list(&app, "another")[0]["id"].clone();
    let facts = app.ok("manga", json!({ "id": id, "refresh": true }));
    let chapter = facts["chapters"][0]["id"].clone();
    assert_eq!(app.ok("pages", json!({ "chapter": chapter }))["count"], 4);
    for (index, name) in [(3, "第3話.png"), (0, "page 1.png"), (2, "page 10.png")] {
        assert!(bytes(&app, json!({ "kind": "page", "chapter": chapter, "index": index })).starts_with(&page(&name.replace("page ", "")).as_slice()[..5]));
    }
    let kept = || std::fs::read_dir(app.dir.join("cache/unpacked")).map_or(0, |f| f.count());
    assert_eq!(kept(), 1);
    app.ok("reading_ended", json!({}));
    let started = std::time::Instant::now();
    while kept() > 0 {
        assert!(started.elapsed().as_secs() < 10);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn no_downloads_but_updates() {
    let app = with_files("local-update");
    let id = list(&app, "my manga")[0]["id"].clone();
    let facts = app.ok("manga", json!({ "id": id, "refresh": true }));
    app.ok("favorite", json!({ "manga": id, "on": true }));
    let one = &facts["chapters"][0]["id"];
    assert_eq!(app.ok("download", json!({ "chapters": [one] }))["count"], 0);
    assert_eq!(app.ok("download", json!({ "manga": id, "next": 0 }))["count"], 0);
    // They can be read without a network, and that is what this filter is for.
    assert_eq!(app.ok("library", json!({ "downloaded": true }))["library"].as_array().unwrap().len(), 1);
    let only_downloaded = app.ok("flags", json!({ "manga": id, "chapters": 0x8 }));
    assert_eq!(chapters(&only_downloaded).len(), 3);

    zip(&app.dir.join("local/My manga/Chapter 5.cbz"), &["e1"]);
    assert_eq!(app.ok("update_library", json!({}))["total"], 1);
    let started = std::time::Instant::now();
    let state = loop {
        let state = app.ok("update", json!({}));
        if state["running"] == false {
            break state;
        }
        assert!(started.elapsed().as_secs() < 30);
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    assert_eq!((&state["new"], &state["failed"], &state["stuck"]), (&json!(1), &json!(0), &Value::Null));
    assert_eq!(app.ok("new_chapters", json!({}))["new_chapters"][0]["name"], "Chapter 5");
}

#[test]
fn files_that_are_gone_or_damaged() {
    let app = with_files("local-gone");
    let id = list(&app, "my manga")[0]["id"].clone();
    let facts = app.ok("manga", json!({ "id": id, "refresh": true }));
    let (second, first) = (facts["chapters"][1]["id"].clone(), facts["chapters"][2]["id"].clone());
    let manga = app.dir.join("local/My manga");
    app.ok("pages", json!({ "chapter": first }));
    app.ok("progress", json!({ "chapter": first, "page": 0, "finished": true, "seconds": 1 }));

    std::fs::remove_file(manga.join("Chapter 2.cbz")).unwrap();
    assert_eq!(app.error("pages", json!({ "chapter": second })), "file_gone");
    std::fs::write(manga.join("Chapter 2.cbz"), b"cut off").unwrap();
    assert_eq!(app.error("pages", json!({ "chapter": second })), "unreadable_file");
    zip(&manga.join("Chapter 2.cbz"), &[]);
    assert_eq!(app.error("pages", json!({ "chapter": second })), "no_pages");
    // Replaced while the app runs: opening it again reads the new one.
    zip(&manga.join("Chapter 1.cbz"), &["new"]);
    assert_eq!(app.ok("pages", json!({ "chapter": first }))["count"], 1);
    assert_eq!(bytes(&app, json!({ "kind": "page", "chapter": first, "index": 0 })), page("new"));

    std::fs::remove_dir_all(&manga).unwrap();
    assert_eq!(app.error("manga", json!({ "id": id, "refresh": true })), "file_gone");
    assert_eq!(app.error("image", json!({ "kind": "cover", "manga": id })), "file_gone");
    let kept = app.ok("manga", json!({ "id": id }));
    assert_eq!((kept["total"].as_i64(), kept["unread"].as_i64()), (Some(3), Some(2)), "what was read stays known");
}

#[test]
fn moves_like_any_other() {
    let app = with_files("local-move");
    let all = list(&app, "");
    let (to, from) = (&all[0]["id"], &all[1]["id"]);
    app.ok("manga", json!({ "id": from, "refresh": true }));
    app.ok("favorite", json!({ "manga": from, "on": true }));
    let sources = app.ok("library_sources", json!({}));
    assert_eq!((&sources["sources"][0]["name"], &sources["sources"][0]["installed"]), (&json!(""), &json!(true)));
    let compared = app.ok("compare", json!({ "from": from, "to": to }));
    assert_eq!((&compared["to"]["chapters"], &compared["to"]["source_name"]), (&json!(1), &json!("")));
    app.ok("move", json!({ "from": from, "to": to }));
    assert_eq!(app.ok("library", json!({}))["library"][0]["title"], "Another");
}
