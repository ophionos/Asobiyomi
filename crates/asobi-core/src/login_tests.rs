use super::*;

const SITE: &str = "https://www.site.example";

fn relay() -> Relay {
    Relay { key: "k".into(), ..Relay::new(SITE.into(), 7000, "Agent".into(), "Done <&>".into()) }
}

fn inward(text: &str) -> String {
    relay().inward(text.as_bytes(), SITE, false).map_or_else(|| "unchanged".into(), |b| String::from_utf8(b).unwrap())
}

fn outward(text: &str) -> String {
    relay().outward(text.as_bytes(), SITE).map_or_else(|| "unchanged".into(), |b| String::from_utf8(b).unwrap())
}

#[test]
fn a_homes_address_is_taken_apart() {
    assert_eq!(split("https://Site.example"), Some(("https://site.example".into(), "/".into())));
    assert_eq!(split("http://site.example:81/A?b#c"), Some(("http://site.example:81".into(), "/A?b".into())));
    assert_eq!(split("https://site.example?a"), Some(("https://site.example".into(), "/?a".into())));
    for wrong in ["", "site.example", "ftp://site.example", "https://", "https://me@site.example/"] {
        assert_eq!(split(wrong), None, "{wrong}");
    }
}

#[test]
fn the_sites_addresses_lead_to_the_relay() {
    assert_eq!(inward("<a href=\"https://www.site.example/a\">"), "<a href=\"http://127.0.0.1:7000/a\">");
    assert_eq!(inward("<a href='//www.site.example/a'>"), "<a href='http://127.0.0.1:7000/a'>");
    assert_eq!(inward(r#"{"u":"https:\/\/api.site.example\/a"}"#), r#"{"u":"http:\/\/127.0.0.1:7000\/.asobi\/at\/https\/api.site.example\/a"}"#);
    assert_eq!(inward("url(https://site.example/a) https://WWW.site.example"), "url(http://127.0.0.1:7000/.asobi/at/https/site.example/a) http://127.0.0.1:7000");
    assert_eq!(inward("http://www.site.example/"), "http://127.0.0.1:7000/.asobi/at/http/www.site.example/");
    for other in ["https://notsite.example/", "https://site.example.org/", "// site.example", "x //site.example is a comment", "", "https://", "\\/\\/"] {
        assert_eq!(inward(other), "unchanged", "{other}");
    }
    let place = relay().inward(b"//www.site.example/b", SITE, true).unwrap();
    assert_eq!(place, b"http://127.0.0.1:7000/b");
}

#[test]
fn the_site_never_sees_the_relays_address() {
    assert_eq!(outward("http://127.0.0.1:7000/a"), "https://www.site.example/a");
    assert_eq!(outward("back=http%3A%2F%2F127.0.0.1%3A7000%2Fa"), "back=https%3A%2F%2Fwww.site.example%2Fa");
    assert_eq!(outward("http://127.0.0.1:7000/.asobi/at/https/api.site.example/a"), "https://api.site.example/a");
    assert_eq!(outward("u=http%3A%2F%2F127.0.0.1%3A7000%2F.asobi%2Fat%2Fhttps%2Fapi.site.example%2Fa"), "u=https%3A%2F%2Fapi.site.example%2Fa");
    assert_eq!(outward("nothing"), "unchanged");
}

#[test]
fn scripts_get_only_the_cookies_that_are_for_them() {
    assert_eq!(for_scripts("a=b; Domain=site.example; Path=/x; Secure; SameSite=None; Max-Age=9").as_deref(), Some("a=b; Path=/x; Max-Age=9"));
    assert_eq!(for_scripts("a=b; Path=/; httponly"), None);
}

#[test]
fn the_button_is_on_the_page_once() {
    let page = String::from_utf8(relay().with_button(b"<body>x</BODY></html>".to_vec())).unwrap();
    assert!(page.starts_with("<body>x<a href=\"/.asobi/done\"") && page.ends_with("Done &lt;&amp;></a></BODY></html>"), "{page}");
}
