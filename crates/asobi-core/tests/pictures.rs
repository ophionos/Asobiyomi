//! Saved pages, own covers and notes: what makes a manga someone's own.

mod app;
use app::*;
use serde_json::{json, Value};

fn manga_of(app: &App) -> Value {
    app.ok("history", json!({}));
    let source = app.from_extensions()[0]["id"].clone();
    app.ok("browse", json!({ "source": source, "list": "popular" }))["manga"][0]["id"].clone()
}

fn files(app: &App, folder: &str) -> Vec<String> {
    let all = std::fs::read_dir(app.dir.join(folder)).into_iter().flatten();
    let mut all: Vec<String> = all.map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
    all.sort();
    all
}

#[test]
fn a_page_is_saved_and_becomes_the_cover() {
    let (app, chapter) = opened("pictures", JUMP);
    let manga = manga_of(&app);
    let cover = |app: &App| app.image(json!({ "kind": "cover", "manga": manga }));
    let own = |app: &App| app.ok("manga", json!({ "id": manga }))["own_cover"].clone();
    let page = app.image(json!({ "kind": "page", "chapter": chapter, "index": 1 }));
    let of_source = cover(&app);
    assert!(page != of_source, "no test otherwise");

    // As the site sent it, and not twice.
    let saved = app.ok("save_page", json!({ "chapter": chapter, "index": 1 }))["file"].as_str().unwrap().to_string();
    assert!(saved.starts_with("pictures/") && saved.ends_with(" 002.png"), "{saved}");
    assert_eq!(std::fs::read(app.dir.join(&saved)).unwrap(), page);
    assert_eq!(app.ok("save_page", json!({ "chapter": chapter, "index": 1 }))["file"], saved);
    // Another picture of that name stays.
    std::fs::write(app.dir.join(&saved), b"\x89PNG mine").unwrap();
    let second = app.ok("save_page", json!({ "chapter": chapter, "index": 1 }))["file"].as_str().unwrap().to_string();
    assert!(second.ends_with(" 002 (2).png"), "{second}");
    let of_cover = app.ok("save_cover", json!({ "manga": manga }))["file"].as_str().unwrap().to_string();
    assert_eq!(std::fs::read(app.dir.join(&of_cover)).unwrap(), of_source);
    // A page that isn't there is an error, and no file.
    app.error("save_page", json!({ "chapter": chapter, "index": 999 }));
    assert_eq!(app.error("save_page", json!({ "chapter": 9999, "index": 0 })), "not_found");
    assert_eq!(files(&app, saved.rsplit_once('/').unwrap().0).len(), 3);

    app.ok("set_cover", json!({ "manga": manga, "chapter": chapter, "index": 1 }));
    assert_eq!((cover(&app), own(&app)), (page.clone(), json!(true)));
    // It is not in what gets cleared, and the source's word changes nothing.
    app.ok("clear_cache", json!({}));
    app.ok("manga", json!({ "id": manga, "refresh": true }));
    let app = app.restart();
    assert_eq!((cover(&app), own(&app)), (page, json!(true)));

    // One from the card. What it replaces is deleted.
    std::fs::write(app.dir.join("pictures/mine.png"), b"\x89PNG and so on").unwrap();
    std::fs::write(app.dir.join("pictures/text.jpg"), b"a text").unwrap();
    std::fs::write(app.dir.join("pictures/notes.txt"), b"no picture").unwrap();
    let list = app.ok("pictures", json!({ "manga": manga }))["files"].clone();
    let list: Vec<&str> = list.as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
    assert_eq!((list.len(), &list[3..]), (5, &["mine.png", "text.jpg"][..]));
    assert_eq!(format!("pictures/{}", list[0]), second);
    app.ok("set_cover", json!({ "manga": manga, "file": "mine.png" }));
    assert_eq!((cover(&app), files(&app, "own-covers").len()), (b"\x89PNG and so on".to_vec(), 1));
    assert_eq!(app.error("set_cover", json!({ "manga": manga, "file": "text.jpg" })), "not_shown");
    for wrong in ["gone.png", "../settings.json", "a/../../settings.json", ""] {
        assert_eq!(app.error("set_cover", json!({ "manga": manga, "file": wrong })), "not_found", "{wrong}");
    }
    // It is a copy. Without that one too, there is the source's.
    std::fs::remove_file(app.dir.join("pictures/mine.png")).unwrap();
    assert_eq!(cover(&app), b"\x89PNG and so on");
    std::fs::remove_file(app.dir.join("own-covers").join(&files(&app, "own-covers")[0])).unwrap();
    assert_eq!(cover(&app), of_source);

    app.ok("set_cover", json!({ "manga": manga, "file": list[0] }));
    app.ok("set_cover", json!({ "manga": manga }));
    assert_eq!((cover(&app), own(&app), files(&app, "own-covers").len()), (of_source, json!(false), 0));
}

/// A cover that two manga have is deleted with the last of them.
#[test]
fn notes_and_a_cover_move_to_another_source() {
    let app = App::new("pictures-move").restart_after(|dir| {
        let db = asobi_db::connect(&dir.join("library.db").to_string_lossy(), asobi_db::vfs::NAME).unwrap();
        db.execute_batch(
            "INSERT INTO manga (id, source_id, remote_url, remote_title, user_favorite_at, state_initialized) VALUES (1, 1, '/a', 'A', 10, 1), (2, 2, '/a', 'B', NULL, 1);
             INSERT INTO chapter (manga_id, remote_url, remote_name, remote_number) VALUES (1, '/1', '1', 1), (2, '/1', '1', 1);",
        )
        .unwrap();
        std::fs::create_dir_all(dir.join("pictures")).unwrap();
        std::fs::write(dir.join("pictures/x.png"), b"\x89PNGx").unwrap();
    });
    app.ok("notes", json!({ "manga": 1, "text": "  **Lent** to\nAnna \n" }));
    app.ok("set_cover", json!({ "manga": 1, "file": "x.png" }));
    let found = |query: &str| app.ok("library", json!({ "query": query }))["library"].as_array().unwrap().len();
    assert_eq!((found("to anna"), found("\"to anna\""), found("notes:lent"), found("title:lent"), found("-anna")), (1, 1, 1, 0, 0));
    app.ok("move", json!({ "from": 1, "to": 2 }));
    let there = app.ok("manga", json!({ "id": 2 }));
    assert_eq!((&there["notes"], &there["notes_shown"], &there["own_cover"]), (&json!("**Lent** to\nAnna"), &json!("Lent to\nAnna"), &json!(true)));
    app.ok("set_cover", json!({ "manga": 1 }));
    assert_eq!(app.image(json!({ "kind": "cover", "manga": 2 })), b"\x89PNGx");
    app.ok("set_cover", json!({ "manga": 2 }));
    assert_eq!(files(&app, "own-covers").len(), 0);
    app.ok("notes", json!({ "manga": 2, "text": " " }));
    assert_eq!((app.ok("manga", json!({ "id": 2 }))["notes"].as_str(), found("anna")), (Some(""), 0));
    assert_eq!(app.error("notes", json!({ "manga": 9, "text": "x" })), "not_found");
}
