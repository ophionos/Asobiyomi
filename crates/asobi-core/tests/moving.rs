//! Moving a manga from one source to another.

mod app;
use app::*;
use serde_json::{json, Value};

#[test]
fn from_one_source_to_another() {
    let app = App::new("moving");
    app.ok("add_store", json!({ "url": ADDRESS }));
    let first = |package: &str| {
        assert_eq!(app.install(package)["event"], "done");
        let sources = app.ok("sources", json!({}))["sources"].clone();
        let source = sources.as_array().unwrap().iter().find(|s| s["package"] == package && s["language"] == "en").unwrap()["id"].clone();
        app.ok("browse", json!({ "source": source, "list": "popular" }))["manga"][0]["id"].clone()
    };
    let (old, new) = (first(PILL), first(SUSHI));
    let chapters = |manga: &Value| app.ok("manga", json!({ "id": manga }))["chapters"].as_array().unwrap().clone();
    let before = app.ok("manga", json!({ "id": old, "refresh": true }));
    app.ok("favorite", json!({ "manga": old, "on": true }));
    // The five oldest are read, the sixth is begun.
    let numbers: Vec<f64> = before["chapters"].as_array().unwrap().iter().rev().map(|c| c["number"].as_f64().unwrap()).collect();
    let ids: Vec<Value> = before["chapters"].as_array().unwrap().iter().rev().map(|c| c["id"].clone()).collect();
    app.ok("read", json!({ "chapters": ids[..5], "on": true }));
    app.ok("progress", json!({ "chapter": ids[5], "page": 7, "finished": false, "seconds": 5 }));

    assert_eq!(app.error("compare", json!({ "from": old, "to": old })), "bad_request");
    assert_eq!(app.error("compare", json!({ "from": old, "to": 9999 })), "not_found");
    // Nobody has asked for its chapters yet.
    assert_eq!(app.error("move", json!({ "from": old, "to": new })), "empty");
    std::fs::write(app.dir.join("test-sites/offline"), "").unwrap();
    assert_eq!(app.error("compare", json!({ "from": old, "to": new })), "offline");
    std::fs::remove_file(app.dir.join("test-sites/offline")).unwrap();
    let c = app.ok("compare", json!({ "from": old, "to": new }));
    let there = chapters(&new);
    assert_eq!((&c["from"]["chapters"], &c["to"]["chapters"]), (&json!(ids.len()), &json!(there.len())));
    assert_eq!(c["from"]["last"], json!(numbers.iter().copied().fold(0.0, f64::max)));
    let up_to = numbers[4];
    let expected = there.iter().filter(|c| c["number"].as_f64().unwrap() <= up_to).count();
    assert!(expected > 0 && c["read"] == expected && c["to"]["source_name"] == "Mangasushi", "{c}");

    let from = |app: &App| -> Vec<(String, bool, i64)> {
        let all = app.ok("library_sources", json!({}))["sources"].clone();
        let one = |s: &Value| (s["name"].as_str().unwrap().to_string(), s["installed"] == true, s["count"].as_i64().unwrap());
        all.as_array().unwrap().iter().map(one).collect()
    };
    assert_eq!(from(&app), [("MangaPill".into(), true, 1)]);
    app.ok("set", json!({ "values": { "downloads_paused": true } }));
    app.ok("download", json!({ "chapters": [ids[7]] }));
    app.ok("move", json!({ "from": old, "to": new, "downloads": true }));
    assert!(app.ok("downloads", json!({}))["queue"].as_array().unwrap().is_empty());
    let library = app.ok("library", json!({}))["library"].clone();
    assert_eq!((library.as_array().unwrap().len(), &library[0]["id"]), (1, &new));
    assert_eq!(from(&app), [("Mangasushi".into(), true, 1)]);
    let source = app.ok("library_sources", json!({}))["sources"][0]["id"].clone();
    assert_eq!(app.ok("library", json!({ "source": source }))["total"], 1);
    assert_eq!(app.ok("library", json!({ "source": 1 }))["total"], 0);
    let after = app.ok("manga", json!({ "id": new }));
    assert_eq!(after["unread"], json!(there.len() - expected));
    let next = after["next"]["id"].clone();
    let next = chapters(&new).into_iter().find(|c| c["id"] == next).unwrap();
    assert_eq!((next["number"].as_f64(), &after["next"]["page"]), (Some(numbers[5]), &json!(7)), "it goes on at the same page");
    let history = app.ok("history", json!({}))["history"].clone();
    assert_eq!((history.as_array().unwrap().len(), &history[0]["manga"]), (1, &new));

    // An extension that is gone comes first: its manga are the ones to move.
    app.ok("favorite", json!({ "manga": old, "on": true }));
    assert_eq!(from(&app).len(), 2);
    app.ok("remove_extension", json!({ "package": SUSHI }));
    assert_eq!(from(&app), [("Mangasushi".into(), false, 1), ("MangaPill".into(), true, 1)]);
}
