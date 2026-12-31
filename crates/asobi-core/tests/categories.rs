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

    // The library's tabs: how many fit, and one that has gone is the first.
    let tabs = library(json!({ "tab": a }));
    assert_eq!((ids(&tabs).len(), &tabs["tab"]), (2, &a));
    assert_eq!(tabs["tabs"], json!([{ "id": 0, "count": 1 }, { "id": b, "name": "Some day", "count": 1 }, { "id": a, "name": "Reading", "count": 2 }]));
    assert_eq!((ids(&library(json!({ "tab": 99 }))), library(json!({ "tab": 99 }))["tab"].clone()), (vec![m[2].clone()], json!(0)));
    let part = library(json!({ "tab": a, "query": "no title has this" }));
    assert_eq!((&part["tab"], &part["tabs"][2]["count"]), (&a, &json!(0)));
    assert!(library(json!({})).get("tabs").is_none());

    // Only what is in the category is asked for.
    let asked = |facts: Value| {
        let started = app.ok("update_library", facts);
        assert_eq!(started["already"], false);
        app.ok("stop_update", json!({}));
        started["total"].as_i64().unwrap()
    };
    assert_eq!(asked(json!({ "category": b })), 1);
    app.slow(3000);
    app.ok("update_library", json!({ "category": b }));
    let second = app.ok("update_library", json!({}));
    assert_eq!((&second["already"], &second["total"]), (&json!(true), &json!(1)), "the first goes on");
    app.ok("stop_update", json!({}));

    // The settings: m0 is in a, m1 in a and b, m2 in none.
    let all = |only: Value, not: Value| {
        app.ok("set", json!({ "values": { "update_only": only, "update_not": not } }));
        asked(json!({}))
    };
    assert_eq!(all(json!([]), json!([])), 3);
    assert_eq!(all(json!([a]), json!([])), 2);
    assert_eq!(all(json!([]), json!([b])), 2);
    assert_eq!(all(json!([a]), json!([b])), 1, "left out counts more than included");
    assert_eq!(all(json!([0]), json!([])), 1, "those in none");
    assert_eq!(all(json!([]), json!([0])), 2);
    assert_eq!(all(json!([99]), json!([98])), 3, "categories that were removed don't count");
    assert_eq!(all(json!([]), json!([a, b, 0])), 0);
    assert_eq!(asked(json!({ "category": b })), 1, "the open category, whatever the settings say");
    all(json!([b]), json!([]));

    app.ok("categorize", json!({ "manga": [m[1]], "remove": [a] }));
    app.ok("remove_category", json!({ "category": b }));
    assert_eq!(ids(&library(json!({ "category": b }))).len(), 0);
    assert_eq!(app.ok("categories", json!({}))["none"], 2);
    assert_eq!(library(json!({}))["total"], 3, "the manga stay");
    assert_eq!(asked(json!({})), 3, "nothing is named any more");
    app.ok("remove_category", json!({ "category": a }));
    let without = library(json!({ "tab": 0 }));
    assert_eq!((ids(&without).len(), &without["tabs"]), (3, &json!([])));
}
