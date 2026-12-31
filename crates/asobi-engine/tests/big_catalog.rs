//! Some sites send their whole catalogue at once. Its own file, because it counts every allocation of the process.
mod common;

use asobi_engine::{set_host, set_memory_guard, Extension, Host, HttpRequest, HttpResponse};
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

/// The answer with the list has this many entries more.
struct Big(usize);
impl Host for Big {
    fn http(&mut self, r: &HttpRequest) -> Result<HttpResponse, String> {
        let mut answer = common::TestSites.http(r)?;
        if r.url.contains("/manga?") {
            let text = String::from_utf8(answer.body).unwrap();
            let (before, after) = text.split_once("\"relationships\": [").or(text.split_once("\"relationships\":[")).unwrap();
            let entry = |n| format!(r#"{{"id":"{n}","type":"artist","attributes":{{"name":"Somebody number {n}"}}}},"#);
            let entries: String = (0..self.0).map(entry).collect();
            answer.body = format!("{before}\"relationships\":[{entries}{after}").into_bytes();
        }
        Ok(answer)
    }
}

#[test]
fn a_whole_catalogue_at_once() {
    const MB: usize = 1 << 20;
    let guard = |most| set_memory_guard(|| USED.load(Relaxed), 48 * MB, most);
    guard(usize::MAX);
    set_host(Box::new(Big(200_000)));
    let ext = Extension::open(&common::fixture("all.mangadex-v1.6.9"), "Mozilla/5.0").unwrap();
    let source = ext.sources().unwrap().into_iter().find(|s| s.lang == "en").unwrap();
    assert_eq!(ext.popular(source.id, 1).unwrap().manga.len(), 20);
    let peak = PEAK.load(Relaxed) / MB;
    println!("peak {peak} MB");
    // It was 986 MB when nothing was cleaned up before the end of a request.
    assert!(peak < 350, "peak {peak} MB");

    // With less memory than it takes, there is an error, and the extension goes on working.
    guard(150 * MB);
    let e = ext.popular(source.id, 1).unwrap_err();
    assert!(e.message.contains("needs more memory than there is"), "{e}");
    set_host(Box::new(Big(0)));
    assert_eq!(ext.popular(source.id, 1).unwrap().manga.len(), 20);
}
