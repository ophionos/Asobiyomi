//! Small archives made for this: a few pages and a text, packed in different ways (files/README.md).

use asobi_archive::{kind, names, Archive, Fault, Kind};
use std::fs::File;
use std::io::{Seek, Write};
use std::path::PathBuf;

const MOST: u64 = 64 << 20;

fn file(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/files").join(name)
}

/// Every file in it.
fn all(mut archive: Archive) -> Result<Vec<(String, Vec<u8>)>, Fault> {
    let mut found = Vec::new();
    while let Some(entry) = archive.next()? {
        let (name, mut bytes) = (entry.name.clone(), Vec::new());
        archive.unpack(MOST, &|| true, |piece| bytes.extend(piece))?;
        found.push((name, bytes));
    }
    Ok(found)
}

fn kind_of(name: &str) -> Option<Kind> {
    kind(&mut File::open(file(name)).unwrap()).unwrap()
}

#[test]
fn every_way_to_pack() {
    for (name, expected) in [
        ("loose.rar", Kind::Loose), ("stored.rar", Kind::Loose), ("solid.rar", Kind::SolidRar), ("plain.7z", Kind::Solid), ("ppmd.7z", Kind::Solid),
        ("pax.tar", Kind::Loose), ("gnu.tar", Kind::Loose),
    ] {
        assert_eq!(kind_of(name), Some(expected), "{name}");
        let mut found = all(Archive::open(&file(name)).unwrap()).unwrap();
        found.sort();
        let names: Vec<_> = found.iter().map(|f| f.0.as_str()).collect();
        assert_eq!(names, ["notes.txt", "page 1.png", "page 10.png", "page 2.png", "第3話.png"], "{name}");
        for (page, bytes) in &found[1..] {
            assert!(bytes[1..].starts_with(format!("PNG {page} ").as_bytes()), "{name} {page}");
            assert_eq!(bytes.len(), 3000 + 6 + page.len(), "{name} {page}");
        }
    }
}

#[test]
fn rars_from_before_2013() {
    assert_eq!(kind_of("old.rar"), Some(Kind::Loose));
    let found = all(Archive::open(&file("old.rar")).unwrap()).unwrap();
    assert!(found.iter().map(|f| f.1.len()).sum::<usize>() > 20_000, "{:?}", found.iter().map(|f| (&f.0, f.1.len())).collect::<Vec<_>>());
    let names: Vec<_> = all(Archive::open(&file("old-names.rar")).unwrap()).unwrap().into_iter().map(|f| f.0).collect();
    assert!(names.iter().any(|n| n.contains('表')), "{names:?}");
}

/// What `names` finds without libarchive is the same, for RARs that aren't solid too.
#[test]
fn names_of_a_rar() {
    for name in ["loose.rar", "solid.rar", "stored.rar", "old.rar"] {
        let found = names(File::open(file(name)).unwrap(), 100).unwrap();
        let expected: Vec<_> = all(Archive::open(&file(name)).unwrap()).unwrap().into_iter().map(|f| f.0).collect();
        assert_eq!(found, expected, "{name}");
    }
    let old = names(File::open(file("old-names.rar")).unwrap(), 100).unwrap();
    assert_eq!(old.len(), all(Archive::open(&file("old-names.rar")).unwrap()).unwrap().len());
    assert!(names(File::open(file("solid.rar")).unwrap(), 3).is_err());
}

#[test]
fn what_needs_a_password_says_so() {
    for name in ["password.rar", "names-too.rar", "password.7z", "names-too.7z", "old-password.rar"] {
        assert!(kind_of(name).is_some());
        assert_eq!(all(Archive::open(&file(name)).unwrap()), Err(Fault::Locked), "{name}");
    }
}

#[test]
fn passed_over_and_stopped() {
    for name in ["loose.rar", "solid.rar", "plain.7z", "gnu.tar"] {
        let mut archive = Archive::open(&file(name)).unwrap();
        let mut last: Vec<u8> = Vec::new();
        while let Some(entry) = archive.next().unwrap() {
            if entry.name == "page 2.png" {
                archive.unpack(MOST, &|| true, |piece| last.extend(piece)).unwrap();
            }
        }
        assert_eq!(last.len(), 3016, "{name}");
        let mut archive = Archive::open(&file(name)).unwrap();
        archive.next().unwrap();
        assert_eq!(archive.unpack(MOST, &|| false, |_| ()), Err(Fault::Stopped), "{name}");
    }
}

/// 80 MB of zeros, packed into a few KB.
#[test]
fn far_too_large() {
    for name in ["zeros.rar", "zeros.7z"] {
        let mut archive = Archive::open(&file(name)).unwrap();
        assert_eq!(archive.next().unwrap().unwrap().size, Some(80 << 20));
        let mut most = 0;
        assert_eq!(archive.unpack(1 << 20, &|| true, |piece| most += piece.len()), Err(Fault::TooLarge), "{name}");
        assert!(most <= 1 << 20);
    }
}

/// Changed or cut off anywhere: an error or the same bytes, and never the end of the app.
#[test]
fn damaged() {
    let mut odd = Vec::new();
    for name in ["loose.rar", "solid.rar", "stored.rar", "plain.7z", "ppmd.7z", "gnu.tar", "old.rar"] {
        let whole = std::fs::read(file(name)).unwrap();
        let good = all(Archive::open(&file(name)).unwrap()).unwrap();
        for at in (0..whole.len()).step_by(whole.len() / 400) {
            let mut changed = whole.clone();
            changed[at] ^= 0xff;
            for (bytes, cut) in [(changed.as_slice(), false), (&whole[..at], true)] {
                let mut copy = tempfile();
                copy.write_all(bytes).unwrap();
                let _ = (kind(&mut copy), names(copy.try_clone().unwrap(), 100));
                copy.rewind().unwrap();
                if let Ok(found) = all(Archive::new(copy)) {
                    if found.iter().any(|(n, b)| good.iter().any(|g| g.0 == *n && g.1 != *b)) {
                        odd.push((name, at, cut));
                    }
                }
            }
        }
    }
    // tar has no checksum for what is in a file, and libarchive 3.8.9 doesn't look at that of a RAR's file that isn't compressed.
    odd.retain(|o| !["gnu.tar", "stored.rar"].contains(&o.0));
    assert!(odd.is_empty(), "changed without a word: {:?}", &odd[..odd.len().min(9)]);
}

fn tempfile() -> File {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let path = std::env::temp_dir().join(format!("asobi-archive-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let file = File::options().create(true).truncate(true).read(true).write(true).open(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    file
}

#[test]
fn not_an_archive() {
    let mut text = tempfile();
    text.write_all(b"PK\x03\x04 or anything else").unwrap();
    assert_eq!(kind(&mut text).unwrap(), None);
    assert_eq!(all(Archive::new(text)), Err(Fault::Broken));
    assert_eq!(kind(&mut tempfile()).unwrap(), None);
    assert_eq!(all(Archive::new(tempfile())).unwrap_or_default(), []);
}
