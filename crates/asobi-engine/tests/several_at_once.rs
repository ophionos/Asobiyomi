//! A page's picture in three steps: what would the extension ask for, fetch it, finish it. The result must be the same as in one go.

mod common;

use asobi_engine::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

type Asked = Rc<RefCell<Vec<String>>>;

struct Noting(Asked, common::TestSites);

impl Host for Noting {
    fn http(&mut self, r: &HttpRequest) -> Result<HttpResponse, String> {
        self.0.borrow_mut().push(format!("{} {}", r.method, r.url));
        self.1.http(r)
    }
}

/// An extension with the pages of its first chapter, and what it asks its sites from now on.
fn opened(name: &str) -> (Extension, i64, Vec<Page>, Asked) {
    let asked = Asked::default();
    set_host(Box::new(Noting(asked.clone(), common::TestSites)));
    let ext = Extension::open(&common::fixture(name), "Mozilla/5.0").unwrap();
    let source = ext.sources().unwrap().into_iter().find(|s| s.lang == "en" || name.starts_with("ja")).unwrap().id;
    let manga = ext.popular(source, 1).unwrap().manga.remove(0);
    let chapter = ext.update(source, &manga).unwrap().1.remove(0);
    let pages = ext.pages(source, &chapter).unwrap();
    asked.borrow_mut().clear();
    (ext, source, pages, asked)
}

#[test]
fn three_steps_give_the_same_picture() {
    for name in ["en.mangapill-v1.6.1", "en.mangasushi-v1.6.72", "all.mangadex-v1.6.9", "ja.shonenjumpplus-v1.6.3"] {
        let (ext, source, pages, asked) = opened(name);
        let whole: Vec<Image> = pages[..4].iter().map(|p| ext.image(source, p).unwrap()).collect();
        let before = std::mem::take(&mut *asked.borrow_mut());

        // All are prepared before the first is fetched, and they come back in another order.
        let prepared: Vec<Prepared> = pages[..4].iter().map(|p| ext.prepare_image(source, p).unwrap()).collect();
        assert_eq!(*asked.borrow(), Vec::<String>::new(), "{name}: preparing sends nothing");
        for at in [2, 0, 3, 1] {
            let request = prepared[at].request.as_ref().unwrap();
            let answer = Noting(asked.clone(), common::TestSites).http(request);
            let (image, used) = ext.finish_image(source, &prepared[at], answer).unwrap();
            assert!(used, "{name}: asked for something else");
            assert!(image.bytes == whole[at].bytes && image.mime == whole[at].mime, "{name}: page {at} differs");
        }
        let mut now = asked.borrow().clone();
        let mut before = before;
        (now.sort(), before.sort());
        assert_eq!(now, before, "{name}: as many requests as in one go");
        println!("{name}: {} requests for 4 pages", now.len());
    }
}

#[test]
fn what_goes_wrong_is_told_as_before() {
    let (ext, source, pages, asked) = opened("ja.shonenjumpplus-v1.6.3");
    let prepared = ext.prepare_image(source, &pages[0]).unwrap();
    let e = ext.finish_image(source, &prepared, Err("timeout: too slow".into())).unwrap_err();
    assert_eq!(e.network.as_deref(), Some("timeout: too slow"));
    let missing = HttpResponse { status: 404, ..Default::default() };
    let e = ext.finish_image(source, &prepared, Ok(missing)).unwrap_err();
    assert!(e.message.contains("HTTP 404") || e.message.contains("HTTP error 404"), "{e}");
    assert!(asked.borrow().is_empty());

    // An answer to something else is left alone, and the picture comes from the site.
    let mut other = prepared.clone();
    other.request.as_mut().unwrap().url.push_str("?other");
    let (image, used) = ext.finish_image(source, &other, Ok(HttpResponse { status: 200, ..Default::default() })).unwrap();
    assert!(!used && !image.bytes.is_empty());
    assert_eq!(asked.borrow().len(), 1);
    // Nothing of it stays for the next page.
    assert_eq!(ext.image(source, &pages[1]).unwrap().bytes, ext.image(source, &pages[1]).unwrap().bytes);
}

/// Another extension's file with the program of tests/awkward in it.
fn awkward() -> (Extension, i64, Asked) {
    let mut from = zip::ZipArchive::new(std::io::Cursor::new(common::fixture("en.mangapill-v1.6.1"))).unwrap();
    let mut to = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    to.start_file("AndroidManifest.xml", zip::write::SimpleFileOptions::default()).unwrap();
    std::io::copy(&mut from.by_name("AndroidManifest.xml").unwrap(), &mut to).unwrap();
    to.start_file("classes.dex", zip::write::SimpleFileOptions::default()).unwrap();
    std::io::Write::write_all(&mut to, include_bytes!("awkward/awkward.dex")).unwrap();
    let asked = Asked::default();
    set_host(Box::new(Awkward(asked.clone())));
    let ext = Extension::open(&to.finish().unwrap().into_inner(), "Mozilla/5.0").unwrap();
    let source = ext.sources().unwrap()[0].id;
    (ext, source, asked)
}

/// Every picture is its address.
struct Awkward(Asked);

impl Host for Awkward {
    fn http(&mut self, r: &HttpRequest) -> Result<HttpResponse, String> {
        let token = r.headers.iter().any(|(name, _)| name == "X-Token");
        let body = format!("{}{}", r.url, if token { " with token" } else { "" });
        self.0.borrow_mut().push(body.clone());
        Ok(HttpResponse { status: 200, body: body.into_bytes(), final_url: r.url.clone(), ..Default::default() })
    }
}

fn page(name: &str) -> Page {
    Page::kept(serde_json::json!({ "index": 0, "url": "", "imageUrl": format!("https://awkward.invalid/{name}") }))
}

fn ready(ext: &Extension, source: i64, page: &Page) -> Prepared {
    loop {
        let prepared = ext.prepare_image(source, page).unwrap();
        if prepared.wait == 0 {
            return prepared;
        }
        assert!(prepared.request.is_none() && prepared.wait <= 400);
        std::thread::sleep(Duration::from_millis(prepared.wait));
    }
}

#[test]
fn a_limit_counts_each_request_once() {
    let (ext, source, asked) = awkward();
    let started = Instant::now();
    let mut times = Vec::new();
    for i in 0..9 {
        let page = page(&format!("plain{i}"));
        // Preparing never sleeps: finished pages would have to wait too.
        let asking = Instant::now();
        let first = ext.prepare_image(source, &page).unwrap();
        assert!(asking.elapsed() < Duration::from_millis(200), "{:?}", asking.elapsed());
        let prepared = if first.wait == 0 { first } else { ready(&ext, source, &page) };
        times.push(started.elapsed());
        let answer = Awkward(asked.clone()).http(prepared.request.as_ref().unwrap());
        let finishing = Instant::now();
        let (image, used) = ext.finish_image(source, &prepared, answer).unwrap();
        assert!(used && image.bytes.ends_with(format!("plain{i}").as_bytes()));
        assert!(finishing.elapsed() < Duration::from_millis(200), "it was counted before");
    }
    println!("9 requests, 2 in 400 ms allowed: {times:?}");
    assert!(times.windows(3).all(|w| w[2] - w[0] >= Duration::from_millis(395)), "more than allowed");
    // Counted twice, it would take twice as long.
    assert!(times[8] < Duration::from_millis(2400));
    assert_eq!(asked.borrow().len(), 9);
}

#[test]
fn awkward_extensions_get_their_pictures_too() {
    let (ext, source, asked) = awkward();
    let get = |prepared: &Prepared| {
        let answer = Awkward(asked.clone()).http(prepared.request.as_ref().unwrap());
        let (image, used) = ext.finish_image(source, prepared, answer).unwrap();
        (String::from_utf8(image.bytes).unwrap(), used)
    };
    // It wants another address the second time: it gets that one, and we hear that preparing is of no use.
    let (picture, used) = get(&ready(&ext, source, &page("changes")));
    assert!(picture.starts_with("https://awkward.invalid/changes?") && !used, "{picture}");
    assert_eq!(asked.borrow().len(), 2);

    // Several requests for a picture: what was fetched is the first one's answer.
    let two = [ready(&ext, source, &page("token1")), ready(&ext, source, &page("token2"))];
    assert_eq!(get(&two[0]), ("https://awkward.invalid/token1 with token".into(), true));
    // The second has a token by now, so it asks for its picture at once.
    assert_eq!(get(&two[1]), ("https://awkward.invalid/token2 with token".into(), false));

    // Neither its lock nor its `catch` noticed that a call ended early, and the other way still works.
    assert_eq!(ext.image(source, &page("plain")).unwrap().bytes, b"https://awkward.invalid/plain with token");
    assert!(!asked.borrow().iter().any(|a| a.contains("second")), "{:?}", asked.borrow());
}
