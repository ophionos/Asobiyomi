//! Asobiyomi's extension engine: runs Mihon extensions through dexvm behind a small typed API.
//!
//! The rest of the app must only use this crate, never dexvm or its bridge directly. That keeps the runtime
//! replaceable (docs/DECISIONS.md, D3).
//!
//! One thread only: dexvm keeps its state in thread-locals, so open and use an [`Extension`] on the same thread.

mod flow;
mod memory;
pub use flow::{run_flow, Flow, Step};
pub use memory::{give_back, hand_over, thread_memory, Counting};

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
    /// Follow redirects. Not for extensions: dexvm does it itself, because each step may bring cookies and may need them.
    pub follow: bool,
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

/// Tells the engine how to measure this thread's memory, so that it cleans up after `limit` more bytes, also in the middle of a
/// request. A request that needs more than `most` ends with an error. Without this, dexvm only counts objects and large images pile
/// up (docs/DECISIONS.md, D5 and D37).
pub fn set_memory_guard(used_bytes: fn() -> usize, limit: usize, most: usize) {
    let _ = dexvm_bridge::engine::HEAP_BYTES.set(used_bytes);
    dexvm_bridge::engine::GC_BYTES.store(limit, std::sync::atomic::Ordering::Relaxed);
    dexvm_bridge::engine::MOST_BYTES.store(most, std::sync::atomic::Ordering::Relaxed);
}

/// How long this thread's extension paused by itself since this was asked last, so as not to ask its site too often.
pub fn paused() -> std::time::Duration {
    dexvm::vm::paused()
}

fn answer_for_dexvm(response: HttpResponse) -> dexvm::keiyoushi::HttpResp {
    dexvm::keiyoushi::HttpResp {
        code: i32::from(response.status),
        message: "OK".into(),
        headers: response.headers,
        body: Some(response.body),
        final_url: response.final_url,
    }
}

fn on_http(req: &dexvm::keiyoushi::HttpData) -> Result<dexvm::keiyoushi::HttpResp, String> {
    let request = HttpRequest {
        method: req.method.clone(),
        url: req.url.clone(),
        headers: req.headers.clone(),
        body: req.body.clone(),
        follow: false,
    };
    let response = HOST.with(|h| match h.borrow_mut().as_mut() {
        Some(host) => host.http(&request),
        None => Err("no host is set on this thread".to_string()),
    });
    response.map(answer_for_dexvm)
}

/// The cookies to send to an address, for pictures that the app fetches itself.
pub fn cookies_for(url: &str) -> Option<String> {
    let found = dexvm_bridge::engine::dispatch("cookies", &json!({ "get": url })).ok()?;
    found["cookie"].as_str().filter(|c| !c.is_empty()).map(String::from)
}

/// Keeps a cookie that a site sent to the app itself: a `Set-Cookie` line, and the address that answered with it.
pub fn keep_cookie(url: &str, line: &str) {
    let _ = dexvm_bridge::engine::dispatch("cookies", &json!({ "store": [[url, line]] }));
}

/// The cookies that are meant to outlive the app, as JSON.
pub fn save_cookies() -> String {
    let all = dexvm_bridge::engine::dispatch("cookies", &json!({ "detailed": true })).unwrap_or_default();
    let lasting: Vec<&Value> = all["cookies"].as_array().into_iter().flatten().filter(|c| c["expires"].is_i64()).collect();
    json!(lasting).to_string()
}

pub fn load_cookies(json: &str) {
    if let Ok(list @ Value::Array(_)) = serde_json::from_str(json) {
        let _ = dexvm_bridge::engine::dispatch("cookies", &json!({ "import": list }));
    }
}

/// The host in an address, without "www.".
fn site(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default().rsplit('@').next().unwrap_or_default();
    let host = host.split(':').next().unwrap_or_default().to_ascii_lowercase();
    host.strip_prefix("www.").unwrap_or(&host).to_string()
}

/// Deletes cookies, and says how many: all, or those of these addresses. An address's cookies are those that would be sent to it, and those of
/// what lies below it, such as `api.` in front of it. All extensions share one jar, so an open one forgets them too.
pub fn delete_cookies(addresses: Option<&[String]>) -> usize {
    let all = dexvm_bridge::engine::dispatch("cookies", &json!({ "detailed": true })).unwrap_or_default();
    let sites: Option<Vec<String>> = addresses.map(|a| a.iter().map(|a| site(a)).filter(|s| !s.is_empty()).collect());
    let below = |a: &str, b: &str| a.strip_suffix(b).is_some_and(|rest| rest.ends_with('.'));
    let mut gone = Vec::new();
    for cookie in all["cookies"].as_array().into_iter().flatten() {
        let domain = cookie["domain"].as_str().unwrap_or_default();
        let for_all_below = cookie["hostOnly"] != true;
        let its = |s: &String| domain == s || below(domain, s) || for_all_below && below(s, domain);
        if sites.as_ref().is_none_or(|sites| sites.iter().any(its)) {
            let mut cookie = cookie.clone();
            // How dexvm writes that one was deleted.
            cookie["expires"] = 0.into();
            gone.push(cookie);
        }
    }
    let count = gone.len();
    if count > 0 {
        let _ = dexvm_bridge::engine::dispatch("cookies", &json!({ "import": gone }));
    }
    count
}

/// Why an operation failed. `kind` is dexvm's: `java` (the extension threw), `vm` (dexvm lacks something), `budget`,
/// `stack`, `load`, `bad_args`...
#[derive(Clone, Debug)]
pub struct Error {
    pub kind: String,
    pub message: String,
    /// What the host answered to the last request, if the network was the reason.
    pub network: Option<String>,
}

impl Error {
    pub fn new(kind: &str, message: impl Into<String>) -> Error {
        Error { kind: kind.into(), message: message.into(), network: None }
    }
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
    dexvm_bridge::engine::dispatch(op, &args).map_err(|e| {
        let message = text(&e, "message");
        // Some operations report it only inside the message.
        let inside = || Some(message.rsplit_once("(network: ")?.1.trim_end_matches(')').to_string());
        Error { kind: text(&e, "kind"), network: e["httpError"].as_str().map(String::from).or_else(inside), message }
    })
}

fn text(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn number(v: &Value, key: &str) -> i64 {
    v.get(key).and_then(Value::as_i64).unwrap_or_default()
}

fn flag(v: &Value, key: &str) -> bool {
    v.get(key).and_then(Value::as_bool).unwrap_or_default()
}

fn memo(v: &Value) -> Option<String> {
    v.get("memo").and_then(Value::as_str).map(String::from)
}

fn pairs(list: &Value) -> Vec<(String, String)> {
    let pair = |p: &Value| Some((p[0].as_str()?.to_string(), p[1].as_str()?.to_string()));
    list.as_array().into_iter().flatten().filter_map(pair).collect()
}

fn malformed(what: &str) -> Error {
    Error::new("malformed", format!("the engine's answer has no {what}"))
}

#[derive(Clone, Debug)]
pub struct Source {
    /// Mihon's 64-bit source id. Backups depend on it.
    pub id: i64,
    pub name: String,
    pub lang: String,
    pub home: String,
    /// It has a list of the latest updates.
    pub latest: bool,
    /// It has settings.
    pub configurable: bool,
}

/// A manga as the source describes it. Everything goes back to the extension unchanged, so store all of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Manga {
    pub url: String,
    pub title: String,
    pub author: String,
    pub artist: String,
    pub description: String,
    /// Separated by commas.
    pub genre: String,
    pub status: i64,
    pub cover: String,
    pub update_strategy: String,
    /// The extension's own notes (JSON).
    pub memo: Option<String>,
}

impl Manga {
    fn from_json(v: &Value) -> Manga {
        Manga {
            url: text(v, "url"),
            title: text(v, "title"),
            author: text(v, "author"),
            artist: text(v, "artist"),
            description: text(v, "description"),
            genre: text(v, "genre"),
            status: number(v, "status"),
            cover: text(v, "thumbnailUrl"),
            update_strategy: text(v, "updateStrategy"),
            memo: memo(v),
        }
    }
    fn to_json(&self) -> Value {
        json!({
            "url": self.url, "title": self.title, "author": self.author, "artist": self.artist, "description": self.description,
            "genre": self.genre, "status": self.status, "thumbnailUrl": self.cover, "updateStrategy": self.update_strategy,
            "memo": self.memo,
        })
    }
}

/// The same for a chapter.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chapter {
    pub url: String,
    pub name: String,
    pub scanlator: String,
    /// Negative: the source doesn't say.
    pub number: f64,
    pub date_upload: i64,
    pub memo: Option<String>,
}

impl Chapter {
    fn from_json(v: &Value) -> Chapter {
        Chapter {
            url: text(v, "url"),
            name: text(v, "name"),
            scanlator: text(v, "scanlator"),
            number: v.get("chapterNumber").and_then(Value::as_f64).unwrap_or(-1.0),
            date_upload: number(v, "dateUpload"),
            memo: memo(v),
        }
    }
    fn to_json(&self) -> Value {
        json!({
            "url": self.url, "name": self.name, "scanlator": self.scanlator, "chapterNumber": self.number,
            "dateUpload": self.date_upload, "memo": self.memo,
        })
    }
}

/// A page of a chapter. It stays usable when the extension was closed and opened again.
#[derive(Clone, Debug)]
pub struct Page {
    pub image_url: String,
    raw: Value,
}

impl Page {
    /// To store it, and to get it back.
    pub fn to_keep(&self) -> &Value {
        &self.raw
    }

    pub fn kept(raw: Value) -> Page {
        Page { image_url: text(&raw, "imageUrl"), raw }
    }
}

/// A page whose picture can be fetched, see [`Extension::prepare_image`].
#[derive(Clone, Debug)]
pub struct Prepared {
    page: Page,
    /// Not 0: the extension's limit of requests per second is reached. Prepare the page again after so many milliseconds.
    pub wait: u64,
    /// What to fetch. None: only the extension can, with [`Extension::image`].
    pub request: Option<HttpRequest>,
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

/// What the file says about itself.
#[derive(Clone, Debug, Default)]
pub struct Manifest {
    pub package: String,
    pub version_name: String,
    pub version_code: i64,
    pub adult: bool,
}

/// An opened extension. Dropping it frees its runtime.
pub struct Extension {
    handle: Value,
    pub manifest: Manifest,
    /// Keeps it on its thread.
    not_send: std::marker::PhantomData<*const ()>,
}

impl Extension {
    /// Opens an extension from the bytes of its APK.
    pub fn open(apk: &[u8], user_agent: &str) -> Result<Extension> {
        Self::open_with(apk, user_agent, "{}")
    }

    /// The same, with the settings that [`Extension::preferences_to_keep`] gave.
    pub fn open_with(apk: &[u8], user_agent: &str, preferences: &str) -> Result<Extension> {
        let apk = base64::engine::general_purpose::STANDARD.encode(apk);
        let preferences: Value = serde_json::from_str(preferences).unwrap_or_default();
        let v = call("open", json!({ "apkBase64": apk, "defaultUserAgent": user_agent, "prefs": preferences }))?;
        let m = &v["manifest"];
        Ok(Extension {
            handle: v.get("handle").cloned().ok_or_else(|| malformed("handle"))?,
            manifest: Manifest {
                package: text(m, "packageId"),
                version_name: text(m, "versionName"),
                version_code: number(m, "versionCode"),
                adult: flag(m, "nsfw"),
            },
            not_send: std::marker::PhantomData,
        })
    }

    fn call(&self, op: &str, source: Option<i64>, mut args: Value) -> Result<Value> {
        args["handle"] = self.handle.clone();
        if let Some(id) = source {
            args["sourceId"] = json!(id.to_string());
        }
        call(op, args)
    }

    pub fn sources(&self) -> Result<Vec<Source>> {
        let v = self.call("sources", None, json!({}))?;
        let list = v.as_array().ok_or_else(|| malformed("sources"))?;
        list.iter()
            .map(|s| {
                let id = text(s, "id").parse().map_err(|_| malformed("source id"))?;
                Ok(Source {
                    id,
                    name: text(s, "name"),
                    lang: text(s, "lang"),
                    home: text(s, "homeUrl"),
                    latest: flag(s, "supportsLatest"),
                    configurable: flag(s, "configurable"),
                })
            })
            .collect()
    }

    /// Its icon as an image file.
    pub fn icon(&self) -> Option<Vec<u8>> {
        let v = self.call("icon", None, json!({})).ok()?;
        base64::engine::general_purpose::STANDARD.decode(v["base64"].as_str()?).ok()
    }

    pub fn popular(&self, source: i64, page: u32) -> Result<MangaList> {
        manga_list(self.call("popular", Some(source), json!({ "page": page }))?)
    }

    pub fn latest(&self, source: i64, page: u32) -> Result<MangaList> {
        manga_list(self.call("latest", Some(source), json!({ "page": page }))?)
    }

    /// The filters a search takes: a list of `{kind, name, state, options, children}`. `kind` is one of `header`, `separator`,
    /// `text`, `select`, `checkbox`, `tristate`, `group` and `sort`.
    pub fn filters(&self, source: i64) -> Result<Value> {
        self.call("filters", Some(source), json!({}))
    }

    /// `filters` is the list from [`Extension::filters`] with changed `state`s, or an empty one.
    pub fn search(&self, source: i64, query: &str, filters: &Value, page: u32) -> Result<MangaList> {
        let filters = if filters.is_array() { filters.clone() } else { json!([]) };
        manga_list(self.call("search", Some(source), json!({ "page": page, "query": query, "filters": filters }))?)
    }

    /// The manga's details and its chapters, in the source's order.
    pub fn update(&self, source: i64, manga: &Manga) -> Result<(Manga, Vec<Chapter>)> {
        let args = json!({ "manga": manga.to_json(), "fetchDetails": true, "fetchChapters": true });
        let v = self.call("mangaUpdate", Some(source), args)?;
        let details = Manga::from_json(v.get("manga").ok_or_else(|| malformed("manga"))?);
        let chapters = v.get("chapters").and_then(Value::as_array).ok_or_else(|| malformed("chapters"))?;
        Ok((details, chapters.iter().map(Chapter::from_json).collect()))
    }

    /// Where a browser finds a manga or a chapter, as the extension says.
    pub fn manga_address(&self, source: i64, manga: &Manga) -> Result<String> {
        Ok(text(&self.call("mangaUrl", Some(source), json!({ "manga": manga.to_json() }))?, "url"))
    }

    pub fn chapter_address(&self, source: i64, chapter: &Chapter) -> Result<String> {
        Ok(text(&self.call("chapterUrl", Some(source), json!({ "chapter": chapter.to_json() }))?, "url"))
    }

    pub fn pages(&self, source: i64, chapter: &Chapter) -> Result<Vec<Page>> {
        let v = self.call("pages", Some(source), json!({ "chapter": chapter.to_json() }))?;
        let pages = v.as_array().ok_or_else(|| malformed("pages"))?;
        Ok(pages.iter().cloned().map(Page::kept).collect())
    }

    /// Fetches a page's image through the extension, which may unscramble or decrypt it.
    pub fn image(&self, source: i64, page: &Page) -> Result<Image> {
        let v = self.call("fetchImage", Some(source), json!({ "page": page.raw }))?;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(text(&v, "base64"))
            .map_err(|_| malformed("image data"))?;
        Ok(Image { mime: text(&v, "mime"), bytes })
    }

    /// The first of three steps, so that several pictures can be fetched at once: asks the extension what it would request for a
    /// page, without sending it. Any thread may then fetch that, and [`Extension::finish_image`] does the rest.
    pub fn prepare_image(&self, source: i64, page: &Page) -> Result<Prepared> {
        let v = self.call("prepareImage", Some(source), json!({ "page": page.raw }))?;
        let mut page = page.clone();
        page.image_url = text(&v, "imageUrl");
        page.raw["imageUrl"] = json!(page.image_url);
        let request = v["request"].as_object().map(|r| HttpRequest {
            method: "GET".into(),
            url: r["url"].as_str().unwrap_or_default().into(),
            headers: pairs(&r["headers"]),
            body: None,
            follow: false,
        });
        Ok(Prepared { page, wait: v["wait"].as_u64().unwrap_or_default(), request })
    }

    /// Gives the extension the answer to the prepared request, and returns the finished picture. The bool is false if the extension
    /// asked for something else this time. The picture is right all the same, but preparing was of no use.
    pub fn finish_image(&self, source: i64, prepared: &Prepared, answer: Result<HttpResponse, String>) -> Result<(Image, bool)> {
        if let Some(request) = &prepared.request {
            // Whoever fetched it counted it, and this thread will free it.
            memory::take_over(answer.as_ref().map_or(0, |a| a.body.capacity()));
            let url = request.url.clone();
            dexvm_bridge::engine::give_answer(dexvm_bridge::engine::Ready { url, answer: answer.map(answer_for_dexvm) });
        }
        let image = self.image(source, &prepared.page);
        let used = !dexvm_bridge::engine::answer_left();
        image.map(|image| (image, used))
    }

    /// The headers this source sends with every request. Covers need them too.
    pub fn headers(&self, source: i64) -> Result<Vec<(String, String)>> {
        let v = self.call("headers", Some(source), json!({}))?;
        if !v["headers"].is_array() {
            return Err(malformed("headers"));
        }
        Ok(pairs(&v["headers"]))
    }

    /// The source's settings in the order to show them.
    pub fn preferences(&self, source: i64) -> Result<Vec<Preference>> {
        let screen = self.call("preferences", Some(source), json!({}))?;
        let stored = self.call("exportPrefs", None, json!({}))?;
        // Each source has its own file; a few extensions share one.
        let own = stored.get(format!("source_{source}"));
        let value_of = |key: &str| {
            let elsewhere = || stored.as_object()?.values().find_map(|f| f.get(key));
            own.and_then(|f| f.get(key)).or_else(elsewhere).cloned()
        };
        let mut found = Vec::new();
        collect_preferences(&screen, &value_of, &mut found);
        Ok(found)
    }

    pub fn set_preference(&self, source: i64, key: &str, value: &Value) -> Result<()> {
        self.call("setPreference", Some(source), json!({ "key": key, "value": value })).map(drop)
    }

    /// Everything the user changed and the extension noted, to be stored and given back to [`Extension::open_with`].
    pub fn preferences_to_keep(&self) -> Result<String> {
        self.call("exportPrefs", None, json!({})).map(|v| v.to_string())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreferenceKind {
    /// A title above others.
    Header,
    /// `value` is true or false.
    Switch,
    /// `value` is one of `values`.
    List,
    /// `value` is a list of some of `values`.
    MultiList,
    /// `value` is a text.
    Text,
    /// Only to read, or something we can't offer.
    Note,
}

impl PreferenceKind {
    pub fn name(self) -> &'static str {
        match self {
            PreferenceKind::Header => "header",
            PreferenceKind::Switch => "switch",
            PreferenceKind::List => "list",
            PreferenceKind::MultiList => "multi_list",
            PreferenceKind::Text => "text",
            PreferenceKind::Note => "note",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Preference {
    pub kind: PreferenceKind,
    pub key: String,
    pub title: String,
    pub summary: String,
    pub enabled: bool,
    /// What it is now.
    pub value: Value,
    /// The choices as the user sees them, and what each stands for.
    pub entries: Vec<String>,
    pub values: Vec<String>,
}

fn collect_preferences(v: &Value, value_of: &dyn Fn(&str) -> Option<Value>, found: &mut Vec<Preference>) {
    for p in v.as_array().into_iter().flatten().filter(|p| flag(p, "visible")) {
        let class = text(p, "kind");
        let is = |name: &str| class.contains(name);
        let kind = if is("PreferenceScreen") || is("PreferenceCategory") {
            PreferenceKind::Header
        } else if is("MultiSelect") {
            PreferenceKind::MultiList
        } else if is("ListPreference") {
            PreferenceKind::List
        } else if is("Switch") || is("CheckBox") {
            PreferenceKind::Switch
        } else if is("EditText") {
            PreferenceKind::Text
        } else {
            PreferenceKind::Note
        };
        let strings = |key: &str| -> Vec<String> {
            p[key].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect()
        };
        let (key, title) = (text(p, "key"), text(p, "title"));
        if kind != PreferenceKind::Header || !title.is_empty() {
            let value = value_of(&key).unwrap_or_else(|| match kind {
                // Java's false and true are 0 and 1.
                PreferenceKind::Switch => json!(p["defaultValue"].as_bool().unwrap_or(p["defaultValue"].as_i64() == Some(1))),
                PreferenceKind::MultiList => p["defaultValues"].clone(),
                PreferenceKind::List | PreferenceKind::Text => {
                    json!(p["defaultValue"].as_str().or(p["defaultText"].as_str()).unwrap_or_default())
                }
                _ => Value::Null,
            });
            found.push(Preference {
                kind,
                key,
                title,
                summary: text(p, "summary"),
                enabled: flag(p, "enabled"),
                value,
                entries: strings("entries"),
                values: strings("entryValues"),
            });
        }
        collect_preferences(&p["children"], value_of, found);
    }
}

impl Drop for Extension {
    fn drop(&mut self) {
        let _ = call("close", json!({ "handle": self.handle }));
    }
}

fn manga_list(v: Value) -> Result<MangaList> {
    let manga = v.get("mangas").and_then(Value::as_array).ok_or_else(|| malformed("mangas"))?;
    Ok(MangaList { manga: manga.iter().map(Manga::from_json).collect(), has_next: flag(&v, "hasNextPage") })
}
