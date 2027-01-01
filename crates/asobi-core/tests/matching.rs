//! Finding many manga at other sources at once, and moving them together.

mod app;
use app::*;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

/// A library of the first manga of one source, and the sources to look in.
struct Setup {
    app: App,
    old: Vec<Value>,
    sushi: Value,
    dex: Value,
}

fn set_up(name: &str, count: usize) -> Setup {
    let app = App::new(name);
    app.ok("add_store", json!({ "url": ADDRESS }));
    let source = |package: &str| {
        assert_eq!(app.install(package)["event"], "done");
        app.from_extensions().iter().find(|s| s["package"] == package && s["language"] == "en").unwrap()["id"].clone()
    };
    let (pill, sushi, dex) = (source(PILL), source(SUSHI), source(DEX));
    let list = app.ok("browse", json!({ "source": pill, "list": "popular" }))["manga"].clone();
    let old: Vec<Value> = list.as_array().unwrap()[1..=count].iter().map(|m| m["id"].clone()).collect();
    app.ok("favorite", json!({ "manga": old, "on": true }));
    Setup { app, old, sushi, dex }
}

impl Setup {
    /// What the second source finds: the number and the title of each.
    fn finds(&self, found: &[(u32, &str)]) {
        let one = |(i, title): &(u32, &str)| {
            let address = format!("https://mangasushi.org/manga/title-{i}/");
            format!(
                "<div class=\"page-item-detail manga\" data-post-id=\"{i}\"><div class=\"item-thumb\"><a href=\"{address}\"><img data-src=\"https://mangasushi.org/c/{i}.jpg\"></a></div>\
                 <div class=\"item-summary\"><div class=\"post-title font-title\"><h3 class=\"h5\"><a href=\"{address}\">{title}</a></h3></div></div></div>"
            )
        };
        self.answers(&[("admin-ajax", "found.html")]);
        std::fs::write(self.app.dir.join("test-sites/found.html"), found.iter().map(one).collect::<String>()).unwrap();
    }

    fn answers(&self, list: &[(&str, &str)]) {
        std::fs::write(self.app.dir.join("test-sites/answers.json"), json!(list).to_string()).unwrap();
    }

    /// All events of a request.
    fn find(&self, manga: &[Value], sources: &[&Value]) -> (Vec<Value>, Value) {
        let id = self.app.core.request(&json!({ "request": "find_matches", "manga": manga, "sources": sources }).to_string());
        let (started, mut came) = (Instant::now(), Vec::new());
        loop {
            while let Some(e) = self.app.core.next_event() {
                let e: Value = serde_json::from_str(&e).unwrap();
                if e["id"] == id && e["event"] != "progress" {
                    return (came, e);
                } else if e["id"] == id {
                    came.push(e);
                }
            }
            assert!(started.elapsed() < Duration::from_secs(60), "no event came");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// The match of the first manga at the second source, if it finds these.
    fn first(&self, found: &[(u32, &str)]) -> Value {
        self.finds(found);
        self.find(&self.old[..1], &[&self.sushi]).0[0]["match"].clone()
    }
}

#[test]
fn many_are_found_and_moved_at_once() {
    let s = set_up("many", 5);
    let (came, last) = s.find(&s.old, &[&s.sushi, &s.dex]);
    assert_eq!((came.len(), &last["event"]), (5, &json!("done")));
    let mut moves = Vec::new();
    for one in &came {
        let found = &one["match"];
        assert_eq!((&found["unsure"], &found["to"]["source_name"], &one["failed"]), (&Value::Null, &json!("Mangasushi"), &json!(0)), "{one}");
        // The one with the same number, whoever was asked first.
        let at = s.old.iter().position(|id| *id == one["manga"]).unwrap();
        assert_eq!(found["to"]["title"], format!("Title {}", at + 1));
        moves.push(json!([one["manga"], found["id"]]));
    }
    // One of them fails: the others move, and it stays.
    let (stays, gone) = (moves[2][0].clone(), moves[2][1].clone());
    moves[2][1] = json!(99999);
    let done = s.app.ok("move_all", json!({ "moves": moves }));
    assert_eq!((done["failed"].as_array().unwrap().len(), &done["failed"][0]["manga"]), (1, &stays), "{done}");
    let library = s.app.ok("library", json!({}))["library"].clone();
    let ids: Vec<&Value> = library.as_array().unwrap().iter().map(|m| &m["id"]).collect();
    assert_eq!(ids.len(), 5);
    assert!(ids.contains(&&stays) && !ids.contains(&&gone));
    assert!(moves.iter().enumerate().all(|(i, m)| i == 2 || ids.contains(&&m[1]) && !ids.contains(&&m[0])));
}

#[test]
fn only_the_same_title_is_sure() {
    let s = set_up("sure", 2);
    let same = s.first(&[(7, "Another"), (8, "TITLE: 1!")]);
    assert_eq!((&same["unsure"], &same["to"]["title"]), (&Value::Null, &json!("TITLE: 1!")));
    let other = s.first(&[(7, "Another"), (9, "Title 1 - The Beginning of It")]);
    assert_eq!((&other["unsure"], &other["to"]["title"]), (&json!("title"), &json!("Title 1 - The Beginning of It")));
    assert_eq!(s.first(&[(8, "Title 1"), (10, "Title 1")])["unsure"], "several");
    // Even if it is the only one that the site found.
    assert_eq!(s.first(&[(11, "Another")]), Value::Null);
    assert_eq!(s.first(&[]), Value::Null);
    // It is in the library already.
    let there = s.first(&[(8, "Title 1")])["id"].clone();
    s.app.ok("favorite", json!({ "manga": there, "on": true }));
    assert_eq!(s.first(&[(8, "Title 1")])["unsure"], "library");
    // The manga's own source is not asked.
    let (came, _) = s.find(&[there], &[&s.sushi]);
    assert_eq!((&came[0]["match"], &came[0]["failed"]), (&Value::Null, &json!(0)));
}

#[test]
fn a_source_that_fails_stops_nobody() {
    let s = set_up("fails", 5);
    s.answers(&[("mangasushi.org", "error:timeout: too slow")]);
    let (came, last) = s.find(&s.old, &[&s.sushi, &s.dex]);
    assert_eq!((came.len(), &last["event"]), (5, &json!("done")));
    // Nothing that the other source has is alike.
    assert!(came.iter().all(|e| e["match"] == Value::Null && e["failed"] == 1), "{came:?}");

    s.answers(&[]);
    // The first of the sources is gone.
    let (came, _) = s.find(&s.old[..1], &[&json!(12345), &s.sushi]);
    assert!(came[0]["match"]["unsure"].is_null() && came[0]["match"]["id"].is_i64() && came[0]["failed"] == 1, "{came:?}");

    std::fs::write(s.app.dir.join("test-sites/offline"), "").unwrap();
    assert_eq!(s.find(&s.old, &[&s.sushi]).1["error"], "offline");
}
