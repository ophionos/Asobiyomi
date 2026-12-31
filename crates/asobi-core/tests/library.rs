//! The library in every order, and narrowed down.

mod app;
use app::*;
use serde_json::{json, Value};

/// Four manga, A to D, with chapters whose numbers say everything about them.
fn filled(name: &str) -> App {
    App::new(name).restart_after(|dir| {
        // Nobody could fetch their chapters.
        std::fs::write(dir.join("settings.json"), json!({ "values": { "downloads_paused": true } }).to_string()).unwrap();
        let db = asobi_db::connect(&dir.join("library.db").to_string_lossy(), asobi_db::vfs::NAME).unwrap();
        db.execute_batch(
            "INSERT INTO source VALUES (1, 'One', 'en'), (2, 'Two', 'pt-BR');
             INSERT INTO manga (id, source_id, remote_url, remote_title, remote_status, user_favorite_at) VALUES
                (1, 1, '/a', 'A', 2, 10), (2, 1, '/b', 'B', 1, 40), (3, 2, '/c', 'C', 1, 30), (4, 3, '/d', 'D', 2, 20),
                (5, 1, '/e', 'Not in the library', 1, NULL);
             INSERT INTO chapter (id, manga_id, remote_url, remote_name, remote_date_upload, state_date_fetch, user_read) VALUES
                (1, 1, '/1', '1', 100, 900, 1), (2, 1, '/2', '2', 300, 900, 1), (3, 1, '/3', '3', 200, 900, 1),
                (4, 2, '/1', '1', 500, 700, 0),
                (5, 3, '/1', '1', 400, 600, 0), (6, 3, '/2', '2', 0, 800, 0), (7, 5, '/1', '1', 999, 999, 0);
             INSERT INTO download (chapter_id, state, place, file, bytes, pages) VALUES (5, 2, 1, 'x', 1, 1), (6, 2, 2, 'y', 1, 1), (4, 0, 3, '', 0, 0);",
        )
        .unwrap();
    })
}

fn titles(app: &App, facts: Value) -> String {
    app.ok("library", facts)["library"].as_array().unwrap().iter().map(|m| m["title"].as_str().unwrap()).collect()
}

#[test]
fn every_order() {
    let app = filled("orders");
    for (sort, order) in [("title", "ABCD"), ("added", "BCDA"), ("unread", "CBAD"), ("chapters", "ACBD"), ("latest", "BCAD"), ("found", "ACBD")] {
        assert_eq!(titles(&app, json!({ "sort": sort })), order, "{sort}");
        assert_eq!(titles(&app, json!({ "sort": sort, "down": true })), order.chars().rev().collect::<String>(), "{sort}");
    }
    // Chance, but the same for the same number.
    let random = |seed: i64| titles(&app, json!({ "sort": "random", "seed": seed }));
    let orders: std::collections::HashSet<String> = (1..=30).map(random).collect();
    assert!(orders.len() > 10, "{orders:?}");
    assert!(orders.iter().all(|o| o.len() == 4 && "ABCD".chars().all(|c| o.contains(c))));
    assert_eq!(random(1_798_736_734_000), random(1_798_736_734_000));
}

#[test]
fn only_these_and_not_these() {
    let app = filled("filters");
    for (filter, only, not) in [("downloaded", "C", "ABD"), ("unread", "BC", "AD"), ("started", "A", "BCD"), ("bookmarked", "", "ABCD"), ("completed", "AD", "BC")] {
        assert_eq!((titles(&app, json!({ filter: true })), titles(&app, json!({ filter: false }))), (only.into(), not.into()), "{filter}");
    }
    assert_eq!(titles(&app, json!({ "completed": false, "downloaded": false })), "B");
    let c = app.ok("library", json!({ "query": "c", "downloaded": true }))["library"][0].clone();
    assert_eq!((&c["downloaded"], &c["language"]), (&json!(2), &json!("pt-BR")));
    let d = app.ok("library", json!({ "query": "d" }))["library"][0].clone();
    assert_eq!((&d["downloaded"], &d["language"]), (&json!(0), &Value::Null), "nobody knows its source");
}

#[test]
fn several_manga_at_once() {
    let app = filled("several");
    let unread = || titles(&app, json!({ "unread": true }));
    app.ok("read", json!({ "manga": [2, 3], "on": true }));
    assert_eq!(unread(), "");
    app.ok("read", json!({ "manga": [1, 3], "on": false }));
    assert_eq!(unread(), "AC");
    app.ok("read", json!({ "chapters": [4], "on": false }));
    assert_eq!(unread(), "ABC");

    // B's chapter waits already, and C's are there.
    assert_eq!(app.ok("download", json!({ "manga": [1, 2, 3], "next": 2 }))["count"], 2);
    assert_eq!(app.ok("download", json!({ "manga": [1, 2, 3], "next": 0 }))["count"], 1);
    let downloads = || {
        let all = app.ok("downloads", json!({}));
        (all["queue"].as_array().unwrap().len(), all["there"].as_array().unwrap().len())
    };
    assert_eq!(downloads(), (4, 1));

    // Out of the library, first with what they have on the card and in the queue, then without a word about it.
    app.ok("favorite", json!({ "manga": [2, 3], "on": false, "downloads": true }));
    assert_eq!((titles(&app, json!({})), downloads()), ("AD".into(), (3, 0)));
    app.ok("favorite", json!({ "manga": [1, 4], "on": false }));
    assert_eq!((titles(&app, json!({})), downloads()), (String::new(), (3, 0)));
    app.ok("favorite", json!({ "manga": 1, "on": true }));
    assert_eq!(titles(&app, json!({})), "A");
}
