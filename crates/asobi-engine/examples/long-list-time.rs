//! How long an extension takes for a very long list and a very long manga on this computer: `long-list-time extension.apk folder`.
//! The folder holds the answers that tools/make-big-site.py makes.
use asobi_engine::{set_host, Extension, Host, HttpRequest, HttpResponse};
use std::path::PathBuf;
use std::time::Instant;

struct Folder(PathBuf, Vec<(String, String)>);

impl Host for Folder {
    fn http(&mut self, r: &HttpRequest) -> Result<HttpResponse, String> {
        let Some((_, file)) = self.1.iter().find(|(part, _)| r.url.contains(part.as_str())) else {
            return Ok(HttpResponse { status: 404, final_url: r.url.clone(), ..Default::default() });
        };
        Ok(HttpResponse {
            status: 200,
            headers: vec![("content-type".into(), "application/json".into())],
            body: std::fs::read(self.0.join(file)).map_err(|e| e.to_string())?,
            final_url: r.url.clone(),
        })
    }
}

fn main() {
    let mut words = std::env::args().skip(1);
    let apk = std::fs::read(words.next().unwrap()).unwrap();
    let folder = PathBuf::from(words.next().unwrap());
    let answers = serde_json::from_slice(&std::fs::read(folder.join("answers.json")).unwrap()).unwrap();
    set_host(Box::new(Folder(folder, answers)));
    let ext = Extension::open(&apk, "Mozilla/5.0").unwrap();
    let source = ext.sources().unwrap().into_iter().find(|s| s.lang == "en").unwrap();
    for _ in 0..3 {
        let start = Instant::now();
        let list = ext.popular(source.id, 1).unwrap().manga;
        let listed = start.elapsed().as_millis();
        let (start, paused) = (Instant::now(), asobi_engine::paused());
        let chapters = ext.update(source.id, &list[0]).unwrap().1;
        let read = (start.elapsed() - (asobi_engine::paused() - paused)).as_millis();
        println!("{} manga: {listed} ms. {} chapters: {read} ms", list.len(), chapters.len());
    }
}
