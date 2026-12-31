//! Four unmodified Mihon extensions, from opening the APK to a page image, on made-up site answers.
mod common;

use asobi_engine::{run_flow, set_host, Extension, Flow, Host, HttpRequest, HttpResponse};
use common::{fixture, TestSites};

fn flow(name: &str, lang: &str) -> Flow {
    set_host(Box::new(TestSites));
    run_flow(&fixture(name), lang, "Mozilla/5.0", |s| println!("{:8} {:5} ms  {}", s.name, s.ms, s.detail)).unwrap()
}

#[test]
fn plain_html_site() {
    let f = flow("en.mangapill-v1.6.1", "en");
    assert_eq!((f.titles, f.chapters, f.pages), (60, 300, 40));
}

#[test]
fn madara_template_site() {
    let f = flow("en.mangasushi-v1.6.72", "en");
    assert_eq!((f.titles, f.chapters, f.pages), (25, 300, 40));
}

#[test]
fn json_api_site() {
    let f = flow("all.mangadex-v1.6.9", "en");
    assert_eq!((f.titles, f.chapters, f.pages), (20, 500, 40));
}

#[test]
fn scrambled_images_come_back_in_order() {
    let f = flow("ja.shonenjumpplus-v1.6.3", "ja");
    assert_eq!((f.titles, f.chapters, f.pages), (100, 50, 40));
    let result = image::load_from_memory(&f.image.bytes).unwrap().to_rgb8();
    let load = |url| image::load_from_memory(asobi_testsites::answer(url, b"").unwrap().0).unwrap().to_rgb8();
    let original = load("https://cdn.example/x.jpg");
    let scrambled = load("https://cdn-ak-img.shonenjumpplus.com/x");
    assert_eq!(result.dimensions(), original.dimensions());
    let difference = |a: &image::RgbImage, b: &image::RgbImage| {
        let sum: u64 = a.iter().zip(b.iter()).map(|(x, y)| u64::from(x.abs_diff(*y))).sum();
        sum as f64 / a.len() as f64
    };
    // JPEG was applied twice, so it is close, not equal. The scrambled picture is far off.
    let (after, before) = (difference(&result, &original), difference(&scrambled, &original));
    println!("average difference from the original: {after:.1}, scrambled {before:.1}");
    assert!(after < before / 4.0, "{after:.1} against {before:.1}");
}

#[test]
fn a_lost_network_is_an_error_not_a_crash() {
    struct Offline;
    impl Host for Offline {
        fn http(&mut self, _: &HttpRequest) -> Result<HttpResponse, String> {
            Err("no route to host".into())
        }
    }
    set_host(Box::new(Offline));
    let e = run_flow(&fixture("en.mangapill-v1.6.1"), "en", "Mozilla/5.0", |_| {}).unwrap_err();
    assert!(e.message.starts_with("popular: ") && e.message.contains("no route to host"), "{e}");
}

/// Every address first leads to itself with "?seen" behind it, and wants the cookie from that step back.
#[test]
fn cookies_from_a_redirect_are_kept_and_sent() {
    struct Gate;
    impl Host for Gate {
        fn http(&mut self, r: &HttpRequest) -> Result<HttpResponse, String> {
            let cookie = r.headers.iter().any(|(k, v)| k.eq_ignore_ascii_case("cookie") && v.contains("gate=open"));
            match r.url.strip_suffix("?seen=1") {
                Some(url) if cookie => TestSites.http(&HttpRequest { url: url.into(), ..r.clone() }),
                Some(_) => Ok(HttpResponse { status: 403, ..Default::default() }),
                None => Ok(HttpResponse {
                    status: 302,
                    headers: vec![("Set-Cookie".into(), "gate=open; Path=/".into()), ("Location".into(), format!("{}?seen=1", r.url))],
                    ..Default::default()
                }),
            }
        }
    }
    set_host(Box::new(Gate));
    let extension = Extension::open(&fixture("en.mangapill-v1.6.1"), "Mozilla/5.0").unwrap();
    let source = extension.sources().unwrap()[0].id;
    assert_eq!(extension.popular(source, 1).unwrap().manga.len(), 60);
}

#[test]
fn a_file_that_is_no_extension_is_refused() {
    set_host(Box::new(TestSites));
    assert!(Extension::open(b"not an apk", "Mozilla/5.0").is_err());
}
