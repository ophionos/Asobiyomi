//! From adding a store to reading a page, through the same requests as the interface.

mod app;
use app::*;
use asobi_core::{Core, Platform};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

#[test]
fn from_a_store_to_a_page() {
    let app = App::new("all");
    assert_eq!(app.ok("ping", json!({}))["library"], "ok");
    assert_eq!(app.ok("sources", json!({}))["sources"], json!([]));
    assert_eq!(app.ok("add_store", json!({ "url": ADDRESS }))["name"], "Test store");
    assert_eq!(app.error("add_store", json!({ "url": ADDRESS })), "known_store");
    assert_eq!(app.error("add_store", json!({ "url": "https://nowhere.example/x" })), "http");
    assert_eq!((app.state(DEX).as_str(), app.state("org.example.old").as_str()), ("available", "too_old"));
    assert_eq!(app.install("org.example.old")["error"], "lib_version");
    assert_eq!(app.install("org.example.none")["error"], "not_found");
    for package in [DEX, PILL, SUSHI, JUMP] {
        let e = app.install(package);
        assert_eq!(e["event"], "done", "{package}: {e}");
        assert_eq!(app.state(package), "installed");
    }

    // Everything must still be there after a restart.
    let app = app.restart();
    let sources = app.ok("sources", json!({}))["sources"].as_array().unwrap().clone();
    assert!(sources.len() > 10);
    let mut read = 0;
    for package in [DEX, PILL, SUSHI, JUMP] {
        let source = sources.iter().find(|s| s["package"] == package && (s["language"] == "en" || package == JUMP)).unwrap();
        let id = source["id"].as_i64().unwrap();
        assert!(app.ok("filters", json!({ "source": id }))["filters"].is_array());
        let list = app.ok("browse", json!({ "source": id, "list": "popular", "page": 1 }));
        let found = app.ok("browse", json!({ "source": id, "list": "search", "query": "title", "page": 1 }));
        assert!(!found["manga"].as_array().unwrap().is_empty(), "{package}: search");
        let manga = list["manga"][0]["id"].as_i64().unwrap();
        let before = app.ok("manga", json!({ "id": manga }));
        assert_eq!((&before["complete"], &before["next"]), (&json!(false), &json!(null)));
        let after = app.ok("manga", json!({ "id": manga, "refresh": true }));
        assert_eq!((&after["complete"], &after["installed"]), (&json!(true), &json!(true)));
        let chapters = after["chapters"].as_array().unwrap();
        assert_eq!(after["next"]["id"], chapters.last().unwrap()["id"], "the oldest comes first");
        // The other order, which the next visit still has, and back.
        let ids = |answer: &Value| answer["chapters"].as_array().unwrap().iter().map(|c| c["id"].as_i64().unwrap()).collect::<Vec<_>>();
        let turned: Vec<i64> = ids(&after).into_iter().rev().collect();
        assert_eq!(ids(&app.ok("flags", json!({ "manga": manga, "chapters": 1 }))), turned);
        let again = app.ok("manga", json!({ "id": manga }));
        assert_eq!((ids(&again), &again["next"]), (turned, &after["next"]), "what to read next stays");
        assert_eq!(ids(&app.ok("flags", json!({ "manga": manga, "chapters": 0 }))), ids(&after));
        assert!(chapters.iter().all(|c| c["number"].as_f64().unwrap() >= 0.0), "{package}: {}", chapters[0]);
        assert!(!app.image(json!({ "kind": "cover", "manga": manga })).is_empty());

        let first = after["next"]["id"].as_i64().unwrap();
        let pages = app.ok("pages", json!({ "chapter": first }));
        assert_eq!((&pages["count"], &pages["previous"]), (&json!(40), &json!(null)));
        assert!(!pages["next"].is_null());
        let page = app.image(json!({ "kind": "page", "chapter": first, "index": 3 }));
        assert_eq!(app.image(json!({ "kind": "page", "chapter": first, "index": 3 })), page);
        assert_eq!(app.image(json!({ "kind": "page", "chapter": first, "index": 3, "fresh": true })), page);
        assert_eq!(app.error("image", json!({ "kind": "page", "chapter": first, "index": 99 })), "source");

        app.ok("progress", json!({ "chapter": first, "page": 12, "finished": false, "seconds": 30 }));
        assert_eq!(app.ok("manga", json!({ "id": manga }))["next"], json!({ "id": first, "name": after["next"]["name"], "page": 12 }));
        app.ok("progress", json!({ "chapter": first, "page": 39, "finished": true, "seconds": 30 }));
        assert_eq!(app.ok("manga", json!({ "id": manga }))["next"]["id"], pages["next"]["id"]);
        app.ok("favorite", json!({ "manga": manga, "on": true }));
        read += 1;
        assert_eq!(app.ok("history", json!({}))["history"].as_array().unwrap().len(), read);
    }

    // The library, and reading what the card has without the extension.
    let library = app.ok("library", json!({ "sort": "title" }));
    assert_eq!((library["library"].as_array().unwrap().len(), &library["total"]), (4, &json!(4)));
    assert_eq!(app.ok("library", json!({ "query": "dex" }))["library"].as_array().unwrap().len(), 1);
    let dex = app.ok("library", json!({ "query": "dex" }))["library"][0].clone();
    assert!(dex["last_read"].as_str().is_some_and(|name| !name.is_empty()) && dex["started"] == true, "{dex}");
    let manga = dex["id"].clone();
    app.ok("remove_extension", json!({ "package": DEX }));
    assert_eq!(app.state(DEX), "available");
    let left = app.ok("manga", json!({ "id": manga }));
    assert_eq!((&left["installed"], &left["source_name"]), (&json!(false), &json!("MangaDex")));
    assert!(!app.image(json!({ "kind": "cover", "manga": manga })).is_empty());
    assert_eq!(app.error("manga", json!({ "id": manga, "refresh": true })), "not_installed");
    assert!(!app.dir.join("extensions").join(format!("{DEX}.apk")).exists());

    let found = app.ok("history", json!({ "query": " DEX " }))["history"].clone();
    assert_eq!((found.as_array().unwrap().len(), &found[0]["manga"]), (1, &manga));
    assert_eq!(app.ok("history", json!({ "query": "no such title" }))["history"], json!([]));

    app.ok("forget", json!({ "chapter": found[0]["chapter"] }));
    assert_eq!(app.ok("history", json!({}))["history"].as_array().unwrap().len(), 3);
    app.ok("forget", json!({ "manga": manga }));
    assert_eq!(app.ok("history", json!({}))["history"].as_array().unwrap().len(), 3);
    app.ok("forget", json!({}));
    assert_eq!(app.ok("history", json!({}))["history"].as_array().unwrap().len(), 0);
    let marked: Vec<_> = left["chapters"].as_array().unwrap().iter().map(|c| c["id"].clone()).collect();
    app.ok("read", json!({ "chapters": marked, "on": true }));
    let all_read = app.ok("flags", json!({ "manga": manga, "chapters": 2, "reader": 4 }));
    assert_eq!((&all_read["unread"], &all_read["chapters"], &all_read["reader_flags"]), (&json!(0), &json!([]), &json!(4)));
    assert!(app.ok("space", json!({}))["pages"].as_u64().unwrap() > 0);
    app.ok("set", json!({ "values": { "card_megabytes": 500 } }));
    assert!(app.ok("space", json!({}))["pages"].as_u64().unwrap() > 0, "far below the limit");
    app.ok("reset_settings", json!({}));
    app.ok("clear_cache", json!({}));
    assert_eq!(app.ok("space", json!({}))["pages"], 0);
    app.ok("set", json!({ "values": { "a": 1 } }));
    let app = app.restart();
    assert_eq!(app.ok("settings", json!({}))["settings"], json!({ "a": 1 }));
}

#[test]
fn only_the_right_file_is_installed() {
    let app = App::new("signatures");
    app.ok("add_store", json!({ "url": ADDRESS }));
    let list = app.dir.join("test-sites/index.min.json");
    let apks = app.dir.join("test-sites/apk");
    let file = |name: &str| std::fs::read_dir(&apks).unwrap().map(|f| f.unwrap().path()).find(|p| p.to_string_lossy().contains(name)).unwrap();
    let nothing = |app: &App| {
        assert_eq!(std::fs::read_dir(app.dir.join("extensions")).unwrap().count(), 0);
        assert_eq!(app.ok("sources", json!({}))["sources"], json!([]));
    };

    // A changed APK.
    let good = std::fs::read(file("mangapill")).unwrap();
    let mut changed = good.clone();
    let middle = changed.len() / 3;
    changed[middle] ^= 1;
    std::fs::write(file("mangapill"), &changed).unwrap();
    assert_eq!(app.install(PILL)["error"], "wrong_signature");
    nothing(&app);
    // Cut off, and not an APK at all.
    for (bytes, code) in [(&good[..good.len() / 2], "damaged"), (b"<html>".as_slice(), "damaged")] {
        std::fs::write(file("mangapill"), bytes).unwrap();
        assert_eq!(app.install(PILL)["error"], code);
    }
    // Rightly signed, but it is another extension, or another version.
    std::fs::copy(file("mangadex"), file("mangapill")).unwrap();
    assert_eq!(app.install(PILL)["error"], "not_as_listed");
    std::fs::write(file("mangapill"), &good).unwrap();
    let original = std::fs::read(&list).unwrap();
    app.change_list(|l| l.as_array_mut().unwrap().iter_mut().for_each(|e| e["code"] = 999_999_999.into()));
    assert_eq!(app.install(PILL)["error"], "not_as_listed");
    nothing(&app);
    std::fs::write(&list, &original).unwrap();
    app.ok("extensions", json!({ "refresh": true }));

    // Signed by someone else than the store says.
    let repo = app.dir.join("test-sites/repo.json");
    let right = std::fs::read_to_string(&repo).unwrap();
    let mut wrong: Value = serde_json::from_str(&right).unwrap();
    wrong["meta"]["signingKeyFingerprint"] = "ab".repeat(32).into();
    app.ok("remove_store", json!({ "url": "https://store.example/repo.json" }));
    std::fs::write(&repo, wrong.to_string()).unwrap();
    app.ok("add_store", json!({ "url": ADDRESS }));
    assert_eq!(app.install(PILL)["error"], "other_signer");
    nothing(&app);

    // An update with another key: installed from the right store, then the store changes its key.
    app.ok("remove_store", json!({ "url": "https://store.example/repo.json" }));
    std::fs::write(&repo, &right).unwrap();
    app.ok("add_store", json!({ "url": ADDRESS }));
    assert_eq!(app.install(PILL)["event"], "done");
    app.change_list(|l| l.as_array_mut().unwrap().iter_mut().for_each(|e| e["code"] = 999_999_999.into()));
    assert_eq!(app.state(PILL), "update");
    app.asked();
    assert_eq!((app.ok("counts", json!({}))["extensions"].clone(), app.asked()), (json!(1), Vec::new()));
    app.ok("remove_store", json!({ "url": "https://store.example/repo.json" }));
    std::fs::write(&repo, wrong.to_string()).unwrap();
    app.ok("add_store", json!({ "url": ADDRESS }));
    assert_eq!(app.state(PILL), "installed", "no update from someone else");
    assert_eq!(app.ok("counts", json!({}))["extensions"], 0);
    assert_eq!(app.install(PILL)["error"], "other_signer");

    // Changed on the card after it was installed: it doesn't open.
    let source = app.ok("sources", json!({}))["sources"][0]["id"].clone();
    app.ok("browse", json!({ "source": source, "list": "popular" }));
    let app = {
        std::fs::write(app.dir.join("extensions").join(format!("{PILL}.apk")), &changed).unwrap();
        app.restart()
    };
    assert_eq!(app.error("browse", json!({ "source": source, "list": "popular", "fresh": true })), "extension_broken");
}

#[test]
fn a_file_put_on_the_card_by_hand_waits_for_permission() {
    let app = App::new("by-hand");
    let from = std::fs::read_dir(app.dir.join("test-sites/apk")).unwrap().map(|f| f.unwrap().path()).find(|p| p.to_string_lossy().contains("jump")).unwrap();
    std::fs::create_dir_all(app.dir.join("extensions")).unwrap();
    std::fs::copy(&from, app.dir.join("extensions/mine.apk")).unwrap();
    std::fs::write(app.dir.join("extensions/junk.apk"), b"junk").unwrap();
    assert_eq!(app.state("mine.apk"), "untrusted");
    assert_eq!(app.ok("sources", json!({}))["sources"], json!([]));
    for bad in ["../x.apk", "x.txt", "sdmc:/x.apk"] {
        assert_eq!(app.error("trust", json!({ "file": bad })), "bad_request");
    }
    assert_eq!(app.error("trust", json!({ "file": "junk.apk" })), "damaged");
    app.ok("trust", json!({ "file": "mine.apk" }));
    assert_eq!((app.state(JUMP).as_str(), app.state("mine.apk").as_str()), ("installed", "missing"));
    assert_eq!(app.ok("sources", json!({}))["sources"].as_array().unwrap().len(), 1);
}

#[test]
fn a_sources_settings_are_kept() {
    let app = App::new("settings");
    app.ok("add_store", json!({ "url": ADDRESS }));
    assert_eq!(app.install(DEX)["event"], "done");
    let sources = app.ok("sources", json!({}))["sources"].clone();
    let source = sources.as_array().unwrap().iter().find(|s| s["language"] == "en").unwrap()["id"].clone();
    let value = |e: &Value| e["preferences"].as_array().unwrap().iter().find(|p| p["key"] == "dataSaverV5_en").unwrap()["value"].clone();
    assert_eq!(value(&app.ok("preferences", json!({ "source": source }))), false);
    let changed = app.ok("set_preference", json!({ "source": source, "key": "dataSaverV5_en", "value": true }));
    assert_eq!(value(&changed), true);
    let app = app.restart();
    assert_eq!(value(&app.ok("preferences", json!({ "source": source }))), true);
    // An update keeps them too.
    assert_eq!(app.install(DEX)["event"], "done");
    assert_eq!(value(&app.ok("preferences", json!({ "source": source }))), true);
}

#[test]
fn leaving_a_screen_stops_its_image() {
    let app = App::new("cancel");
    app.ok("add_store", json!({ "url": ADDRESS }));
    assert_eq!(app.install(JUMP)["event"], "done");
    let source = app.ok("sources", json!({}))["sources"][0]["id"].clone();
    let manga = app.ok("browse", json!({ "source": source, "list": "popular" }))["manga"][0]["id"].clone();
    let chapter = app.ok("manga", json!({ "id": manga, "refresh": true }))["next"]["id"].clone();
    app.ok("pages", json!({ "chapter": chapter }));
    let ask = |i: i32| app.core.request(&json!({ "request": "image", "kind": "page", "chapter": chapter, "index": i }).to_string());
    let asked: Vec<_> = (0..10).map(ask).collect();
    let started = Instant::now();
    asked.iter().for_each(|id| app.core.cancel(*id));
    // Unscrambling ten pages would take seconds.
    assert!(!app.image(json!({ "kind": "page", "chapter": chapter, "index": 20 })).is_empty());
    println!("a page after ten cancelled ones: {:?}", started.elapsed());
    assert!(asked.iter().all(|id| app.core.take_bytes(*id).is_none()));
}

#[test]
fn an_update_that_fails_leaves_the_old_version_in_use() {
    let app = App::new("failed-update");
    app.ok("add_store", json!({ "url": ADDRESS }));
    assert_eq!(app.install(PILL)["event"], "done");
    let source = app.ok("sources", json!({}))["sources"][0]["id"].clone();
    // Nothing can be written under a folder's name.
    let in_the_way = app.dir.join(format!("extensions/{PILL}.apk.new"));
    std::fs::create_dir(&in_the_way).unwrap();
    assert_eq!(app.install(PILL)["error"], "storage");
    app.ok("browse", json!({ "source": source, "list": "popular" }));
    std::fs::remove_dir(&in_the_way).unwrap();
}

#[test]
fn a_file_that_was_being_replaced_is_found_again() {
    let app = App::new("replaced");
    app.ok("add_store", json!({ "url": ADDRESS }));
    assert_eq!(app.install(PILL)["event"], "done");
    let source = app.ok("sources", json!({}))["sources"][0]["id"].clone();
    app.ok("set", json!({ "values": { "theme": 2 } }));
    // As the power goes on a console, between removing the old file and renaming the new one.
    let App { core, dir } = app;
    drop(core);
    for name in ["settings.json", "stores.json", &format!("extensions/{PILL}.apk")] {
        std::fs::rename(dir.join(name), dir.join(format!("{name}.new"))).unwrap();
    }
    let app = App { core: Core::start(&dir, Platform::default()).unwrap(), dir };
    assert_eq!(app.ok("settings", json!({}))["settings"]["theme"], 2);
    assert_eq!(app.state(DEX), "available");
    app.ok("browse", json!({ "source": source, "list": "popular" }));
}

#[test]
fn a_store_removed_while_it_is_asked_stays_away() {
    let app = App::new("removed-store");
    app.ok("add_store", json!({ "url": ADDRESS }));
    assert!(app.ok("languages", json!({}))["languages"].as_array().unwrap().contains(&json!("ja")));
    std::fs::write(app.dir.join("test-sites/slow"), "").unwrap();
    let asked = app.core.request(r#"{"request":"extensions","refresh":true}"#);
    app.ok("remove_store", json!({ "url": "https://store.example/repo.json" }));
    assert_eq!(app.wait(asked)["extensions"], json!([]));
    assert_eq!(app.ok("languages", json!({}))["languages"], json!([]));
}

#[test]
fn a_store_that_does_not_answer_is_named_with_the_reason() {
    let app = App::new("failed-store");
    app.ok("add_store", json!({ "url": ADDRESS }));
    std::fs::remove_file(app.dir.join("test-sites/index.min.json")).unwrap();
    let failed = app.ok("extensions", json!({ "refresh": true }))["failed"].clone();
    assert_eq!(failed, json!([{ "name": "Test store", "error": "http", "detail": "404" }]));
}

#[test]
fn other_settings_ask_for_a_page_again() {
    let app = App::new("page-settings");
    app.ok("add_store", json!({ "url": ADDRESS }));
    assert_eq!(app.install(DEX)["event"], "done");
    let sources = app.ok("sources", json!({}))["sources"].clone();
    let source = sources.as_array().unwrap().iter().find(|s| s["language"] == "en").unwrap()["id"].clone();
    let manga = app.ok("browse", json!({ "source": source, "list": "popular" }))["manga"][0]["id"].clone();
    let chapter = app.ok("manga", json!({ "id": manga, "refresh": true }))["next"]["id"].clone();
    app.ok("pages", json!({ "chapter": chapter }));
    let page = json!({ "kind": "page", "chapter": chapter, "index": 0 });
    app.image(page.clone());
    // It is stored after it was sent.
    std::thread::sleep(Duration::from_millis(500));
    std::fs::write(app.dir.join("test-sites/offline"), "").unwrap();
    app.image(page.clone());
    app.ok("set_preference", json!({ "source": source, "key": "dataSaverV5_en", "value": true }));
    assert_eq!(app.error("image", page), "offline");
}

/// An extension with the first chapter of its first manga: where to ask for pages.
/// One after the other they took 10.1 and 10.5 seconds (#6).
#[test]
fn twenty_pages_of_a_slow_site() {
    for package in [PILL, JUMP] {
        let (app, chapter) = opened("twenty", package);
        app.slow(500);
        let started = Instant::now();
        let asked: Vec<_> = (0..20).map(|i| app.page(&chapter, i)).collect();
        let came = app.all(asked.clone());
        let took = started.elapsed();
        println!("20 pages of {package}, half a second each: {took:?}");
        assert!(came.iter().all(|e| e["event"] == "image"), "{came:?}");
        assert!(took < Duration::from_millis(3300), "{took:?}");
        let first: Vec<_> = came[..3].iter().map(|e| e["id"].as_u64().unwrap()).collect();
        assert!(asked[..3].iter().all(|id| first.contains(id)), "the first ones come first");
    }
}

#[test]
fn pages_wait_on_the_card_and_the_chapter_opens_without_the_site() {
    let (app, chapter) = opened("ahead", JUMP);
    app.slow(200);
    let ahead = |from: usize| app.core.request(&json!({ "request": "ahead", "chapter": chapter, "from": from, "count": 8 }).to_string());
    // The second takes the place of the first. A page that is on its way comes once, for both who want it.
    let (first, second) = (ahead(0), ahead(2));
    let now = app.page(&chapter, 3);
    let came = app.all(vec![first, now, second]);
    let ends: Vec<_> = came.iter().map(|e| e["error"].as_str().or(e["event"].as_str()).unwrap()).collect();
    assert_eq!(ends, ["cancelled", "image", "done"], "{came:?}");
    let pages: Vec<_> = (2..10).map(|i| app.image(json!({ "kind": "page", "chapter": chapter, "index": i }))).collect();
    std::thread::sleep(Duration::from_millis(300));
    std::fs::write(app.dir.join("test-sites/offline"), "").unwrap();
    let app = app.restart();
    assert_eq!(app.ok("pages", json!({ "chapter": chapter }))["count"], 40);
    for (i, page) in pages.iter().enumerate() {
        assert!(app.image(json!({ "kind": "page", "chapter": chapter, "index": i + 2 })) == *page);
    }
    assert_eq!(app.error("image", json!({ "kind": "page", "chapter": chapter, "index": 30 })), "offline");
    // A failure doesn't keep it from ending.
    assert_eq!(app.ok("ahead", json!({ "chapter": chapter, "from": 20, "count": 5 }))["event"], "done");
}

/// The list on the card names addresses that have ended.
#[test]
fn an_old_list_is_asked_for_again() {
    let (app, chapter) = opened("old-list", PILL);
    std::thread::sleep(Duration::from_millis(300));
    let app = {
        let folder = app.dir.join("cache/pages");
        let files = std::fs::read_dir(folder).unwrap().flat_map(|f| std::fs::read_dir(f.unwrap().path()).unwrap());
        let list = files.map(|f| f.unwrap().path()).find(|p| std::fs::read(p).unwrap().starts_with(b"[")).unwrap();
        let text = std::fs::read_to_string(&list).unwrap();
        std::fs::write(&list, text.replace("https://", "https://gone.invalid/")).unwrap();
        app.restart()
    };
    app.ok("pages", json!({ "chapter": chapter }));
    let came = app.all((0..6).map(|i| app.page(&chapter, i)).collect());
    assert!(came.iter().all(|e| e["event"] == "image"), "{came:?}");
}

#[test]
fn a_page_that_is_wanted_again_comes() {
    let (app, chapter) = opened("again", PILL);
    app.slow(200);
    for _ in 0..5 {
        let asked: Vec<_> = (0..8).map(|i| app.page(&chapter, i)).collect();
        std::thread::sleep(Duration::from_millis(50));
        asked.iter().for_each(|id| app.core.cancel(*id));
    }
    let two = vec![app.page(&chapter, 0), app.page(&chapter, 0)];
    let started = Instant::now();
    assert!(app.all(two).iter().all(|e| e["event"] == "image"));
    assert!(started.elapsed() < Duration::from_millis(900), "{:?}", started.elapsed());
}

/// Invented: 18,000 manga in one answer, 5,000 chapters in each (tools/make-big-site.py).
fn big(name: &str) -> (App, Value) {
    let app = App::new(name);
    let script = format!("{}/../../tools/make-big-site.py", env!("CARGO_MANIFEST_DIR"));
    assert!(std::process::Command::new("python3").arg(script).arg(app.dir.join("test-sites")).status().unwrap().success());
    app.ok("add_store", json!({ "url": ADDRESS }));
    assert_eq!(app.install(DEX)["event"], "done");
    let sources = app.ok("sources", json!({}))["sources"].clone();
    let source = sources.as_array().unwrap().iter().find(|s| s["language"] == "en").unwrap()["id"].clone();
    (app, source)
}

impl App {
    /// The addresses that were asked for since the last time.
    fn events(&self, facts: Value) -> Vec<Value> {
        let (id, started, mut events) = (self.core.request(&facts.to_string()), Instant::now(), Vec::new());
        while events.last().is_none_or(|e: &Value| e["event"] == "part") {
            assert!(started.elapsed() < Duration::from_secs(60), "no event came");
            match self.core.next_event() {
                Some(e) => events.extend(serde_json::from_str::<Value>(&e).ok().filter(|e| e["id"] == id)),
                None => std::thread::sleep(Duration::from_millis(1)),
            }
        }
        events
    }
}

#[test]
fn very_long_lists_come_in_parts() {
    let (app, source) = big("big");
    let started = Instant::now();
    let browse = json!({ "request": "browse", "source": source, "list": "popular", "page": 1, "parts": true });
    let list = app.events(browse.clone());
    println!("18,000 manga: {:?}", started.elapsed());
    let count = |events: &[Value], what: &str| events.iter().map(|e| e[what].as_array().unwrap().len()).sum::<usize>();
    assert_eq!((count(&list, "manga"), list.len()), (18000, 72));
    // Reading one is quick, even on a console.
    assert!(list.iter().all(|e| e["manga"].as_array().unwrap().len() <= 250));
    let started = Instant::now();
    let again = app.events(browse);
    println!("again: {:?}", started.elapsed());
    assert!(again.iter().zip(&list).all(|(a, b)| a["manga"] == b["manga"]) && again.len() == list.len());

    let manga = list[0]["manga"][0]["id"].clone();
    let started = Instant::now();
    let facts = app.events(json!({ "request": "manga", "id": manga, "refresh": true, "parts": true }));
    println!("5,000 chapters: {:?}", started.elapsed());
    assert_eq!((count(&facts, "chapters"), facts.len(), &facts.last().unwrap()["total"]), (5000, 20, &json!(5000)));
    let whole = app.ok("manga", json!({ "id": manga }));
    let parts: Vec<_> = facts.iter().flat_map(|e| e["chapters"].as_array().unwrap().clone()).collect();
    assert_eq!(whole["chapters"], json!(parts), "in the same order");
}

/// What the site is asked for at a second visit: nothing, unless it is too long ago.
#[test]
fn a_second_visit_asks_for_nothing_but_the_page() {
    let (app, chapter) = opened("second", PILL);
    let sources = app.ok("sources", json!({}))["sources"].clone();
    let source = sources.as_array().unwrap().iter().find(|s| s["package"] == PILL).unwrap()["id"].clone();
    let list = |page: u32, more: Value| {
        let mut request = json!({ "source": source, "list": "popular", "page": page });
        request.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        app.ok("browse", request)
    };
    let first = list(1, json!({}));
    let manga = first["manga"][0]["id"].clone();
    assert_eq!(app.ok("manga", json!({ "id": first["manga"][1]["id"] }))["old"], true, "never asked for");
    app.asked();

    // The same list, then the manga, its chapter and a page.
    assert_eq!(list(1, json!({}))["manga"], first["manga"]);
    let facts = app.ok("manga", json!({ "id": manga }));
    assert_eq!((&facts["old"], &facts["next"]["id"]), (&json!(false), &chapter));
    app.ok("pages", json!({ "chapter": chapter }));
    assert_eq!(app.asked(), Vec::<String>::new());
    app.image(json!({ "kind": "page", "chapter": chapter, "index": 0 }));
    assert_eq!(app.asked().len(), 1);

    // Another list, and the same one when the user wants it anew.
    list(2, json!({}));
    assert_eq!(app.asked().len(), 1);
    list(2, json!({}));
    list(1, json!({ "list": "search", "query": "title" }));
    assert_eq!(app.asked().len(), 1);
    list(1, json!({ "fresh": true }));
    // The second page belonged to the old first one.
    list(2, json!({}));
    assert_eq!(app.asked().len(), 2);

    // After a restart they are on the card. Then two hours pass; and the console's clock is set back.
    let mut app = app;
    for (hours, asked) in [(0, 0), (2, 1), (-2, 1)] {
        std::thread::sleep(Duration::from_millis(300));
        app = app.restart_after(|dir| {
            let files = std::fs::read_dir(dir.join("cache/pages")).unwrap().flat_map(|f| std::fs::read_dir(f.unwrap().path()).unwrap());
            for file in files.map(|f| f.unwrap().path()) {
                let Ok(mut kept) = serde_json::from_slice::<Value>(&std::fs::read(&file).unwrap()) else { continue };
                if kept["at"].is_i64() {
                    kept["at"] = json!(kept["at"].as_i64().unwrap() - hours * 3600 * 1000);
                    std::fs::write(&file, kept.to_string()).unwrap();
                }
            }
        });
        assert_eq!(app.ok("browse", json!({ "source": source, "list": "popular", "page": 1 }))["manga"], first["manga"]);
        assert_eq!(app.asked().len(), asked, "{hours} hours");
    }
}

/// Small habits from Mihon (#11).
#[test]
fn chapters_are_skipped_and_marked_as_the_settings_say() {
    let (app, chapter) = opened("habits", PILL);
    let facts = app.ok("pages", json!({ "chapter": chapter }));
    let (manga, second) = (facts["manga"]["id"].clone(), facts["next"]["id"].clone());
    let third = app.ok("pages", json!({ "chapter": second }))["next"]["id"].clone();
    let next = |app: &App| app.ok("pages", json!({ "chapter": chapter }))["next"]["id"].clone();
    app.ok("read", json!({ "chapters": [second], "on": true }));
    assert_eq!(next(&app), second);
    app.ok("set", json!({ "values": { "skip_read": true } }));
    assert_eq!(next(&app), third);
    app.ok("set", json!({ "values": { "skip_read": false } }));
    // 2: only unread ones are shown.
    app.ok("flags", json!({ "manga": manga, "chapters": 2 }));
    assert_eq!(next(&app), third);
    app.ok("set", json!({ "values": { "skip_hidden": false } }));
    assert_eq!(next(&app), second);

    app.ok("bookmark", json!({ "chapters": [third], "on": true }));
    let shown = app.ok("flags", json!({ "manga": manga, "chapters": 0x20 }))["chapters"].clone();
    assert_eq!((shown.as_array().unwrap().len(), &shown[0]["id"]), (1, &third));
    app.ok("favorite", json!({ "manga": manga, "on": true }));
    let count = |filter: Value| app.ok("library", filter)["library"].as_array().unwrap().len();
    assert_eq!((count(json!({ "bookmarked": true })), count(json!({ "bookmarked": false }))), (1, 0));
    assert_eq!((count(json!({ "started": true, "unread": true })), count(json!({ "downloaded": true }))), (1, 0));

    // The same chapter by someone else, and the same manga from another source.
    let app = app.restart_after(|dir| {
        let db = asobi_db::connect(&dir.join("library.db").to_string_lossy(), asobi_db::vfs::NAME).unwrap();
        db.execute_batch(
            "INSERT INTO chapter (manga_id, remote_url, remote_name, remote_scanlators, remote_number, remote_order)
             SELECT manga_id, remote_url || '-copy', remote_name, 'Others', remote_number, remote_order FROM chapter WHERE user_bookmark <> 0;
             INSERT INTO manga (source_id, remote_url, remote_title) SELECT 5, '/copy', upper(remote_title) FROM manga WHERE user_favorite_at IS NOT NULL;",
        )
        .unwrap();
    });
    let unread = |app: &App| app.ok("manga", json!({ "id": manga }))["unread"].as_i64().unwrap();
    app.ok("set", json!({ "values": { "read_copies": true } }));
    let before = unread(&app);
    app.ok("progress", json!({ "chapter": third, "page": 39, "finished": true, "seconds": 1 }));
    assert_eq!(unread(&app), before - 2);
    let copy = (1..500).find(|id| app.ask("manga", json!({ "id": id }))["source"] == 5).unwrap();
    assert_eq!(app.ok("manga", json!({ "id": copy }))["others"], json!(["MangaPill"]));
    assert_eq!(app.ok("manga", json!({ "id": manga }))["others"], json!([]));
}

#[test]
fn missing_chapters_are_told() {
    let (app, first) = opened("missing", PILL);
    let app = app.restart_after(|dir| {
        let db = asobi_db::connect(&dir.join("library.db").to_string_lossy(), asobi_db::vfs::NAME).unwrap();
        db.execute("DELETE FROM chapter WHERE remote_number IN (3, 4, 7)", []).unwrap();
    });
    let manga = app.ok("pages", json!({ "chapter": first }))["manga"]["id"].clone();
    let show = |flags: i64| app.ok("flags", json!({ "manga": manga, "chapters": flags }));
    let gaps = |answer: &Value| -> Vec<(f64, i64)> {
        let all = answer["chapters"].as_array().unwrap().iter();
        all.map(|c| (c["number"].as_f64().unwrap(), c["skipped"].as_i64().unwrap())).filter(|c| c.1 > 0).collect()
    };
    let all = show(1);
    assert_eq!((gaps(&all), &all["missing"]), (vec![(5.0, 2), (8.0, 1)], &json!(3)));
    let by_date = show(0x201);
    assert_eq!((gaps(&by_date), &by_date["missing"]), (vec![], &json!(0)), "by date, a gap says nothing");

    // In the reader, on the way there and back.
    let id = |number: f64| all["chapters"].as_array().unwrap().iter().find(|c| c["number"] == number).unwrap()["id"].clone();
    show(1);
    let (two, five) = (app.ok("pages", json!({ "chapter": id(2.0) })), app.ok("pages", json!({ "chapter": id(5.0) })));
    assert_eq!((&two["next"]["number"], &two["next"]["skipped"], &two["chapter"]["skipped"]), (&json!(5.0), &json!(2), &json!(0)));
    assert_eq!((&five["previous"]["number"], &five["chapter"]["skipped"], &five["next"]["skipped"]), (&json!(2.0), &json!(2), &json!(0)));

    // The filter hides 5, which isn't missing: the gap before it is told at 6.
    app.ok("read", json!({ "chapters": [id(5.0)], "on": true }));
    assert_eq!(gaps(&show(1 | 2)), [(6.0, 2), (8.0, 1)]);
    app.ok("set", json!({ "values": { "hide_missing": true } }));
    let hidden = show(1);
    assert_eq!((gaps(&hidden), &hidden["missing"]), (vec![], &json!(0)));
}

#[test]
fn the_order_and_filter_of_one_manga_for_all() {
    let (app, chapter) = opened("defaults", PILL);
    let first = app.ok("pages", json!({ "chapter": chapter }))["manga"]["id"].clone();
    let source = app.ok("manga", json!({ "id": first }))["source"].clone();
    let list = app.ok("browse", json!({ "source": source, "list": "popular" }))["manga"].clone();
    let (kept, seen, new) = (list[1]["id"].clone(), list[2]["id"].clone(), list[3]["id"].clone());
    let flags = |app: &App, manga: &Value| app.ok("manga", json!({ "id": manga }))["chapter_flags"].clone();
    for manga in [&kept, &seen] {
        app.ok("manga", json!({ "id": manga, "refresh": true }));
        app.ok("flags", json!({ "manga": manga, "chapters": 0x0010_0002, "reader": 3 }));
    }
    app.ok("favorite", json!({ "manga": kept, "on": true }));

    // Unread ones, by number, the oldest first.
    app.ok("flags", json!({ "manga": first, "chapters": 0x103 }));
    app.ok("chapter_defaults", json!({ "manga": first, "library": false }));
    assert_eq!((flags(&app, &kept), flags(&app, &seen)), (json!(0x0010_0002), json!(0x0010_0103)), "not those in the library");
    let app = app.restart();
    let opened = app.ok("manga", json!({ "id": new, "refresh": true }));
    assert_eq!((&opened["chapter_flags"], &opened["chapters"][0]["number"]), (&json!(0x103), &json!(1.0)));
    // It has its own from then on.
    app.ok("flags", json!({ "manga": new, "chapters": 0 }));
    assert_eq!(app.ok("manga", json!({ "id": new, "refresh": true }))["chapter_flags"], 0);

    app.ok("chapter_defaults", json!({ "manga": first, "library": true }));
    assert_eq!((flags(&app, &kept), flags(&app, &new)), (json!(0x0010_0103), json!(0x103)));
    assert_eq!(app.error("chapter_defaults", json!({ "manga": 99999 })), "not_found");

    app.ok("reset_reading", json!({}));
    assert_eq!(app.ok("manga", json!({ "id": kept }))["reader_flags"], 0);
}
