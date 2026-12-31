//! Reading many scrambled pages must not fill the memory (docs/DECISIONS.md, D5). Its own file, because it counts
//! every allocation of the process.
mod common;

use asobi_engine::{set_host, set_memory_guard, Extension};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

static USED: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
struct Counting;
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        PEAK.fetch_max(USED.fetch_add(l.size(), Relaxed) + l.size(), Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        USED.fetch_sub(l.size(), Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[test]
fn memory_stays_flat_over_many_pages() {
    const MB: usize = 1 << 20;
    set_host(Box::new(common::TestSites));
    set_memory_guard(|| USED.load(Relaxed), 48 * MB, usize::MAX);
    let ext = Extension::open(&common::fixture("ja.shonenjumpplus-v1.6.3"), "Mozilla/5.0").unwrap();
    let source = ext.sources().unwrap().remove(0);
    let manga = ext.popular(source.id, 1).unwrap().manga.remove(0);
    let chapter = ext.update(source.id, &manga).unwrap().1.remove(0);
    let pages = ext.pages(source.id, &chapter).unwrap();
    for page in pages.iter().cycle().take(120) {
        ext.image(source.id, page).unwrap();
    }
    let peak = PEAK.load(Relaxed) / MB;
    println!("peak {peak} MB, now {} MB", USED.load(Relaxed) / MB);
    assert!(peak < 100, "peak {peak} MB");
}
