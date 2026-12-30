//! Makes an invented extension store out of extension files, for tests without a network (docs/TESTING.md):
//! `cargo run --release -p asobi-core --example make-test-store -- fixtures out`. The app reads it as https://store.example/repo.json
//! when `out` is its folder `test-sites`.

use asobi_core::signature::signer;
use asobi_engine::Extension;
use serde_json::json;
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (from, to) = (Path::new(&args[1]), Path::new(&args[2]));
    std::fs::create_dir_all(to.join("apk")).unwrap();
    std::fs::create_dir_all(to.join("icon")).unwrap();
    let mut list = Vec::new();
    let mut key = String::new();
    let mut files: Vec<_> = std::fs::read_dir(from).unwrap().map(|f| f.unwrap().path()).collect();
    files.sort();
    for path in files.iter().filter(|p| p.extension().is_some_and(|e| e == "apk")) {
        let apk = std::fs::read(path).unwrap();
        key = signer(&apk).unwrap();
        let apk_copy = apk.clone();
        let open = move || {
            let e = Extension::open(&apk_copy, "test").unwrap();
            (e.manifest.clone(), e.sources().unwrap(), e.icon())
        };
        let (m, sources, icon) = std::thread::Builder::new().stack_size(16 << 20).spawn(open).unwrap().join().unwrap();
        let file = path.file_name().unwrap().to_string_lossy();
        std::fs::write(to.join("apk").join(file.as_ref()), &apk).unwrap();
        if let Some(icon) = icon {
            std::fs::write(to.join("icon").join(format!("{}.png", m.package)), icon).unwrap();
        }
        let one = sources.iter().all(|s| s.lang == sources[0].lang);
        list.push(json!({ "name": format!("Tachiyomi: {}", sources[0].name), "pkg": m.package, "apk": file, "code": m.version_code,
            "lang": if one { sources[0].lang.as_str() } else { "all" }, "version": m.version_name, "nsfw": i32::from(m.adult),
            "sources": sources.iter().map(|s| json!({ "id": s.id.to_string(), "name": s.name, "lang": s.lang, "baseUrl": s.home }))
                .collect::<Vec<_>>() }));
    }
    // One that can't be installed: made for an older Mihon.
    list.push(json!({ "name": "Tachiyomi: Old one", "pkg": "org.example.old", "apk": "old.apk", "code": 1, "lang": "en",
        "version": "1.4.1", "nsfw": 0, "sources": [] }));
    std::fs::write(to.join("index.min.json"), json!(list).to_string()).unwrap();
    let repo = json!({ "meta": { "name": "Test store", "website": "https://store.example", "signingKeyFingerprint": key } });
    std::fs::write(to.join("repo.json"), repo.to_string()).unwrap();
}
