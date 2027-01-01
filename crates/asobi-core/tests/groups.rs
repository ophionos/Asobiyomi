//! Groups whose chapters the user doesn't want to see, from the request to the counts, the reader, an update and downloads.

mod app;
use app::*;
use serde_json::{json, Value};

/// A manga with the chapters 1 to 6, 1 to 4 by two groups, 5 only by "Bad", and 6 without a group. The source is gone, so nobody asks it.
fn filled(name: &str) -> App {
    App::new(name).restart_after(|dir| {
        let db = asobi_db::connect(&dir.join("library.db").to_string_lossy(), asobi_db::vfs::NAME).unwrap();
        db.execute_batch(
            "INSERT INTO manga (id, source_id, remote_url, remote_title, user_favorite_at, state_initialized) VALUES (1, 1, '/a', 'A', 10, 1);
             INSERT INTO chapter (id, manga_id, remote_url, remote_name, remote_scanlators, remote_number, remote_order) VALUES
                (60, 1, '/6', '6', '', 6, 0), (50, 1, '/5b', '5', 'Bad', 5, 1),
                (41, 1, '/4', '4', 'Good', 4, 2), (40, 1, '/4b', '4', 'Bad', 4, 3), (31, 1, '/3', '3', 'Good', 3, 4), (30, 1, '/3b', '3', 'Bad', 3, 5),
                (21, 1, '/2', '2', 'Good', 2, 6), (20, 1, '/2b', '2', 'Bad', 2, 7), (11, 1, '/1', '1', 'Good', 1, 8), (10, 1, '/1b', '1', 'Bad', 1, 9);",
        )
        .unwrap();
    })
}

fn ids(manga: &Value) -> Vec<i64> {
    manga["chapters"].as_array().unwrap().iter().map(|c| c["id"].as_i64().unwrap()).collect()
}

#[test]
fn a_group_is_hidden_and_shown_again() {
    let app = filled("groups");
    let groups = |a, b| json!([{ "name": "Bad", "chapters": 5, "hidden": a }, { "name": "Good", "chapters": 4, "hidden": b }]);
    let all = app.ok("manga", json!({ "id": 1 }));
    assert_eq!((&all["groups"], &all["total"], &all["hidden"], &all["begun"]), (&groups(false, false), &json!(10), &json!(0), &json!(false)));
    app.ok("read", json!({ "chapters": [10, 20], "on": true }));

    let some = app.ok("hide_groups", json!({ "manga": 1, "groups": ["Bad"] }));
    assert_eq!((ids(&some), &some["groups"]), (vec![60, 41, 31, 21, 11], &groups(true, false)));
    assert_eq!((&some["total"], &some["unread"], &some["hidden"], &some["begun"]), (&json!(5), &json!(5), &json!(5), &json!(true)));
    assert_eq!(some["next"]["id"], 31, "1 and 2 were read");
    assert_eq!(some["missing"], 1, "nobody else made 5");
    let (app, library) = { let app = app.restart(); let l = app.ok("library", json!({})); (app, l) };
    assert_eq!(library["library"][0]["unread"], 5);

    // The next two to download, without the hidden ones.
    app.ok("set", json!({ "values": { "downloads_paused": true } }));
    app.ok("download", json!({ "manga": 1, "next": 2 }));
    let queue = app.ok("downloads", json!({}))["queue"].clone();
    assert_eq!(queue.as_array().unwrap().iter().map(|d| d["chapter"].clone()).collect::<Vec<_>>(), [31, 41]);

    // All groups: the chapter without one stays. Then the way back.
    let none = app.ok("hide_groups", json!({ "manga": 1, "groups": ["Bad", "Good"] }));
    assert_eq!((ids(&none), &none["total"], &none["next"]["id"]), (vec![60], &json!(1), &json!(60)));
    let back = app.ok("hide_groups", json!({ "manga": 1, "groups": [] }));
    assert_eq!((ids(&back).len(), &back["groups"], &back["unread"]), (10, &groups(false, false), &json!(8)));
    assert_eq!(app.error("hide_groups", json!({ "manga": 99, "groups": [] })), "not_found");
}
