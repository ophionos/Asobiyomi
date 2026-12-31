//! Made-up answers in the shape four Mihon extensions expect, so they can be tested without contacting any site.
//! `tools/make-testsites.py` creates `sites/`. The content is invented: no text or picture comes from a real site.

pub mod tracking;

macro_rules! file {
    ($name:literal) => {
        (include_bytes!(concat!("../sites/", $name)).as_slice(), $name)
    };
}

/// The answer for a request: body and content type. `None` is a 404.
pub fn answer(url: &str, body: &[u8]) -> Option<(&'static [u8], &'static str)> {
    let has = |s: &str| url.contains(s);
    let (bytes, name) = if has("mangapill.com") {
        if has("/chapters/") { file!("pill_chapter.html") }
        else if has("/manga/") { file!("pill_manga.html") }
        else { file!("pill_home.html") }
    } else if has("mangasushi.org") {
        if has("/ajax/chapters") { file!("madara_chapters.html") }
        else if has("admin-ajax") { file!("madara_list.html") }
        else if has("/p/") || has("/c/") { file!("plain.jpg") }
        else if has("/chapter-") { file!("madara_chapter.html") }
        else { file!("madara_manga.html") }
    } else if has("api.mangadex.org") {
        if has("/at-home/") { file!("dex_home.json") }
        else if has("/feed") { file!("dex_feed.json") }
        else if has("/aggregate") { file!("dex_aggregate.json") }
        else if has("/statistics") { file!("dex_statistics.json") }
        else if has("/cover") { file!("dex_cover.json") }
        else if has("/manga/") { file!("dex_manga.json") }
        else if has("/manga?") { file!("dex_list.json") }
        else { return None }
    } else if has("cdn-ak-img.shonenjumpplus") {
        file!("scrambled.jpg")
    } else if has("cdn-img.shonenjumpplus") {
        file!("plain.jpg")
    } else if has("shonenjumpplus.com") {
        if has("/graphql") {
            if contains(body, b"searchSeries") { file!("sj_search.json") } else { file!("sj_series.json") }
        } else if has("pagination_readable") {
            if has("offset=0") { file!("sj_products.json") } else { return None }
        } else if has("/episode/") { file!("sj_episode.html") }
        else { file!("sj_list.html") }
    } else if has("cdn.example") || has("//x.example") || has("node.mangadex") || has("uploads.mangadex") {
        file!("plain.jpg")
    } else {
        return None;
    };
    let kind = match name.rsplit('.').next() {
        Some("json") => "application/json",
        Some("jpg") => "image/jpeg",
        _ => "text/html; charset=utf-8",
    };
    Some((bytes, kind))
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}
