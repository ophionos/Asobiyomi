//! Who looks up the names of sites, and what the app calls itself.

mod app;
use app::*;
use serde_json::{json, Value};

#[test]
fn a_service_for_names() {
    let app = App::new("names");
    let now = || asobi_net::names().map(|n| n.service.clone());
    assert_eq!(now(), None, "off at first");
    let mut all = Vec::new();
    for number in 1..=3 {
        app.ok("set", json!({ "values": { "dns": number } }));
        let names = asobi_net::names().unwrap();
        assert!(names.service.starts_with("https://") && names.at.len() > 1, "{names:?}");
        all.push(names.service.clone());
    }
    all.dedup();
    assert_eq!(all.len(), 3);
    let last = now();
    asobi_net::look_up_names(None);
    let app = app.restart();
    app.ok("ping", json!({}));
    assert_eq!(now(), last, "also after a start");
    // One that a newer version may have had.
    app.ok("set", json!({ "values": { "dns": 99 } }));
    assert_eq!(now(), None);
    app.ok("set", json!({ "values": { "dns": 1 } }));
    app.ok("reset_settings", json!({}));
    assert_eq!(now(), None);
}

/// What extensions and the store list were asked as.
fn sent(app: &App, source: &Value, words: &str) -> [Vec<String>; 2] {
    let file = app.dir.join("test-sites/agents");
    let during = |ask: &dyn Fn()| -> Vec<String> {
        std::fs::write(&file, "").unwrap();
        ask();
        std::fs::read_to_string(&file).unwrap().lines().map(String::from).collect()
    };
    // Other words each time: a list that was fetched is kept.
    let by_extension = during(&|| drop(app.ask("browse", json!({ "source": source, "list": "search", "query": words }))));
    [by_extension, during(&|| drop(app.ok("extensions", json!({ "refresh": true }))))]
}

#[test]
fn another_user_agent() {
    let (app, _) = opened("agent", PILL);
    let source = app.from_extensions()[0]["id"].clone();
    let text = |app: &App| app.ok("user_agent", json!({}))["text"].as_str().unwrap().to_string();
    let all_are = |app: &App, words: &str, agent: &str| {
        for agents in sent(app, &source, words) {
            assert!(!agents.is_empty() && agents.iter().all(|a| a == agent), "{words}: {agents:?}");
        }
    };
    let ours = text(&app);
    assert_eq!(app.ok("user_agent", json!({}))["own"], false);
    all_are(&app, "one", &ours);

    for broken in ["", "  ", "a\nb", "ä", "()", &"a".repeat(301)] {
        assert_eq!(app.error("user_agent", json!({ "text": broken })), "bad_user_agent", "{broken}");
    }
    assert_eq!(text(&app), ours);
    // The extension is open already, and hears of it.
    assert_eq!(app.ok("user_agent", json!({ "text": " Invented/1.0 (Test) " }))["own"], true);
    all_are(&app, "two", "Invented/1.0 (Test)");

    let app = app.restart();
    assert_eq!(text(&app), "Invented/1.0 (Test)");
    assert_eq!(app.ok("user_agent", json!({ "reset": true }))["own"], false);
    all_are(&app, "three", &ours);
}
