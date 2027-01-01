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
             INSERT INTO manga (id, source_id, remote_url, remote_title, remote_status, user_favorite_at, state_asked_at) VALUES
                (1, 1, '/a', 'A', 2, 10, 60), (2, 1, '/b', 'B', 1, 40, 50), (3, 2, '/c', 'C', 1, 30, 70), (4, 3, '/d', 'D', 2, 20, 0),
                (5, 1, '/e', 'Not in the library', 1, NULL, 0);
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
    for (sort, order) in [("title", "ABCD"), ("added", "BCDA"), ("unread", "CBAD"), ("chapters", "ACBD"), ("latest", "BCAD"), ("found", "ACBD"), ("checked", "CABD")] {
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
fn by_what_the_tracking_services_know() {
    let accounts = |dir: &std::path::Path, who: Value| std::fs::write(dir.join("accounts.json"), who.to_string()).unwrap();
    let app = filled("tracked").restart_after(|dir| {
        accounts(dir, json!({ "anilist": { "token": "x", "user": "Reader" }, "myanimelist": { "token": "x", "user": "Reader", "ended": true } }));
        let db = asobi_db::connect(&dir.join("library.db").to_string_lossy(), asobi_db::vfs::NAME).unwrap();
        // A has 90 and 50, so 70. B has no score at the other service, which doesn't count. C has none at all, and D isn't linked.
        db.execute_batch("INSERT INTO manga_track (manga_id, service, remote_id, user_score) VALUES (1, 1, 1, 90), (1, 2, 1, 50), (2, 2, 2, 80), (2, 1, 2, 0), (3, 1, 3, 0), (5, 1, 5, 100);").unwrap();
    });
    assert_eq!(app.ok("library", json!({}))["trackers"], json!([{ "service": "anilist", "name": "AniList" }, { "service": "myanimelist", "name": "MyAnimeList" }]));
    let all = [("anilist", "AB", "CD"), ("myanimelist", "ABC", "D")];
    for (service, only, not) in all {
        let filter = format!("tracked_{service}");
        assert_eq!((titles(&app, json!({ &filter: true })), titles(&app, json!({ &filter: false }))), (only.into(), not.into()), "{filter}");
    }
    assert_eq!(titles(&app, json!({ "tracked_anilist": false, "tracked_myanimelist": true })), "C");
    assert_eq!(titles(&app, json!({ "sort": "score" }))[..2], *"BA");
    let around = titles(&app, json!({ "sort": "score", "down": true }));
    assert!(around.starts_with("AB") && around.len() == 4, "those without a score stay last: {around}");
    // Logged out at one: its filter doesn't count.
    let app = app.restart_after(|dir| accounts(dir, json!({ "anilist": { "token": "x", "user": "Reader" } })));
    assert_eq!(titles(&app, json!({ "tracked_myanimelist": true, "tracked_anilist": true })), "AB");
    assert_eq!(app.ok("library", json!({}))["trackers"].as_array().unwrap().len(), 1);
}

#[test]
fn each_category_in_its_own_order() {
    let app = filled("own-orders");
    app.ok("set", json!({ "values": { "library_sort": "added" } }));
    let add = |name: &str| app.ok("add_category", json!({ "name": name }))["category"].clone();
    let (x, y) = (add("X"), add("Y"));
    app.ok("categorize", json!({ "manga": [1, 2, 3], "add": [x, y] }));
    let shown = |tab: &Value, each: bool, sort: &str| {
        let facts = app.ok("library", json!({ "tab": tab, "each": each, "sort": sort }));
        let titles: String = facts["library"].as_array().unwrap().iter().map(|m| m["title"].as_str().unwrap()).collect();
        (titles, facts["sort"].as_str().unwrap().to_string(), facts["down"] == true)
    };
    let is = |titles: &str, sort: &str, down| (titles.to_string(), sort.to_string(), down);
    assert_eq!(shown(&x, true, "title"), is("ABC", "title", false), "none of its own yet");
    app.ok("sort_category", json!({ "category": x, "sort": "title", "down": true }));
    assert_eq!(shown(&x, true, "added"), is("CBA", "title", true));
    assert_eq!(shown(&x, false, "added"), is("BCA", "added", false), "the setting is off");
    // Each goes its own way from here, also a new one.
    app.ok("sort_categories", json!({}));
    app.ok("set", json!({ "values": { "category_sort": true, "library_sort": "unread" } }));
    let z = add("Z");
    app.ok("categorize", json!({ "manga": [1, 2, 3], "add": [z] }));
    assert_eq!((shown(&x, true, "title"), shown(&y, true, "title")), (is("CBA", "title", true), is("BCA", "added", false)));
    assert_eq!(shown(&z, true, "title"), is("CBA", "unread", false));
    assert_eq!(shown(&json!(0), true, "title"), is("D", "title", false), "manga in none follow the library");
    assert_eq!(app.error("sort_category", json!({ "category": 99, "sort": "title" })), "not_found");
    assert_eq!(app.error("sort_category", json!({ "category": x, "sort": "nothing" })), "bad_request");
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

#[test]
fn searching() {
    let app = filled("searching").restart_after(|dir| {
        let db = asobi_db::connect(&dir.join("library.db").to_string_lossy(), asobi_db::vfs::NAME).unwrap();
        db.execute_batch(
            "UPDATE manga SET remote_author = 'Ödön Årsson', remote_genre = 'Action, Slice of Life' WHERE id = 1;
             UPDATE manga SET remote_description = 'A ghost at a
                SCHOOL. Élan, жизнь.', remote_genre = 'Action, Romance' WHERE id = 2;
             UPDATE manga SET remote_description = 'School of a ghost', remote_artist = 'Romance Dawn', remote_title = 'C: Re' WHERE id = 3;
             INSERT INTO manga (id, source_id, remote_url, remote_title, user_favorite_at) VALUES (6, 0, 'L', 'L', 1);",
        )
        .unwrap();
    });
    let all = "ABC: ReDL";
    for (query, found) in [
        // Every word, in any order and place.
        ("ghost school", "BC: Re"), ("school, GHOST", "BC: Re"), ("action ghost", "B"), ("ghost nowhere", ""),
        ("\"ghost at a school\"", "B"), ("\"at a school\" romance", "B"),
        // Letters beyond A to Z.
        ("öDÖN", "A"), ("ÅRS", "A"), ("éLAN ЖИЗНЬ", "B"), ("-ÖDÖN -ЖИЗНЬ", "C: ReDL"),
        // Sources. Nobody knows that of D.
        ("two", "C: Re"), ("src:one", "AB"), ("source:One -ghost", "A"), ("-src:one", "C: ReDL"), ("lang:pt", "C: Re"), ("lang:t", ""), ("files", "L"),
        // Without these.
        ("-ghost", "ADL"), ("action -romance", "A"), ("-action -school", "DL"), ("-\"slice of life\" action", "B"), ("ghost -ghost", ""),
        // Only there.
        ("romance", "BC: Re"), ("genre:romance", "B"), ("Artist:romance", "C: Re"), ("-genre:\"slice of life\" src:one", "B"), ("author:ödön", "A"),
        ("title:a", "A"), ("desc:school", "BC: Re"), ("genre:school", ""),
        // A colon that is no field's, and a hyphen inside a word.
        ("c:", "C: Re"), ("pt-br", ""),
        // Half typed.
        ("", all), ("  ", all), ("-", all), ("--", all), ("\"", all), ("-\"", all), ("\"\"", all), (",", all), ("src:", all), ("-src:", all), ("genre:\"", all),
        ("\"ghost at", "B"), ("genre:\"slice of", "A"), ("ghost -", "BC: Re"), ("ghost src:", "BC: Re"),
        // Another keyboard.
        ("ghost\u{3000}－romance", ""), ("“at a school”", "B"), ("src：two", "C: Re"),
    ] {
        assert_eq!(titles(&app, json!({ "query": query, "local": "Local files" })), found, "{query}");
    }
    for (query, asked) in [("One  Piece", "One Piece"), ("\"One Piece\" -Ghost src:x", "One Piece"), ("author:Oda genre:x", "Oda"), ("-x", "")] {
        assert_eq!(app.ok("library", json!({ "query": query }))["for_sources"], asked, "{query}");
    }
}

/// 1,000 manga, each with a description of 1,500 letters.
#[test]
fn searching_a_large_library() {
    let app = filled("searching-large").restart_after(|dir| {
        let db = asobi_db::connect(&dir.join("library.db").to_string_lossy(), asobi_db::vfs::NAME).unwrap();
        db.execute_batch(
            "WITH RECURSIVE n(i) AS (SELECT 10 UNION ALL SELECT i + 1 FROM n WHERE i < 1009)
             INSERT INTO manga (id, source_id, remote_url, remote_title, remote_description, user_favorite_at)
             SELECT i, 1, '/' || i, 'Many', replace(hex(zeroblob(250)), '00', 'Letter') || ' number' || i || '.', 1 FROM n;",
        )
        .unwrap();
    });
    let started = std::time::Instant::now();
    assert_eq!(titles(&app, json!({ "query": "letter number1009 -nothing" })), "Many");
    let took = started.elapsed();
    println!("searched in {} ms", took.as_millis());
    assert!(took.as_millis() < 500, "{took:?}");
}
