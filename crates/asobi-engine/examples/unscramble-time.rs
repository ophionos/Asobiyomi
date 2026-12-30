//! How long a scrambled page takes on this computer, on built-in answers: `unscramble-time extension.apk`.
#[path = "../tests/common/mod.rs"]
#[allow(dead_code)]
mod common;

use asobi_engine::{set_host, Extension};
use std::time::Instant;

fn main() {
    set_host(Box::new(common::TestSites));
    let apk = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let ext = Extension::open(&apk, "Mozilla/5.0").unwrap();
    let source = ext.sources().unwrap().remove(0);
    let manga = ext.popular(source.id, 1).unwrap().manga.remove(0);
    let chapter = ext.update(source.id, &manga).unwrap().1.remove(0);
    let page = ext.pages(source.id, &chapter).unwrap().remove(0);
    let mut times: Vec<f64> = (0..20)
        .map(|_| {
            let start = Instant::now();
            ext.image(source.id, &page).unwrap();
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    let image = ext.image(source.id, &page).unwrap();
    println!("{:.0} ms in the middle, {:.0} ms at best, {} KB", times[10], times[0], image.bytes.len() / 1024);
}
