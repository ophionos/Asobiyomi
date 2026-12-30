//! Asobiyomi's extension engine: runs Mihon extensions through dexvm behind a small typed API.
//!
//! The rest of the app must only use this crate, never dexvm or its bridge directly. That keeps the runtime
//! replaceable (docs/DECISIONS.md, D3).
//!
//! One thread only: dexvm keeps its state in thread-locals, so open and use an [`Extension`] on the same thread.

mod flow;
pub use flow::{run_flow, Flow, Step};

use base64::Engine as _;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::fmt;

/// A request an extension makes. The host performs it.
#[derive(Clone, Debug)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
}

#[derive(Clone, Debug, Default)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// The URL after redirects. Empty means it is the one asked for.
    pub final_url: String,
}

/// What the engine needs from the device it runs on.
pub trait Host {
    /// Performs one request and waits for the answer. `Err` is a network failure, not an HTTP error status.
    fn http(&mut self, request: &HttpRequest) -> Result<HttpResponse, String>;
}

thread_local! {
    static HOST: RefCell<Option<Box<dyn Host>>> = const { RefCell::new(None) };
}

/// Sets the host for this thread. Call it before opening extensions.
pub fn set_host(host: Box<dyn Host>) {
    let _ = dexvm_bridge::host::HOOK.set(on_http);
    HOST.with(|h| *h.borrow_mut() = Some(host));
}

/// Tells the engine how much memory the app uses, so it can clean up when `limit` bytes are exceeded. Without this,
/// dexvm only counts objects and large images pile up (docs/DECISIONS.md, D5).
pub fn set_memory_guard(used_bytes: fn() -> usize, limit: usize) {
    let _ = dexvm_bridge::engine::HEAP_BYTES.set(used_bytes);
    dexvm_bridge::engine::GC_BYTES.store(limit, std::sync::atomic::Ordering::Relaxed);
}

fn on_http(req: &dexvm::keiyoushi::HttpData) -> Result<dexvm::keiyoushi::HttpResp, String> {
    let request = HttpRequest {
        method: req.method.clone(),
        url: req.url.clone(),
        headers: req.headers.clone(),
        body: req.body.clone(),
    };
    let response = HOST.with(|h| match h.borrow_mut().as_mut() {
        Some(host) => host.http(&request),
        None => Err("no host is set on this thread".to_string()),
    })?;
    Ok(dexvm::keiyoushi::HttpResp {
        code: i32::from(response.status),
        message: "OK".into(),
        headers: response.headers,
        body: Some(response.body),
        final_url: response.final_url,
    })
}

/// Why an operation failed. `kind` is dexvm's: `java` (the extension threw), `vm` (dexvm lacks something), `budget`,
/// `stack`, `load`, `bad_args`...
#[derive(Clone, Debug)]
pub struct Error {
    pub kind: String,
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.kind, self.message)
    }
}
impl std::error::Error for Error {}

pub type Result<T, E = Error> = std::result::Result<T, E>;

fn call(op: &str, mut args: Value) -> Result<Value> {
    args["op"] = json!(op);
    dexvm_bridge::engine::dispatch(op, &args).map_err(|e| Error {
        kind: text(&e, "kind"),
        message: text(&e, "message"),
    })
}

fn text(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn malformed(what: &str) -> Error {
    Error { kind: "malformed".into(), message: format!("the engine's answer has no {what}") }
}

#[derive(Clone, Debug)]
pub struct Source {
    /// Mihon's 64-bit source id. Backups depend on it.
    pub id: i64,
    pub name: String,
    pub lang: String,
}

/// A manga as the source describes it. `url` and the raw value go back to the extension unchanged.
#[derive(Clone, Debug)]
pub struct Manga {
    pub url: String,
    pub title: String,
    pub author: String,
    raw: Value,
}

#[derive(Clone, Debug)]
pub struct Chapter {
    pub url: String,
    pub name: String,
    raw: Value,
}

#[derive(Clone, Debug)]
pub struct Page {
    pub image_url: String,
    raw: Value,
}

#[derive(Clone, Debug)]
pub struct Image {
    /// The type the extension declared. It can be wrong (an unscrambled page is PNG data labelled JPEG): decode by
    /// content.
    pub mime: String,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct MangaList {
    pub manga: Vec<Manga>,
    pub has_next: bool,
}

/// An opened extension. Dropping it frees its runtime.
pub struct Extension {
    handle: Value,
}

impl Extension {
    /// Opens an extension from the bytes of its APK.
    pub fn open(apk: &[u8], user_agent: &str) -> Result<Extension> {
        let apk = base64::engine::general_purpose::STANDARD.encode(apk);
        let v = call("open", json!({ "apkBase64": apk, "defaultUserAgent": user_agent }))?;
        Ok(Extension { handle: v.get("handle").cloned().ok_or_else(|| malformed("handle"))? })
    }

    fn call(&self, op: &str, source: Option<&Source>, mut args: Value) -> Result<Value> {
        args["handle"] = self.handle.clone();
        if let Some(s) = source {
            args["sourceId"] = json!(s.id.to_string());
        }
        call(op, args)
    }

    pub fn sources(&self) -> Result<Vec<Source>> {
        let v = self.call("sources", None, json!({}))?;
        let list = v.as_array().ok_or_else(|| malformed("sources"))?;
        list.iter()
            .map(|s| {
                let id = text(s, "id").parse().map_err(|_| malformed("source id"))?;
                Ok(Source { id, name: text(s, "name"), lang: text(s, "lang") })
            })
            .collect()
    }

    pub fn popular(&self, source: &Source, page: u32) -> Result<MangaList> {
        manga_list(self.call("popular", Some(source), json!({ "page": page }))?)
    }

    pub fn search(&self, source: &Source, query: &str, page: u32) -> Result<MangaList> {
        manga_list(self.call("search", Some(source), json!({ "page": page, "query": query, "filters": [] }))?)
    }

    /// The manga's details and its chapters, in the source's order.
    pub fn update(&self, source: &Source, manga: &Manga) -> Result<(Manga, Vec<Chapter>)> {
        let args = json!({ "manga": manga.raw, "fetchDetails": true, "fetchChapters": true });
        let v = self.call("mangaUpdate", Some(source), args)?;
        let details = manga_from(v.get("manga").ok_or_else(|| malformed("manga"))?);
        let chapters = v.get("chapters").and_then(Value::as_array).ok_or_else(|| malformed("chapters"))?;
        let chapters = chapters
            .iter()
            .map(|c| Chapter { url: text(c, "url"), name: text(c, "name"), raw: c.clone() })
            .collect();
        Ok((details, chapters))
    }

    pub fn pages(&self, source: &Source, chapter: &Chapter) -> Result<Vec<Page>> {
        let v = self.call("pages", Some(source), json!({ "chapter": chapter.raw }))?;
        let pages = v.as_array().ok_or_else(|| malformed("pages"))?;
        Ok(pages.iter().map(|p| Page { image_url: text(p, "imageUrl"), raw: p.clone() }).collect())
    }

    /// Fetches a page's image through the extension, which may unscramble or decrypt it.
    pub fn image(&self, source: &Source, page: &Page) -> Result<Image> {
        let v = self.call("fetchImage", Some(source), json!({ "page": page.raw }))?;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(text(&v, "base64"))
            .map_err(|_| malformed("image data"))?;
        Ok(Image { mime: text(&v, "mime"), bytes })
    }
}

impl Drop for Extension {
    fn drop(&mut self) {
        let _ = call("close", json!({ "handle": self.handle }));
    }
}

fn manga_from(m: &Value) -> Manga {
    Manga { url: text(m, "url"), title: text(m, "title"), author: text(m, "author"), raw: m.clone() }
}

fn manga_list(v: Value) -> Result<MangaList> {
    let manga = v.get("mangas").and_then(Value::as_array).ok_or_else(|| malformed("mangas"))?;
    Ok(MangaList {
        manga: manga.iter().map(manga_from).collect(),
        has_next: v.get("hasNextPage").and_then(Value::as_bool).unwrap_or(false),
    })
}
