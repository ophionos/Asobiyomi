//! The limit holds for all archives, so this is a program of its own.

use asobi_archive::{limit_memory, Archive, Fault};

#[test]
fn a_dictionary_that_is_too_large() {
    let unpack = |name: &str| {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/files").join(name);
        let mut archive = Archive::open(&path).unwrap();
        archive.next()?;
        archive.unpack(u64::MAX, &|| true, |_| ())
    };
    for name in ["zeros.rar", "zeros.7z"] {
        limit_memory(8 << 20);
        assert_eq!(unpack(name), Err(Fault::Memory), "{name}");
        limit_memory(128 << 20);
        assert_eq!(unpack(name), Ok(80 << 20), "{name}");
    }
}
