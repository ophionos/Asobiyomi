//! Cleaning up in the middle of a request, at every chance there is, must not take anything that is still needed. Its own file, because
//! it changes the memory guard of the process.
mod common;

use asobi_engine::{run_flow, set_host, set_memory_guard};
use common::{fixture, TestSites};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

#[test]
fn nothing_in_use_is_cleaned_up() {
    static ASKED: AtomicUsize = AtomicUsize::new(0);
    set_host(Box::new(TestSites));
    // Each time it is asked, there seems to be more memory in use.
    set_memory_guard(|| ASKED.fetch_add(1, Relaxed), 0, usize::MAX);
    for (name, lang, found) in [
        ("en.mangapill-v1.6.1", "en", (60, 300, 40)),
        ("en.mangasushi-v1.6.72", "en", (25, 300, 40)),
        ("all.mangadex-v1.6.9", "en", (20, 500, 40)),
        ("ja.shonenjumpplus-v1.6.3", "ja", (100, 50, 40)),
    ] {
        let before = ASKED.load(Relaxed);
        let f = run_flow(&fixture(name), lang, "Mozilla/5.0", |_| {}).unwrap();
        assert_eq!((f.titles, f.chapters, f.pages), found, "{name}");
        println!("{name}: {} times", ASKED.load(Relaxed) - before);
    }
}
