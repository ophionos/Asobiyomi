//! Sorting the library into categories.

mod app;
use app::*;
use serde_json::{json, Value};

fn ids(list: &Value) -> Vec<Value> {
    list["library"].as_array().unwrap().iter().map(|m| m["id"].clone()).collect()
}

#[test]
fn a_library_sorted_into_categories() {
    let app = App::new("categories");
    app.ok("add_store", json!({ "url": ADDRESS }));
    assert_eq!(app.install(DEX)["event"], "done");
    let sources = app.ok("sources", json!({}))["sources"].clone();
    let source = sources.as_array().unwrap().iter().find(|s| s["package"] == DEX && s["language"] == "en").unwrap()["id"].clone();
    let list = app.ask("browse", json!({ "source": source, "list": "popular", "page": 1 }));
    let m: Vec<Value> = list["manga"].as_array().unwrap().iter().take(3).map(|m| m["id"].clone()).collect();
    m.iter().for_each(|id| drop(app.ok("favorite", json!({ "manga": id, "on": true }))));
    assert_eq!(app.ok("categories", json!({}))["none"], 3);

    let add = |name: &str| app.ok("add_category", json!({ "name": name }))["category"].clone();
    let (a, b) = (add(" Reading "), add("Later"));
    assert_eq!(app.error("add_category", json!({ "name": "Reading" })), "name_taken");
    assert_eq!(app.error("add_category", json!({ "name": "  " })), "name_missing");
    assert_eq!(app.error("rename_category", json!({ "category": b, "name": "Reading" })), "name_taken");
    assert_eq!(app.error("rename_category", json!({ "category": 99, "name": "New" })), "not_found");
    assert_eq!(app.error("move_category", json!({ "category": a })), "bad_request");
    assert_eq!(app.error("remove_category", json!({ "category": 99 })), "not_found");
    app.ok("rename_category", json!({ "category": b, "name": "Later" }));
    app.ok("rename_category", json!({ "category": b, "name": "Some day" }));
    app.ok("move_category", json!({ "category": b, "to": 0 }));

    app.ok("categorize", json!({ "manga": [m[0], m[1]], "add": [a] }));
    app.ok("categorize", json!({ "manga": [m[1]], "add": [b] }));
    let c = app.ok("categories", json!({ "manga": [m[0], m[1]] }));
    assert_eq!(c["categories"], json!([
        { "id": b, "name": "Some day", "count": 1, "chosen": 1 }, { "id": a, "name": "Reading", "count": 2, "chosen": 2 }]));
    assert_eq!(c["none"], 1);
    assert!(app.ok("categories", json!({}))["categories"][0].get("chosen").is_none());

    let app = app.restart();
    let library = |facts: Value| app.ok("library", facts);
    assert_eq!(ids(&library(json!({ "category": b }))), [m[1].clone()]);
    assert_eq!(ids(&library(json!({ "category": 0 }))), [m[2].clone()]);
    assert_eq!(library(json!({}))["total"], 3);
    let part = library(json!({ "category": a, "query": "no title has this" }));
    assert_eq!((ids(&part).len(), &part["total"]), (0, &json!(2)));

    // Only what is in the category is asked for.
    assert_eq!(app.ok("update_library", json!({ "category": b }))["total"], 1);
    app.ok("stop_update", json!({}));

    app.ok("categorize", json!({ "manga": [m[1]], "remove": [a] }));
    app.ok("remove_category", json!({ "category": b }));
    assert_eq!(ids(&library(json!({ "category": b }))).len(), 0);
    assert_eq!(app.ok("categories", json!({}))["none"], 2);
    assert_eq!(library(json!({}))["total"], 3, "the manga stay");
}
