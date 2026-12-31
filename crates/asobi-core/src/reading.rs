//! Finding, keeping and reading manga.
//!
//! | Request | Events |
//! |---|---|
//! | `browse` with `source`, `list`: `popular`, `latest` or `search`, `query`, `filters`, `page` | `manga`: a list of `id`, `title`, `favorite`; `more` |
//! | `filters` with `source` | `filters`: a list to show, change and give back to `browse` |
//! | `manga` with `id`, `refresh`: ask the source | `manga` (below) |
//! | `favorite` with `manga`, `on` | `done` |
//! | `flags` with `manga`, and `chapters` or `reader`: Mihon's numbers | `manga` |
//! | `read` with `chapters` (ids), `on` | `done` |
//! | `library` with `sort`: `title`, `added`, `read` or `unread`, `down`, `query` | `library`: a list of `id`, `title`, `unread` |
//! | `history` with `before` | `history`: a list, newest first; `more` |
//! | `forget` with `manga`, or none for all | `done` |
//! | `pages` with `chapter` | `pages` with `count`, and `chapter`, `previous`, `next`, `manga` |
//! | `progress` with `chapter`, `page`, `finished`, `seconds` | `done` |
//! | `image` with `kind`: `cover` and `manga`; `page`, `chapter` and `index`; or `icon` and `package`. `fresh`: not from the card | `image` with data |
//!
//! `manga` holds what is stored about it, its `chapters` in the order to show them, and `next`: the chapter to continue with.

use crate::following::{next_chapter, step, Languages};
use crate::app::{App, Pages};
use crate::cache::{key, Cache};
use crate::limits::{HISTORY, PAGE_LISTS};
use crate::network::{get, Stop};
use crate::{chapter_names, lock, log, Fail, Reply};
use asobi_db::{Chapter, ChapterInfo, Manga, MangaInfo};
use asobi_engine::Error;
use serde_json::{json, Value};
use std::cmp::Ordering::Equal;
use std::sync::Arc;

// Mihon's bits for how chapters are shown, so that a backup fits.
const ASCENDING: i64 = 0x1;
const ONLY_UNREAD: i64 = 0x2;
const ONLY_READ: i64 = 0x4;
const ONLY_BOOKMARKED: i64 = 0x20;
const NOT_BOOKMARKED: i64 = 0x40;
const SORT_BY: i64 = 0x300;
const BY_NUMBER: i64 = 0x100;
const BY_DATE: i64 = 0x200;
const BY_NAME: i64 = 0x300;

fn stored(m: asobi_engine::Manga) -> MangaInfo {
    MangaInfo {
        url: m.url,
        title: m.title.trim().into(),
        author: m.author,
        artist: m.artist,
        description: m.description,
        genre: m.genre,
        status: m.status,
        cover: m.cover,
        update_strategy: m.update_strategy,
        memo: m.memo,
    }
}

fn for_source(m: &MangaInfo) -> asobi_engine::Manga {
    let m = m.clone();
    asobi_engine::Manga {
        url: m.url,
        title: m.title,
        author: m.author,
        artist: m.artist,
        description: m.description,
        genre: m.genre,
        status: m.status,
        cover: m.cover,
        update_strategy: m.update_strategy,
        memo: m.memo,
    }
}

fn stored_chapter(c: asobi_engine::Chapter, title: &str) -> ChapterInfo {
    ChapterInfo {
        number: if c.number >= 0.0 { c.number } else { chapter_names::number(&c.name, title) },
        name: chapter_names::short(&c.name, title),
        url: c.url,
        scanlators: c.scanlator,
        date_upload: c.date_upload,
        memo: c.memo,
    }
}

fn chapter_for_source(c: &ChapterInfo) -> asobi_engine::Chapter {
    let c = c.clone();
    asobi_engine::Chapter {
        url: c.url,
        name: c.name,
        scanlator: c.scanlators,
        number: c.number,
        date_upload: c.date_upload,
        memo: c.memo,
    }
}

/// From the first chapter to the newest, whatever the user sorts by. `chapters` come in the source's order: newest first.
fn in_reading_order(mut chapters: Vec<Chapter>, flags: i64) -> Vec<Chapter> {
    chapters.reverse();
    match flags & SORT_BY {
        BY_NUMBER => chapters.sort_by(|a, b| a.info.number.partial_cmp(&b.info.number).unwrap_or(Equal)),
        BY_DATE => chapters.sort_by_key(|c| c.info.date_upload),
        BY_NAME => chapters.sort_by_cached_key(|c| c.info.name.to_lowercase()),
        _ => {}
    }
    chapters
}

fn shown(c: &Chapter, flags: i64) -> bool {
    !(flags & ONLY_UNREAD != 0 && c.read
        || flags & ONLY_READ != 0 && !c.read
        || flags & ONLY_BOOKMARKED != 0 && !c.bookmark
        || flags & NOT_BOOKMARKED != 0 && c.bookmark)
}

fn genres(m: &Manga) -> Vec<&str> {
    m.info.genre.split(',').map(str::trim).filter(|g| !g.is_empty()).collect()
}

fn chapter_json(c: &Chapter) -> Value {
    json!({ "id": c.id, "name": c.info.name, "number": c.info.number, "scanlators": c.info.scanlators, "date": c.info.date_upload,
        "read": c.read, "bookmark": c.bookmark, "page": c.last_page })
}

/// Fetches an image unless the card has it. `find` gets it from elsewhere and gives it to the function it is handed.
fn from_card(app: &App, cache: &Cache, reply: Reply, key: String, fresh: bool, find: impl FnOnce(Reply, Keep) + Send + 'static) {
    let keep = Keep { cache: cache.clone(), key, pool: app.pool.clone() };
    app.pool.run(reply.stop.clone(), move |_| match keep.cache.get(&keep.key).filter(|_| !fresh) {
        Some(bytes) => reply.data("image", bytes),
        None => find(reply, keep),
    });
}

struct Keep {
    cache: Cache,
    key: String,
    pool: crate::pool::Pool,
}

impl Keep {
    fn end(self, reply: &Reply, result: Result<Vec<u8>, Fail>) {
        let bytes = match result {
            Ok(bytes) if !bytes.is_empty() => bytes,
            Ok(_) => return reply.error("empty"),
            Err(fail) => return reply.fail(&fail),
        };
        if let Some(start) = strange_start(&bytes) {
            log::line(&format!("not a picture we know ({} bytes): {start}", bytes.len()));
        }
        // Not kept, or it would come back the next time.
        if is_text(&bytes) {
            return reply.error("not_a_picture");
        }
        reply.data("image", bytes.clone());
        // Not on this thread: it may be an extension's, and the card is slow.
        asobi_engine::hand_over(bytes.capacity());
        self.pool.run(Stop::default(), move |_| {
            if let Err(e) = self.cache.put(&self.key, &bytes) {
                log::line(&format!("an image was not kept: {e}"));
            }
        });
    }
}

impl App {
    /// The extension that runs a source, or why there is none.
    fn package_of(&self, source: i64) -> Result<String, Fail> {
        self.sources.get(&source).map(|s| s.package.clone()).ok_or_else(|| Fail::new("not_installed"))
    }

    fn stored_manga(&mut self, id: i64) -> Result<Manga, Fail> {
        self.library(|l| l.manga(id))?.ok_or_else(|| Fail::new("not_found"))
    }

    fn stored_chapter(&mut self, id: i64) -> Result<(Chapter, Manga), Fail> {
        let chapter = self.library(|l| l.chapter(id))?.ok_or_else(|| Fail::new("not_found"))?;
        let manga = self.stored_manga(chapter.manga)?;
        Ok((chapter, manga))
    }

    /// Gives the request back when it isn't one of these.
    pub(crate) fn reading_request(&mut self, name: &str, reply: Reply, r: &Value) -> Option<Reply> {
        let id = |key: &str| r[key].as_i64().unwrap_or_default();
        let done = |result: Result<(), Fail>, reply: &Reply| reply.end("done", result.map(|()| json!({})));
        match name {
            "browse" => self.browse(reply, r),
            "filters" => {
                let source = id("source");
                match self.package_of(source) {
                    Err(fail) => reply.fail(&fail),
                    Ok(package) => self.workers.run(&package, reply.stop.clone(), move |e| {
                        let filters = e.map_err(Error::clone).and_then(|e| e.filters(source));
                        reply.end("filters", filters.map(|f| json!({ "filters": f })).map_err(Fail::from));
                    }),
                }
            }
            "manga" if r["refresh"] == true => self.refresh(reply, id("id")),
            "manga" => {
                let facts = self.manga_facts(id("id"));
                reply.end("manga", facts);
            }
            "favorite" => done(self.library(|l| l.set_favorite(id("manga"), r["on"] == true)), &reply),
            "flags" => {
                let manga = id("manga");
                let result = self.library(|l| {
                    if let Some(flags) = r["chapters"].as_i64() {
                        l.set_chapter_flags(manga, flags)?;
                    }
                    if let Some(flags) = r["reader"].as_i64() {
                        l.set_reader_flags(manga, flags)?;
                    }
                    Ok(())
                });
                let facts = result.and_then(|()| self.manga_facts(manga));
                reply.end("manga", facts);
            }
            "read" => {
                let chapters: Vec<i64> = r["chapters"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect();
                done(self.library(|l| l.set_read(&chapters, r["on"] == true)), &reply);
            }
            "library" => {
                let facts = self.library_facts(r);
                reply.end("library", facts);
            }
            "history" => {
                let before = r["before"].as_i64().unwrap_or(i64::MAX);
                let list = self.library(|l| l.history(before, HISTORY));
                reply.end("history", list.map(|list| {
                    let more = list.len() == HISTORY;
                    let list: Value = (list.iter())
                        .map(|h| {
                            json!({ "manga": h.manga, "chapter": h.chapter, "title": h.title, "name": h.chapter_name,
                                "number": h.chapter_number, "page": h.last_page, "read": h.read, "at": h.read_at })
                        })
                        .collect();
                    json!({ "history": list, "more": more })
                }));
            }
            "forget" => done(self.library(|l| l.forget_history(r["manga"].as_i64())), &reply),
            "pages" => self.pages(reply, id("chapter")),
            "progress" => {
                let (page, seconds) = (id("page"), id("seconds"));
                done(self.library(|l| l.save_progress(id("chapter"), page, r["finished"] == true, seconds * 1000)), &reply);
            }
            "image" => self.image(reply, r),
            _ => return Some(reply),
        }
        None
    }

    fn browse(&mut self, reply: Reply, r: &Value) {
        let source = r["source"].as_i64().unwrap_or_default();
        let package = match self.package_of(source) {
            Ok(package) => package,
            Err(fail) => return reply.fail(&fail),
        };
        let page = r["page"].as_u64().unwrap_or(1) as u32;
        let list = r["list"].as_str().unwrap_or_default().to_string();
        let (query, filters) = (r["query"].as_str().unwrap_or_default().to_string(), r["filters"].clone());
        let back = self.back.clone();
        self.workers.run(&package, reply.stop.clone(), move |extension| {
            let found = extension.map_err(Error::clone).and_then(|e| match list.as_str() {
                "latest" => e.latest(source, page),
                "search" => e.search(source, &query, &filters, page),
                _ => e.popular(source, page),
            });
            let found = match found {
                Ok(found) => found,
                Err(e) => return reply.fail(&e.into()),
            };
            back.run(move |app| {
                let list: Vec<MangaInfo> = found.manga.into_iter().map(stored).filter(|m| !m.url.is_empty()).collect();
                let rows = app.library(|l| l.remember(source, &list));
                reply.end("manga", rows.map(|rows| {
                    let list: Value =
                        rows.iter().map(|m| json!({ "id": m.id, "title": m.info.title, "favorite": m.favorite_at.is_some() })).collect();
                    json!({ "manga": list, "more": found.has_next })
                }));
            });
        });
    }

    fn languages(&self) -> Languages {
        let chosen = self.settings["values"]["languages"].as_array();
        let chosen: Vec<String> = chosen.into_iter().flatten().filter_map(|l| Some(l.as_str()?.to_string())).collect();
        Languages(if chosen.is_empty() { vec!["en".into()] } else { chosen })
    }

    fn manga_facts(&mut self, id: i64) -> Result<Value, Fail> {
        let m = self.stored_manga(id)?;
        let known = self.library(|l| l.source_name(m.source))?;
        let (source, language) = known.unwrap_or_default();
        let flags = m.chapter_flags;
        let chapters = in_reading_order(self.library(|l| l.chapters(id))?, flags);
        let next = next_chapter(&chapters, &self.languages()).map(|c| json!({ "id": c.id, "name": c.info.name, "page": c.last_page }));
        let mut list: Vec<Value> = chapters.iter().filter(|c| shown(c, flags)).map(chapter_json).collect();
        if flags & ASCENDING == 0 {
            list.reverse();
        }
        Ok(json!({ "id": id, "source": m.source, "source_name": source, "language": language,
            "installed": self.sources.contains_key(&m.source), "title": m.info.title, "author": m.info.author,
            "artist": m.info.artist, "description": plain_text(&m.info.description), "genres": genres(&m), "status": m.info.status,
            "favorite": m.favorite_at.is_some(), "complete": m.initialized, "total": m.chapters, "unread": m.unread,
            "chapter_flags": flags, "reader_flags": m.reader_flags, "chapters": list, "next": next }))
    }

    fn refresh(&mut self, reply: Reply, id: i64) {
        let found = self.stored_manga(id).and_then(|m| Ok((self.package_of(m.source)?, m)));
        let (package, manga) = match found {
            Ok(found) => found,
            Err(fail) => return reply.fail(&fail),
        };
        let back = self.back.clone();
        self.workers.run(&package, reply.stop.clone(), move |extension| {
            let update = extension.map_err(Error::clone).and_then(|e| e.update(manga.source, &for_source(&manga.info)));
            let (details, chapters) = match update {
                Ok(update) => update,
                Err(e) => return reply.fail(&e.into()),
            };
            back.run(move |app| {
                let details = stored(details);
                let title = if details.title.is_empty() { manga.info.title.clone() } else { details.title.clone() };
                let chapters: Vec<_> = chapters.into_iter().map(|c| stored_chapter(c, &title)).collect();
                let result = app.library(|l| {
                    l.set_details(id, &details)?;
                    l.merge_chapters(id, &chapters)
                });
                let facts = result.and_then(|_| app.manga_facts(id));
                reply.end("manga", facts);
            });
        });
    }

    fn library_facts(&mut self, r: &Value) -> Result<Value, Fail> {
        let mut all = self.library(|l| l.library())?;
        let total = all.len();
        let query = r["query"].as_str().unwrap_or_default().trim().to_lowercase();
        if !query.is_empty() {
            all.retain(|e| {
                let i = &e.manga.info;
                [&i.title, &i.author, &i.artist, &i.genre].iter().any(|t| t.to_lowercase().contains(&query))
            });
        }
        match r["sort"].as_str() {
            Some("added") => all.sort_by_key(|e| std::cmp::Reverse(e.manga.favorite_at)),
            Some("read") => all.sort_by_key(|e| std::cmp::Reverse(e.last_read_at)),
            Some("unread") => all.sort_by_key(|e| std::cmp::Reverse(e.manga.unread)),
            _ => all.sort_by_cached_key(|e| e.manga.info.title.to_lowercase()),
        }
        if r["down"] == true {
            all.reverse();
        }
        let list: Value =
            all.iter().map(|e| json!({ "id": e.manga.id, "title": e.manga.info.title, "unread": e.manga.unread })).collect();
        Ok(json!({ "library": list, "total": total }))
    }

    fn pages(&mut self, reply: Reply, id: i64) {
        let found = self.stored_chapter(id).and_then(|(c, m)| {
            let all = in_reading_order(self.library(|l| l.chapters(m.id))?, m.chapter_flags);
            let at = all.iter().position(|c| c.id == id).unwrap_or_default();
            let languages = self.languages();
            let beside = |forward| step(&all, at, forward, &languages).map(|i| chapter_json(&all[i]));
            let facts = json!({ "chapter": chapter_json(&c), "previous": beside(false), "next": beside(true),
                "manga": { "id": m.id, "title": m.info.title, "genres": genres(&m), "reader_flags": m.reader_flags } });
            Ok((self.package_of(m.source)?, c, m, facts))
        });
        let (package, chapter, manga, mut facts) = match found {
            Ok(found) => found,
            Err(fail) => return reply.fail(&fail),
        };
        if let Some((_, pages)) = self.pages.iter().find(|(c, _)| *c == id) {
            facts["count"] = pages.len().into();
            return reply.send("pages", facts);
        }
        let back = self.back.clone();
        self.workers.run(&package, reply.stop.clone(), move |extension| {
            let pages = extension.map_err(Error::clone).and_then(|e| e.pages(manga.source, &chapter_for_source(&chapter.info)));
            match pages {
                Err(e) => reply.fail(&e.into()),
                Ok(pages) if pages.is_empty() => reply.error("empty"),
                Ok(pages) => back.run(move |app| {
                    facts["count"] = pages.len().into();
                    app.keep_pages(id, Arc::new(pages));
                    reply.send("pages", facts);
                }),
            }
        });
    }

    fn keep_pages(&mut self, chapter: i64, pages: Pages) {
        self.pages.retain(|(c, _)| *c != chapter);
        if self.pages.len() >= PAGE_LISTS {
            self.pages.remove(0);
        }
        self.pages.push((chapter, pages));
    }

    fn image(&mut self, reply: Reply, r: &Value) {
        let fresh = r["fresh"] == true;
        match r["kind"].as_str() {
            Some("cover") => match self.stored_manga(r["manga"].as_i64().unwrap_or_default()) {
                Ok(manga) => self.cover(reply, manga, fresh),
                Err(fail) => reply.fail(&fail),
            },
            Some("page") => {
                let index = r["index"].as_u64().unwrap_or_default() as usize;
                match self.stored_chapter(r["chapter"].as_i64().unwrap_or_default()) {
                    Ok((chapter, manga)) => self.page(reply, chapter, manga, index, fresh),
                    Err(fail) => reply.fail(&fail),
                }
            }
            Some("icon") => {
                let package = r["package"].as_str().unwrap_or_default();
                let mut offers = self.offers.iter().flat_map(|(_, offers)| offers);
                match offers.find(|o| o.package == package && !o.icon.is_empty()) {
                    None => reply.error("not_found"),
                    Some(offer) => {
                        let (address, pool) = (offer.icon.clone(), self.pool.clone());
                        from_card(self, &self.covers, reply, key(&["icon", &address]), fresh, move |reply, keep| {
                            pool.run(reply.stop.clone(), move |host| keep.end(&reply, get(host, &address, Vec::new())));
                        });
                    }
                }
            }
            _ => reply.error("bad_request"),
        }
    }

    fn cover(&mut self, reply: Reply, m: Manga, fresh: bool) {
        let (source, address) = (m.source, m.info.cover);
        if address.is_empty() {
            return reply.error("empty");
        }
        let package = self.package_of(source).ok();
        let (workers, pool, headers) = (self.workers.clone(), self.pool.clone(), self.headers.clone());
        from_card(self, &self.covers, reply, key(&["cover", &address]), fresh, move |reply, keep| {
            let fetch = move |reply: Reply, headers: Vec<(String, String)>| {
                pool.run(reply.stop.clone(), move |host| {
                    let mut headers = headers;
                    if let Some(cookies) = asobi_engine::cookies_for(&address) {
                        headers.push(("Cookie".into(), cookies));
                    }
                    keep.end(&reply, get(host, &address, headers));
                });
            };
            let known = lock(&headers).get(&source).cloned();
            match (known, package) {
                (Some(known), _) => fetch(reply, known),
                (None, None) => fetch(reply, Vec::new()),
                (None, Some(package)) => workers.run(&package, reply.stop.clone(), move |extension| {
                    let found = extension.ok().and_then(|e| e.headers(source).ok());
                    // Only what the extension said: a failure may not last.
                    if let Some(found) = &found {
                        lock(&headers).insert(source, found.clone());
                    }
                    fetch(reply, found.unwrap_or_default());
                }),
            }
        });
    }

    fn page(&mut self, reply: Reply, c: Chapter, m: Manga, index: usize, fresh: bool) {
        let source = m.source;
        // Other settings may mean other pictures. An update rarely does, and what was read offline should stay readable.
        let settings = self.package_of(source).map(|p| self.workers.preferences(&p)).unwrap_or_default();
        let name = key(&["page", &source.to_string(), &settings, &c.info.url, &index.to_string()]);
        let pages = self.pages.iter().find(|(id, _)| *id == c.id).map(|(_, p)| p.clone());
        let package = self.package_of(source);
        let (workers, back) = (self.workers.clone(), self.back.clone());
        from_card(self, &self.pages_on_card, reply, name, fresh, move |reply, keep| {
            let package = match package {
                Ok(package) => package,
                Err(fail) => return reply.fail(&fail),
            };
            workers.run(&package, reply.stop.clone(), move |extension| {
                let image = extension.map_err(Error::clone).and_then(|e| {
                    let pages = match pages.filter(|_| !fresh) {
                        Some(pages) => pages,
                        // Addresses can expire: a second try asks for new ones.
                        None => {
                            let pages = Arc::new(e.pages(source, &chapter_for_source(&c.info))?);
                            let (id, copy) = (c.id, pages.clone());
                            back.run(move |app| app.keep_pages(id, copy));
                            pages
                        }
                    };
                    let page = pages.get(index).ok_or_else(|| Error::new("source", "the chapter has fewer pages now"))?;
                    e.image(source, page)
                });
                let image = image.map(|i| i.bytes).map_err(Fail::from);
                if let Err(fail) = &image {
                    if fail.code != "cancelled" {
                        log::line(&format!("page {} not shown: {} {}", index + 1, fail.code, fail.detail));
                    }
                }
                keep.end(&reply, image);
            });
        });
    }
}

/// The first bytes of something that is none of the formats the app shows, for the log.
fn strange_start(bytes: &[u8]) -> Option<String> {
    let at = |i: usize, name: &[u8]| bytes.get(i..).is_some_and(|b| b.starts_with(name));
    let known = at(0, b"\xFF\xD8\xFF") || at(0, b"\x89PNG") || at(0, b"GIF8") || at(8, b"WEBP") || (at(4, b"ftyp") && at(8, b"avi"));
    (!known).then(|| bytes[..bytes.len().min(48)].escape_ascii().to_string())
}

/// A web page or a site's message.
fn is_text(bytes: &[u8]) -> bool {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes).trim_ascii_start();
    let start = bytes[..bytes.len().min(500)].to_ascii_lowercase();
    start.starts_with(b"{") || (start.starts_with(b"<") && start.windows(5).any(|w| w == b"<html"))
}

/// A description without the marks that sites put into it (Markdown, a little HTML), which the screen would show as they are.
fn plain_text(text: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let text = text.replace("\r\n", "\n").replace("<br>", "\n").replace("<br/>", "\n").replace("<br />", "\n");
    for line in text.lines() {
        let line = line.trim();
        let rule = line.len() >= 3 && ["-", "*", "_"].iter().any(|mark| line.replace(mark, "").trim().is_empty());
        let line = if rule { "" } else { line.trim_start_matches('#').trim_start() };
        let line = match line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            Some(rest) => format!("• {rest}"),
            None => line.to_string(),
        };
        let line = links(&line).replace("**", "").replace("__", "");
        // At most one empty line in a row, and none on top.
        if !line.is_empty() || lines.last().is_some_and(|l| !l.is_empty()) {
            lines.push(line);
        }
    }
    lines.join("\n").trim_end().to_string()
}

/// "[text](address)" becomes "text".
fn links(line: &str) -> String {
    let (mut out, mut rest) = (String::new(), line);
    while let Some(open) = rest.find('[') {
        let link = rest[open..].find("](").and_then(|middle| {
            let middle = open + middle;
            Some((middle, middle + rest[middle..].find(')')?))
        });
        // Another "[" before the end: only the inner one can be a link.
        match link {
            Some((middle, end)) if !rest[open + 1..middle].contains('[') => {
                out.push_str(&rest[..open]);
                out.push_str(&rest[open + 1..middle]);
                rest = &rest[end + 1..];
            }
            _ => {
                out.push_str(&rest[..=open]);
                rest = &rest[open + 1..];
            }
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Else an extension would seem to need more and more memory, until its requests end with an error (D37).
    #[test]
    fn sent_pages_no_longer_count() {
        let folder = std::env::temp_dir().join(format!("asobi-sent-{}", std::process::id()));
        let (events, sent) = std::sync::mpsc::channel();
        let host: crate::network::MakeHost = std::sync::Arc::new(|| Box::<crate::network::TestSites>::default());
        let (cache, pool, blobs) = (Cache::new(&folder, 1 << 30), crate::pool::Pool::new(&host), crate::Blobs::default());
        let before = asobi_engine::thread_memory();
        for id in 0..50 {
            let reply = Reply { id, stop: Stop::default(), open: Default::default(), events: events.clone(), blobs: blobs.clone() };
            let mut page = vec![0; 1 << 20];
            page[..4].copy_from_slice(b"\x89PNG");
            Keep { cache: cache.clone(), key: id.to_string(), pool: pool.clone() }.end(&reply, Ok(page));
        }
        assert_eq!((sent.try_iter().count(), crate::lock(&blobs).len()), (50, 50));
        let counted = asobi_engine::thread_memory().saturating_sub(before);
        assert!(counted < 1 << 20, "{counted}");
        pool.close();
        std::fs::remove_dir_all(&folder).unwrap();
    }

    fn chapter(id: i64, number: f64, read: bool, page: i64) -> Chapter {
        let info = ChapterInfo { url: id.to_string(), name: format!("c{id}"), scanlators: String::new(), number, date_upload: -id, memo: None };
        Chapter { id, manga: 1, info, order: id, read, bookmark: false, last_page: page, date_fetch: 0 }
    }

    #[test]
    fn what_comes_next() {
        let next = |c: &[Chapter]| next_chapter(c, &Languages(Vec::new())).map(|c| c.id);
        let c = |id, read, page| chapter(id, 0.0, read, page);
        assert_eq!(next(&[c(1, false, 0), c(2, false, 0)]), Some(1));
        assert_eq!(next(&[c(1, true, 0), c(2, false, 0)]), Some(2));
        assert_eq!(next(&[c(1, true, 0), c(2, false, 5), c(3, false, 0)]), Some(2));
        assert_eq!(next(&[c(1, false, 0), c(2, true, 0), c(3, false, 0)]), Some(3), "started in the middle");
        assert_eq!(next(&[c(1, false, 0), c(2, true, 0)]), Some(1), "only an earlier one is left");
        assert_eq!(next(&[c(1, true, 0)]), None);
        assert_eq!(next(&[]), None);
    }

    #[test]
    fn reading_order() {
        let ids = |flags| -> Vec<i64> {
            let source = vec![chapter(3, 1.0, false, 0), chapter(2, 3.0, false, 0), chapter(1, 2.0, false, 0)];
            in_reading_order(source, flags).iter().map(|c| c.id).collect()
        };
        assert_eq!(ids(0), [1, 2, 3], "the source lists the newest first");
        assert_eq!(ids(BY_NUMBER), [3, 1, 2]);
        assert_eq!(ids(BY_DATE), [3, 2, 1]);
        assert_eq!(ids(BY_NAME), [1, 2, 3]);
    }

    #[test]
    fn a_web_page_is_no_picture() {
        assert!(is_text(b"\xEF\xBB\xBF\n<!DOCTYPE html>\n<HTML lang=en>") && is_text(b"{\"error\":1}"));
        assert!(!is_text(b"\xFF\xD8\xFF\xE0") && !is_text(b"<svg xmlns=") && !is_text(b""));
        assert_eq!(strange_start(b"\x00\x00\x00\x1Cftypavif\x00"), None);
        assert_eq!(strange_start(b"RIFF\x00\x00\x00\x00WEBP"), None);
        assert_eq!(strange_start(b"\xFF\x0A"), Some("\\xff\\n".into()));
    }

    #[test]
    fn filters() {
        let (read, unread) = (chapter(1, 1.0, true, 0), chapter(2, 2.0, false, 0));
        assert!(shown(&read, 0) && shown(&unread, 0));
        assert!(!shown(&read, ONLY_UNREAD) && shown(&unread, ONLY_UNREAD));
        assert!(shown(&read, ONLY_READ) && !shown(&unread, ONLY_READ));
        assert!(!shown(&read, ONLY_BOOKMARKED) && shown(&read, NOT_BOOKMARKED));
    }
    #[test]
    fn a_description_loses_its_marks_but_no_words() {
        let text = "# About\r\n**Bold** and [a site](https://x.example/a) [sic].\n\n\n---\n\n- one\n- two<br>three\n\n";
        assert_eq!(super::plain_text(text), "About\nBold and a site [sic].\n\n• one\n• two\nthree");
        assert_eq!(super::plain_text("5 * 3 [x [y](z) 説明 [open](never"), "5 * 3 [x y 説明 [open](never");
        assert_eq!(super::plain_text(""), "");
    }

    #[test]
    fn a_sites_error_is_not_blamed_on_the_extension() {
        assert_eq!(crate::http_status("uncaught java.lang.Exception: HTTP error 404"), Some("404"));
        assert_eq!(crate::http_status("vm: HTTP 503"), Some("503"));
        assert_eq!(crate::http_status("HTTP error in the log"), None);
        assert_eq!(crate::http_status("HTTP 12 über"), None);
    }
}
