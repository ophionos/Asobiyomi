use asobi_db::*;
use std::path::PathBuf;
use std::time::Instant;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("asobi-db-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn new(name: &str) -> Library {
    let (library, opened) = Library::open(&folder(name).join("library.db")).unwrap();
    assert_eq!(opened, Opened::Normally);
    library
}

fn info(url: &str, title: &str) -> MangaInfo {
    MangaInfo { url: url.into(), title: title.into(), memo: Some("{\"a\": 1}".into()), ..Default::default() }
}

fn ch(url: &str, number: f64) -> ChapterInfo {
    ChapterInfo {
        url: url.into(),
        name: format!("Chapter {number}"),
        scanlators: String::new(),
        number,
        date_upload: 5,
        memo: Some(format!("memo {url}")),
    }
}

#[test]
fn addresses_and_memos_are_kept_exactly() {
    let mut l = new("exact");
    let odd = "/manga/%E3%81%82?x=1#fragment  ";
    let id = l.remember(-5, &[info(odd, "A")]).unwrap()[0].id;
    let m = l.manga(id).unwrap().unwrap();
    assert_eq!((m.source, m.info.url.as_str(), m.info.memo.as_deref()), (-5, odd, Some("{\"a\": 1}")));
    // The same address at another source is another manga.
    assert_ne!(l.remember(6, &[info(odd, "A")]).unwrap()[0].id, m.id);
}

#[test]
fn a_list_does_not_overwrite_details() {
    let mut l = new("details");
    let id = l.remember(1, &[info("/a", "Short")]).unwrap()[0].id;
    assert_eq!(l.remember(1, &[info("/a", "Other")]).unwrap()[0].title, "Other");
    l.set_favorite(id, true).unwrap();
    let mut full = info("/ignored", "Full title");
    full.description = "Text".into();
    full.cover = "c.jpg".into();
    l.set_details(id, &full).unwrap();
    assert_eq!(l.manga(id).unwrap().unwrap().asked_at, l.manga(id).unwrap().unwrap().asked_at.max(1));
    l.remember(1, &[info("/a", "Short")]).unwrap();
    let m = l.manga(id).unwrap().unwrap();
    assert_eq!((m.info.title.as_str(), m.info.description.as_str(), m.info.url.as_str()), ("Full title", "Text", "/a"));
    full.cover.clear();
    l.set_details(id, &full).unwrap();
    let m = l.manga(id).unwrap().unwrap();
    assert_eq!(m.info.cover, "c.jpg");
    assert!(m.initialized && m.favorite_at.is_some(), "a refresh leaves user_ columns alone");
}

#[test]
fn a_new_chapter_list_keeps_what_the_user_did() {
    let mut l = new("merge");
    let id = l.remember(1, &[info("/a", "A")]).unwrap()[0].id;
    let first = [ch("/3", 3.0), ch("/2", 2.0), ch("/1", 1.0), ch("/x", -1.0)];
    let merged = l.merge_chapters(id, &first).unwrap();
    assert_eq!((merged.added, merged.removed, merged.moved, merged.new.len()), (4, 0, 0, 4));
    let c = l.chapters(id).unwrap();
    assert_eq!(c.iter().map(|c| c.info.url.as_str()).collect::<Vec<_>>(), ["/3", "/2", "/1", "/x"]);
    assert_eq!(c[0].info.memo.as_deref(), Some("memo /3"));
    let fetched = c[2].date_fetch;
    assert!(fetched > 0);
    l.set_read(&[c[2].id, c[3].id], true).unwrap();
    l.set_bookmark(&[c[2].id], true).unwrap();
    l.save_progress(c[1].id, 7, false, 1000).unwrap();
    l.save_progress(c[2].id, 0, true, 1000).unwrap();
    assert_eq!(l.manga(id).unwrap().unwrap().unread, 2);

    // 1 moved to another address, 2 has a new name, x is gone and has no number to go by, 4 is new.
    let mut two = ch("/2", 2.0);
    two.name = "New name".into();
    let second = [ch("/4", 4.0), ch("/3", 3.0), two, ch("/one", 1.0), ch("/y", -1.0), ch("/4", 4.0)];
    let merged = l.merge_chapters(id, &second).unwrap();
    assert_eq!((merged.added, merged.removed, merged.moved, merged.new.len()), (3, 2, 1, 2));
    let c = l.chapters(id).unwrap();
    assert_eq!(c.iter().map(|c| c.info.url.as_str()).collect::<Vec<_>>(), ["/4", "/3", "/2", "/one", "/y"]);
    assert_eq!((c[2].info.name.as_str(), c[2].last_page, c[2].read), ("New name", 7, false));
    assert!(c[3].read && c[3].bookmark && c[3].date_fetch == fetched);
    assert!(!c[4].read && !c[0].read);
    let m = l.manga(id).unwrap().unwrap();
    assert_eq!((m.chapters, m.unread), (5, 4));
    assert_eq!(l.history(i64::MAX, 10, |_| true).unwrap()[0].chapter, c[3].id, "history follows the moved chapter");

    // A broken site.
    assert_eq!(l.merge_chapters(id, &[]).unwrap(), Merged::default());
    assert_eq!(l.chapters(id).unwrap().len(), 5);
}

#[test]
fn progress_and_history() {
    let mut l = new("history");
    let ids: Vec<i64> = l.remember(1, &[info("/a", "A"), info("/b", "B")]).unwrap().iter().map(|m| m.id).collect();
    for id in &ids {
        l.merge_chapters(*id, &[ch("/2", 2.0), ch("/1", 1.0)]).unwrap();
    }
    let (a, b) = (l.chapters(ids[0]).unwrap(), l.chapters(ids[1]).unwrap());
    let mut read = |chapter: i64, page, finished| {
        l.save_progress(chapter, page, finished, 10).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(3));
    };
    read(a[1].id, 3, false);
    read(b[1].id, 1, false);
    read(a[1].id, 9, true);
    read(a[0].id, 2, false);
    let h = l.history(i64::MAX, 10, |_| true).unwrap();
    // One row for each manga: its last chapter.
    assert_eq!(h.iter().map(|h| (h.manga, h.chapter)).collect::<Vec<_>>(), [(ids[0], a[0].id), (ids[1], b[1].id)]);
    assert_eq!(l.history(h[0].read_at, 10, |_| true).unwrap().len(), 1, "the next part of the list");
    l.set_favorite(ids[0], true).unwrap();
    assert_eq!(l.library().unwrap()[0].last_read, Some(a[0].info.name.clone()));
    let done = l.chapter(a[1].id).unwrap().unwrap();
    assert!(done.read && done.last_page == 0);
    l.save_progress(a[1].id, 4, false, 10).unwrap();
    assert!(l.chapter(a[1].id).unwrap().unwrap().read, "reading again doesn't make it unread");
    // What fits comes from behind what doesn't.
    assert_eq!(l.history(i64::MAX, 1, |h| h.title == "B").unwrap()[0].manga, ids[1]);
    // One entry less: the chapter read before it is the last one again.
    l.forget_reading(a[1].id).unwrap();
    assert_eq!(l.history(i64::MAX, 1, |_| true).unwrap()[0].chapter, a[0].id);
    l.forget_history(Some(ids[0])).unwrap();
    assert_eq!(l.library().unwrap()[0].last_read, None);
    assert_eq!(l.history(i64::MAX, 10, |_| true).unwrap().len(), 1);
    assert!(l.chapter(a[1].id).unwrap().unwrap().read);
}

#[test]
fn the_library_and_its_order() {
    let mut l = new("library");
    let ids: Vec<i64> =
        l.remember(1, &[info("/b", "beta"), info("/a", "Alpha"), info("/c", "gamma")]).unwrap().iter().map(|m| m.id).collect();
    l.set_favorite(ids[0], true).unwrap();
    l.set_favorite(ids[1], true).unwrap();
    let titles: Vec<String> = l.library().unwrap().into_iter().map(|e| e.manga.info.title).collect();
    assert_eq!(titles, ["Alpha", "beta"]);
    l.set_favorite(ids[1], false).unwrap();
    assert_eq!(l.library().unwrap().len(), 1);
}

#[test]
fn categories_and_what_is_in_them() {
    let mut l = new("categories");
    let ids: Vec<i64> = l.remember(1, &[info("/a", "A"), info("/b", "B"), info("/c", "C")]).unwrap().iter().map(|m| m.id).collect();
    l.set_favorite(ids[0], true).unwrap();
    l.set_favorite(ids[1], true).unwrap();
    let [x, y, z] = ["x", "y", "z"].map(|n| l.add_category(n, 0).unwrap());
    let names = |l: &Library| l.categories().unwrap().into_iter().map(|c| c.name).collect::<String>();
    assert_eq!(names(&l), "xyz");
    assert!(l.move_category(z, 0).unwrap());
    assert_eq!(names(&l), "zxy");
    assert!(l.move_category(z, 1).unwrap());
    assert_eq!(names(&l), "xzy");
    assert!(l.move_category(x, 99).unwrap() && !l.move_category(99, 0).unwrap());
    assert_eq!(names(&l), "zyx");
    assert!(l.rename_category(y, "Y").unwrap() && !l.rename_category(99, "Y").unwrap());
    assert_eq!((l.category_named("Y").unwrap(), l.category_named("y").unwrap()), (Some(y), None));

    // One that isn't in the library can be in a category, but isn't counted. Numbers that don't exist do no harm.
    l.categorize(&[ids[0], ids[2], 999], &[x, y, 999], &[]).unwrap();
    l.categorize(&[ids[0]], &[x], &[y, z]).unwrap();
    assert_eq!(l.categories_of(ids[0]).unwrap(), [x]);
    assert_eq!(l.categories_of(ids[2]).unwrap(), [y, x]);
    let counts: Vec<i64> = l.categories().unwrap().iter().map(|c| c.manga).collect();
    assert_eq!((counts, l.uncategorized().unwrap()), (vec![0, 0, 1], 1));
    assert_eq!(l.categorized(Some(y)).unwrap(), [ids[2]].into());
    assert_eq!(l.categorized(None).unwrap(), [ids[0], ids[2]].into());

    // Taken out of the library and put back, a manga is where it was.
    l.set_favorite(ids[0], false).unwrap();
    l.set_favorite(ids[0], true).unwrap();
    assert_eq!(l.categories_of(ids[0]).unwrap(), [x]);
    assert!(l.remove_category(x).unwrap() && !l.remove_category(x).unwrap());
    assert_eq!((l.library().unwrap().len(), l.uncategorized().unwrap()), (2, 2));
    // The number of one that is gone never comes back: a setting may still name it.
    assert!(l.add_category("new", 68).unwrap() > z);
    assert_eq!(l.categories().unwrap().last().map(|c| (c.name.as_str(), c.flags)), Some(("new", 68)));
}

#[test]
fn what_a_backup_had_is_kept_until_the_chapter_changes() {
    let mut l = new("leftovers");
    let chapter = |url: &str| RestoredChapter {
        info: ch(url, 1.0), order: 0, read: false, bookmark: false, last_page: 0, date_fetch: 1, leftovers: url.into(),
    };
    let r = Restored { source: 1, info: info("/a", "A"), chapters: vec![chapter("/1"), chapter("/2"), chapter("/3")], leftovers: b"m".to_vec(),
        ..Default::default() };
    assert_eq!(l.restore(&[r]).unwrap(), 1);
    assert!(l.to_back_up().unwrap().is_empty(), "neither in the library nor read");
    let kept = |l: &Library| {
        let w = l.whole(1).unwrap().unwrap();
        assert_eq!(w.leftovers, b"m");
        w.chapters.iter().filter(|c| w.chapter_leftovers.contains_key(&c.id)).map(|c| c.info.url.clone()).collect::<Vec<_>>()
    };
    assert_eq!(kept(&l), ["/1", "/2", "/3"]);
    // The first is only at another place, the second has another name, the third is gone.
    let second = ChapterInfo { name: "New".into(), ..ch("/2", 1.0) };
    l.merge_chapters(1, &[second, ch("/1", 1.0)]).unwrap();
    assert_eq!(kept(&l), ["/1"]);
    l.set_read(&[l.chapters(1).unwrap()[1].id], true).unwrap();
    assert_eq!((kept(&l), l.to_back_up().unwrap()), (vec!["/1".to_string()], vec![1]));
}

#[test]
fn stores_and_extensions() {
    let mut l = new("stores");
    let mut store = Store { index_url: "https://store.example/index.pb".into(), name: "S".into(), ..Default::default() };
    l.save_store(&store).unwrap();
    store.name = "T".into();
    l.save_store(&store).unwrap();
    assert_eq!(l.stores().unwrap(), [store.clone()]);
    let mut e = Extension { package: "a.b".into(), name: "E".into(), version_code: 1, sources: "[]".into(), ..Default::default() };
    l.save_extension(&e).unwrap();
    l.save_preferences("a.b", "{\"x\":1}").unwrap();
    e.version_code = 2;
    l.save_extension(&e).unwrap();
    let found = l.extensions().unwrap().remove(0);
    assert_eq!((found.version_code, found.preferences.as_str()), (2, "{\"x\":1}"), "an update keeps the settings");
    l.remember_source(7, "Source", "en").unwrap();
    l.remember(7, &[info("/a", "A")]).unwrap();
    l.remove_extension("a.b").unwrap();
    l.remove_store(&store.index_url).unwrap();
    assert_eq!(l.source_name(7).unwrap(), Some(("Source".into(), "en".into())));
}

#[test]
fn a_broken_file_is_put_aside() {
    let path = folder("broken").join("library.db");
    std::fs::write(&path, b"this is not a database, but it is long enough to be looked at".repeat(50)).unwrap();
    let (library, opened) = Library::open(&path).unwrap();
    let Opened::PutAside(aside) = opened else { panic!("{opened:?}") };
    assert!(std::fs::read(aside).unwrap().starts_with(b"this is not"));
    assert!(library.library().unwrap().is_empty());
    drop(library);
    assert_eq!(Library::open(&path).unwrap().1, Opened::Normally);
}

#[test]
fn five_thousand_manga() {
    let mut l = new("large");
    let list: Vec<_> = (0..5000)
        .map(|i| MangaInfo { description: "Text ".repeat(100), ..info(&format!("/{i}"), &format!("Title {}", i * 7919 % 5000)) })
        .collect();
    let chapters: Vec<_> = (0..100).map(|i| ch(&format!("/{i}"), i as f64)).collect();
    for m in l.remember(1, &list).unwrap() {
        l.merge_chapters(m.id, &chapters).unwrap();
        l.set_favorite(m.id, true).unwrap();
        if m.id % 10 == 0 {
            let c = l.chapters(m.id).unwrap();
            l.save_progress(c[3].id, 1, true, 1).unwrap();
        }
    }
    l.library().unwrap();
    let started = Instant::now();
    let all = l.library().unwrap();
    let took = started.elapsed();
    println!("library of {} with 500,000 chapters: {took:?}", all.len());
    assert_eq!((all.len(), all[0].manga.chapters), (5000, 100));
    if !cfg!(debug_assertions) {
        assert!(took.as_millis() < 50, "{took:?}");
    }
    let started = Instant::now();
    assert_eq!(l.latest_chapters().unwrap().len(), 5000);
    println!("the latest chapter of each: {:?}", started.elapsed());
    let all: Vec<i64> = all.iter().map(|e| e.manga.id).collect();
    let started = Instant::now();
    l.set_manga_read(&all[..500], true).unwrap();
    println!("500 manga with 50,000 chapters marked as read: {:?}", started.elapsed());
    let waiting: Vec<i64> = all[500..1000].iter().flat_map(|m| l.chapters(*m).unwrap()).map(|c| c.id).collect();
    let started = Instant::now();
    assert_eq!(l.queue_downloads(&waiting).unwrap(), 50_000);
    println!("50,000 chapters to be downloaded: {:?}", started.elapsed());
    let manga = |l: &Library, at: usize| l.manga(all[at]).unwrap().unwrap().unread;
    assert_eq!((manga(&l, 0), manga(&l, 499), manga(&l, 500)), (0, 0, 100));
    for i in 0..20 {
        let c = l.add_category(&format!("{i}"), 0).unwrap();
        l.categorize(&all[i * 100..], &[c], &[]).unwrap();
    }
    let started = Instant::now();
    assert_eq!((l.categories().unwrap()[1].manga, l.uncategorized().unwrap()), (4900, 0));
    let took = started.elapsed();
    println!("20 categories with their counts: {took:?}");
    if !cfg!(debug_assertions) {
        assert!(took.as_millis() < 100, "{took:?}");
    }
    let started = Instant::now();
    assert_eq!(l.merge_chapters(1, &chapters).unwrap(), Merged::default());
    println!("a chapter list without news: {:?}", started.elapsed());
}

#[test]
fn downloads_and_their_queue() {
    let mut l = new("downloads");
    let manga = l.remember(1, &[info("/a", "A")]).unwrap()[0].id;
    let list = [ch("/3", 3.0), ch("/2", 2.0), ch("/1", 1.0)];
    l.merge_chapters(manga, &list).unwrap();
    let id: Vec<i64> = l.chapters(manga).unwrap().iter().map(|c| c.id).collect();
    assert_eq!(l.queue_downloads(&[id[2], id[1], 99]).unwrap(), 2);
    assert_eq!(l.queue_downloads(&[id[2], id[0]]).unwrap(), 1, "it waits already");
    assert_eq!(l.next_download().unwrap().unwrap().chapter, id[2]);
    l.move_downloads(|d| d.chapter == id[0], true).unwrap();
    assert_eq!(l.download_queue().unwrap().iter().map(|d| d.chapter).collect::<Vec<_>>(), [id[0], id[2], id[1]]);
    assert!(l.download_done(id[2], "a/b.cbz", 700, 20).unwrap());
    l.download_failed(id[0], "http").unwrap();
    assert_eq!(l.next_download().unwrap().unwrap().chapter, id[1]);
    assert_eq!(l.queue_downloads(&[id[0], id[2]]).unwrap(), 1, "the failed one gets another try");
    assert_eq!(l.download_bytes().unwrap(), 700);
    assert_eq!(l.chapters(manga).unwrap()[2].download, Some(DownloadState::There));

    // The source no longer lists it, or has it at another address.
    let merged = l.merge_chapters(manga, &list[..2]).unwrap();
    assert_eq!((merged.removed, l.chapters(manga).unwrap().len()), (0, 3));
    let merged = l.merge_chapters(manga, &[ch("/new", 1.0), list[1].clone()]).unwrap();
    assert_eq!((merged.added, merged.moved, merged.removed), (1, 1, 2), "a waiting one goes");
    let there = l.downloads(Some(manga)).unwrap();
    assert_eq!((there.len(), there[0].file.as_str()), (1, "a/b.cbz"));
    assert_eq!(l.chapter(there[0].chapter).unwrap().unwrap().info.url, "/new");
    l.set_favorite(manga, true).unwrap();
    assert_eq!(l.library().unwrap()[0].downloaded, 1);
    l.forget_downloads(&[there[0].chapter]).unwrap();
    assert!(l.downloads(None).unwrap().is_empty() && l.library().unwrap()[0].downloaded == 0);
}

#[test]
fn the_queue_in_every_order() {
    let mut l = new("order");
    let manga: Vec<i64> = l.remember(1, &[info("/a", "A"), info("/b", "B")]).unwrap().iter().map(|m| m.id).collect();
    let at = |url: &str, number: f64, date: i64| ChapterInfo { date_upload: date, ..ch(url, number) };
    l.merge_chapters(manga[0], &[at("/3", 3.0, 10), at("/1", 1.0, 40), at("/?", -1.0, 20)]).unwrap();
    l.merge_chapters(manga[1], &[at("/2", 2.0, 30), at("/1", 1.0, 0)]).unwrap();
    let all: Vec<i64> = manga.iter().flat_map(|m| l.chapters(*m).unwrap()).map(|c| c.id).collect();
    let [a3, a1, a, b2, b1] = all[..] else { panic!() };
    l.queue_downloads(&all).unwrap();
    let order = |l: &Library| l.download_queue().unwrap().iter().map(|d| d.chapter).collect::<Vec<_>>();
    use DownloadOrder::*;
    for (by, down, wanted) in [
        (Number, false, [a1, b1, b2, a3, a]),
        (Number, true, [a3, b2, a1, b1, a]),
        (Uploaded, false, [a3, a, b2, a1, b1]),
        (Uploaded, true, [a1, b2, a, a3, b1]),
    ] {
        l.sort_downloads(by, down).unwrap();
        assert_eq!(order(&l), wanted, "{by:?} {down}");
    }
    let of = |manga: i64| move |d: &Download| d.manga == manga;
    l.download_failed(b1, "http").unwrap();
    l.move_downloads(of(manga[1]), true).unwrap();
    assert_eq!(order(&l), [b2, b1, a1, a, a3]);
    assert!(l.download_queue().unwrap().iter().all(|d| d.state == DownloadState::Waiting), "it gets another try");
    l.move_downloads(of(manga[1]), false).unwrap();
    assert_eq!(order(&l), [a1, a, a3, b2, b1]);
    l.move_downloads(|d| d.chapter == a1, false).unwrap();
    assert_eq!(l.next_download().unwrap().unwrap().chapter, a);
    // Later ones still go to the end.
    l.forget_downloads(&[a]).unwrap();
    l.queue_downloads(&[a]).unwrap();
    assert_eq!(order(&l), [a3, b2, b1, a1, a]);
}

#[test]
fn new_chapters_are_listed_once() {
    let mut l = new("new-chapters");
    let manga = l.remember(1, &[info("/a", "A")]).unwrap()[0].id;
    l.set_favorite(manga, true).unwrap();
    let new = |l: &Library| l.new_chapters((i64::MAX, 0), 50, |_| true).unwrap().iter().map(|c| c.name.clone()).collect::<Vec<_>>();
    let mut list = vec![ch("/2", 2.0), ch("/1", 1.0)];
    l.merge_chapters(manga, &list).unwrap();
    assert!(new(&l).is_empty(), "the first time all of them are new");
    list.insert(0, ch("/3", 3.0));
    list.insert(0, ch("/4", 4.0));
    for _ in 0..3 {
        l.merge_chapters(manga, &list).unwrap();
        assert_eq!(new(&l), ["Chapter 4", "Chapter 3"]);
    }
    // Another address for the same chapter isn't news.
    list[2] = ch("/2b", 2.0);
    l.merge_chapters(manga, &list).unwrap();
    assert_eq!(new(&l).len(), 2);
    let first = &l.new_chapters((i64::MAX, 0), 1, |_| true).unwrap()[0];
    let rest = l.new_chapters((first.at, first.chapter), 50, |_| true).unwrap();
    assert_eq!((rest.len(), rest[0].name.as_str()), (1, "Chapter 3"));
    assert_eq!((l.count_new(0).unwrap(), l.count_new(l.newest_new().unwrap()).unwrap()), (2, 0));
    l.set_read(&[first.chapter], true).unwrap();
    assert_eq!(l.count_new(0).unwrap(), 1, "one was read");
    assert_eq!(l.new_chapters((i64::MAX, 0), 1, |c| !c.read).unwrap()[0].name, "Chapter 3");
    l.set_favorite(manga, false).unwrap();
    assert!(new(&l).is_empty() && l.count_new(0).unwrap() == 0, "not in the library");
}

#[test]
fn a_manga_moves_to_another_source_and_back() {
    let mut l = new("moves");
    let old = l.remember(1, &[info("/old", "A")]).unwrap()[0].id;
    let to = l.remember(2, &[info("/new", "A")]).unwrap()[0].id;
    l.merge_chapters(old, &[ch("/3", 3.0), ch("/2", 2.0), ch("/1", 1.0)]).unwrap();
    l.merge_chapters(to, &[ch("/n4", 4.0), ch("/n3", 3.0), ch("/n3b", 3.0), ch("/n1", 1.0), ch("/n0", 0.5)]).unwrap();
    l.set_favorite(old, true).unwrap();
    let added = l.manga(old).unwrap().unwrap().favorite_at;
    l.set_reader_flags(old, 3).unwrap();
    l.set_chapter_flags(old, 0x100).unwrap();
    let id = |l: &Library, manga, url: &str| l.chapters(manga).unwrap().into_iter().find(|c| c.info.url == url).unwrap().id;
    let category = l.add_category("Reading", 0).unwrap();
    l.categorize(&[old], &[category], &[]).unwrap();
    for (url, page, finished) in [("/1", 9, true), ("/2", 9, true), ("/3", 7, false)] {
        l.save_progress(id(&l, old, url), page, finished, 1000).unwrap();
        // Nobody reads two chapters in the same millisecond, but a fast machine does, and then neither is the last one.
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    l.set_bookmark(&[id(&l, old, "/1")], true).unwrap();

    let state = |l: &Library, manga| -> Vec<(String, bool, bool, i64)> {
        l.chapters(manga).unwrap().into_iter().map(|c| (c.info.url, c.read, c.bookmark, c.last_page)).collect()
    };
    let s = |url: &str, read, bookmark, page| (url.to_string(), read, bookmark, page);
    let link = Track { manga: old, service: 2, remote: 77, title: "A".into(), status: 1, read: 2.0, ..Default::default() };
    l.save_track(&link).unwrap();
    assert_eq!((l.read_up_to(old, &[]).unwrap(), l.read_up_to(old, &[id(&l, old, "/1")]).unwrap()), (2.0, 1.0));
    l.move_manga(old, to, false, |_| true).unwrap();
    assert_eq!((l.tracks(old).unwrap(), l.tracks(to).unwrap()), (vec![], vec![Track { manga: to, ..link.clone() }]));
    assert_eq!(state(&l, to), [s("/n4", false, false, 0), s("/n3", false, false, 7), s("/n3b", false, false, 0), s("/n1", true, true, 0), s("/n0", true, false, 0)]);
    let m = l.manga(to).unwrap().unwrap();
    assert_eq!((m.favorite_at, m.reader_flags, m.chapter_flags, m.unread), (added, 3, 0x100, 3));
    assert_eq!(l.categories_of(to).unwrap(), [category]);
    assert_eq!(l.library().unwrap().len(), 1);
    // Chapter 2 isn't there: when it was read stays with the old manga.
    let history = |l: &Library| -> Vec<(i64, String)> { l.history(i64::MAX, 9, |_| true).unwrap().into_iter().map(|h| (h.manga, h.chapter_name)).collect() };
    assert_eq!(history(&l), [(to, "Chapter 3".to_string()), (old, "Chapter 2".to_string())]);

    // Back, after reading on.
    l.set_read(&[id(&l, to, "/n3")], true).unwrap();
    l.move_manga(to, old, false, |_| true).unwrap();
    assert_eq!(state(&l, old), [s("/3", true, false, 0), s("/2", true, false, 0), s("/1", true, true, 0)]);
    let ids: Vec<i64> = l.library().unwrap().iter().map(|e| e.manga.id).collect();
    assert_eq!((ids, l.manga(old).unwrap().unwrap().favorite_at), (vec![old], added));
    assert_eq!(history(&l), [(old, "Chapter 3".to_string())]);

    // Both stay.
    l.move_manga(old, to, true, |_| true).unwrap();
    assert_eq!(l.library().unwrap().len(), 2);
    assert_eq!(history(&l).len(), 2);
    assert_eq!((l.tracks(old).unwrap(), l.tracks(to).unwrap()), (vec![link.clone()], vec![Track { manga: to, ..link }]));
}

#[test]
fn hidden_groups_and_the_counts() {
    let mut l = new("groups");
    let id = l.remember(1, &[info("/a", "A")]).unwrap()[0].id;
    l.set_favorite(id, true).unwrap();
    let by = |url: &str, number, group: &str| ChapterInfo { scanlators: group.into(), ..ch(url, number) };
    let counts = |l: &Library| {
        let m = l.manga(id).unwrap().unwrap();
        // They must be what one finds by counting.
        let shown: Vec<_> = l.chapters(id).unwrap().into_iter().filter(|c| !c.hidden).collect();
        assert_eq!((m.chapters, m.unread), (shown.len() as i64, shown.iter().filter(|c| !c.read).count() as i64));
        (m.chapters, m.unread, m.hidden)
    };
    let mut list = vec![by("/3", 3.0, "Bad"), by("/2b", 2.0, "Bad"), by("/2", 2.0, "Good, Bad"), by("/1", 1.0, "")];
    l.merge_chapters(id, &list).unwrap();
    let chapter = |l: &Library, url: &str| l.chapters(id).unwrap().into_iter().find(|c| c.info.url == url).unwrap();
    l.set_read(&[chapter(&l, "/2b").id, chapter(&l, "/1").id], true).unwrap();
    l.set_bookmark(&[chapter(&l, "/3").id], true).unwrap();
    assert_eq!(counts(&l), (4, 2, 0));

    // The whole text counts: "Good, Bad" is another one. A chapter without a group can't be hidden.
    l.set_hidden_groups(id, &["Bad".into(), "".into(), "Nobody".into()]).unwrap();
    assert_eq!((counts(&l), l.hidden_groups(id).unwrap()), ((2, 1, 2), vec!["Bad".to_string(), "Nobody".into()]));
    assert!(!l.library().unwrap()[0].bookmarked);

    // Read and unread while hidden.
    l.set_read(&[chapter(&l, "/3").id], true).unwrap();
    l.set_read(&[chapter(&l, "/2b").id], false).unwrap();
    assert_eq!(counts(&l), (2, 1, 2));

    // An update: one of each, one that changes its group, and one that goes.
    list.remove(1);
    list[1].scanlators = "Bad".into();
    list.splice(0..0, [by("/5", 5.0, "Good"), by("/4", 4.0, "Bad")]);
    let merged = l.merge_chapters(id, &list).unwrap();
    assert_eq!((merged.added, merged.removed, &merged.new), (2, 1, &vec![chapter(&l, "/5").id]), "a hidden one is no news");
    assert_eq!(counts(&l), (2, 1, 3));
    let new = |l: &Library| l.new_chapters((i64::MAX, 0), 9, |_| true).unwrap().into_iter().map(|c| c.name).collect::<Vec<_>>();
    assert_eq!((new(&l), l.count_new(0).unwrap()), (vec!["Chapter 5".to_string()], 1));

    // Shown again.
    l.set_hidden_groups(id, &["Nobody".into()]).unwrap();
    assert_eq!((counts(&l), new(&l).len()), ((5, 3, 0), 2));
    assert!(l.library().unwrap()[0].bookmarked);

    // A group of a whole manga: it still has chapters, and it isn't forgotten in a backup when it was never read.
    l.set_hidden_groups(id, &["Good".into(), "Bad".into()]).unwrap();
    l.set_read(&[chapter(&l, "/1").id], false).unwrap();
    l.set_favorite(id, false).unwrap();
    assert!(l.manga(id).unwrap().unwrap().has_chapters());
    assert_eq!(l.to_back_up().unwrap(), [id]);
}

#[test]
fn hidden_groups_move_along() {
    let mut l = new("groups-move");
    let by = |url: &str, number, group: &str| ChapterInfo { scanlators: group.into(), ..ch(url, number) };
    let old = l.remember(1, &[info("/old", "A")]).unwrap()[0].id;
    let to = l.remember(2, &[info("/new", "A")]).unwrap()[0].id;
    l.merge_chapters(old, &[by("/1b", 1.0, "Bad"), by("/1", 1.0, "Good")]).unwrap();
    l.merge_chapters(to, &[by("/n1b", 1.0, "Bad"), by("/n1", 1.0, "Other")]).unwrap();
    l.set_favorite(old, true).unwrap();
    l.set_hidden_groups(old, &["Bad".into()]).unwrap();
    l.save_progress(l.chapters(old).unwrap()[0].id, 7, false, 1000).unwrap();
    l.move_manga(old, to, false, |_| true).unwrap();
    let pages: Vec<_> = l.chapters(to).unwrap().into_iter().map(|c| (c.info.url, c.hidden, c.last_page)).collect();
    assert_eq!(pages, [("/n1b".to_string(), true, 0), ("/n1".into(), false, 7)], "the page goes to the one that is shown");
}

/// Who reads 1 to 3 has read them, whatever a hidden group put in between.
#[test]
fn tracking_passes_hidden_groups() {
    let mut l = new("groups-track");
    let id = l.remember(1, &[info("/a", "A")]).unwrap()[0].id;
    let extra = ChapterInfo { scanlators: "Bad".into(), ..ch("/2.5", 2.5) };
    l.merge_chapters(id, &[ch("/3", 3.0), extra, ch("/2", 2.0), ch("/1", 1.0)]).unwrap();
    let read: Vec<i64> = l.chapters(id).unwrap().iter().filter(|c| c.info.scanlators.is_empty()).map(|c| c.id).collect();
    l.set_read(&read, true).unwrap();
    assert_eq!(l.read_up_to(id, &[]).unwrap(), 2.0);
    l.set_hidden_groups(id, &["Bad".into()]).unwrap();
    assert_eq!(l.read_up_to(id, &[]).unwrap(), 3.0);
}

#[test]
fn notes_and_own_covers_move_along() {
    let mut l = new("notes-move");
    let old = l.remember(1, &[info("/old", "A")]).unwrap()[0].id;
    let to = l.remember(2, &[info("/new", "A")]).unwrap()[0].id;
    let has = |l: &Library, id| l.manga(id).unwrap().map(|m| (m.notes, m.own_cover)).unwrap();
    let is = |notes: &str, cover: &str| (notes.to_string(), cover.to_string());
    assert!(l.to_back_up().unwrap().is_empty());
    l.set_notes(old, "Good").unwrap();
    assert_eq!(l.to_back_up().unwrap(), [old], "also outside the library");
    l.set_own_cover(old, "a.jpg").unwrap();
    l.set_favorite(old, true).unwrap();
    // The source knows nothing of them.
    l.set_details(old, &info("/old", "A")).unwrap();
    l.move_manga(old, to, false, |_| true).unwrap();
    assert_eq!((has(&l, old), has(&l, to)), (is("Good", "a.jpg"), is("Good", "a.jpg")));
    // Back again: what was changed meanwhile counts, not what stayed there.
    l.set_notes(to, "Better").unwrap();
    l.set_own_cover(to, "b.jpg").unwrap();
    assert!(l.uses_cover("a.jpg").unwrap());
    l.move_manga(to, old, false, |_| true).unwrap();
    assert_eq!(has(&l, old), is("Better", "b.jpg"));
    assert!(!l.uses_cover("a.jpg").unwrap());
    // Both in the library: no note is lost, and the cover that is there stays.
    l.set_favorite(to, true).unwrap();
    l.set_notes(to, "There").unwrap();
    l.set_own_cover(to, "c.jpg").unwrap();
    l.move_manga(old, to, true, |_| true).unwrap();
    assert_eq!(has(&l, to), is("Better\n\nThere", "c.jpg"));
    // From one without any.
    l.set_notes(old, "").unwrap();
    l.set_own_cover(old, "").unwrap();
    l.move_manga(old, to, true, |_| true).unwrap();
    assert_eq!(has(&l, to), is("Better\n\nThere", "c.jpg"));
}
