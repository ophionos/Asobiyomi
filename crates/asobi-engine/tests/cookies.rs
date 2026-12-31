//! Deleting the cookies of one extension: it sends none any more, while it is open, and another site's are still there.

mod common;

use asobi_engine::*;
use std::cell::RefCell;
use std::rc::Rc;

/// Writes down which cookies each request sends.
struct Noting(Rc<RefCell<Vec<String>>>, common::TestSites);

impl Host for Noting {
    fn http(&mut self, r: &HttpRequest) -> Result<HttpResponse, String> {
        let cookies = r.headers.iter().filter(|(name, _)| name.eq_ignore_ascii_case("cookie")).map(|(_, c)| c.as_str());
        self.0.borrow_mut().push(cookies.collect::<Vec<_>>().join("; "));
        self.1.http(r)
    }
}

fn cookie(name: &str, domain: &str, host_only: bool) -> serde_json::Value {
    serde_json::json!({ "name": name, "value": "1", "domain": domain, "hostOnly": host_only, "path": "/", "secure": true, "httpOnly": true,
        "expires": 4_000_000_000_i64 })
}

#[test]
fn an_extension_forgets_its_cookies_and_no_others() {
    let sent = Rc::<RefCell<Vec<String>>>::default();
    set_host(Box::new(Noting(sent.clone(), common::TestSites)));
    let ext = Extension::open(&common::fixture("en.mangapill-v1.6.1"), "Mozilla/5.0").unwrap();
    let source = ext.sources().unwrap().remove(0);
    let list = [
        cookie("login", "mangapill.com", false),
        cookie("own", "mangapill.com", true),
        cookie("below", "api.mangapill.com", true),
        cookie("other", "site.example", false),
        cookie("alike", "notmangapill.com", false),
    ];
    load_cookies(&serde_json::json!(list).to_string());
    let asks = || {
        sent.borrow_mut().clear();
        ext.popular(source.id, 1).unwrap();
        sent.borrow().join(" ")
    };
    let before = asks();
    assert!(before.contains("login=1") && before.contains("own=1"), "{before}");
    assert_eq!(delete_cookies(Some(&[source.home.clone()])), 3);
    assert_eq!(asks(), "", "the open extension");
    let left = save_cookies();
    assert!(left.contains("other") && left.contains("alike") && !left.contains("login") && !left.contains("below"), "{left}");
    assert_eq!(cookies_for("https://site.example/x").as_deref(), Some("other=1"));

    // What is sent below a site belongs to the whole of it, unless the cookie is for its own address only.
    load_cookies(&serde_json::json!([cookie("whole", "mangapill.com", false), cookie("top", "mangapill.com", true)]).to_string());
    assert_eq!(delete_cookies(Some(&["https://www.en.mangapill.com:443/path".into()])), 1);
    assert_eq!(cookies_for("https://mangapill.com/").as_deref(), Some("top=1"));
    assert_eq!(delete_cookies(Some(&[String::new()])), 0);
    assert_eq!(delete_cookies(None), 3);
    assert_eq!(save_cookies(), "[]");
}
