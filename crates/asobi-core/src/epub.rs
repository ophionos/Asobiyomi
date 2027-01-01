//! An EPUB made of pictures (docs/specs/local-files.md): a small web site in a zip. A list in it names all its files, and the order of its
//! documents. Here each document is looked through for pictures. This is no real reader of XML: it knows tags and what is in them.

use crate::limits::{BOOK_DOCUMENTS, BOOK_TEXT, LOCAL_ABOUT};
use crate::local::{is_picture, plain_text, About};
use crate::{network, Fail};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek};
use zip::ZipArchive;

const START: &str = "META-INF/container.xml";
const LOCKS: &str = "META-INF/encryption.xml";
pub(crate) const NOVEL: &str = "novel_file";
pub(crate) const LOCKED: &str = "locked_file";
const BROKEN: &str = "unreadable_file";

/// What its list says. All paths are names in the zip.
pub(crate) struct Book {
    /// In reading order. Seldom a picture is named there itself.
    documents: Vec<String>,
    /// In the order of the list, which may be any.
    pictures: Vec<String>,
    pub about: About,
}

impl Book {
    /// None if the zip is no EPUB.
    pub fn open<R: Read + Seek>(zip: &mut ZipArchive<R>) -> Result<Option<Book>, Fail> {
        if zip.index_for_name(START).is_none() {
            return Ok(None);
        }
        let start = text(zip, START)?;
        let list = tags(&start).find(|t| t.name == "rootfile").and_then(|t| t.value("full-path")).ok_or(BROKEN)?;
        let list = path("", &list);
        let all = text(zip, &list)?;
        let (mut files, mut pictures, mut order) = (HashMap::new(), Vec::new(), Vec::new());
        for tag in tags(&all) {
            match tag.name {
                "item" => {
                    let (Some(id), Some(address)) = (tag.value("id"), tag.value("href")) else { continue };
                    let (file, kind) = (path(&list, &address), tag.value("media-type").unwrap_or_default());
                    if zip.index_for_name(&file).is_none() {
                        continue;
                    }
                    if is_picture(&file) || kind.starts_with("image/") && !kind.contains("svg") {
                        pictures.push(file.clone());
                    }
                    files.insert(id, file);
                }
                "itemref" => order.extend(tag.value("idref")),
                _ => {}
            }
        }
        let documents: Vec<String> = order.iter().filter_map(|id| files.get(id).cloned()).take(BOOK_DOCUMENTS).collect();
        if documents.is_empty() && pictures.is_empty() {
            return Err(BROKEN.into());
        }
        let book = Book { documents, pictures, about: About::of_book(&all) };
        if book.is_locked(zip) {
            return Err(LOCKED.into());
        }
        // Looking at every document would take too long for a list of chapters. One from the middle tells most novels.
        if book.pictures.is_empty() || book.middle_is_text(zip)? {
            return Err(NOVEL.into());
        }
        Ok(Some(book))
    }

    /// Shops lock the pages. That a font is locked is common, and doesn't matter.
    fn is_locked<R: Read + Seek>(&self, zip: &mut ZipArchive<R>) -> bool {
        if zip.index_for_name(LOCKS).is_none() {
            return false;
        }
        let Ok(locks) = text(zip, LOCKS) else { return true };
        let needed: HashSet<&String> = self.documents.iter().chain(&self.pictures).collect();
        let found = tags(&locks).any(|t| t.name == "CipherReference" && t.value("URI").is_some_and(|a| needed.contains(&path("", &a))));
        found
    }

    fn middle_is_text<R: Read + Seek>(&self, zip: &mut ZipArchive<R>) -> Result<bool, Fail> {
        let Some(file) = self.documents.get(self.documents.len() / 2).filter(|f| !is_picture(f)) else { return Ok(false) };
        let document = text(zip, file)?;
        Ok(document.len() > BOOK_TEXT && pictures_in(file, &document).is_empty())
    }

    /// Its pictures in reading order, the first `most` of them.
    pub fn pages<R: Read + Seek>(&self, zip: &mut ZipArchive<R>, most: usize) -> Result<Vec<String>, Fail> {
        let mut pages = Vec::new();
        let mut read = 0;
        for file in &self.documents {
            if network::stopped() {
                return Err("cancelled".into());
            }
            if self.pictures.contains(file) {
                pages.push(file.clone());
            } else {
                let document = text(zip, file)?;
                read += document.len();
                pages.extend(pictures_in(file, &document).into_iter().filter(|p| zip.index_for_name(p).is_some()));
            }
            if pages.len() >= most {
                pages.truncate(most);
                return Ok(pages);
            }
            // A novel has pictures too, but much more text.
            if read > BOOK_TEXT * (self.pictures.len() + 1) {
                return Err(NOVEL.into());
            }
        }
        // They may be shown in a way that we don't know, such as by a style.
        if pages.is_empty() {
            pages = self.pictures.iter().take(most).cloned().collect();
        }
        if read > BOOK_TEXT * pages.len() {
            return Err(NOVEL.into());
        }
        Ok(pages)
    }
}

/// Each one once: some documents have the same one again for a closer look at its parts.
fn pictures_in(file: &str, document: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for tag in tags(document) {
        let address = match tag.name {
            "img" => tag.value("src"),
            "image" => tag.value("href"),
            "object" => tag.value("data"),
            _ => None,
        };
        let picture = address.map(|a| path(file, &a)).filter(|p| !p.to_ascii_lowercase().ends_with(".svg"));
        if let Some(picture) = picture.filter(|p| !found.contains(p)) {
            found.push(picture);
        }
    }
    found
}

fn text<R: Read + Seek>(zip: &mut ZipArchive<R>, name: &str) -> Result<String, Fail> {
    let mut bytes = Vec::new();
    let file = zip.by_name(name).map_err(crate::local::zip_fault)?;
    match file.take(LOCAL_ABOUT + 1).read_to_end(&mut bytes) {
        Ok(size) if size as u64 <= LOCAL_ABOUT => Ok(String::from_utf8_lossy(&bytes).into_owned()),
        // A document as large as that is no page.
        Ok(_) => Err(NOVEL.into()),
        Err(_) => Err(BROKEN.into()),
    }
}

/// The name in the zip of what `address` means in the file `from`.
fn path(from: &str, address: &str) -> String {
    let address = address.split(['#', '?']).next().unwrap_or_default().trim();
    let mut parts: Vec<&str> = if address.starts_with('/') { Vec::new() } else { from.split('/').collect() };
    parts.pop();
    let address = unescaped(address);
    for part in address.split('/') {
        match part {
            "" | "." => {}
            ".." => drop(parts.pop()),
            _ => parts.push(part),
        }
    }
    parts.join("/")
}

/// "%20" is a space.
pub(crate) fn unescaped(address: &str) -> String {
    let bytes = address.as_bytes();
    let mut plain = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let digit = |i: usize| bytes.get(i).and_then(|b| (*b as char).to_digit(16));
        if let (b'%', Some(a), Some(b)) = (bytes[at], digit(at + 1), digit(at + 2)) {
            plain.push((a * 16 + b) as u8);
            at += 3;
        } else {
            plain.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8_lossy(&plain).into_owned()
}

/// The beginning of an element. Names are without what is in front of a colon.
pub(crate) struct Tag<'a> {
    pub name: &'a str,
    rest: &'a str,
}

impl Tag<'_> {
    pub fn value(&self, wanted: &str) -> Option<String> {
        let mut rest = self.rest;
        while let Some((name, after)) = rest.split_once('=') {
            let name = name.split_whitespace().next_back().unwrap_or_default();
            let after = after.trim_start();
            let quote = after.chars().next().filter(|c| "\"'".contains(*c));
            let (value, after) = match quote {
                Some(quote) => after[1..].split_once(quote)?,
                None => after.split_at(after.find(char::is_whitespace).unwrap_or(after.len())),
            };
            if name.rsplit(':').next() == Some(wanted) {
                return Some(plain_text(value));
            }
            rest = after;
        }
        None
    }
}

pub(crate) fn tags(text: &str) -> impl Iterator<Item = Tag<'_>> {
    let mut rest = text;
    std::iter::from_fn(move || loop {
        rest = &rest[rest.find('<')? + 1..];
        if let Some(comment) = rest.strip_prefix("!--") {
            rest = comment.split_once("-->")?.1;
            continue;
        }
        if !rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
            continue;
        }
        // A > between quotes doesn't end it.
        let mut quote = None;
        let end = rest.find(|c| match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                }
                false
            }
            None => {
                if c == '"' || c == '\'' {
                    quote = Some(c);
                }
                c == '>'
            }
        })?;
        let tag = rest[..end].trim_end_matches('/');
        rest = &rest[end + 1..];
        let (name, values) = tag.split_at(tag.find(char::is_whitespace).unwrap_or(tag.len()));
        return Some(Tag { name: name.rsplit(':').next().unwrap_or_default(), rest: values });
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_an_address_means() {
        for (from, address, file) in [
            ("OEBPS/text/1.xhtml", "../images/a%20b.jpg", "OEBPS/images/a b.jpg"), ("1.html", "./i/1.png#x", "i/1.png"),
            ("a/b.opf", "/i/1.png", "i/1.png"), ("", "a/b.opf", "a/b.opf"), ("a/b", "../../../c", "c"), ("a/b", "%e3%81%82.png?1", "a/あ.png"),
            ("a/b", "100%.png", "a/100%.png"), ("a/b", "%", "a/%"),
        ] {
            assert_eq!(path(from, address), file, "{address}");
        }
    }

    #[test]
    fn tags_and_what_is_in_them() {
        let text = "<?xml?><!DOCTYPE html><!-- <img src='no'/> --><p>1 < 2 isn't</p><img alt=\"a > b\" src = 'x&amp;y.png'/>\
                    <svg:image width=5 xlink:href=\"b.png\"></svg:image><br/><IMG";
        let found: Vec<_> = tags(text).map(|t| (t.name, t.value("src"), t.value("href"))).collect();
        assert_eq!(found, [("p", None, None), ("img", Some("x&y.png".into()), None), ("image", None, Some("b.png".into())), ("br", None, None)]);
        for (end, _) in text.char_indices() {
            tags(&text[..end]).for_each(|t| drop(t.value("src")));
        }
    }
}
