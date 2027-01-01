//! Adds invented manga to a library, to see how the screens do with many (tools/prepare-script.sh):
//! `fill-library library.db 1000`, perhaps with what to call them instead of "Invented manga". They belong to the source of the first manga in it.

use asobi_db::{Library, MangaInfo};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (mut library, _) = Library::open(args[1].as_ref()).unwrap();
    let name = args.get(3).map_or("Invented manga", String::as_str);
    let source = library.library().unwrap()[0].manga.source;
    let list: Vec<MangaInfo> = (0..args[2].parse().unwrap())
        .map(|i| MangaInfo {
            url: format!("/invented/{i}"),
            title: format!("{name} {i}"),
            cover: format!("https://uploads.mangadex.org/{i}.jpg"),
            // Every fourth is completed.
            status: if i % 4 == 3 { 2 } else { 0 },
            ..Default::default()
        })
        .collect();
    for manga in library.remember(source, &list).unwrap() {
        library.set_favorite(manga.id, true).unwrap();
    }
}
