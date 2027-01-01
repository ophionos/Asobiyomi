//! The reader's own manga on the card (docs/specs/local-files.md): a folder for each manga, in it a zip, an EPUB or a folder for each chapter.
//! Only reads. Addresses are Mihon's, `Manga` and `Manga/Chapter.cbz`, so that a backup fits.

use crate::epub::{Book, LOCKED};
use crate::packed::Packed;
use crate::limits::{LOCAL_ABOUT, LOCAL_PAGE};
use crate::{chapter_names, network, Fail};
use asobi_db::{ChapterInfo, MangaInfo};
use std::cmp::Ordering;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use zip::result::ZipError;
use zip::ZipArchive;

/// Mihon's number for this source.
pub const SOURCE: i64 = asobi_db::LOCAL;

pub(crate) const ABOUT: &str = "ComicInfo.xml";
/// Also some that no decoder of ours knows: a page that shows an error is better than one that is missing without a word.
const PICTURES: [&str; 11] = ["jpg", "jpeg", "png", "gif", "webp", "avif", "jxl", "heif", "heic", "bmp", "jfif"];
const ARCHIVES: [&str; 9] = ["zip", "cbz", "rar", "cbr", "7z", "cb7", "tar", "cbt", "epub"];

#[derive(Debug, Default, PartialEq)]
pub struct Chapters {
    /// The newest first, as sources give them.
    pub chapters: Vec<ChapterInfo>,
    /// Files that look like chapters, but can't be opened: their names, and the code of the error.
    pub unreadable: Vec<(String, String)>,
}

pub(crate) struct Entry {
    pub name: String,
    pub folder: bool,
    /// Milliseconds since 1970.
    modified: i64,
}

/// What is in a folder, without hidden files, in the order people expect.
pub(crate) fn entries(folder: &Path) -> std::io::Result<Vec<Entry>> {
    let mut found = Vec::new();
    for file in std::fs::read_dir(folder)?.flatten() {
        let (Ok(name), Ok(about)) = (file.file_name().into_string(), file.metadata()) else { continue };
        if name.starts_with('.') {
            continue;
        }
        let modified = about.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
        found.push(Entry { name, folder: about.is_dir(), modified: modified.map_or(0, |t| t.as_millis() as i64) });
    }
    found.sort_by(|a, b| natural(&a.name, &b.name));
    Ok(found)
}

/// "Page 2" before "page 10".
fn natural(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a, b);
    loop {
        let (Some(p), Some(q)) = (x.chars().next(), y.chars().next()) else {
            return x.len().cmp(&y.len()).then_with(|| a.cmp(b));
        };
        if p.is_ascii_digit() && q.is_ascii_digit() {
            let (m, n) = (digits(&mut x), digits(&mut y));
            // Without zeros in front, the longer number is the larger one. It may be too long for any type of number.
            match m.len().cmp(&n.len()).then_with(|| m.cmp(n)) {
                Ordering::Equal => continue,
                other => return other,
            }
        }
        match p.to_lowercase().cmp(q.to_lowercase()) {
            Ordering::Equal => (x, y) = (&x[p.len_utf8()..], &y[q.len_utf8()..]),
            other => return other,
        }
    }
}

fn digits<'a>(text: &mut &'a str) -> &'a str {
    let end = text.bytes().take_while(u8::is_ascii_digit).count();
    let number = text[..end].trim_start_matches('0');
    *text = &text[end..];
    number
}

fn ending(name: &str) -> String {
    name.rsplit_once('.').map(|n| n.1.to_ascii_lowercase()).unwrap_or_default()
}

pub(crate) fn is_picture(name: &str) -> bool {
    PICTURES.contains(&ending(name).as_str())
}

/// An address comes from the library, and that may come from someone else's backup: it must not lead out of the folder.
pub(crate) fn inside(base: &Path, address: &str, parts: usize) -> Result<PathBuf, Fail> {
    let names: Vec<&str> = address.split('/').collect();
    let fine = |n: &&str| !n.is_empty() && !n.starts_with('.') && !n.contains(['\\', ':', '\0']);
    if names.len() != parts || !names.iter().all(fine) {
        return Err("not_found".into());
    }
    Ok(names.iter().fold(base.to_path_buf(), |path, name| path.join(name)))
}

pub(crate) fn missing(e: std::io::Error) -> Fail {
    if e.kind() == std::io::ErrorKind::NotFound { "not_found" } else { "storage" }.into()
}

// ---- Chapters ----

enum Pages {
    Folder(PathBuf),
    Zip(Box<ZipArchive<BufReader<File>>>),
    /// An EPUB, which is a zip too.
    Book(Box<ZipArchive<BufReader<File>>>, Book),
    /// RAR, 7z or tar.
    Packed(Box<Packed>),
}

pub(crate) const UNREADABLE: &str = "unreadable_file";

pub(crate) fn zip_fault(e: ZipError) -> Fail {
    match e {
        ZipError::FileNotFound => "not_found",
        ZipError::UnsupportedArchive(ZipError::PASSWORD_REQUIRED) => LOCKED,
        _ => UNREADABLE,
    }
    .into()
}

/// Macs add a hidden file for each one, with the same ending.
pub(crate) fn is_page(name: &str) -> bool {
    is_picture(name) && !name.split(['/', '\\']).any(|part| part.starts_with('.') || part == "__MACOSX")
}

impl Pages {
    fn open(path: &Path) -> Result<Pages, Fail> {
        if path.metadata().map_err(missing)?.is_dir() {
            return Ok(Pages::Folder(path.to_path_buf()));
        }
        // Whatever else it is called: many a .cbr is a zip.
        let file = match Packed::open(path, File::open(path).map_err(missing)?)? {
            Ok(packed) => return Ok(Pages::Packed(Box::new(packed))),
            Err(file) => file,
        };
        let mut zip = ZipArchive::new(BufReader::new(file)).map_err(|_| UNREADABLE)?;
        // The names can be read without the password.
        let page = (0..zip.len()).find(|i| zip.name_for_index(*i).is_some_and(is_page));
        if page.is_some_and(|i| zip.by_index_raw(i).is_ok_and(|p| p.encrypted())) {
            return Err(LOCKED.into());
        }
        Ok(match Book::open(&mut zip)? {
            Some(book) => Pages::Book(Box::new(zip), book),
            None => Pages::Zip(Box::new(zip)),
        })
    }

    /// The names of its pictures in reading order, the first `most` of them. In a zip they may be in folders.
    fn names(&mut self, most: usize) -> Result<Vec<String>, Fail> {
        match self {
            Pages::Folder(path) => {
                let all = entries(path).map_err(missing)?;
                Ok(all.into_iter().filter(|e| !e.folder && is_picture(&e.name)).map(|e| e.name).take(most).collect())
            }
            Pages::Zip(zip) => {
                let mut names: Vec<String> = zip.file_names().filter(|n| is_page(n)).map(str::to_string).collect();
                names.sort_by(|a, b| natural(a, b));
                names.truncate(most);
                Ok(names)
            }
            Pages::Book(zip, book) => book.pages(zip, most),
            Pages::Packed(packed) => {
                let mut names = packed.names()?;
                names.sort_by(|a, b| natural(a, b));
                names.truncate(most);
                Ok(names)
            }
        }
    }

    fn read(&mut self, name: &str, most: u64) -> Result<Vec<u8>, Fail> {
        let mut bytes = Vec::new();
        // One more than allowed, to notice that there is more. What the zip says about sizes isn't trusted.
        let got = match self {
            Pages::Folder(path) => File::open(inside(path, name, 1)?).map_err(missing)?.take(most + 1).read_to_end(&mut bytes),
            Pages::Zip(zip) | Pages::Book(zip, _) => zip.by_name(name).map_err(zip_fault)?.take(most + 1).read_to_end(&mut bytes),
            Pages::Packed(packed) => return packed.read(name, most),
        };
        match got {
            Ok(size) if size as u64 <= most => Ok(bytes),
            _ => Err(UNREADABLE.into()),
        }
    }

    fn about(&mut self) -> Option<About> {
        let about = self.read(ABOUT, LOCAL_ABOUT).ok().map(|about| About::read(&about));
        match self {
            Pages::Book(_, book) if about.is_none() => Some(std::mem::take(&mut book.about)),
            _ => about,
        }
    }
}

/// Whether there is a manga at all.
pub fn any(base: &Path) -> bool {
    let visible = |f: std::fs::DirEntry| !f.file_name().to_string_lossy().starts_with('.') && f.path().is_dir();
    std::fs::read_dir(base).into_iter().flatten().flatten().any(visible)
}

/// The names of the folders with manga, which are their addresses.
pub fn manga(base: &Path) -> Result<Vec<String>, Fail> {
    match entries(base) {
        Ok(all) => Ok(all.into_iter().filter(|e| e.folder).map(|e| e.name).collect()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(_) => Err("storage".into()),
    }
}

/// What the files say about a manga: ComicInfo.xml in its folder, else Mihon's old details in JSON, else the first chapter's.
pub fn details(base: &Path, address: &str) -> Result<MangaInfo, Fail> {
    let folder = inside(base, address, 1)?;
    let all = entries(&folder).map_err(missing)?;
    let mut info = MangaInfo {
        url: address.into(),
        title: address.into(),
        update_strategy: "ALWAYS_UPDATE".into(),
        ..MangaInfo::default()
    };
    let read = |name: &str| Pages::Folder(folder.clone()).read(name, LOCAL_ABOUT).ok();
    let json = || all.iter().find(|e| !e.folder && ending(&e.name) == "json").and_then(|e| serde_json::from_slice(&read(&e.name)?).ok());
    if let Some(about) = read(ABOUT) {
        About::read(&about).describe(&mut info);
    } else if let Some(old) = json() {
        old_details(&old, &mut info);
    } else if let Some(about) = all.iter().filter(|e| is_chapter(e)).find_map(|e| Pages::open(&folder.join(&e.name)).ok()?.about()) {
        about.describe(&mut info);
    }
    Ok(info)
}

fn old_details(old: &serde_json::Value, info: &mut MangaInfo) {
    for (name, to) in [
        ("title", &mut info.title), ("author", &mut info.author), ("artist", &mut info.artist), ("description", &mut info.description),
    ] {
        if let Some(text) = old[name].as_str() {
            *to = text.into();
        }
    }
    if let Some(genres) = old["genre"].as_array() {
        info.genre = genres.iter().filter_map(|g| g.as_str()).collect::<Vec<_>>().join(", ");
    }
    // Some write the number as text.
    let status = &old["status"];
    info.status = status.as_i64().or_else(|| status.as_str()?.parse().ok()).unwrap_or_default();
}

fn is_chapter(e: &Entry) -> bool {
    e.folder || ARCHIVES.contains(&ending(&e.name).as_str())
}

/// Opens each one: only its content says what it is, and it may say more about itself.
pub fn chapters(base: &Path, address: &str, title: &str) -> Result<Chapters, Fail> {
    let folder = inside(base, address, 1)?;
    let mut found = Chapters::default();
    for entry in entries(&folder).map_err(missing)?.into_iter().filter(is_chapter).rev() {
        // There may be hundreds, and nobody may be waiting any more.
        if network::stopped() {
            return Err("cancelled".into());
        }
        let mut pages = match Pages::open(&folder.join(&entry.name)) {
            Ok(pages) => pages,
            Err(fail) => {
                found.unreadable.push((entry.name, fail.code));
                continue;
            }
        };
        let name = if entry.folder { &entry.name } else { entry.name.rsplit_once('.').map_or(&*entry.name, |n| n.0) };
        let mut chapter = ChapterInfo {
            url: format!("{address}/{}", entry.name),
            name: name.into(),
            scanlators: String::new(),
            number: -1.0,
            date_upload: entry.modified,
            memo: None,
        };
        let about = pages.about().unwrap_or_default();
        about.text("Title").into_iter().for_each(|t| chapter.name = t);
        about.text("Translator").into_iter().for_each(|t| chapter.scanlators = t);
        let number = about.text("Number").and_then(|n| n.parse().ok()).filter(|n: &f64| n.is_finite());
        chapter.number = number.unwrap_or_else(|| chapter_names::number(name, title));
        about.date().into_iter().for_each(|d| chapter.date_upload = d);
        found.chapters.push(chapter);
    }
    Ok(found)
}

/// A chapter being read. A zip stays open, so that its list of files is read only once.
pub struct Opened {
    pages: Pages,
    names: Vec<String>,
}

impl Opened {
    /// `unpacked`: a folder of its own for pages of a file that can't be read from the middle. It is made only if needed, and removed again.
    pub fn new(base: &Path, chapter: &str, unpacked: Option<PathBuf>) -> Result<Opened, Fail> {
        let mut pages = Pages::open(&inside(base, chapter, 2)?)?;
        if let (Pages::Packed(packed), Some(folder)) = (&mut pages, unpacked) {
            packed.keep(folder);
        }
        Ok(Opened { names: pages.names(usize::MAX)?, pages })
    }

    /// Of its pages, in reading order.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    pub fn page(&mut self, index: usize) -> Result<Vec<u8>, Fail> {
        self.pages.read(self.names.get(index).ok_or("not_found")?, LOCAL_PAGE)
    }
}

/// The picture called "cover", or the first page of the first chapter that has one.
pub fn cover(base: &Path, address: &str) -> Result<Vec<u8>, Fail> {
    let folder = inside(base, address, 1)?;
    let all = entries(&folder).map_err(missing)?;
    let is_cover = |e: &&Entry| {
        !e.folder && is_picture(&e.name) && e.name.rsplit_once('.').is_some_and(|n| n.0.eq_ignore_ascii_case("cover"))
    };
    if let Some(cover) = all.iter().find(is_cover) {
        return Pages::Folder(folder).read(&cover.name, LOCAL_PAGE);
    }
    let first = |e: &Entry| {
        let mut pages = Pages::open(&folder.join(&e.name)).ok()?;
        let name = pages.names(1).ok()?.into_iter().next()?;
        pages.read(&name, LOCAL_PAGE).ok()
    };
    all.iter().filter(|e| is_chapter(e)).find_map(first).ok_or_else(|| "not_found".into())
}

// ---- ComicInfo.xml ----

/// The names and texts in it. The format is flat, so this is no real XML reader: names inside others are found just the same.
#[derive(Default)]
pub(crate) struct About(Vec<(String, String)>);

impl About {
    pub(crate) fn read(bytes: &[u8]) -> About {
        let all = String::from_utf8_lossy(bytes);
        let mut found = Vec::new();
        let mut rest = &*all;
        while let Some(start) = rest.find('<') {
            rest = &rest[start..];
            if let Some(comment) = rest.strip_prefix("<!--") {
                rest = comment.split_once("-->").map_or("", |c| c.1);
                continue;
            }
            let Some((tag, after)) = rest[1..].split_once('>') else { break };
            rest = after;
            if tag.starts_with(['/', '?', '!']) || tag.ends_with('/') {
                continue;
            }
            let name = tag.split_whitespace().next().unwrap_or_default();
            if let Some((text, after)) = text(rest) {
                // "ty:PublishingStatusTachiyomi": what is in front depends on who wrote it.
                found.push((name.rsplit(':').next().unwrap_or_default().to_string(), text.trim().to_string()));
                rest = after;
            }
        }
        About(found)
    }

    /// What an EPUB's list says. Not its title: that is often the series', and the reader has chosen the file's name.
    pub(crate) fn of_book(list: &str) -> About {
        let all = About::read(list.as_bytes());
        let writers: Vec<&str> = all.0.iter().filter(|f| f.0 == "creator" && !f.1.is_empty()).map(|f| f.1.as_str()).collect();
        // It may be written for a web page, where a word can be bold, and paragraphs follow each other without a space.
        let text = all.text("description").unwrap_or_default();
        let mut parts = text.split('<');
        let mut summary = parts.next().unwrap_or_default().to_string();
        for part in parts {
            let (tag, plain) = part.split_once('>').unwrap_or(("p", part));
            let ends_line = ["p", "br", "div", "li"].contains(&tag.trim_matches('/').split_whitespace().next().unwrap_or_default());
            summary += if ends_line { " " } else { "" };
            summary += plain;
        }
        let summary = summary.split_whitespace().collect::<Vec<_>>().join(" ");
        About(vec![("Writer".into(), writers.join(", ")), ("Summary".into(), summary)])
    }

    pub(crate) fn text(&self, name: &str) -> Option<String> {
        self.0.iter().find(|f| f.0 == name && !f.1.is_empty()).map(|f| f.1.clone())
    }

    /// Several, each a list with commas, as one without doubles.
    fn list(&self, names: &[&str]) -> String {
        let mut all: Vec<String> = Vec::new();
        for text in names.iter().filter_map(|n| self.text(n)) {
            for one in text.split(',').map(str::trim).filter(|o| !o.is_empty()) {
                if !all.iter().any(|a| a == one) {
                    all.push(one.into());
                }
            }
        }
        all.join(", ")
    }

    /// Fields and numbers as in Mihon's `ComicInfo.kt`.
    fn describe(&self, info: &mut MangaInfo) {
        self.text("Series").into_iter().for_each(|t| info.title = t);
        self.text("Writer").into_iter().for_each(|t| info.author = t);
        self.text("Summary").into_iter().for_each(|t| info.description = t);
        info.genre = self.list(&["Genre", "Tags", "Categories"]);
        info.artist = self.list(&["Penciller", "Inker", "Colorist", "Letterer", "CoverArtist"]);
        const STATUS: [&str; 6] = ["Ongoing", "Completed", "Licensed", "Publishing finished", "Cancelled", "On hiatus"];
        let status = self.text("PublishingStatusTachiyomi");
        info.status = STATUS.iter().position(|s| Some(*s) == status.as_deref()).map_or(0, |i| i as i64 + 1);
    }

    /// Milliseconds since 1970, if at least the year is there.
    fn date(&self) -> Option<i64> {
        let number = |name| self.text(name).and_then(|t| t.parse::<i64>().ok());
        let year = number("Year").filter(|y| (1..=9999).contains(y))?;
        let (month, day) = (number("Month").unwrap_or(1).clamp(1, 12), number("Day").unwrap_or(1).clamp(1, 31));
        // Days since 1970, with years that begin in March, so that a leap day comes last.
        let (y, m) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
        let days = y * 365 + y / 4 - y / 100 + y / 400 + (m * 153 + 2) / 5 + day - 1 - 719_468;
        Some(days * 86_400_000)
    }
}

/// The text up to the end of a tag, and what comes after it. `None` if another tag begins first.
fn text(from: &str) -> Option<(String, &str)> {
    let mut found = String::new();
    let mut rest = from;
    loop {
        let (plain, after) = rest.split_at(rest.find('<')?);
        found += &plain_text(plain);
        if let Some(raw) = after.strip_prefix("<![CDATA[") {
            let (raw, after) = raw.split_once("]]>")?;
            found += raw;
            rest = after;
        } else {
            return after.starts_with("</").then_some((found, after));
        }
    }
}

pub(crate) fn plain_text(xml: &str) -> String {
    let mut parts = xml.split('&');
    let mut found = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let sign = part.split_once(';').and_then(|(name, after)| {
            let number = |digits: &str, base| u32::from_str_radix(digits, base).ok().and_then(char::from_u32);
            let sign = match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                _ => match name.strip_prefix("#x") {
                    Some(hex) => number(hex, 16)?,
                    None => number(name.strip_prefix('#')?, 10)?,
                },
            };
            Some((sign, after))
        });
        match sign {
            Some((sign, after)) => {
                found.push(sign);
                found += after;
            }
            None => {
                found.push('&');
                found += part;
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_of_names() {
        let mut names = ["page 10", "Page 2", "page 02b", "page 2", "a", "ä1", "1", "001", "99999999999999999999999", "Page", "ß", "10/1", "9/20"];
        names.sort_by(|a, b| natural(a, b));
        assert_eq!(names, ["001", "1", "9/20", "10/1", "99999999999999999999999", "a", "Page", "Page 2", "page 2", "page 02b", "page 10", "ß", "ä1"]);
    }

    #[test]
    fn dates() {
        let date = |y: &str, m: &str, d: &str| About(vec![("Year".into(), y.into()), ("Month".into(), m.into()), ("Day".into(), d.into())]).date();
        assert_eq!(date("1970", "1", "1"), Some(0));
        assert_eq!(date("2024", "2", "29"), Some(1_709_164_800_000));
        assert_eq!(date("2026", "12", "31"), Some(1_798_675_200_000));
        assert_eq!(date("2026", "", ""), Some(1_767_225_600_000));
        assert_eq!(date("-1", "5", "5"), None);
    }

    #[test]
    fn what_comicinfo_says() {
        let about = About::read(
            "\u{feff}<?xml version=\"1.0\"?><ComicInfo xmlns:ty=\"x\"><!-- <Title>no</Title> --><Title>A &amp; B &#x904A;&#33; &nope; &</Title>\
             <Series/><Summary><![CDATA[<b>1</b> & 2]]> end</Summary><Pages><Page Image=\"0\"/></Pages><Number> 3.5 </Number>\
             <Genre>Action, Drama</Genre><Tags>Drama,Food</Tags>\
             <ty:PublishingStatusTachiyomi xmlns:ty=\"y\">On hiatus</ty:PublishingStatusTachiyomi></ComicInfo>"
                .as_bytes(),
        );
        assert_eq!(about.text("Title").unwrap(), "A & B 遊! &nope; &");
        assert_eq!(about.text("Series"), None);
        assert_eq!(about.text("Summary").unwrap(), "<b>1</b> & 2 end");
        assert_eq!(about.text("Number").unwrap(), "3.5");
        let mut info = MangaInfo { title: "folder".into(), ..MangaInfo::default() };
        about.describe(&mut info);
        assert_eq!((info.title.as_str(), info.genre.as_str(), info.status), ("folder", "Action, Drama, Food", 6));
        // Never the end of the app, whatever is in the file.
        let whole = "<ComicInfo><Title>x&#1;</Title><!-- a --><Summary><![CDATA[é]]></Summary></ComicInfo>";
        for (end, _) in whole.char_indices() {
            About::read(&whole.as_bytes()[..end]);
        }
    }
}
