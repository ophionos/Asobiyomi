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
    local::Opened::new(base, chapter).map(|o| o.names().to_vec())
}

fn page(base: &Path, chapter: &str, name: &str) -> Result<Vec<u8>, asobi_core::Fail> {
    let mut opened = local::Opened::new(base, chapter)?;
    let index = opened.names().iter().position(|n| n == name).unwrap_or(usize::MAX);
    opened.page(index)
}

fn code<T: std::fmt::Debug>(result: Result<T, asobi_core::Fail>) -> String {
    result.unwrap_err().code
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
    f.zip("Beta/Book.epub", &[("1.jpg", b"x")]);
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
    assert_eq!(found.unreadable, ["Chapter 4.cbz", "Chapter 3.cbr", "Book.epub"]);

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
