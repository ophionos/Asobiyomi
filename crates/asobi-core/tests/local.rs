//! Manga from the card, in a folder made here.

use asobi_core::local;
use std::io::Write;
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let path = std::env::temp_dir().join(format!("asobi-local-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(path.join("local")).unwrap();
        Folder(path)
    }
    fn base(&self) -> PathBuf {
        self.0.join("local")
    }
    fn file(&self, name: &str, bytes: &[u8]) {
        let path = self.base().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
    fn zip(&self, name: &str, files: &[(&str, &[u8])]) {
        self.file(name, &zipped(files, CompressionMethod::Deflated));
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn zipped(files: &[(&str, &[u8])], how: CompressionMethod) -> Vec<u8> {
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, bytes) in files {
        zip.start_file(*name, SimpleFileOptions::default().compression_method(how)).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn pages(base: &Path, chapter: &str) -> Result<Vec<String>, asobi_core::Fail> {
    local::Opened::new(base, chapter, None).map(|o| o.names().to_vec())
}

fn page(base: &Path, chapter: &str, name: &str) -> Result<Vec<u8>, asobi_core::Fail> {
    let mut opened = local::Opened::new(base, chapter, None)?;
    let index = opened.names().iter().position(|n| n == name).unwrap_or(usize::MAX);
    opened.page(index)
}

fn code<T: std::fmt::Debug>(result: Result<T, asobi_core::Fail>) -> String {
    result.unwrap_err().code
}

fn why(found: &local::Chapters) -> Vec<(&str, &str)> {
    found.unreadable.iter().map(|(name, why)| (name.as_str(), why.as_str())).collect()
}

/// The files of an EPUB: each document with its text, and pictures, whose content is their name. They are listed in another order than read.
fn book(documents: &[(&str, &str)], pictures: &[&str]) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<(String, Vec<u8>)> = vec![
        ("mimetype".into(), b"application/epub+zip".to_vec()),
        ("META-INF/container.xml".into(), b"<container><rootfiles><rootfile full-path='O%20E/book.opf' media-type='x'/></rootfiles></container>".to_vec()),
    ];
    let (mut items, mut order) = (String::new(), String::new());
    for (i, name) in pictures.iter().enumerate() {
        items += &format!("<opf:item id=\"p{i}\" href=\"{}\" media-type=\"image/jpeg\"/>", name.replace(' ', "%20"));
        files.push((format!("O E/{name}"), name.as_bytes().to_vec()));
    }
    for (i, (name, text)) in documents.iter().enumerate() {
        items.insert_str(0, &format!("<opf:item href='{name}' id='d{i}' media-type='application/xhtml+xml'/>"));
        order += &format!("<opf:itemref idref='d{i}'/>");
        files.push((format!("O E/{name}"), format!("<html><body>{text}</body></html>").into_bytes()));
    }
    let list = format!(
        "<?xml version='1.0'?><opf:package><opf:metadata><dc:title>A Title</dc:title><dc:creator>One</dc:creator><dc:creator>Two</dc:creator>\
         <dc:description>&lt;p&gt;It &lt;b&gt;begins&lt;/b&gt;.&lt;/p&gt;</dc:description></opf:metadata>\
         <opf:manifest><opf:item id='gone' href='gone.html'/>{items}</opf:manifest><opf:spine><opf:itemref idref='gone'/>{order}</opf:spine></opf:package>"
    );
    files.push(("O E/book.opf".into(), list.into_bytes()));
    files
}

fn packed(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let files: Vec<(&str, &[u8])> = files.iter().map(|(name, bytes)| (name.as_str(), bytes.as_slice())).collect();
    zipped(&files, CompressionMethod::Deflated)
}

#[test]
fn books_of_pictures() {
    let f = Folder::new("books");
    let base = f.base();
    let documents = [
        ("t/cover.xhtml", "<svg><image xlink:href='../i/z.jpg'/></svg>"),
        // The same one again is a closer look at a part of it.
        ("t/2.xhtml", "<img alt='>' src=\"../i/b%202.jpg\"/><img src='../i/b%202.jpg'/><img src='../i/a.jpg'/>"),
        ("t/3.xhtml", "<!-- <img src='../i/a.jpg'/> --><p>Nothing</p><img src='../i/gone.jpg'/>"),
        ("t/4.xhtml", "<img src='../i/c.jpg'/>"),
    ];
    let pictures = ["i/a.jpg", "i/b 2.jpg", "i/c.jpg", "i/z.jpg"];
    let whole = book(&documents, &pictures);
    f.file("M/Volume 1.epub", &packed(&whole));
    // What it is called doesn't matter, and nor does one without documents that we understand.
    f.file("M/Volume 2.zip", &packed(&book(&[("t/1.xhtml", "<div style='background: url(i/a.jpg)'/>")], &pictures)));
    let found = local::chapters(&base, "M", "M").unwrap();
    assert_eq!(found.chapters.iter().map(|c| (c.name.as_str(), c.number)).collect::<Vec<_>>(), [("Volume 2", 2.0), ("Volume 1", 1.0)]);
    assert_eq!(pages(&base, "M/Volume 1.epub").unwrap(), ["O E/i/z.jpg", "O E/i/b 2.jpg", "O E/i/a.jpg", "O E/i/c.jpg"]);
    assert_eq!(page(&base, "M/Volume 1.epub", "O E/i/b 2.jpg").unwrap(), b"i/b 2.jpg");
    assert_eq!(pages(&base, "M/Volume 2.zip").unwrap(), pictures.map(|p| format!("O E/{p}")));
    assert_eq!(local::cover(&base, "M").unwrap(), b"i/z.jpg");
    let info = local::details(&base, "M").unwrap();
    assert_eq!((info.title.as_str(), info.author.as_str(), info.description.as_str()), ("M", "One, Two", "It begins."));
    let mut with_about = whole.clone();
    with_about.push(("ComicInfo.xml".into(), b"<ComicInfo><Series>S</Series><Number>7</Number></ComicInfo>".to_vec()));
    f.file("M/Volume 1.epub", &packed(&with_about));
    assert_eq!(local::details(&base, "M").unwrap().title, "S");
    assert_eq!(local::chapters(&base, "M", "M").unwrap().chapters[1].number, 7.0);

    // Damaged anywhere: an error or another list, never the end of the app.
    for (i, (name, bytes)) in whole.iter().enumerate().filter(|(_, file)| file.0.ends_with("ml") || file.0.ends_with("opf")) {
        for at in (0..bytes.len()).step_by(7) {
            let mut damaged = whole.clone();
            damaged[i].1.truncate(at);
            f.file("D/1.epub", &packed(&damaged));
            let _ = (local::chapters(&base, "D", ""), pages(&base, "D/1.epub"), name);
        }
    }
}

#[test]
fn novels_and_locked_files() {
    let f = Folder::new("novels");
    let base = f.base();
    let text = "Once upon a time. ".repeat(1000);
    let long: Vec<String> = (0..9).map(|i| format!("t/{i}.xhtml")).collect();
    let chapters: Vec<(&str, &str)> = long.iter().map(|name| (name.as_str(), text.as_str())).collect();
    f.file("M/no pictures.epub", &packed(&book(&[("t/1.xhtml", "short")], &[])));
    let mut novel = vec![("t/cover.xhtml", "<img src='../i/1.jpg'/>")];
    novel.extend(&chapters);
    f.file("M/novel.epub", &packed(&book(&novel, &["i/1.jpg", "i/2.jpg"])));
    // The document in the middle has a picture, so the list of chapters doesn't notice.
    novel.insert(5, ("t/picture.xhtml", "<img src='../i/2.jpg'/>"));
    f.file("M/missed.epub", &packed(&book(&novel, &["i/1.jpg", "i/2.jpg"])));

    let lock = |file: &str| format!("<encryption><enc:CipherReference URI='{file}'/></encryption>").into_bytes();
    let mut shop = book(&[("t/1.xhtml", "<img src='../i/1.jpg'/>")], &["i/1.jpg"]);
    shop.push(("META-INF/encryption.xml".into(), lock("O%20E/font.ttf")));
    f.file("M/font.epub", &packed(&shop));
    shop.last_mut().unwrap().1 = lock("O%20E/i/1.jpg");
    f.file("M/shop.epub", &packed(&shop));
    // The mark that a zip's file needs a password, in both places that have it.
    let mut secret = zipped(&[("1.jpg", b"page")], CompressionMethod::Stored);
    let second = secret.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    secret[6] |= 1;
    secret[second + 8] |= 1;
    f.file("M/secret.cbz", &secret);

    let found = local::chapters(&base, "M", "M").unwrap();
    assert_eq!(found.chapters.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["missed", "font"]);
    assert_eq!(why(&found), [("shop.epub", "locked_file"), ("secret.cbz", "locked_file"), ("novel.epub", "novel_file"), ("no pictures.epub", "novel_file")]);
    for (file, error) in [("novel.epub", "novel_file"), ("missed.epub", "novel_file"), ("shop.epub", "locked_file"), ("secret.cbz", "locked_file")] {
        assert_eq!(code(pages(&base, &format!("M/{file}"))), error, "{file}");
    }
    assert_eq!(pages(&base, "M/font.epub").unwrap(), ["O E/i/1.jpg"]);
}

/// From the tests of asobi-archive.
fn packed_file(name: &str) -> Vec<u8> {
    std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../asobi-archive/tests/files").join(name)).unwrap()
}

#[test]
fn rar_7z_and_tar() {
    let f = Folder::new("packed");
    let base = f.base();
    let kept = f.0.join("kept");
    for (i, name) in ["loose.rar", "solid.rar", "stored.rar", "plain.7z", "ppmd.7z", "pax.tar", "gnu.tar"].iter().enumerate() {
        // What it is called doesn't matter.
        let chapter = format!("M/Chapter {}.{}", i + 1, if i % 2 == 0 { "cbr" } else { "cb7" });
        f.file(&chapter, &packed_file(name));
        let mut opened = local::Opened::new(&base, &chapter, Some(kept.clone())).unwrap();
        assert_eq!(opened.names(), ["page 1.png", "page 2.png", "page 10.png", "第3話.png"], "{name}");
        let solid = ["solid.rar", "plain.7z", "ppmd.7z"].contains(name);
        // Forwards, back, and far ahead.
        for page in [2, 0, 1, 3, 2, 0, 3] {
            let expected = [b"\x89PNG ", opened.names()[page].clone().as_bytes()].concat();
            assert!(opened.page(page).unwrap().starts_with(&expected), "{name} {page}");
            assert_eq!(kept.exists(), solid, "{name}");
        }
        assert_eq!(opened.page(9).unwrap_err().code, "not_found");
        drop(opened);
        assert!(!kept.exists(), "{name}: nothing stays");
        assert!(page(&base, &chapter, "page 10.png").unwrap().starts_with(b"\x89PNG page 10.png"), "{name}");
    }
    let found = local::chapters(&base, "M", "M").unwrap();
    assert_eq!((found.chapters.len(), found.chapters[6].number, found.unreadable.len()), (7, 1.0, 0));
    assert!(local::cover(&base, "M").unwrap().starts_with(b"\x89PNG page 1.png"));
}

#[test]
fn packed_files_that_cannot_be_read() {
    let f = Folder::new("packed-wrong");
    let base = f.base();
    for name in ["password.rar", "names-too.rar", "password.7z", "names-too.7z", "old-password.rar"] {
        f.file(&format!("M/{name}"), &packed_file(name));
        assert_eq!(code(pages(&base, &format!("M/{name}"))), "locked_file", "{name}");
    }
    f.file("M/1.cbr", &packed_file("solid.rar")[..40]);
    let found = local::chapters(&base, "M", "M").unwrap();
    assert_eq!((found.chapters.len(), found.unreadable.iter().filter(|u| u.1 == "locked_file").count()), (0, 5));
    assert!(why(&found).contains(&("1.cbr", "unreadable_file")));
    // 80 MB of zeros: more than a page may have.
    for name in ["zeros.rar", "zeros.7z"] {
        f.file(&format!("Z/{name}"), &packed_file(name));
        assert_eq!(code(page(&base, &format!("Z/{name}"), "zeros.png")), "unreadable_file", "{name}");
    }
    let whole = packed_file("solid.rar");
    for at in (0..whole.len()).step_by(61) {
        let mut damaged = whole.clone();
        damaged[at] ^= 0xff;
        f.file("D/1.cbr", &damaged);
        for page_name in pages(&base, "D/1.cbr").unwrap_or_default() {
            let _ = page(&base, "D/1.cbr", &page_name);
        }
    }
}

#[test]
fn a_manga_of_folders_and_zips() {
    let f = Folder::new("kinds");
    let base = f.base();
    f.file("Beta/Chapter 2/10.png", b"ten");
    f.file("Beta/Chapter 2/9.PNG", b"nine");
    f.file("Beta/Chapter 2/notes.txt", b"no page");
    f.file("Beta/Chapter 2/.hidden.png", b"no page");
    f.file("Beta/Chapter 2/more/1.png", b"no page");
    f.zip("Beta/Chapter 10.cbz", &[("p/2.jpg", b"b"), ("p/10.jpg", b"c"), ("p/1.jpg", b"a"), ("__MACOSX/p/._1.jpg", b"x"), ("p/x.txt", b"x")]);
    f.zip("Beta/chapter 1.cbr", &[("1.jpg", b"really a zip")]);
    f.file("Beta/Chapter 3.cbr", b"Rar!\x1a\x07\x01\x00");
    f.file("Beta/Chapter 4.cbz", b"PK\x03\x04 cut off");
    f.file("Beta/Book.epub", b"no zip");
    f.file("Beta/readme.txt", b"");
    f.file("alpha 10/1/1.jpg", b"");
    f.file("Alpha 9/1/1.jpg", b"");
    f.file(".trash/1/1.jpg", b"");
    f.file("loose.cbz", b"");

    assert_eq!(local::manga(&base).unwrap(), ["Alpha 9", "alpha 10", "Beta"]);
    let found = local::chapters(&base, "Beta", "Beta").unwrap();
    let list: Vec<_> = found.chapters.iter().map(|c| (c.url.as_str(), c.name.as_str(), c.number)).collect();
    assert_eq!(list, [
        ("Beta/Chapter 10.cbz", "Chapter 10", 10.0), ("Beta/Chapter 2", "Chapter 2", 2.0), ("Beta/chapter 1.cbr", "chapter 1", 1.0),
    ]);
    assert!(found.chapters.iter().all(|c| c.date_upload > 1_700_000_000_000));
    assert_eq!(why(&found), [("Chapter 4.cbz", "unreadable_file"), ("Chapter 3.cbr", "unreadable_file"), ("Book.epub", "unreadable_file")]);

    assert_eq!(pages(&base, "Beta/Chapter 2").unwrap(), ["9.PNG", "10.png"]);
    assert_eq!(page(&base, "Beta/Chapter 2", "10.png").unwrap(), b"ten");
    assert_eq!(pages(&base, "Beta/Chapter 10.cbz").unwrap(), ["p/1.jpg", "p/2.jpg", "p/10.jpg"]);
    assert_eq!(page(&base, "Beta/Chapter 10.cbz", "p/10.jpg").unwrap(), b"c");
    assert_eq!(code(pages(&base, "Beta/Chapter 3.cbr")), "unreadable_file");
    assert_eq!(code(pages(&base, "Beta/Book.epub")), "unreadable_file");
    assert_eq!(code(pages(&base, "Beta/Chapter 99")), "not_found");
    assert_eq!(code(page(&base, "Beta/Chapter 10.cbz", "p/11.jpg")), "not_found");
    assert_eq!(local::cover(&base, "Beta").unwrap(), b"really a zip", "the first page of the first chapter");
}

#[test]
fn details_and_covers() {
    let f = Folder::new("details");
    let base = f.base();
    let about = "<ComicInfo><Series>From a chapter</Series><Title>The start</Title><Number>7.5</Number><Writer>W</Writer>\
                 <Translator>Group</Translator><Year>2024</Year><Month>2</Month><Day>29</Day></ComicInfo>";
    f.zip("One/b.cbz", &[("1.jpg", b"page"), ("ComicInfo.xml", about.as_bytes())]);
    f.zip("One/a.cbz", &[("1.jpg", b"page")]);
    let info = local::details(&base, "One").unwrap();
    assert_eq!((info.url.as_str(), info.title.as_str(), info.author.as_str()), ("One", "From a chapter", "W"));
    let chapters = local::chapters(&base, "One", "From a chapter").unwrap().chapters;
    // The order is that of the files, not of the titles.
    assert_eq!(chapters.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["The start", "a"]);
    assert_eq!((chapters[0].number, chapters[0].scanlators.as_str(), chapters[0].date_upload), (7.5, "Group", 1_709_164_800_000));

    f.file("One/details.json", br#"{"title":"Old","genre":["A","B"],"status":"2"}"#);
    let info = local::details(&base, "One").unwrap();
    assert_eq!((info.title.as_str(), info.genre.as_str(), info.status), ("Old", "A, B", 2));
    f.file("One/ComicInfo.xml", b"<ComicInfo><Series>Best</Series></ComicInfo>");
    f.file("One/Cover.webp", b"cover");
    assert_eq!(local::details(&base, "One").unwrap().title, "Best");
    assert_eq!(local::cover(&base, "One").unwrap(), b"cover");
    // Nothing was written into the reader's folder.
    assert_eq!(std::fs::read_dir(base.join("One")).unwrap().count(), 5);

    f.file("Nothing/readme.txt", b"");
    assert_eq!(local::details(&base, "Nothing").unwrap().title, "Nothing");
    assert_eq!(code(local::cover(&base, "Nothing")), "not_found");
    assert_eq!(code(local::details(&base, "Gone")), "not_found");
    assert_eq!(local::manga(&base.join("no folder")).unwrap(), [""; 0]);
}

/// A backup from someone else can hold any address.
#[test]
fn no_way_out_of_the_folder() {
    let f = Folder::new("outside");
    let base = f.base();
    std::fs::create_dir_all(f.0.join("secret/chapter")).unwrap();
    std::fs::write(f.0.join("secret/chapter/1.png"), b"secret").unwrap();
    f.file("M/c/1.png", b"fine");
    let outside = f.0.join("secret").to_string_lossy().into_owned();
    for address in ["..", ".", "", "../secret", "/", "M/..", "M\\..", "sdmc:", &outside] {
        assert_eq!(code(local::details(&base, address)), "not_found", "{address}");
        assert_eq!(code(local::cover(&base, address)), "not_found", "{address}");
        assert_eq!(code(local::chapters(&base, address, "")), "not_found", "{address}");
    }
    for address in ["../secret", "M/../../secret/chapter", "../secret/chapter", "M/..", "M/", "/c", "M", "M/c/1.png"] {
        assert_eq!(code(pages(&base, address)), "not_found", "{address}");
    }
    for name in ["../1.png", "../../../secret/chapter/1.png", &format!("{outside}/chapter/1.png"), ""] {
        assert_eq!(code(page(&base, "M/c", name)), "not_found", "{name}");
    }
    assert_eq!(page(&base, "M/c", "1.png").unwrap(), b"fine");
}

#[test]
fn damaged_and_dishonest_zips() {
    let f = Folder::new("damaged");
    let base = f.base();
    // 100 MB of zeros in 100 KB: more than a page may have.
    let zeros = vec![0; 100 << 20];
    f.zip("M/bomb.cbz", &[("1.png", &zeros)]);
    drop(zeros);
    assert_eq!(code(page(&base, "M/bomb.cbz", "1.png")), "unreadable_file");

    let whole = zipped(&[("1.png", &[7; 300]), ("ComicInfo.xml", b"<ComicInfo><Title>T</Title></ComicInfo>")], CompressionMethod::Stored);
    let mut wrong = 0;
    for at in 0..whole.len() {
        let mut damaged = whole.clone();
        damaged[at] ^= 0xff;
        f.file("M/x.cbz", &damaged);
        f.file("M/y.cbz", &whole[..at]);
        let _ = local::chapters(&base, "M", "");
        for name in pages(&base, "M/x.cbz").unwrap_or_default() {
            wrong += usize::from(page(&base, "M/x.cbz", &name).is_ok_and(|p| p != [7; 300]));
        }
        assert!(pages(&base, "M/y.cbz").is_err(), "cut at {at}");
    }
    assert_eq!(wrong, 0, "a changed page is noticed by its checksum");
}

/// By hand: `LOCAL=folder cargo test --release -p asobi-core --test local -- --ignored --nocapture`
#[test]
#[ignore]
fn a_folder_of_your_own() {
    let base = PathBuf::from(std::env::var("LOCAL").unwrap());
    let base = Path::new(&base);
    let (mut chapters, mut unreadable, mut page_count) = (0, 0, 0);
    let started = std::time::Instant::now();
    for manga in local::manga(base).unwrap() {
        let found = local::chapters(base, &manga, &manga).unwrap();
        chapters += found.chapters.len();
        unreadable += found.unreadable.len();
        page_count += found.chapters.iter().map(|c| pages(base, &c.url).unwrap().len()).sum::<usize>();
    }
    println!("{chapters} chapters, {page_count} pages, {unreadable} unreadable, in {:?}", started.elapsed());
}
