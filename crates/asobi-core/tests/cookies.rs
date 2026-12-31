//! Deleting cookies from the interface: in the file too, and for good.

mod app;
use app::*;
use serde_json::{json, Value};

#[test]
fn deleted_cookies_do_not_come_back() {
    let (app, _) = opened("cookies", PILL);
    let cookie = |domain: &str| json!({ "name": "login", "value": "1", "domain": domain, "hostOnly": false, "path": "/", "expires": 4_000_000_000_i64 });
    let file = json!([cookie("mangapill.com"), cookie("site.example")]).to_string();
    let app = app.restart_after(|dir| std::fs::write(dir.join("cookies.json"), file).unwrap());
    let kept = |app: &App| -> Vec<Value> {
        let list: Vec<Value> = serde_json::from_slice(&std::fs::read(app.dir.join("cookies.json")).unwrap()).unwrap();
        list.into_iter().map(|c| c["domain"].clone()).collect()
    };
    assert_eq!(app.error("delete_cookies", json!({ "package": "org.example.none" })), "not_installed");
    assert_eq!(kept(&app).len(), 2);
    assert_eq!(app.ok("delete_cookies", json!({ "package": PILL }))["count"], 1);
    assert_eq!(kept(&app), ["site.example"]);
    assert_eq!(app.ok("delete_cookies", json!({ "package": PILL }))["count"], 0);
    let app = app.restart();
    assert_eq!(app.ok("delete_cookies", json!({}))["count"], 1);
    assert_eq!(kept(&app), Vec::<Value>::new());
}
