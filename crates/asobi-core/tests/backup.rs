//! Mihon's backups. `backup/mihon.tachibk` was written by Mihon's own code and is invented (tools/mihon-backup/run.sh).

use asobi_core::backup::*;
use std::io::{Read, Write as _};

const MIHON: &[u8] = include_bytes!("backup/mihon.tachibk");

fn all(bytes: &[u8]) -> Result<(Vec<Manga>, Others), String> {
    let mut reader = Reader::new(bytes).map_err(|e| e.code)?;
    let mut found = Vec::new();
    while let Some(manga) = reader.next_manga().map_err(|e| e.code)? {
        found.push(manga);
    }
    Ok((found, reader.others().map_err(|e| e.code)?))
}

fn written(manga: &[Manga], others: &Others) -> Vec<u8> {
    let mut writer = Writer::new(Vec::new());
    manga.iter().for_each(|m| writer.manga(m).unwrap());
    writer.finish(others).unwrap()
}

fn unzipped(bytes: &[u8]) -> Vec<u8> {
    let mut plain = Vec::new();
    flate2::read::GzDecoder::new(bytes).read_to_end(&mut plain).unwrap();
    plain
}

fn zipped(bytes: &[u8]) -> Vec<u8> {
    let mut to = flate2::write::GzEncoder::new(Vec::new(), Default::default());
    to.write_all(bytes).unwrap();
    to.finish().unwrap()
}

#[test]
fn reads_what_mihon_wrote() {
    let (manga, others) = all(MIHON).unwrap();
    assert_eq!(summary(MIHON).unwrap(), (4, others.clone()));

    let m = &manga[0];
    assert_eq!((m.source, m.url.as_str(), m.title.as_str()), (-6_000_000_000_000_000_001, "/manga/one?x=1#ü", "Invented: 遊び読み"));
    assert_eq!((m.artist.as_str(), m.author.as_str(), m.status), ("An Artist", "An Author", 1));
    assert_eq!(m.genres, ["Action", "Slice of Life"]);
    assert_eq!((m.favorite_at, m.reader_flags, m.chapter_flags), (Some(1_700_000_000_123), 0x2a, 0x0010_0102));
    assert_eq!((m.initialized, m.fetch_once, m.memo.as_deref()), (true, false, Some(r#"{"key":"value"}"#)));
    assert_eq!(m.categories, [0, 2]);
    assert!(m.rest.windows(6).any(|w| w == b"A note"), "notes are kept");
    assert_eq!(m.links.iter().map(|l| (l.service, l.id, l.read, l.score, l.status, l.private)).collect::<Vec<_>>(),
        [(1, 5, 0.0, 8.0, 6, true), (2, 77, 10.1, 85.0, 1, false)]);
    assert!(m.rest.windows(9).any(|w| w == b"Elsewhere"), "a link at a service that we don't know is kept");

    let c = &m.chapters[0];
    assert_eq!((c.url.as_str(), c.scanlators.as_str(), c.read, c.bookmark), ("/c/10.1", "Group A, Group B", true, false));
    assert_eq!((c.fetched_at, c.uploaded_at, c.order), (1_700_000_001_000, 1_690_000_000_000, 0));
    assert_eq!(c.memo.as_deref(), Some(r#"{"id":"abc","n":[1,2]}"#));
    assert_eq!(m.chapters.iter().map(|c| c.number).collect::<Vec<_>>(), [10.1, 10.0, -1.0, 0.0]);
    assert_eq!((m.chapters[1].bookmark, m.chapters[1].last_page, &m.chapters[1].memo), (true, 7, &None));
    assert_eq!(m.history[0], History { url: "/c/10.1".into(), read_at: 1_700_000_100_000, duration: 61_000 });

    assert_eq!((manga[1].favorite_at, manga[1].fetch_once), (None, true));
    assert_eq!((manga[2].favorite_at, manga[2].reader_flags), (Some(1_600_000_000_000), 3), "an old backup");
    assert_eq!(manga[3].favorite_at, Some(0), "in the library, nobody knows since when");

    assert_eq!(others.categories[1], Category { name: "Later".into(), order: 2, id: 9, flags: 68 });
    assert_eq!(others.sources[0].name, "Invented Source");
    assert_eq!(others.stores.iter().map(|s| s.legacy).collect::<Vec<_>>(), [false, true]);
    assert_eq!(others.stores[1].badge_label, "Old Store");
    assert_eq!(others.source_settings[0].key, "source_2");
    let expected = [
        ("int", Setting::Int(-3)),
        ("long", Setting::Long(5_000_000_000)),
        ("float", Setting::Float(1.5)),
        ("text", Setting::Text(String::new())),
        ("switch", Setting::Switch(false)),
        ("texts", Setting::Texts(vec!["en".into(), "de".into()])),
        ("none", Setting::Texts(Vec::new())),
    ];
    assert_eq!(others.source_settings[0].values, expected.map(|(k, v)| (k.to_string(), v)));
    assert!(!others.app_settings.is_empty() && others.rest.is_empty());
}

#[test]
fn what_is_written_reads_the_same() {
    let (manga, others) = all(MIHON).unwrap();
    assert_eq!(all(&written(&manga, &others)).unwrap(), (manga, others));
}

/// Fields as in Mihon's unreleased code, and some that nobody has, of each kind.
#[test]
fn unknown_fields_come_back() {
    let chapter_extra = b"\x7a\x0410.1\x82\x01\x01G\xb1\x01\0\0\0\0\0\0\xf0\x3f"; // 15 a text, 16 a text, 22 a double
    let manga_extra = b"\x82\x08\x0a2027-01-31\xb0\x07\x05\xbd\x3e\x01\x02\x03\x04"; // 128 a date, 118 a number, 999 four bytes
    let mut chapter = b"\x0a\x01c\x12\x01n".to_vec();
    chapter.extend(chapter_extra);
    let mut manga = b"\x08\x07\x12\x01u\x82\x01".to_vec();
    manga.push(chapter.len() as u8);
    manga.extend(chapter);
    manga.extend(manga_extra);
    let mut file = b"\x18\x96\x01\x21\x2a\0\0\0\0\0\0\0".to_vec(); // 3 a number, 4 eight bytes, before the manga
    file.extend([0x0a, manga.len() as u8]);
    file.extend(manga);
    file.extend(b"\x2d\x2a\0\0\0"); // 5, four bytes, after it

    let (manga, others) = all(&file).unwrap();
    assert_eq!(manga[0].chapters[0].rest, chapter_extra);
    assert_eq!(manga[0].rest, manga_extra);
    assert_eq!(others.rest, b"\x18\x96\x01\x21\x2a\0\0\0\0\0\0\0\x2d\x2a\0\0\0");
    assert_eq!(all(&written(&manga, &others)).unwrap(), (manga, others));
}

/// The database takes no "not a number".
#[test]
fn a_broken_chapter_number() {
    let (manga, _) = all(b"\x0a\x0c\x08\x07\x82\x01\x07\x0a\x00\x4d\0\0\xc0\x7f").unwrap();
    assert_eq!(manga[0].chapters[0].number, -1.0);
}

#[test]
fn categories_may_be_packed() {
    let (manga, _) = all(b"\x0a\x0a\x08\x07\x12\x00\x8a\x01\x03\x00\x02\x05").unwrap();
    assert_eq!(manga[0].categories, [0, 2, 5]);
}

#[test]
fn unzipped_ones_are_read_and_others_refused() {
    assert_eq!(all(&unzipped(MIHON)), all(MIHON));
    let code = |bytes: &[u8]| all(bytes).unwrap_err();
    assert_eq!(code(b""), "not_a_backup");
    assert_eq!(code(b"PK\x03\x04 a zip file, not a backup"), "not_a_backup");
    assert_eq!(code(br#"{"version":2,"mangas":[]}"#), "old_backup");
    assert_eq!(code(b"\x0a\x02\x12\x00"), "not_a_backup", "a manga without a source");
    // A manga that says it has 8 exabytes, and one that says 4 GB.
    assert_eq!(code(b"\x0a\xff\xff\xff\xff\xff\xff\xff\xff\x7f\x08"), "not_a_backup");
    assert_eq!(code(b"\x0a\xff\xff\xff\xff\x0f\x08"), "not_a_backup");
}

/// A cut file must not look like a small library. Zipped, every cut is noticed; plain, every one inside a field.
#[test]
fn cut_and_damaged_files() {
    for end in 0..MIHON.len() {
        assert!(summary(&MIHON[..end]).is_err(), "cut at {end}");
    }
    let plain = unzipped(MIHON);
    let (mut ok, mut refused) = (0, 0);
    for at in 0..plain.len() {
        for change in [0x01, 0x80, 0xff] {
            let mut damaged = plain.clone();
            damaged[at] ^= change;
            match all(&zipped(&damaged)) {
                // Only a changed word or number. What is read can be written and read again.
                Ok((manga, others)) => {
                    let again = all(&written(&manga, &others)).unwrap();
                    assert_eq!(format!("{again:?}"), format!("{:?}", (manga, others)), "byte {at}");
                    ok += 1;
                }
                Err(code) => {
                    assert_eq!(code, "not_a_backup");
                    refused += 1;
                }
            }
        }
    }
    println!("{ok} damaged files read, {refused} refused");
}

/// Memory for one manga, whatever the size of the library.
#[test]
fn a_large_library() {
    let chapter = |i: usize| Chapter {
        url: format!("/title/some-long-name-of-a-manga/chapter/{i}/0123456789abcdef"),
        name: format!("Chapter {i}: a name"),
        scanlators: "Some Group".into(),
        number: i as f64,
        fetched_at: 1_700_000_000_000 + i as i64,
        uploaded_at: 1_600_000_000_000 + i as i64 * 1000,
        ..Chapter::default()
    };
    let one = Manga { source: 1, favorite_at: Some(1), chapters: (0..250).map(chapter).collect(), ..Manga::default() };
    let started = std::time::Instant::now();
    let mut writer = Writer::new(Vec::new());
    for i in 0..2000 {
        writer.manga(&Manga { url: format!("/{i}"), ..one.clone() }).unwrap();
    }
    let file = writer.finish(&Others::default()).unwrap();
    println!("2,000 manga with 500,000 chapters: {} MB, written in {:?}", file.len() >> 20, started.elapsed());
    let started = std::time::Instant::now();
    assert_eq!(summary(file.as_slice()).unwrap().0, 2000);
    println!("read in {:?}", started.elapsed());
}
