//! The video on a page of the web (#29), for a player that is a program of its own.
//!
//! | Request | Event |
//! |---|---|
//! | `web_video` with `manga` or `chapter` | `web_video` with `address`, and `list`: a file that plays it. `address` is empty if there is none, and `refused` says whether there is one that the site keeps from other programs |
//!
//! The player gets a playlist and not the address: SwitchWave 1.1.1 and 1.1.2 stop at once if what they play isn't on a drive they know.
//! Nothing here writes an address to the log.

use crate::app::{replace_file, App};
use crate::epub::{tags, unescaped, Tag};
use crate::login::split;
use crate::{log, Fail, Reply};
use asobi_engine::{Host, HttpRequest};
use serde_json::{json, Value};

const LIST: &str = "video.m3u";
/// How SwitchWave introduces itself. A site may refuse that.
const PLAYER: &str = "SwitchWave/1.0";
const ENDINGS: [&str; 6] = [".mp4", ".m3u8", ".webm", ".m4v", ".mkv", ".mov"];
/// Of each page: what comes later is more likely an advertisement.
const MOST_VIDEOS: usize = 4;
const MOST_FRAMES: usize = 3;

enum Found {
    Video(String),
    /// There is one, but only for a browser.
    Refused,
    Nothing,
}

impl App {
    pub(crate) fn video_request(&mut self, name: &str, reply: Reply, r: &Value) -> Option<Reply> {
        if name != "web_video" {
            return Some(reply);
        }
        self.find_page(reply, r, |app, reply, page| {
            let list = app.dir.join(LIST);
            app.pool.run(reply.stop.clone(), move |host| match look(host, &page.address, &page.agent) {
                Ok(Found::Video(address)) => match replace_file(&list, format!("#EXTM3U\n{address}\n").as_bytes()) {
                    Ok(()) => reply.send("web_video", json!({ "address": address, "list": list.to_string_lossy() })),
                    Err(e) => reply.fail(&Fail { code: "storage".into(), detail: e.to_string() }),
                },
                Ok(found) => reply.send("web_video", json!({ "address": "", "refused": matches!(found, Found::Refused) })),
                Err(fail) => reply.fail(&fail),
            });
        });
        None
    }
}

/// On the page, or in the pages inside it: many sites leave their videos to another one.
fn look(host: &mut dyn Host, page: &str, agent: &str) -> Result<Found, Fail> {
    let (mut videos, frames) = on(host, page, agent, None)?;
    let mut refused = false;
    let mut frames = frames.into_iter().take(MOST_FRAMES);
    loop {
        for video in videos.iter().take(MOST_VIDEOS) {
            if plays(host, video) {
                log::line("web video: found");
                return Ok(Found::Video(video.clone()));
            }
            refused = true;
        }
        let Some(frame) = frames.next() else { break };
        // One that doesn't open may be an advertisement.
        videos = on(host, &frame, agent, Some(page)).map_or_else(|_| Vec::new(), |(videos, _)| videos);
    }
    log::line(if refused { "web video: only for a browser" } else { "web video: none" });
    Ok(if refused { Found::Refused } else { Found::Nothing })
}

/// The addresses of the videos on a page, and of the pages inside it.
fn on(host: &mut dyn Host, page: &str, agent: &str, from: Option<&str>) -> Result<(Vec<String>, Vec<String>), Fail> {
    if is_video(page) {
        return Ok((vec![page.into()], Vec::new()));
    }
    let mut headers = vec![("User-Agent".into(), agent.into()), ("Accept".into(), "text/html,*/*;q=0.8".into())];
    headers.extend(from.map(|from| ("Referer".into(), from.into())));
    headers.extend(asobi_engine::cookies_for(page).map(|cookies| ("Cookie".into(), cookies)));
    let answer = host.http(&HttpRequest { method: "GET".into(), url: page.into(), headers, body: None, follow: true }).map_err(|e| {
        let (code, detail) = e.split_once(": ").unwrap_or(("connection", &e));
        Fail { code: code.into(), detail: detail.into() }
    })?;
    if !(200..300).contains(&answer.status) {
        return Err(Fail { code: "http".into(), detail: answer.status.to_string() });
    }
    let base = if answer.final_url.is_empty() { page } else { &answer.final_url };
    Ok(addresses(&String::from_utf8_lossy(&answer.body), base))
}

/// Whether a program gets the video that is no browser, and doesn't say from which page it comes.
fn plays(host: &mut dyn Host, video: &str) -> bool {
    let headers = vec![("User-Agent".into(), PLAYER.into()), ("Accept".into(), "*/*".into())];
    // HEAD: only the answer's beginning, not the video.
    let asked = HttpRequest { method: "HEAD".into(), url: video.into(), headers, body: None, follow: true };
    host.http(&asked).is_ok_and(|answer| {
        let page = answer.headers.iter().any(|(name, value)| name.eq_ignore_ascii_case("content-type") && value.starts_with("text/html"));
        // Some sites don't know HEAD, which says nothing about the video.
        matches!(answer.status, 405 | 501) || (200..300).contains(&answer.status) && !page
    })
}

fn is_video(address: &str) -> bool {
    let path = address.split(['?', '#']).next().unwrap_or_default().to_ascii_lowercase();
    ENDINGS.iter().any(|ending| path.ends_with(ending))
}

fn addresses(html: &str, base: &str) -> (Vec<String>, Vec<String>) {
    let (mut videos, mut frames) = (Vec::new(), Vec::new());
    let add = |to: &mut Vec<String>, address: &str| {
        if let Some(address) = absolute(address, base).filter(|a| !to.contains(a)) {
            to.push(address);
        }
    };
    let is = |tag: &Tag, name: &str| tag.name.eq_ignore_ascii_case(name);
    // Pages that load things late keep the address elsewhere.
    let source = |tag: &Tag| ["src", "data-src", "data-lazy-src"].iter().filter_map(|name| tag.value(name)).find(|a| absolute(a, base).is_some());
    let mut in_video = false;
    for tag in tags(&without_scripts(html)) {
        // `<source>` is for sound too, and has no meaning outside.
        in_video = is(&tag, "video") || in_video && is(&tag, "source");
        if in_video {
            source(&tag).iter().for_each(|a| add(&mut videos, a));
        } else if is(&tag, "iframe") {
            source(&tag).iter().for_each(|a| add(&mut frames, a));
        } else if is(&tag, "meta") {
            let named = tag.value("property").or_else(|| tag.value("name")).is_some_and(|n| n.to_ascii_lowercase().starts_with("og:video"));
            tag.value("content").filter(|a| named && is_video(a)).iter().for_each(|a| add(&mut videos, a));
        }
    }
    // Whatever looks like one, also in scripts, and in an address that carries another one.
    let plain = html.replace("\\/", "/").replace("\\u0026", "&").replace("&amp;", "&");
    for word in plain.split(|c: char| c.is_whitespace() || "\"'`<>()\\,;".contains(c)) {
        let word = if word.to_ascii_lowercase().contains("%3a%2f%2f") { unescaped(word) } else { word.into() };
        let start = word.rfind("https://").or_else(|| word.rfind("http://")).or_else(|| word.starts_with('/').then_some(0));
        if let Some(address) = start.map(|at| &word[at..]).filter(|a| is_video(a)) {
            add(&mut videos, address);
        }
    }
    (videos, frames)
}

/// Scripts contain half tags and quotes that never end.
fn without_scripts(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let (mut rest, mut at) = (String::with_capacity(html.len()), 0);
    while let Some(start) = lower[at..].find("<script").map(|i| at + i) {
        rest += &html[at..start];
        at = lower[start..].find("</script").map_or(html.len(), |i| start + i + "</script".len());
    }
    rest + &html[at..]
}

/// With its site, and nothing in it that could end a line of the playlist. None if it isn't on the web: "blob:", "data:", "about:".
fn absolute(address: &str, base: &str) -> Option<String> {
    let address = address.trim();
    let (origin, path) = split(base)?;
    let whole = if split(address).is_some() {
        address.into()
    } else if address.is_empty() || address.starts_with('#') || address.split(['/', '?']).next()?.contains(':') {
        return None;
    } else if address.starts_with("//") {
        format!("{}:{address}", origin.split(':').next()?)
    } else if address.starts_with('/') {
        format!("{origin}{address}")
    } else {
        let folder = path.split('?').next()?.rsplit_once('/')?.0;
        format!("{origin}{folder}/{address}")
    };
    split(&whole)?;
    (!whole.contains(char::is_control)).then(|| whole.replace(' ', "%20"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use asobi_engine::HttpResponse;

    const PAGE: &str = "https://site.example/a/post?id=1";

    #[test]
    fn where_videos_are() {
        for (html, found) in [
            ("<VIDEO src='/v/1.mp4'>", "https://site.example/v/1.mp4"),
            ("<video poster=x.jpg><source src=\"v 1.webm?a=1&amp;b=2\" type=video/webm></video>", "https://site.example/a/v%201.webm?a=1&b=2"),
            // No ending, but a video all the same.
            ("<video data-src=\"//files.example/get/7\" src=\"blob:x\"></video>", "https://files.example/get/7"),
            ("<meta property=\"og:video:url\" content=\"https://files.example/1.MP4\">", "https://files.example/1.MP4"),
            (r#"<script type="application/ld+json">{"contentUrl":"https:\/\/files.example\/1.mp4?t=1\u0026u=2"}</script>"#, "https://files.example/1.mp4?t=1&u=2"),
            ("<script>if (a<b) say('it\"s'); play({file: '/live/list.m3u8'})</script>", "https://site.example/live/list.m3u8"),
            ("<a href=\"https://player.example/?v=https%3A%2F%2Ffiles.example%2F1.mp4\">", "https://files.example/1.mp4"),
            ("<script>x = \"<video \"</script><video src=1.mp4>", "https://site.example/a/1.mp4"),
        ] {
            assert_eq!(addresses(html, PAGE).0, [found], "{html}");
        }
        for none in ["<picture><source src=1.png></picture>", "<audio><source src=1.ogg></audio>", "<video src='data:x'>", "mp4 .mp4 <p>1.mp4</p>", ""] {
            assert_eq!(addresses(none, PAGE).0, [""; 0], "{none}");
        }
        assert_eq!(addresses("<iframe src=about:blank data-src='/e/1'></iframe><iframe src=//x.example/2>", PAGE).1, ["https://site.example/e/1", "https://x.example/2"]);
        assert_eq!(absolute("https://x.example/1.mp4\nhttps://y.example/2.mp4", PAGE), None);
    }

    /// Pages with their addresses. What isn't there is a 403.
    struct Site(Vec<(&'static str, &'static str)>, Vec<HttpRequest>);

    impl Host for Site {
        fn http(&mut self, r: &HttpRequest) -> Result<HttpResponse, String> {
            self.1.push(r.clone());
            let body = self.0.iter().find(|(address, _)| *address == r.url).map(|(_, body)| *body);
            let kind = if r.method == "HEAD" { "video/mp4" } else { "text/html" };
            Ok(HttpResponse {
                status: if body.is_some() { 200 } else { 403 },
                headers: vec![("Content-Type".into(), kind.into())],
                body: body.unwrap_or_default().into(),
                final_url: r.url.clone(),
            })
        }
    }

    fn find(pages: &[(&'static str, &'static str)]) -> (Result<Found, Fail>, Vec<HttpRequest>) {
        let mut site = Site(pages.to_vec(), Vec::new());
        (look(&mut site, PAGE, "A browser"), site.1)
    }

    #[test]
    fn only_what_a_player_gets() {
        let (found, asked) = find(&[
            (PAGE, "<video><source src=/no.mp4><source src=/yes.mp4></video>"),
            ("https://site.example/yes.mp4", ""),
        ]);
        assert!(matches!(found, Ok(Found::Video(address)) if address == "https://site.example/yes.mp4"));
        assert_eq!(asked.iter().map(|r| r.method.as_str()).collect::<Vec<_>>(), ["GET", "HEAD", "HEAD"]);
        assert!(asked[2].headers.contains(&("User-Agent".into(), PLAYER.into())));

        assert!(matches!(find(&[(PAGE, "<video src=/no.mp4>")]).0, Ok(Found::Refused)));
        assert!(matches!(find(&[(PAGE, "<p>Words</p>")]).0, Ok(Found::Nothing)));
        assert!(matches!(find(&[]).0, Err(fail) if fail.code == "http"));
    }

    #[test]
    fn a_video_in_a_page_inside_the_page() {
        let (found, asked) = find(&[
            (PAGE, "<iframe src=https://ads.example/></iframe><iframe src=https://player.example/1></iframe>"),
            ("https://player.example/1", "<script>play('https://files.example/1.mp4')</script>"),
            ("https://files.example/1.mp4", ""),
        ]);
        assert!(matches!(found, Ok(Found::Video(address)) if address == "https://files.example/1.mp4"));
        assert!(asked[2].headers.contains(&("Referer".into(), PAGE.into())));
    }
}
