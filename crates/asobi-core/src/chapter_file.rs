//! A downloaded chapter: one `.cbz`, a zip of its pages as the site sent them, which other readers open too. Its name says what it is;
//! the library knows where it is.

use crate::limits::LOCAL_ABOUT;
use crate::local::{About, ABOUT};
use asobi_db::{Chapter, Manga};
use std::fs::File;
use std::io::{BufReader, BufWriter, Error, ErrorKind, Read, Result, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// Makes a name out of any text. The card is FAT32 or exFAT, and people copy the files to a PC.
pub(crate) fn name(text: &str, most: usize) -> String {
    let clean: String = text.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { ' ' } else { c }).collect();
    let words = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = words.chars().take(most).collect();
    // Neither may end in a dot, and a dot in front hides it.
    let short = short.trim_matches(|c| c == '.' || c == ' ');
    if short.is_empty() { "_".into() } else { short.into() }
}

/// Where a chapter goes, below the folder for downloads. The code at the end tells chapters of the same name apart.
pub fn place(source: &str, manga: &Manga, chapter: &Chapter) -> String {
    let code = crate::cache::key(&[&chapter.info.url]);
    let group = &chapter.info.scanlators;
    let chapter = if group.is_empty() { chapter.info.name.clone() } else { format!("{group} {}", chapter.info.name) };
    format!("{}/{}/{} {}.cbz", name(source, 40), name(&manga.info.title, 70), name(&chapter, 70), &code[..6])
}

pub(crate) fn ending(page: &[u8]) -> &'static str {
    match page {
        [0x89, b'P', b'N', b'G', ..] => "png",
        [b'G', b'I', b'F', ..] => "gif",
        _ if page.get(8..12) == Some(b"WEBP") => "webp",
        _ if page.get(4..8) == Some(b"ftyp") => "avif",
        [0xFF, 0x0A, ..] => "jxl",
        _ if page.get(4..8) == Some(b"JXL ") => "jxl",
        _ => "jpg",
    }
}

fn xml(text: &str) -> String {
    let text: String = text.chars().filter(|c| !c.is_control() || *c == '\n').collect();
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// What comic readers read about a chapter.
pub fn about(source: &str, manga: &Manga, chapter: &Chapter) -> String {
    let number = if chapter.info.number >= 0.0 { chapter.info.number.to_string() } else { String::new() };
    let facts = [
        ("Title", &chapter.info.name), ("Series", &manga.info.title), ("Number", &number), ("Summary", &manga.info.description),
        ("Writer", &manga.info.author), ("Penciller", &manga.info.artist), ("Translator", &chapter.info.scanlators),
        ("Genre", &manga.info.genre), ("Web", &chapter.info.url), ("Notes", &source.to_string()),
    ];
    let facts: String = facts.iter().filter(|f| !f.1.is_empty()).map(|(k, v)| format!("  <{k}>{}</{k}>\n", xml(v))).collect();
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<ComicInfo>\n{facts}</ComicInfo>\n")
}

fn broken(e: impl std::fmt::Display) -> Error {
    Error::new(ErrorKind::InvalidData, e.to_string())
}

/// Writes the file from single pages. It gets its name only once it is whole. Returns its size.
pub fn pack(pages: &[PathBuf], about: &str, to: &Path) -> Result<u64> {
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let new = to.with_extension("new");
    let result = write(pages, about, &new).and_then(|size| {
        let _ = std::fs::remove_file(to);
        std::fs::rename(&new, to)?;
        Ok(size)
    });
    if result.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    result
}

fn write(pages: &[PathBuf], about: &str, new: &Path) -> Result<u64> {
    let mut zip = ZipWriter::new(BufWriter::with_capacity(256 << 10, File::create(new)?));
    // Pictures are packed already.
    let how = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for (i, page) in pages.iter().enumerate() {
        let bytes = std::fs::read(page)?;
        zip.start_file(format!("{:03}.{}", i + 1, ending(&bytes)), how).map_err(broken)?;
        zip.write_all(&bytes)?;
    }
    zip.start_file("ComicInfo.xml", how).map_err(broken)?;
    zip.write_all(about.as_bytes())?;
    let file = zip.finish().map_err(broken)?.into_inner().map_err(|e| e.into_error())?;
    file.sync_all()?;
    Ok(file.metadata()?.len())
}

/// What a file says about where it comes from.
#[derive(Debug, PartialEq)]
pub struct Origin {
    /// As in `about`.
    pub source: String,
    /// The chapter's.
    pub address: String,
}

/// Also its size, and how many pages it has. None for a file that isn't ours, or is damaged.
pub fn origin(file: &Path) -> Option<(Origin, u64, usize)> {
    let bytes = file.metadata().ok()?.len();
    let mut zip = ZipArchive::new(BufReader::new(File::open(file).ok()?)).ok()?;
    // `write` puts it last. Pages are read by their place, so a file that someone packed anew in another order can't be used.
    let pages = zip.len().checked_sub(1).filter(|n| *n > 0)?;
    let in_order = (0..pages).all(|i| zip.name_for_index(i).is_some_and(|n| n.starts_with(&format!("{:03}.", i + 1))));
    if !in_order || zip.name_for_index(pages) != Some(ABOUT) {
        return None;
    }
    let mut about = Vec::new();
    zip.by_index(pages).ok()?.take(LOCAL_ABOUT).read_to_end(&mut about).ok()?;
    let about = About::read(&about);
    Some((Origin { source: about.text("Notes")?, address: about.text("Web")? }, bytes, pages))
}

/// One page of such a file.
pub fn page(file: &Path, index: usize) -> Result<Vec<u8>> {
    let mut zip = ZipArchive::new(BufReader::new(File::open(file)?)).map_err(broken)?;
    let mut page = zip.by_index(index).map_err(broken)?;
    let mut bytes = Vec::with_capacity(page.size().min(64 << 20) as usize);
    page.read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Removes a file, and its folders when nothing else is in them.
pub fn remove(folder: &Path, file: &str) {
    let path = folder.join(file);
    let _ = std::fs::remove_file(&path);
    for above in path.ancestors().skip(1).take_while(|p| p.starts_with(folder) && *p != folder) {
        // The console refuses a folder with something in it, but the emulator falls over.
        let empty = std::fs::read_dir(above).is_ok_and(|mut all| all.next().is_none());
        if !empty || std::fs::remove_dir(above).is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_every_card_takes() {
        assert_eq!(name("What? A/B: \"C\" <1>\u{7}..", 40), "What A B C 1");
        assert_eq!(name("...", 40), "_");
        assert_eq!(name("ガールズ&パンツァー", 5), "ガールズ&");
        assert_eq!(name("abc def", 4), "abc");
    }

    #[test]
    fn pages_come_back_as_they_were() {
        let folder = std::env::temp_dir().join(format!("asobi-cbz-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let pages: Vec<_> = (0..12u8).map(|i| (folder.join(i.to_string()), [b"\x89PNG".as_slice(), &[i; 3000]].concat())).collect();
        pages.iter().for_each(|(path, bytes)| std::fs::write(path, bytes).unwrap());
        let paths: Vec<_> = pages.iter().map(|p| p.0.clone()).collect();
        let file = folder.join("Source/Manga/Chapter.cbz");
        assert_eq!(pack(&paths, "<ComicInfo/>", &file).unwrap(), file.metadata().unwrap().len());
        for (i, (_, bytes)) in pages.iter().enumerate() {
            assert_eq!(page(&file, i).unwrap(), *bytes);
        }
        assert!(page(&file, 13).is_err());
        // Ours says where it is from. One without that, or cut off, says nothing.
        assert_eq!(origin(&file), None);
        let ours = folder.join("Source/Manga/Ours.cbz");
        let address = "/read?a=1&b=<2>";
        let about = format!("<ComicInfo>\n  <Web>{}</Web>\n  <Notes>{}</Notes>\n</ComicInfo>\n", xml(address), xml("A & B (EN)"));
        let size = pack(&paths, &about, &ours).unwrap();
        assert_eq!(origin(&ours), Some((Origin { source: "A & B (EN)".into(), address: address.into() }, size, 12)));
        let whole = std::fs::read(&ours).unwrap();
        std::fs::write(&ours, &whole[..whole.len() - 40]).unwrap();
        assert_eq!(origin(&ours), None);
        std::fs::remove_file(&ours).unwrap();
        // One page is missing: no file, and no half of one.
        std::fs::remove_file(&paths[5]).unwrap();
        let other = folder.join("Source/Manga/Other.cbz");
        assert!(pack(&paths, "", &other).is_err());
        assert_eq!(std::fs::read_dir(folder.join("Source/Manga")).unwrap().count(), 1);
        remove(&folder, "Source/Manga/Chapter.cbz");
        assert!(!folder.join("Source").exists() && folder.exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
