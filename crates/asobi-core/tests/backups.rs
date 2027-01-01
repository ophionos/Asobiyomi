//! Restoring backups into the library and making them. The backup is invented (tests/backup.rs).

mod app;
use app::*;
use asobi_core::backup::*;
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::path::Path;
use std::time::Instant;

const MIHON: &[u8] = include_bytes!("backup/mihon.tachibk");

fn read(bytes: &[u8]) -> (Vec<Manga>, Others) {
    let mut reader = Reader::new(bytes).unwrap();
    let mut all = Vec::new();
    while let Some(m) = reader.next_manga().unwrap() {
        all.push(m);
    }
    (all, reader.others().unwrap())
}

fn put(app: &App, name: &str, bytes: &[u8]) {
    std::fs::create_dir_all(app.dir.join("backups")).unwrap();
    std::fs::write(app.dir.join("backups").join(name), bytes).unwrap();
}

/// All rows of the tables a restore may change. The app must not run.
fn rows(dir: &Path) -> String {
    let db = asobi_db::connect(&dir.join("library.db").to_string_lossy(), asobi_db::vfs::NAME).unwrap();
    let mut all = String::new();
    for table in ["manga", "chapter", "history", "category", "manga_category", "source", "extension_store", "manga_leftovers",
        "chapter_leftovers", "backup_leftovers"]
    {
        let mut get = db.prepare(&format!("SELECT * FROM {table} ORDER BY 1, 2")).unwrap();
        let columns = get.column_count();
        let mut found = get.query([]).unwrap();
        while let Some(row) = found.next().unwrap() {
            let values: Vec<_> = (0..columns).map(|i| row.get_ref(i).unwrap()).collect();
            writeln!(all, "{table} {values:?}").unwrap();
        }
    }
    assert_eq!(db.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0)).unwrap(), "ok");
    all
}

fn after(app: App) -> (App, String) {
    let mut found = String::new();
    let app = app.restart_after(|dir| found = rows(dir));
    (app, found)
}

/// The last event, after those that tell how far it is.
fn finished(app: &App, name: &str, mut facts: Value) -> Value {
    facts["request"] = name.into();
    let id = app.core.request(&facts.to_string());
    let (mut e, mut done) = (app.wait(id), 0);
    while e["event"] == "progress" {
        assert!(e["done"].as_u64().unwrap() >= done && e["done"].as_u64() <= e["total"].as_u64(), "{e}");
        done = e["done"].as_u64().unwrap();
        e = app.wait(id);
    }
    assert_eq!(e["event"], "done", "{name}: {e}");
    e
}

fn made(app: &App) -> (Vec<Manga>, Others) {
    let done = finished(app, "make_backup", json!({}));
    let bytes = std::fs::read(app.dir.join("backups").join(done["file"].as_str().unwrap())).unwrap();
    let all = read(&bytes);
    assert_eq!(done["manga"], all.0.len());
    all
}

#[test]
fn into_an_empty_library_and_back() {
    let app = App::new("backup-empty");
    assert_eq!(app.ok("backups", json!({}))["backups"], json!([]));
    put(&app, "mihon.tachibk", MIHON);
    put(&app, "notes.txt", b"not listed");
    let list = app.ok("backups", json!({}))["backups"].clone();
    assert_eq!((list.as_array().unwrap().len(), &list[0]["file"], &list[0]["bytes"]), (1, &json!("mihon.tachibk"), &json!(MIHON.len())));

    let facts = app.ok("look_in_backup", json!({ "file": "mihon.tachibk" }));
    assert_eq!((&facts["manga"], &facts["categories"]), (&json!(4), &json!(["Reading", "Later"])));
    assert_eq!((&facts["missing"], &facts["app_settings"]), (&json!(["Invented Source", "2"]), &json!(true)));
    let (app, before) = after(app);
    assert_eq!(before, "", "looking changes nothing");

    let done = finished(&app, "restore", json!({ "file": "mihon.tachibk" }));
    assert_eq!((&done["manga"], &done["added"], &done["failed"]), (&json!(4), &json!(4), &json!([])));
    assert_eq!(app.ok("library", json!({}))["total"], 3, "one was only read");
    let categories = app.ok("categories", json!({}));
    assert_eq!(categories["categories"].as_array().unwrap().iter().map(|c| c["count"].clone()).collect::<Vec<_>>(), [1, 1]);
    let (app, once) = after(app);
    assert_eq!(finished(&app, "restore", json!({ "file": "mihon.tachibk" }))["added"], 0);
    let (app, twice) = after(app);
    assert_eq!(once, twice, "the second time changes nothing");

    // Mihon's own settings are nowhere, also not among what is kept.
    let (manga, others) = read(MIHON);
    let kept = std::fs::read(app.dir.join("library.db")).unwrap();
    assert!(!others.app_settings.is_empty() && !kept.windows(others.app_settings.len()).any(|w| w == others.app_settings));

    let (ours, back) = made(&app);
    // The one that is neither in the library nor read stays out. Categories are counted without gaps, history is in order.
    let mut expected: Vec<Manga> = manga.into_iter().filter(|m| m.favorite_at.is_some()).collect();
    expected[0].categories = vec![0, 1];
    assert_eq!(ours, expected);
    assert_eq!(back.categories.iter().map(|c| (c.name.as_str(), c.order, c.flags)).collect::<Vec<_>>(), [("Reading", 0, 0x100), ("Later", 1, 68)], "0 is a choice at Mihon");
    let order = |name: &str| {
        let id = categories["categories"].as_array().unwrap().iter().find(|c| c["name"] == name).unwrap()["id"].clone();
        let facts = app.ok("library", json!({ "tab": id, "each": true }));
        (facts["sort"].as_str().unwrap().to_string(), facts["down"] == true)
    };
    assert_eq!((order("Reading"), order("Later")), (("title".into(), true), ("read".into(), true)));
    // Without an order of its own it has the library's.
    app.ok("add_category", json!({ "name": "Ours" }));
    app.ok("set", json!({ "values": { "library_sort": "added" } }));
    assert_eq!(made(&app).1.categories[2].flags, 0x1C);
    assert_eq!((&back.stores, &back.source_settings, &back.rest), (&others.stores, &others.source_settings, &others.rest));
    assert!(back.app_settings.is_empty());
    assert_eq!(back.sources.iter().find(|s| s.id < 0).unwrap().name, "Invented Source");
    let there: Vec<_> = std::fs::read_dir(app.dir.join("backups")).unwrap().map(|f| f.unwrap().file_name()).collect();
    assert_eq!(there.len(), 4, "nothing unfinished: {there:?}");
    // Two in one minute.
    assert_ne!(finished(&app, "make_backup", json!({}))["file"], finished(&app, "make_backup", json!({}))["file"]);
}

fn one(chapters: Vec<Chapter>) -> Manga {
    Manga { source: 7, url: "/m".into(), title: "Theirs".into(), favorite_at: Some(2000), initialized: true, chapters, ..Default::default() }
}

fn ch(url: &str) -> Chapter {
    Chapter { url: url.into(), name: url.into(), number: 1.0, ..Default::default() }
}

fn file(all: &[Manga], others: &Others) -> Vec<u8> {
    let mut to = Writer::new(Vec::new());
    all.iter().for_each(|m| to.manga(m).unwrap());
    to.finish(others).unwrap()
}

/// What each side has is kept, and where both say something, the rules decide.
#[test]
fn into_a_library_that_has_some_of_it() {
    let app = App::new("backup-some");
    let category = |name: &str, order| Category { name: name.into(), order, ..Default::default() };
    let first = Manga {
        title: "Ours".into(),
        reader_flags: 5,
        favorite_at: Some(3000),
        categories: vec![0],
        memo: Some(r#"{"a":1,"b":1}"#.into()),
        history: vec![History { url: "a".into(), read_at: 900, duration: 50 }],
        hidden_groups: vec!["A".into()],
        notes: "Our note".into(),
        rest: b"\x92\x07\x04ours".to_vec(),
        links: vec![Link { service: 2, id: 1, read: 3.0, score: 70.0, status: 3, ..Default::default() }],
        ..one(vec![Chapter { read: true, last_page: 3, ..ch("a") }, Chapter { fetched_at: 5, ..ch("b") }, ch("ours")])
    };
    put(&app, "1.tachibk", &file(&[first], &Others { categories: vec![category("One", 0), category("Two", 1)], ..Default::default() }));
    finished(&app, "restore", json!({ "file": "1.tachibk" }));
    let second = Manga {
        reader_flags: 9,
        categories: vec![0, 7],
        memo: Some(r#"{"b":2,"c":2}"#.into()),
        history: vec![
            History { url: "a".into(), read_at: 800, duration: 30 },
            History { url: "a".into(), read_at: 700, duration: 30 },
            History { url: "gone".into(), read_at: 700, duration: 30 },
        ],
        hidden_groups: vec!["B".into(), "A".into(), "".into()],
        notes: "Their note".into(),
        rest: b"\x92\x07\x06theirs".to_vec(),
        links: vec![
            Link { service: 2, id: 1, read: 9.0, score: 20.0, status: 1, ..Default::default() },
            Link { service: 1, id: 4, status: 7, score: 9.0, ..Default::default() },
        ],
        ..one(vec![
            Chapter { bookmark: true, last_page: 1, ..ch("a") },
            Chapter { fetched_at: 9, last_page: 4, name: "Other".into(), ..ch("b") },
            Chapter { read: true, ..ch("theirs") },
            Chapter { bookmark: true, ..ch("theirs") },
        ])
    };
    // The same category at another place, and a place that no category has.
    let others = Others { categories: vec![category("Two", 0), category("Three", 3)], ..Default::default() };
    put(&app, "2.tachibk", &file(&[second], &others));
    assert_eq!(finished(&app, "restore", json!({ "file": "2.tachibk" }))["added"], 0);

    let (all, others) = made(&app);
    let m = &all[0];
    assert_eq!((m.title.as_str(), m.reader_flags, m.favorite_at, m.memo.as_deref()), ("Ours", 5, Some(2000), Some(r#"{"b":1,"c":2,"a":1}"#)));
    assert_eq!(others.categories.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["One", "Two", "Three"]);
    assert_eq!((&m.categories, m.rest.as_slice()), (&vec![1], b"\x92\x07\x04ours".as_slice()));
    assert_eq!((m.hidden_groups.as_slice(), m.notes.as_str()), (["A".to_string(), "B".into()].as_slice(), "Our note"));
    let links: Vec<_> = m.links.iter().map(|l| (l.service, l.id, l.read, l.score, l.status)).collect();
    assert_eq!(links, [(1, 4, 0.0, 9.0, 7), (2, 1, 9.0, 70.0, 3)]);
    // In our own numbers: reading again, and 9 of 10.
    let tracks = app.ok("tracks", json!({ "manga": app.ok("library", json!({}))["library"][0]["id"] }))["tracks"].clone();
    assert_eq!((&tracks[0]["status"], &tracks[0]["score"], &tracks[1]["status"]), (&json!("rereading"), &json!(90), &json!("on_hold")));
    assert_eq!(m.history, [History { url: "a".into(), read_at: 900, duration: 60 }]);
    let chapters: Vec<_> = m.chapters.iter().map(|c| (c.url.as_str(), c.name.as_str(), c.read, c.bookmark, c.last_page, c.fetched_at)).collect();
    assert_eq!(chapters, [("a", "a", true, true, 3, 0), ("b", "b", false, false, 4, 5), ("ours", "ours", false, false, 0, 0),
        ("theirs", "theirs", true, true, 0, 0)]);
}

/// Its lists in Mihon's numbers, and a score with a part: both come back as they were.
#[test]
fn links_at_mangaupdates() {
    let app = App::new("backup-mangaupdates");
    let link = |list: i64, score: f64| Link { service: 7, id: 70_000_000_000 + list, read: 3.0, score, status: list, ..Default::default() };
    let all: Vec<_> = (0..5).map(|n| Manga { url: format!("/{n}"), title: n.to_string(), links: vec![link(n, n as f64 + 0.5)], ..one(Vec::new()) }).collect();
    put(&app, "1.tachibk", &file(&all, &Others::default()));
    finished(&app, "restore", json!({ "file": "1.tachibk" }));
    let mut found: Vec<_> = app.ok("library", json!({}))["library"].as_array().unwrap().iter().map(|m| {
        let t = app.ok("tracks", json!({ "manga": m["id"] }))["tracks"][0].clone();
        (m["title"].as_str().unwrap().to_string(), t["status"].as_str().unwrap().to_string(), t["score"].as_i64().unwrap())
    }).collect();
    found.sort();
    let found: Vec<_> = found.iter().map(|(_, status, score)| (status.as_str(), *score)).collect();
    assert_eq!(found, [("reading", 5), ("planned", 15), ("completed", 25), ("dropped", 35), ("on_hold", 45)]);
    let mut back: Vec<_> = made(&app).0.into_iter().flat_map(|m| m.links).collect();
    back.sort_by_key(|l| l.id);
    assert_eq!(back, all.into_iter().flat_map(|m| m.links).collect::<Vec<_>>());
}

/// One manga for each number, and what the library has for them after `file` was restored.
fn with_modes(numbers: &[i64]) -> Vec<Manga> {
    numbers.iter().map(|n| Manga { url: format!("/{n:04}"), title: format!("{n:04}"), reader_flags: *n, ..one(Vec::new()) }).collect()
}

fn modes_after(app: &App, name: &str) -> Vec<i64> {
    finished(app, "restore", json!({ "file": name }));
    modes(app)
}

fn modes(app: &App) -> Vec<i64> {
    let mut all: Vec<(String, i64)> = app.ok("library", json!({}))["library"].as_array().unwrap().iter()
        .map(|m| app.ok("manga", json!({ "id": m["id"] })))
        .map(|m| (m["title"].as_str().unwrap().to_string(), m["reader_flags"].as_i64().unwrap()))
        .collect();
    all.sort();
    all.into_iter().map(|(_, flags)| flags).collect()
}

/// As settings, left to right, right to left, downward, strip, strip with gaps; then the last two with a turned screen.
const MODES: [i64; 8] = [0, 1, 2, 3, 4, 5, 0x14, 0x2d];
const OURS: [i64; 8] = [0, 1, 2, 0x200, 3, 0x203, 0x803, 0x1603];

#[test]
fn reading_modes_come_from_mihon_and_go_back() {
    let app = App::new("backup-modes");
    put(&app, "mihon.tachibk", &file(&with_modes(&MODES), &Others::default()));
    assert_eq!(modes_after(&app, "mihon.tachibk"), OURS);
    let mut back = made(&app).0;
    back.sort_by(|a, b| a.url.cmp(&b.url));
    assert_eq!(back.iter().map(|m| m.reader_flags).collect::<Vec<_>>(), MODES);
}

#[test]
fn a_backup_of_ours_keeps_how_manga_are_read() {
    let ours = [0, 1, 2, 3, 4, 7, 8, 0x0f, 0x100, 0x203];
    // Made by an older version, with the numbers as they are in the library.
    let app = App::new("backup-modes-old");
    put(&app, "asobiyomi_old.tachibk", &file(&with_modes(&ours), &Others::default()));
    assert_eq!(modes_after(&app, "asobiyomi_old.tachibk"), ours);
    // Made by this one, under any name.
    let name = finished(&app, "make_backup", json!({}))["file"].as_str().unwrap().to_string();
    let bytes = std::fs::read(app.dir.join("backups").join(name)).unwrap();
    for name in ["asobiyomi_new.tachibk", "renamed.tachibk"] {
        let other = App::new("backup-modes-new");
        put(&other, name, &bytes);
        assert_eq!(modes_after(&other, name), ours, "{name}");
    }
}

/// Older versions copied Mihon's number untranslated. The same backup once more puts that right, and leaves what the user chose.
#[test]
fn restoring_again_repairs_reading_modes() {
    let app = App::new("backup-modes-repair");
    put(&app, "asobiyomi_as_copied.tachibk", &file(&with_modes(&MODES), &Others::default()));
    assert_eq!(modes_after(&app, "asobiyomi_as_copied.tachibk"), MODES);
    put(&app, "mihon.tachibk", &file(&with_modes(&MODES), &Others::default()));
    // 3 stays: it can as well be a strip that was chosen here.
    let mut repaired = OURS;
    repaired[3] = 3;
    assert_eq!(modes_after(&app, "mihon.tachibk"), repaired);
    let last = app.ok("library", json!({}))["library"].as_array().unwrap().iter()
        .find(|m| app.ok("manga", json!({ "id": m["id"] }))["title"] == "0005").unwrap()["id"].clone();
    app.ok("flags", json!({ "manga": last, "reader": 2 }));
    repaired[5] = 2;
    assert_eq!(modes_after(&app, "mihon.tachibk"), repaired, "a choice made here stays");
}

fn large(manga: usize, chapters: usize) -> Vec<u8> {
    let all: Vec<Manga> = (0..manga)
        .map(|n| Manga {
            url: format!("/{n}"),
            title: format!("Title {n}"),
            description: "Text ".repeat(60),
            history: vec![History { url: "/c/0".into(), read_at: 5 + n as i64, duration: 1 }],
            ..one((0..chapters).map(|c| Chapter { read: c % 2 == 0, order: c as i64, ..ch(&format!("/c/{c}")) }).collect())
        })
        .collect();
    file(&all, &Others::default())
}

#[test]
fn a_restore_that_is_stopped_in_the_middle() {
    let bytes = large(500, 200);
    let app = App::new("backup-whole");
    put(&app, "large.tachibk", &bytes);
    let started = Instant::now();
    assert_eq!(finished(&app, "restore", json!({ "file": "large.tachibk" }))["added"], 500);
    println!("500 manga with 200 chapters each restored in {:?}", started.elapsed());
    let started = Instant::now();
    assert_eq!(finished(&app, "make_backup", json!({}))["manga"], 500);
    println!("and a backup of them made in {:?}", started.elapsed());
    let (_, whole) = after(app);

    for cancel in [true, false] {
        let app = App::new(&format!("backup-stopped-{cancel}"));
        put(&app, "large.tachibk", &bytes);
        let id = app.core.request(&json!({ "request": "restore", "file": "large.tachibk" }).to_string());
        let progress = app.wait(id);
        assert_eq!(progress["event"], "progress", "{progress}");
        assert_eq!(app.error("restore", json!({ "file": "large.tachibk" })), "busy");
        if cancel {
            app.core.cancel(id);
            assert_eq!(app.ok("settings", json!({}))["event"], "settings", "the core goes on");
        }
        // Or the app is closed.
        let (app, part) = after(app);
        let count = part.lines().filter(|l| l.starts_with("manga ")).count();
        assert!((25..500).contains(&count), "{count}");
        assert_eq!(part.lines().filter(|l| l.starts_with("chapter ")).count(), count * 200, "no manga is there in part");
        assert_eq!(finished(&app, "restore", json!({ "file": "large.tachibk" }))["added"], 500 - count);
        assert_eq!(after(app).1, whole);
    }
}

#[test]
fn a_backup_that_is_cancelled_leaves_nothing() {
    let app = App::new("backup-cancelled");
    put(&app, "large.tachibk", &large(300, 100));
    finished(&app, "restore", json!({ "file": "large.tachibk" }));
    let id = app.core.request(&json!({ "request": "make_backup" }).to_string());
    app.wait(id);
    app.core.cancel(id);
    let (app, _) = after(app);
    assert_eq!(std::fs::read_dir(app.dir.join("backups")).unwrap().count(), 1);
}

#[test]
fn what_is_refused_changes_nothing() {
    let app = App::new("backup-refused");
    put(&app, "cut.tachibk", &MIHON[..MIHON.len() - 9]);
    put(&app, "old.tachibk", br#"{"version":2,"mangas":[]}"#);
    std::fs::write(app.dir.join("outside.tachibk"), MIHON).unwrap();
    let error = |file: Value| app.error("restore", json!({ "file": file }));
    assert_eq!(error("cut.tachibk".into()), "not_a_backup");
    assert_eq!(error("old.tachibk".into()), "old_backup");
    for name in ["missing.tachibk", "../outside.tachibk", "", "."] {
        assert_eq!(error(name.into()), "not_found", "{name}");
    }
    assert_eq!(error(Value::Null), "not_found");
    assert_eq!(after(app).1, "");
}

fn settings_of(source: &Value, values: Vec<(&str, Setting)>) -> SourceSettings {
    SourceSettings { key: format!("source_{source}"), values: values.into_iter().map(|(k, v)| (k.into(), v)).collect() }
}

/// The value the extension itself has for one of its settings.
fn value(app: &App, source: &Value, key: &str) -> Value {
    let list = app.ok("preferences", json!({ "source": source }))["preferences"].clone();
    list.as_array().unwrap().iter().find(|p| p["key"] == key).unwrap()["value"].clone()
}

/// MangaDex has settings of all kinds that a user can change. Numbers are only what an extension notes for itself.
#[test]
fn settings_of_sources_come_and_go() {
    let (app, _) = opened("backup-settings", DEX);
    let sources = app.ok("sources", json!({}))["sources"].clone();
    let source = sources.as_array().unwrap().iter().find(|s| s["language"] == "en").unwrap()["id"].clone();
    app.ok("set_preference", json!({ "source": source, "key": "dataSaverV5_en", "value": true }));
    app.ok("set_preference", json!({ "source": source, "key": "thumbnailQuality_en", "value": ".256.jpg" }));
    let ours = |app: &App| made(app).1.source_settings.into_iter().find(|s| s.key == format!("source_{source}")).unwrap();
    let has = |s: &SourceSettings, key: &str, value: Setting| assert!(s.values.contains(&(key.into(), value)), "{key}: {s:?}");
    has(&ours(&app), "dataSaverV5_en", Setting::Switch(true));
    has(&ours(&app), "thumbnailQuality_en", Setting::Text(".256.jpg".into()));

    let numbers = [("whole", Setting::Int(5)), ("long", Setting::Long(5)), ("point", Setting::Float(0.1))];
    let mut values = vec![("dataSaverV5_en", Setting::Switch(false)), ("thumbnailQuality_en", Setting::Int(3))];
    values.extend(numbers.clone());
    let other = SourceSettings { key: "source_77".into(), values: vec![("a".into(), Setting::Long(1))] };
    let all = Others { source_settings: vec![settings_of(&source, values), other.clone()], ..Default::default() };
    put(&app, "settings.tachibk", &file(&[one(vec![])], &all));
    finished(&app, "restore", json!({ "file": "settings.tachibk" }));
    // The open extension has them at once. One of another kind is left out.
    assert_eq!(value(&app, &source, "dataSaverV5_en"), false);
    assert_eq!(value(&app, &source, "thumbnailQuality_en"), ".256.jpg");
    // Through the extension, which stores all of them anew, numbers stay what they were.
    app.ok("set_preference", json!({ "source": source, "key": "dataSaverV5_en", "value": true }));
    let app = app.restart();
    let back = ours(&app);
    has(&back, "dataSaverV5_en", Setting::Switch(true));
    for (key, number) in numbers {
        has(&back, key, number);
    }
    assert!(made(&app).1.source_settings.contains(&other), "those without an extension are kept");
}

#[test]
fn settings_wait_for_their_extension() {
    let (app, _) = opened("backup-settings-wait", DEX);
    let sources = app.ok("sources", json!({}))["sources"].clone();
    let source = sources.as_array().unwrap().iter().find(|s| s["language"] == "en").unwrap()["id"].clone();
    app.ok("remove_extension", json!({ "package": DEX }));
    let all = Others { source_settings: vec![settings_of(&source, vec![("dataSaverV5_en", Setting::Switch(true))])], ..Default::default() };
    put(&app, "settings.tachibk", &file(&[one(vec![])], &all));
    finished(&app, "restore", json!({ "file": "settings.tachibk" }));
    assert_eq!(made(&app).1.source_settings, all.source_settings);
    assert_eq!(app.install(DEX)["event"], "done");
    assert_eq!(value(&app, &source, "dataSaverV5_en"), true);
    // Used once: what the user changes afterwards stays, also through an update of the extension.
    app.ok("set_preference", json!({ "source": source, "key": "dataSaverV5_en", "value": false }));
    assert_eq!(app.install(DEX)["event"], "done");
    assert_eq!(value(&app, &source, "dataSaverV5_en"), false);
    assert_eq!(made(&app).1.source_settings.iter().filter(|s| s.key == all.source_settings[0].key).count(), 1);
}
