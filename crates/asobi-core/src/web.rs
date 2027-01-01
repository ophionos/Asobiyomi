//! Where a source, a manga or a chapter is on the web (#29), for a browser or a phone.
//!
//! | Request | Event |
//! |---|---|
//! | `web_page` with `source`, `manga` or `chapter` | `web_page` with `address`, and `code`: the same as a QR code, a text of 0 and 1 for each row, without the border. It is empty if the address is too long for one. `chromium`: whether Chromium NX is there to open it (chromium.rs) |
//!
//! Nothing here writes an address to the log.

use crate::app::App;
use crate::login::split;
use crate::network::user_agent;
use crate::reading::{chapter_for_source, for_source};
use crate::{log, Fail, Reply};
use qrcodegen::{QrCode, QrCodeEcc};
use serde_json::{json, Value};

/// A phone reads smaller squares badly from a console's screen: this is 77 of them in a row.
const MOST_SQUARES: i32 = 77;

pub(crate) struct WebPage {
    pub address: String,
    /// What the extension calls itself. A site may tie a login to that.
    pub agent: String,
}

enum Of {
    Source,
    Manga(asobi_engine::Manga),
    Chapter(asobi_engine::Chapter),
}

impl App {
    pub(crate) fn web_request(&mut self, name: &str, reply: Reply, r: &Value) -> Option<Reply> {
        if name != "web_page" {
            return Some(reply);
        }
        self.find_page(reply, r, |app, reply, page| {
            let code = code(&page.address, MOST_SQUARES);
            reply.send("web_page", json!({ "code": code, "address": page.address, "chromium": app.has_chromium() }));
        });
        None
    }

    /// Asks the extension, which knows its address: some let the user change it. `then` doesn't run if there is none.
    pub(crate) fn find_page(&mut self, reply: Reply, r: &Value, then: impl FnOnce(&mut App, Reply, WebPage) + Send + 'static) {
        let what = match (r["chapter"].as_i64(), r["manga"].as_i64()) {
            (Some(id), _) => self.stored_chapter(id).map(|(c, m)| (m.source, Of::Chapter(chapter_for_source(&c.info)))),
            (None, Some(id)) => self.stored_manga(id).map(|m| (m.source, Of::Manga(for_source(&m.info)))),
            (None, None) => Ok((r["source"].as_i64().unwrap_or_default(), Of::Source)),
        };
        let (source, of, package) = match what.and_then(|(source, of)| Ok((source, of, self.package_of(source)?))) {
            Ok(found) => found,
            Err(fail) => return reply.fail(&fail),
        };
        let back = self.back.clone();
        self.workers.run(&package, reply.stop.clone(), move |e| {
            let found = e.map_err(Fail::from).and_then(|e| {
                let home = e.sources()?.into_iter().find(|s| s.id == source).map(|s| s.home).unwrap_or_default();
                let own = match &of {
                    Of::Source => Ok(String::new()),
                    Of::Manga(manga) => e.manga_address(source, manga),
                    Of::Chapter(chapter) => e.chapter_address(source, chapter),
                };
                // Not each extension can say it. The site's first page is better than nothing.
                let address = own.unwrap_or_else(|e| {
                    log::line(&format!("web page: the extension doesn't know it: {}", e.kind));
                    String::new()
                });
                let address = whole(&address, &home).ok_or_else(|| Fail::new("bad_address"))?;
                let agent = e.headers(source)?.into_iter().find(|(name, _)| name.eq_ignore_ascii_case("user-agent"));
                Ok(WebPage { address, agent: agent.map_or_else(user_agent, |(_, value)| value) })
            });
            back.run(move |app| match found {
                Ok(page) => then(app, reply, page),
                Err(fail) => reply.fail(&fail),
            });
        });
    }
}

/// An address with its site. Some extensions say only the path, or nothing.
fn whole(address: &str, home: &str) -> Option<String> {
    let address = address.trim();
    if split(address).is_some() {
        return Some(address.into());
    }
    let (origin, _) = split(home)?;
    Some(match address {
        "" => home.trim().into(),
        // "//host/path" has the site's scheme.
        _ if address.starts_with("//") => format!("{}:{address}", origin.split(':').next().unwrap_or_default()),
        _ => format!("{origin}/{}", address.trim_start_matches('/')),
    })
}

/// A text as a QR code for `QrView` (app/src/ui/qr.hpp), or nothing if it needs more than `most` squares in a row: 77 are enough for
/// 520 bytes, 105 for 1,003.
pub(crate) fn code(text: &str, most: i32) -> Vec<String> {
    match QrCode::encode_text(text, QrCodeEcc::Low) {
        Ok(code) if code.size() <= most => {
            (0..code.size()).map(|y| (0..code.size()).map(|x| if code.get_module(x, y) { '1' } else { '0' }).collect()).collect()
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_gets_its_site() {
        let home = "https://site.example/en";
        for (said, address) in [
            ("https://other.example/a?b=c", "https://other.example/a?b=c"),
            ("/manga/1", "https://site.example/manga/1"),
            ("manga/1", "https://site.example/manga/1"),
            ("//cdn.site.example/1", "https://cdn.site.example/1"),
            (" ", home),
        ] {
            assert_eq!(whole(said, home).as_deref(), Some(address));
        }
        assert_eq!(whole("/manga/1", ""), None);
        assert_eq!(whole("javascript:alert(1)", ""), None);
    }

    #[test]
    fn a_code_is_a_square_with_three_corners() {
        let rows = code("https://site.example/manga/1", MOST_SQUARES);
        assert!(rows.len() >= 21 && rows.iter().all(|r| r.len() == rows.len()));
        let last = rows.len() - 7;
        for (x, y) in [(0, 0), (last, 0), (0, last)] {
            assert_eq!(&rows[y][x..x + 7], "1111111");
            assert_eq!(&rows[y + 1][x..x + 7], "1000001");
        }
        for (bytes, squares) in [(520, 77), (1003, 105)] {
            assert_eq!(code(&"x".repeat(bytes), squares).len(), squares as usize);
            assert!(code(&"x".repeat(bytes + 1), squares).is_empty());
        }
    }
}
