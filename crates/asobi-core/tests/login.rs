//! Logging in to a source's site with a browser, over the relay in login.rs. Here the browser is a few lines, and the site invented
//! (`wants_a_login` in network.rs).

mod app;
use app::*;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

struct Browser {
    host: String,
    cookies: Vec<(String, String)>,
}

struct Page {
    status: u16,
    head: String,
    body: String,
}

impl Page {
    fn header(&self, name: &str) -> &str {
        self.head.lines().filter_map(|l| l.split_once(": ")).find(|(n, _)| n.eq_ignore_ascii_case(name)).map_or("", |(_, v)| v)
    }
}

impl Browser {
    fn once(&mut self, method: &str, path: &str, body: &str) -> Page {
        let cookies: Vec<String> = self.cookies.iter().map(|(n, v)| format!("{n}={v}")).collect();
        let text = format!(
            "{method} {path} HTTP/1.1\r\nHost: {0}\r\nOrigin: http://{0}\r\nAccept: text/html\r\nCookie: {1}\r\nContent-Length: {2}\r\n\r\n{body}",
            self.host, cookies.join("; "), body.len()
        );
        let mut stream = TcpStream::connect(&self.host).unwrap();
        // In two pieces, as it happens on a network.
        let (one, two) = text.as_bytes().split_at(text.len() / 2);
        stream.write_all(one).unwrap();
        std::thread::sleep(Duration::from_millis(30));
        stream.write_all(two).unwrap();
        let mut all = String::new();
        stream.read_to_string(&mut all).unwrap();
        let (head, body) = all.split_once("\r\n\r\n").unwrap();
        let page = Page { status: head[9..12].parse().unwrap(), head: head.into(), body: body.into() };
        for line in head.lines().filter_map(|l| l.strip_prefix("Set-Cookie: ")) {
            let (name, value) = line.split(';').next().unwrap().split_once('=').unwrap();
            self.cookies.retain(|(n, _)| n != name);
            self.cookies.push((name.into(), value.into()));
        }
        page
    }

    /// Follows redirects as a browser does.
    fn go(&mut self, method: &str, place: &str, body: &str) -> Page {
        let (mut method, mut place, mut body) = (method, place.to_string(), body);
        for _ in 0..9 {
            let path = place.strip_prefix(&format!("http://{}", self.host)).unwrap_or(&place).to_string();
            assert!(path.starts_with('/'), "away from the relay: {path}");
            let page = self.once(method, &path, body);
            if !(300..400).contains(&page.status) {
                return page;
            }
            if page.status != 307 {
                (method, body) = ("GET", "");
            }
            place = page.header("location").into();
        }
        panic!("it goes round and round");
    }
}

/// The first event of a request.
fn event(app: &App, id: u64) -> Value {
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(20) {
        if let Some(e) = app.core.next_event().map(|e| serde_json::from_str::<Value>(&e).unwrap()) {
            if e["id"] == id {
                return e;
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("no event came");
}

fn begin(app: &App, source: &Value) -> (u64, Browser, String) {
    let id = app.core.request(&json!({ "request": "login", "source": source, "done": "Done" }).to_string());
    let e = event(app, id);
    assert_eq!(e["event"], "part", "{e}");
    let url = e["url"].as_str().unwrap().to_string();
    let host = url.strip_prefix("http://").unwrap().split('/').next().unwrap().to_string();
    assert!(host.starts_with("127.0.0.1:"), "{host}");
    (id, Browser { host, cookies: Vec::new() }, url)
}

fn wants_login(name: &str) -> (App, Value) {
    let (app, _) = opened(name, PILL);
    std::fs::write(app.dir.join("test-sites/login"), "").unwrap();
    // The jar belongs to the program, so to all tests of this file.
    app.ok("delete_cookies", json!({}));
    let source = app.ok("sources", json!({}))["sources"][0]["id"].clone();
    (app, source)
}

fn list(app: &App, source: &Value) -> Value {
    app.ask("browse", json!({ "source": source, "list": "popular", "fresh": true }))
}

#[test]
fn a_login_in_the_browser_counts_for_the_extension() {
    let (app, source) = wants_login("login");
    assert_eq!(list(&app, &source)["error"], "login");
    let (id, mut browser, url) = begin(&app, &source);

    // Nobody gets in without the address.
    assert_eq!(browser.once("GET", "/", "").status, 403);
    assert_eq!(browser.once("GET", "/.asobi/start/0", "").status, 403);
    assert_eq!(browser.once("GET", "/.asobi/done", "").status, 403);

    let home = browser.go("GET", &url, "");
    assert!(home.body.contains("<title>Home") && home.body.contains(">Done</a>"), "{}", home.body);
    assert!(!home.body.contains("//account.mangapill.com") && home.header("content-security-policy").is_empty(), "{}", home.body);
    // Silent connections, as browsers open them, hold nobody up.
    let silent: Vec<_> = (0..9).map(|_| TcpStream::connect(&browser.host).unwrap()).collect();
    let link = home.body.split("href=\"").nth(1).unwrap().split('"').next().unwrap().to_string();
    assert!(browser.go("GET", &link, "").body.contains("<title>Log in"));
    assert_eq!(browser.go("POST", "/enter", "user=me&password=wrong").status, 403);
    let welcome = browser.go("POST", "/enter", "user=me&password=test");
    assert!(welcome.body.contains("<title>Welcome"), "{}", welcome.body);
    drop(silent);
    // The browser has the cookie for scripts, and not the one that is only for the site.
    let names: Vec<&str> = browser.cookies.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["asobi_relay", "seen"]);

    assert_eq!(browser.go("GET", "/.asobi/done", "").status, 200);
    let end = app.wait(id);
    assert_eq!((&end["event"], &end["cookies"]), (&json!("done"), &json!(2)), "{end}");
    assert!(TcpStream::connect(&browser.host).is_err(), "it still listens");

    assert_ne!(list(&app, &source)["event"], "error");
    let app = app.restart();
    assert_ne!(list(&app, &source)["event"], "error", "after a restart");
    let log = std::fs::read_to_string(app.dir.join("log.txt")).unwrap_or_default();
    assert!(!log.contains("secret") && !log.contains("password") && !log.contains("mangapill.com"), "{log}");

    // Logging out is deleting the cookies.
    app.ok("delete_cookies", json!({ "package": PILL }));
    assert_eq!(list(&app, &source)["error"], "login");
}

#[test]
fn a_closed_browser_and_a_second_login() {
    let (app, source) = wants_login("login-closed");
    assert_eq!(list(&app, &source)["error"], "login");
    let (first, mut browser, url) = begin(&app, &source);
    browser.go("GET", &url, "");
    // A second one ends the first.
    let (second, mut browser, url) = begin(&app, &source);
    assert_ne!(first, second);
    browser.go("GET", &url, "");
    browser.go("GET", "/.asobi/at/https/account.mangapill.com/", "");
    browser.go("POST", "/enter", "password=test");
    // The user closes the browser without the button.
    app.core.cancel(second);
    let started = Instant::now();
    while list(&app, &source)["event"] == "error" {
        assert!(started.elapsed() < Duration::from_secs(5));
    }
    assert_eq!(app.error("login", json!({ "source": 1 })), "not_installed");
}

#[test]
fn a_site_that_cannot_be_reached_ends_it() {
    let (app, source) = wants_login("login-offline");
    let (id, mut browser, url) = begin(&app, &source);
    std::fs::write(app.dir.join("test-sites/offline"), "").unwrap();
    assert_eq!(browser.go("GET", &url, "").status, 502);
    let end = app.wait(id);
    assert_eq!(end["error"], "offline", "{end}");
}

#[test]
fn where_things_are_on_the_web() {
    let (app, _) = opened("web", PILL);
    let source = app.ok("sources", json!({}))["sources"][0]["id"].clone();
    let home = app.ok("web_page", json!({ "source": source }));
    assert_eq!(home["address"], "https://mangapill.com");
    assert!(home["code"].as_array().unwrap().len() >= 21, "{home}");

    let manga = app.ok("browse", json!({ "source": source, "list": "popular" }))["manga"][0]["id"].clone();
    let chapter = app.ok("manga", json!({ "id": manga, "refresh": true }))["chapters"][0]["id"].clone();
    for (what, id) in [("manga", manga), ("chapter", chapter.clone())] {
        let page = app.ok("web_page", json!({ what: id }));
        let address = page["address"].as_str().unwrap();
        assert!(address.starts_with(if what == "manga" { "https://mangapill.com/manga/" } else { "https://mangapill.com/chapters/" }), "{page}");
    }
    assert_eq!(app.error("web_page", json!({ "manga": 999 })), "not_found");
    assert_eq!(app.error("web_page", json!({ "source": 1 })), "not_installed");

    // Chromium NX gets the page with its own line, as the last word.
    let chromium = app.dir.join("test-sites/chromium-nx");
    assert_eq!(app.ok("web_page", json!({ "chapter": chapter }))["chromium"], false);
    std::fs::create_dir(&chromium).unwrap();
    std::fs::write(chromium.join("chromium-full.ext4"), "").unwrap();
    std::fs::write(chromium.join("chromium-nx.nro"), "no program").unwrap();
    assert_eq!(app.ok("web_page", json!({ "chapter": chapter }))["chromium"], true);
    assert_eq!(app.error("chromium", json!({ "chapter": chapter })), "chromium");
    std::fs::write(chromium.join("chromium-nx.nro"), b"\0-w @chromium-full.ext4 chromium https://start.example/\0").unwrap();
    app.ok("chromium", json!({ "source": source, "keep": true }));
    assert_eq!(std::fs::read_to_string(chromium.join("launch.txt")).unwrap(), "-w @chromium-full.ext4 chromium https://mangapill.com\n");

    // The login comes back once Chromium NX has run. Here its disk knows another site.
    assert_eq!(app.ok("chromium_login", json!({}))["cookies"], 0);
    assert!(app.dir.join("chromium.json").exists());
    std::fs::remove_file(chromium.join("launch.txt")).unwrap();
    let mut disk = std::fs::File::create(chromium.join("profile.ext4")).unwrap();
    std::io::copy(&mut flate2::read::GzDecoder::new(&include_bytes!("chromium/profile.ext4.gz")[..]), &mut disk).unwrap();
    std::fs::write(app.dir.join("chromium.json"), r#"{"site":"https://www.site.example/"}"#).unwrap();
    assert_eq!(app.ok("chromium_login", json!({}))["cookies"], 3);
    assert!(std::fs::read_to_string(app.dir.join("cookies.json")).unwrap().contains("secret"));
    assert_eq!(app.ok("chromium_login", json!({}))["cookies"], 0);

    // A browser can begin at a chapter too.
    std::fs::write(app.dir.join("test-sites/login"), "").unwrap();
    let id = app.core.request(&json!({ "request": "login", "chapter": chapter, "done": "Done" }).to_string());
    let url = event(&app, id)["url"].as_str().unwrap().to_string();
    let host = url.strip_prefix("http://").unwrap().split('/').next().unwrap().to_string();
    let mut browser = Browser { host, cookies: Vec::new() };
    let first = browser.once("GET", url.split_once(&browser.host.clone()).unwrap().1, "");
    assert!(first.header("location").contains("/chapters/"), "{}", first.head);
    app.core.cancel(id);
    let log = std::fs::read_to_string(app.dir.join("log.txt")).unwrap_or_default();
    assert!(!log.contains("mangapill.com"), "{log}");
}
