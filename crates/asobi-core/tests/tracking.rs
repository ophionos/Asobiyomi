//! What is read here goes into the user's list at a tracking service.

mod app;
use app::*;
use asobi_testsites::tracking::{put, CODE, NAME, PASSWORD, TOKEN};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::time::{Duration, Instant};

/// The user's list at the invented AniList.
fn list(app: &App) -> Value {
    std::fs::read(app.dir.join("test-sites/list.json")).map_or(json!({}), |b| serde_json::from_slice(&b).unwrap())
}

fn until(app: &App, what: &str, fits: impl Fn(&App) -> bool) {
    let started = Instant::now();
    while !fits(app) {
        assert!(started.elapsed() < Duration::from_secs(10), "{what}: {}", list(app));
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn waiting(app: &App) -> i64 {
    app.ok("trackers", json!({}))["trackers"][0]["waiting"].as_i64().unwrap()
}

#[test]
fn what_is_read_goes_into_the_list() {
    let (app, _) = opened("tracking", DEX);
    let manga = app.ok("browse", json!({ "source": app.ok("sources", json!({}))["sources"].as_array().unwrap().iter()
        .find(|s| s["language"] == "en").unwrap()["id"], "list": "popular" }))["manga"][0]["id"].clone();
    // From the first to the newest: chapter 1 is `chapters[0]`.
    let mut chapters: Vec<Value> = app.ok("manga", json!({ "id": manga }))["chapters"].as_array().unwrap().iter().map(|c| c["id"].clone()).collect();
    chapters.reverse();
    let one = |facts: Value| {
        let mut all = json!({ "manga": manga, "service": "anilist" });
        all.as_object_mut().unwrap().extend(facts.as_object().unwrap().clone());
        all
    };
    let read = |app: &App, n: usize| drop(app.ok("progress", json!({ "chapter": chapters[n - 1], "page": 39, "finished": true, "seconds": 1 })));
    let there = |app: &App, id: &str| list(app)[id]["progress"].as_i64();

    assert_eq!(app.error("track_find", json!({ "service": "anilist", "query": "x" })), "not_logged_in");
    assert_eq!(app.error("track_find", json!({ "service": "other", "query": "x" })), "bad_request");
    assert_eq!(app.error("track_login", json!({ "service": "anilist", "token": "wrong" })), "login_ended");
    assert_eq!(app.ok("track_login", json!({ "service": "anilist", "token": format!(" {TOKEN}\n") }))["user"], "Reader");
    let found = app.ok("track_find", json!({ "service": "anilist", "query": "x" }))["found"].clone();
    assert_eq!((found.as_array().unwrap().len(), &found[0]["title"]), (5, &json!("Listed manga 101")));
    assert_eq!(app.error("track", one(json!({ "id": 999 }))), "not_found");

    // Not in the list yet: it is added with what was read here.
    // Chapter 20 was only looked into.
    read(&app, 2);
    read(&app, 20);
    let t = app.ok("track", one(json!({ "id": 102 })))["tracks"][0].clone();
    assert_eq!((&t["status"], &t["read"], &t["total"]), (&json!("reading"), &json!(2.0), &json!(500)));
    until(&app, "added", |a| there(a, "102") == Some(2));
    assert_eq!(list(&app)["102"]["status"], "CURRENT");
    assert!(list(&app)["102"]["startedAt"]["year"].as_i64() > Some(2025));

    // Reading on. An older one changes nothing.
    read(&app, 4);
    until(&app, "read on", |a| there(a, "102") == Some(4));
    read(&app, 3);
    app.ok("read", json!({ "chapters": [chapters[0]], "on": true }));
    assert_eq!((waiting(&app), there(&app, "102")), (0, Some(4)));
    // In incognito mode nobody hears of it.
    app.ok("incognito", json!({ "on": true }));
    read(&app, 9);
    app.ok("read", json!({ "chapters": [chapters[8]], "on": true }));
    app.ok("incognito", json!({ "on": false }));
    // Nor when only the extension is incognito.
    app.ok("incognito", json!({ "package": DEX, "on": true }));
    read(&app, 9);
    app.ok("read", json!({ "chapters": [chapters[8]], "on": true }));
    app.ok("incognito", json!({ "package": DEX, "on": false }));
    assert_eq!(waiting(&app), 0);

    // Read further on the site, and given a score there: neither is lost.
    let mut there_now = list(&app);
    there_now["102"]["progress"] = 7.into();
    there_now["102"]["score"] = 80.into();
    put(&app.dir.join("test-sites/list.json"), &there_now);
    read(&app, 6);
    until(&app, "taken over", |a| waiting(a) == 0);
    let t = app.ok("tracks", json!({ "manga": manga }))["tracks"][0].clone();
    assert_eq!((&t["read"], &t["score"], there(&app, "102")), (&json!(7.0), &json!(80), Some(7)));

    // Without a network it waits, also over a restart.
    std::fs::write(app.dir.join("test-sites/offline"), "").unwrap();
    read(&app, 8);
    until(&app, "waits", |a| waiting(a) == 1);
    std::thread::sleep(Duration::from_millis(100));
    let app = app.restart_after(|dir| std::fs::remove_file(dir.join("test-sites/offline")).unwrap());
    until(&app, "told later", |a| there(a, "102") == Some(8) && waiting(a) == 0);
    assert_eq!(list(&app)["102"]["score"], 80);

    // By hand, also backwards.
    app.ok("track_set", one(json!({ "read": 5, "score": 60, "status": "on_hold" })));
    until(&app, "set by hand", |a| there(a, "102") == Some(5));
    assert_eq!((&list(&app)["102"]["status"], &list(&app)["102"]["score"]), (&json!("PAUSED"), &json!(60)));
    app.ok("track_set", one(json!({ "status": "completed" })));
    until(&app, "completed", |a| there(a, "102") == Some(500));
    assert_eq!(app.error("track_set", one(json!({ "status": "lost" }))), "bad_request");

    // The days, and who may see it.
    let track = |app: &App| app.ok("tracks", json!({ "manga": manga, "refresh": true }))["tracks"][0].clone();
    let t = app.ok("track_set", one(json!({ "started": "2026-02-28", "finished": "2026-03-01", "private": true })))["tracks"][0].clone();
    assert_eq!((&t["started"], &t["finished"], &t["undated"], &t["private"]), (&json!("2026-02-28"), &json!("2026-03-01"), &json!(true), &json!(true)));
    until(&app, "days", |a| waiting(a) == 0 && list(a)["102"]["private"] == true);
    assert_eq!(list(&app)["102"]["startedAt"], json!({ "year": 2026, "month": 2, "day": 28 }));
    assert_eq!(list(&app)["102"]["completedAt"], json!({ "year": 2026, "month": 3, "day": 1 }));
    assert_eq!(app.error("track_set", one(json!({ "started": "2026-03-02" }))), "bad_days");
    assert_eq!(app.error("track_set", one(json!({ "started": "2026-02-30" }))), "bad_request");
    app.ok("track_set", one(json!({ "started": null, "finished": null, "private": false })));
    until(&app, "no days", |a| waiting(a) == 0 && list(a)["102"]["private"] == false);
    assert_eq!(list(&app)["102"]["startedAt"]["year"], Value::Null);
    // Changed on the site.
    let mut there_now = list(&app);
    there_now["102"]["private"] = true.into();
    there_now["102"]["startedAt"] = json!({ "year": 2025, "month": 12, "day": 31 });
    put(&app.dir.join("test-sites/list.json"), &there_now);
    assert_eq!((&track(&app)["started"], &track(&app)["finished"], &track(&app)["private"]), (&json!("2025-12-31"), &Value::Null, &json!(true)));

    // Another entry that is ahead: it stays as it is, and is asked again on request.
    put(&app.dir.join("test-sites/list.json"), &json!({ "103": { "id": 1103, "status": "CURRENT", "progress": 90, "score": 0 } }));
    let t = app.ok("track", one(json!({ "id": 103 })))["tracks"].clone();
    assert_eq!((t.as_array().unwrap().len(), &t[0]["read"], &t[0]["waiting"]), (1, &json!(90.0), &json!(false)));
    put(&app.dir.join("test-sites/list.json"), &json!({ "103": { "id": 1103, "status": "DROPPED", "progress": 91, "score": 0 } }));
    let t = app.ok("tracks", json!({ "manga": manga, "refresh": true }))["tracks"][0].clone();
    assert_eq!((&t["read"], &t["status"]), (&json!(91.0), &json!("dropped")));

    // Asked too often: it waits.
    put(&app.dir.join("test-sites/list.json"), &json!({ "busy": true }));
    read(&app, 95);
    until(&app, "busy", |a| waiting(a) == 1);
    put(&app.dir.join("test-sites/list.json"), &json!({ "103": { "id": 1103, "status": "CURRENT", "progress": 91, "score": 0 } }));
    let app = app.restart();
    until(&app, "no longer busy", |a| there(a, "103") == Some(95));

    // Out of the list, and out of the account.
    assert_eq!(app.ok("untrack", one(json!({ "there": true })))["tracks"], json!([]));
    assert_eq!(list(&app), json!({}));
    app.ok("track", one(json!({ "id": 101 })));
    until(&app, "linked again", |a| waiting(a) == 0);
    app.ok("track_logout", json!({ "service": "anilist" }));
    read(&app, 100);
    assert_eq!((waiting(&app), &app.ok("trackers", json!({}))["trackers"][0]["user"]), (1, &Value::Null));
    // The service ends a login: that is said, and the next one goes on.
    let app = app.restart_after(|dir| {
        std::fs::write(dir.join("accounts.json"), json!({ "anilist": { "token": "old", "user": "Reader" } }).to_string()).unwrap();
    });
    until(&app, "ended", |a| a.ok("trackers", json!({}))["trackers"][0]["ended"] == true);
    app.ok("track_login", json!({ "service": "anilist", "token": TOKEN }));
    until(&app, "logged in again", |a| there(a, "101") == Some(100));

    let log = std::fs::read_to_string(app.dir.join("log.txt")).unwrap_or_default();
    assert!(!log.contains(TOKEN), "a login is in the log");
}

/// As a browser asks. The whole answer.
fn visit(address: &str, method: &str, body: &str) -> String {
    let (host, path) = address.split_once('/').unwrap();
    let mut phone = std::net::TcpStream::connect(host).unwrap();
    // In two pieces, as they may come.
    write!(phone, "{method} /{path} HTTP/1.1\r\nHost: {host}\r\ncontent-length: {}\r\n\r\n", body.len()).unwrap();
    std::thread::sleep(Duration::from_millis(50));
    let _ = phone.write_all(body.as_bytes());
    let mut answer = String::new();
    let _ = phone.read_to_string(&mut answer);
    answer
}

fn closes(address: &str) {
    let started = Instant::now();
    while std::net::TcpStream::connect(address.split_once('/').unwrap().0).is_ok() {
        assert!(started.elapsed() < Duration::from_secs(5), "it stays open");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_phone_logs_in() {
    let app = App::new("door");
    let words = json!({ "title": "Log in <now>", "open": "Open", "paste": "Paste", "button": "Send", "sent": "Look at the console" });
    let ask = || app.core.request(&json!({ "request": "track_door", "service": "anilist", "words": words }).to_string());
    let id = ask();
    let door = app.wait(id);
    assert_eq!(door["event"], "part", "{door}");
    let address = door["address"].as_str().unwrap();
    // One that says nothing holds up nobody.
    let _silent = std::net::TcpStream::connect(address.split_once('/').unwrap().0).unwrap();
    let page = visit(address, "GET", "");
    assert!(page.starts_with("HTTP/1.1 200") && page.contains("Log in &lt;now&gt;") && page.contains("anilist.co/api/v2/oauth/authorize"), "{page}");
    let other = format!("{}/12345", address.split_once('/').unwrap().0);
    assert!(visit(&other, "GET", "").starts_with("HTTP/1.1 404"));
    assert!(visit(&other, "POST", &format!("login={TOKEN}")).starts_with("HTTP/1.1 404"));

    assert!(visit(address, "POST", "login=+").contains("<form"), "nothing was pasted: the form again");
    assert!(visit(address, "POST", "login=wrong").contains("Look at the console"));
    let refused = app.wait(id);
    assert_eq!((&refused["event"], &refused["error"]), (&json!("part"), &json!("login_ended")));
    visit(address, "POST", &format!("login=https%3A%2F%2Fanilist.co%2Fapi%2Fv2%2Foauth%2Fpin%23access_token%3D{TOKEN}%26expires_in%3D9%0D%0A"));
    let done = app.wait(id);
    assert_eq!((&done["event"], &done["user"]), (&json!("done"), &json!("Reader")));
    closes(address);

    // The screen was left, or another one was opened instead.
    let (first, second) = (ask(), ask());
    let address = app.wait(second)["address"].as_str().unwrap().to_string();
    app.core.cancel(first);
    app.core.cancel(second);
    closes(&address);
    assert!(!std::fs::read_to_string(app.dir.join("log.txt")).unwrap_or_default().contains(TOKEN));
}

#[test]
fn a_login_is_renewed() {
    let (app, _) = opened("mal", DEX);
    let file = app.dir.join("test-sites/mal.json");
    let known = |app: &App| -> Value { serde_json::from_slice(&std::fs::read(app.dir.join("test-sites/mal.json")).unwrap()).unwrap() };
    let source = app.ok("sources", json!({}))["sources"].as_array().unwrap().iter().find(|s| s["language"] == "en").unwrap()["id"].clone();
    let manga = app.ok("browse", json!({ "source": source, "list": "popular" }))["manga"][0]["id"].clone();
    let mut chapters: Vec<Value> = app.ok("manga", json!({ "id": manga }))["chapters"].as_array().unwrap().iter().map(|c| c["id"].clone()).collect();
    chapters.reverse();
    let read = |app: &App, n: usize| drop(app.ok("progress", json!({ "chapter": chapters[n - 1], "page": 39, "finished": true, "seconds": 1 })));
    let there = |app: &App| known(app)["list"]["202"]["num_chapters_read"].as_i64();
    let login = |app: &App, code: &str| {
        let id = app.core.request(&json!({ "request": "track_door", "service": "myanimelist", "words": {} }).to_string());
        let address = app.wait(id)["address"].as_str().unwrap().to_string();
        assert!(visit(&address, "GET", "").contains("code_challenge="));
        visit(&address, "POST", &format!("login=http%3A%2F%2Flocalhost%2Foauth%3Fcode%3D{code}"));
        let answer = app.wait(id);
        app.core.cancel(id);
        answer
    };
    assert_eq!(login(&app, "wrong")["error"], "login_ended");
    assert_eq!(login(&app, "wr%26ong")["error"], "login_ended");
    assert_eq!(login(&app, CODE)["user"], "Reader");
    let found = app.ok("track_find", json!({ "service": "myanimelist", "query": "a & b" }))["found"].clone();
    assert_eq!((found.as_array().unwrap().len(), &found[0]["year"]), (4, &json!(2001)), "the novel is left out");

    read(&app, 1);
    let one = |facts: Value| {
        let mut all = json!({ "manga": manga, "service": "myanimelist" });
        all.as_object_mut().unwrap().extend(facts.as_object().unwrap().clone());
        all
    };
    app.ok("track", one(json!({ "id": 202 })));
    until(&app, "added", |a| there(a) == Some(1));
    app.ok("track_set", one(json!({ "score": 80, "status": "rereading" })));
    until(&app, "set by hand", |a| known(a)["list"]["202"]["is_rereading"] == true);
    assert_eq!(known(&app)["list"]["202"]["score"], 8);
    let t = app.ok("tracks", json!({ "manga": manga, "refresh": true }))["tracks"][0].clone();
    assert_eq!((&t["status"], &t["score"]), (&json!("rereading"), &json!(80)));

    // It has days, but no way to remove one, and no private entries.
    let t = app.ok("track_set", one(json!({ "started": "2026-02-28", "private": true })))["tracks"][0].clone();
    assert_eq!((&t["started"], &t["undated"], t.get("private")), (&json!("2026-02-28"), &json!(false), None));
    until(&app, "a day", |a| known(a)["list"]["202"]["start_date"] == "2026-02-28");
    assert_eq!(app.ok("tracks", json!({ "manga": manga, "refresh": true }))["tracks"][0]["started"], "2026-02-28");
    assert_eq!(app.error("track_set", one(json!({ "started": null }))), "bad_request");

    // The token has expired: it is renewed, and nobody notices.
    let mut now = known(&app);
    let before = now["login"].as_i64().unwrap();
    now["expired"] = true.into();
    put(&file, &now);
    read(&app, 2);
    until(&app, "renewed", |a| there(a) == Some(2));
    assert_eq!(known(&app)["login"], before + 1);
    // Half of its time is over: renewed before it expires.
    let app = app.restart_after(|dir| {
        let file = dir.join("accounts.json");
        let mut accounts: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        accounts["myanimelist"]["until"] = 1.into();
        std::fs::write(file, accounts.to_string()).unwrap();
    });
    read(&app, 3);
    until(&app, "renewed again", |a| there(a) == Some(3));
    assert_eq!(known(&app)["login"], before + 2);

    // Not used for too long: the service no longer renews it.
    let mut now = known(&app);
    now["login"] = 50.into();
    put(&file, &now);
    read(&app, 4);
    let mal = |a: &App| a.ok("trackers", json!({}))["trackers"][1].clone();
    until(&app, "ended", |a| mal(a)["ended"] == true);
    assert_eq!((&mal(&app)["waiting"], &mal(&app)["user"]), (&json!(1), &json!("Reader")));
    assert_eq!(login(&app, CODE)["user"], "Reader");
    until(&app, "sent after all", |a| there(a) == Some(4));
    app.ok("untrack", one(json!({ "there": true })));
    assert_eq!(known(&app)["list"]["202"], Value::Null);

    let log = std::fs::read_to_string(app.dir.join("log.txt")).unwrap_or_default();
    assert!(!log.contains(TOKEN) && !log.contains(CODE) && !log.contains("refresh-"), "a login is in the log");
}

#[test]
fn a_name_and_a_password_log_in() {
    let (app, _) = opened("mangaupdates", DEX);
    let file = app.dir.join("test-sites/mu.json");
    let known = |app: &App| -> Value {
        std::fs::read(app.dir.join("test-sites/mu.json")).map_or(json!({}), |b| serde_json::from_slice(&b).unwrap())
    };
    let source = app.ok("sources", json!({}))["sources"].as_array().unwrap().iter().find(|s| s["language"] == "en").unwrap()["id"].clone();
    let manga = app.ok("browse", json!({ "source": source, "list": "popular" }))["manga"][0]["id"].clone();
    let mut chapters: Vec<Value> = app.ok("manga", json!({ "id": manga }))["chapters"].as_array().unwrap().iter().map(|c| c["id"].clone()).collect();
    chapters.reverse();
    let read = |app: &App, n: usize| drop(app.ok("progress", json!({ "chapter": chapters[n - 1], "page": 39, "finished": true, "seconds": 1 })));
    let one = |facts: Value| {
        let mut all = json!({ "manga": manga, "service": "mangaupdates" });
        all.as_object_mut().unwrap().extend(facts.as_object().unwrap().clone());
        all
    };
    let mu = |a: &App| a.ok("trackers", json!({}))["trackers"][2].clone();
    let id = 70_000_000_302_i64;
    let there = |app: &App| {
        let item = known(app)["list"][id.to_string()].clone();
        (item["list"].as_i64(), item["chapter"].as_i64())
    };
    let with = |change: &dyn Fn(&mut Value)| {
        let mut now = known(&app);
        change(&mut now);
        put(&file, &now);
    };

    // Its password must not go through the page for a phone.
    assert_eq!(app.error("track_door", json!({ "service": "mangaupdates", "words": {} })), "bad_request");
    assert_eq!((&mu(&app)["password"], &mu(&app)["rereads"]), (&json!(true), &json!(false)));
    let login = |user: &str, password: &str| json!({ "service": "mangaupdates", "user": user, "password": password });
    for (user, password) in [(NAME, "wrong"), (NAME, PASSWORD.trim()), ("", PASSWORD), (NAME, "")] {
        assert_eq!(app.error("track_login", login(user, password)), "login_ended");
    }
    assert_eq!(app.ok("track_login", login("Reader ", PASSWORD))["user"], NAME);
    let agents = app.dir.join("test-sites/agents");
    std::fs::write(&agents, "").unwrap();
    let found = app.ok("track_find", json!({ "service": "mangaupdates", "query": "a \"b\"" }))["found"].clone();
    let sent = std::fs::read_to_string(&agents).unwrap();
    assert!(sent.starts_with("Asobiyomi/") && sent.contains(" (+https://github.com/ophionos/Asobiyomi)"), "{sent}");
    assert_eq!(found[1], json!({ "id": id, "title": "Manga \"302\"", "cover": "https://cdn.example/cover.jpg", "kind": "manhwa", "year": 2003, "chapters": 0 }));
    assert_eq!(app.error("track", one(json!({ "id": 999 }))), "not_found");

    // Not in a list yet: added with what was read. Nobody gave it a score, so none is sent.
    read(&app, 2);
    app.ok("track", one(json!({ "id": id })));
    until(&app, "added", |a| there(a) == (Some(0), Some(2)));
    until(&app, "told", |a| mu(a)["waiting"] == 0);
    assert_eq!(known(&app)["changes"], json!(["POST lists/series"]));

    // In a list of the user's own, and given a score on the site: both stay. The next change waits five seconds.
    with(&|now| {
        now["list"][id.to_string()]["list"] = 101.into();
        now["ratings"] = json!({ id.to_string(): 7.5 });
    });
    let started = Instant::now();
    read(&app, 3);
    until(&app, "read on", |a| there(a) == (Some(101), Some(3)));
    assert!(started.elapsed() > Duration::from_secs(3), "too quick for the site");
    // The site has it a moment before the app knows that. Until then, asking again leaves ours as it is.
    until(&app, "told of it", |a| mu(a)["waiting"] == 0);
    let t = app.ok("tracks", json!({ "manga": manga, "refresh": true }))["tracks"][0].clone();
    assert_eq!((&t["status"], &t["score"], &t["read"], &t["total"]), (&json!("reading"), &json!(75), &json!(3.0), &json!(0)));
    assert_eq!(known(&app)["changes"], json!(["POST lists/series", "POST lists/series/update"]));

    // By hand: another list, and another score.
    assert_eq!(app.error("track_set", one(json!({ "status": "rereading" }))), "bad_request");
    app.ok("track_set", one(json!({ "status": "on_hold", "score": 80 })));
    until(&app, "set by hand", |a| known(a)["ratings"][id.to_string()] == 8.0);
    assert_eq!(there(&app), (Some(4), Some(3)));
    app.ok("track_set", one(json!({ "status": "dropped", "score": 0 })));
    until(&app, "no score", |a| known(a)["ratings"][id.to_string()].is_null());
    assert_eq!(there(&app), (Some(3), Some(3)));

    // Too quick: it waits, and is not dropped.
    with(&|now| now["quick"] = true.into());
    let app = app.restart();
    read(&app, 4);
    until(&app, "refused", |a| known(a)["refused"] == true);
    assert_eq!((&mu(&app)["waiting"], there(&app)), (&json!(1), (Some(3), Some(3))));

    // The login ends. What was read is sent after the next one.
    let mut now = known(&app);
    (now["quick"], now["expired"]) = (false.into(), true.into());
    put(&app.dir.join("test-sites/mu.json"), &now);
    let app = app.restart();
    until(&app, "ended", |a| mu(a)["ended"] == true);
    app.ok("track_login", login(NAME, PASSWORD));
    until(&app, "sent after all", |a| there(a) == (Some(3), Some(4)));
    until(&app, "told", |a| mu(a)["waiting"] == 0);
    app.ok("untrack", one(json!({ "there": true })));
    assert_eq!(there(&app), (None, None));

    for file in ["log.txt", "accounts.json"] {
        let text = std::fs::read_to_string(app.dir.join(file)).unwrap_or_default();
        assert!(!text.contains(PASSWORD.trim()) && (file != "log.txt" || !text.contains(TOKEN)), "a login is in {file}");
    }
}
