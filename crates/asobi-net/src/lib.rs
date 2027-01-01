//! One HTTP client for extensions, stores and images. Each thread has its own [`Client`], which keeps its connections open.
//!
//! Certificates are Mozilla's, brought along, so HTTPS doesn't depend on the console's firmware (D22).

mod door;
mod names;
pub use door::Door;
pub use names::{look_up_names, names, Names};

use base64::Engine as _;
use std::ffi::{c_char, c_int, c_long, c_void, CStr, CString};
use std::fmt;
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

#[derive(Clone, Debug, Default)]
pub struct Request {
    /// Empty means GET.
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    /// The largest answer to accept, unpacked. 0 means 64 MB.
    pub limit: usize,
    /// Give back an answer that names another address, instead of going there.
    pub stay: bool,
}

impl Request {
    pub fn get(url: &str) -> Request {
        Request { url: url.into(), ..Default::default() }
    }
}

#[derive(Clone, Debug)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// The address after redirects.
    pub final_url: String,
}

impl Response {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    /// The site wants a real browser before it answers (Cloudflare and others).
    pub fn asks_for_a_browser(&self) -> bool {
        matches!(self.status, 403 | 429 | 503)
            && (self.header("cf-mitigated").is_some_and(|v| v.eq_ignore_ascii_case("challenge"))
                || self.header("server").is_some_and(|v| v.to_ascii_lowercase().contains("cloudflare"))
                    && self.body.windows(16).any(|w| w == b"challenge-platfo"))
    }
}

/// Why there was no answer. An answer with a status like 404 is not one of these.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Cancelled,
    /// The device has no internet connection.
    Offline,
    /// No server has this name.
    NoSuchSite,
    /// The service that the user chose for looking up names doesn't answer (names.rs).
    NameService,
    /// The server can't prove who it is.
    Certificate,
    /// The same, and this device's clock is certainly wrong, which causes it.
    Clock,
    Timeout,
    /// Refused, or lost on the way.
    Connection,
    TooLarge,
    BadAddress,
}

impl Kind {
    /// For the interface, which has a text for each (D16).
    pub fn code(self) -> &'static str {
        match self {
            Kind::Cancelled => "cancelled",
            Kind::Offline => "offline",
            Kind::NoSuchSite => "no_such_site",
            Kind::NameService => "name_service",
            Kind::Certificate => "certificate",
            Kind::Clock => "clock",
            Kind::Timeout => "timeout",
            Kind::Connection => "connection",
            Kind::TooLarge => "too_large",
            Kind::BadAddress => "bad_address",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Error {
    pub kind: Kind,
    /// curl's words, for the log.
    pub text: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.kind.code(), self.text)
    }
}
impl std::error::Error for Error {}

/// Set once, before the first client.
#[derive(Clone, Default)]
pub struct Settings {
    pub proxy: Option<String>,
    /// More certificates to trust (PEM), for a network that brings its own.
    pub certificates: String,
    /// Whether the device has a connection, where it can say so.
    pub online: Option<fn() -> bool>,
}

static SETTINGS: OnceLock<Settings> = OnceLock::new();

pub fn setup(settings: Settings) {
    let _ = SETTINGS.set(settings);
}

/// Mozilla's certificates and the added ones, as text that ends in a zero byte.
fn certificates() -> &'static CStr {
    static ALL: OnceLock<CString> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all = String::with_capacity(256 << 10);
        for certificate in webpki_root_certs::TLS_SERVER_ROOT_CERTS {
            all += "-----BEGIN CERTIFICATE-----\n";
            let text = base64::engine::general_purpose::STANDARD.encode(certificate.as_ref());
            for line in text.as_bytes().chunks(64) {
                all.extend(line.iter().map(|b| char::from(*b)));
                all.push('\n');
            }
            all += "-----END CERTIFICATE-----\n";
        }
        all += &SETTINGS.get_or_init(Settings::default).certificates;
        // The usual way to tell programs on a PC about a proxy's certificate.
        #[cfg(not(target_os = "horizon"))]
        if let Some(more) = std::env::var_os("SSL_CERT_FILE").and_then(|f| std::fs::read_to_string(f).ok()) {
            all += &more;
        }
        CString::new(all).unwrap_or_default()
    })
}

#[repr(C)]
struct Buffer {
    data: *mut c_char,
    length: usize,
    capacity: usize,
    limit: usize,
    full: bool,
}

/// Must match client.c.
#[repr(C)]
struct Raw {
    status: c_long,
    body: Buffer,
    headers: Buffer,
    final_url: *mut c_char,
    next_url: *mut c_char,
    error: [c_char; 256],
}

type Stop = extern "C" fn(*mut c_void, usize) -> c_int;

extern "C" {
    fn asobi_net_init() -> c_int;
    fn asobi_net_open(certificates: *const c_char, length: usize, proxy: *const c_char) -> *mut c_void;
    fn asobi_net_close(client: *mut c_void);
    fn asobi_net_fetch(
        client: *mut c_void,
        method: *const c_char,
        url: *const c_char,
        headers: *const *const c_char,
        header_count: usize,
        body: *const c_char,
        body_length: usize,
        limit: usize,
        fresh: c_int,
        stay: c_int,
        resolved: *const c_char,
        stop: Stop,
        stop_data: *mut c_void,
        out: *mut Raw,
    ) -> c_int;
    fn asobi_net_free(r: *mut Raw);
}

/// Opens at the first request.
pub struct Client {
    raw: Option<std::ptr::NonNull<c_void>>,
    last_used: SystemTime,
    /// How often the way to look up names had changed when this was opened.
    changes: u64,
    /// Connections that nobody used for this long are not used again. By the clock on the wall, so that the time the device
    /// slept counts: after that they are dead, even if they don't look it.
    pub idle: Duration,
}

impl Default for Client {
    fn default() -> Self {
        Client { raw: None, last_used: SystemTime::UNIX_EPOCH, changes: 0, idle: Duration::from_secs(60) }
    }
}

// SAFETY: curl's handles may move between threads as long as one uses them at a time, which `&mut self` ensures.
unsafe impl Send for Client {}

impl Drop for Client {
    fn drop(&mut self) {
        self.close();
    }
}

impl Client {
    fn close(&mut self) {
        if let Some(raw) = self.raw.take() {
            // SAFETY: from asobi_net_open, and gone from here.
            unsafe { asobi_net_close(raw.as_ptr()) };
        }
    }

    fn open(&mut self) -> Result<*mut c_void, Error> {
        // An error means that the clock was set back.
        if self.last_used.elapsed().map_or(true, |unused| unused > self.idle) || self.changes != names::changes() {
            self.close();
        }
        self.changes = names::changes();
        if self.raw.is_none() {
            static INIT: OnceLock<c_int> = OnceLock::new();
            let proxy = SETTINGS.get_or_init(Settings::default).proxy.as_deref().and_then(|p| CString::new(p).ok());
            // SAFETY: the certificates live for good, the proxy's name is copied.
            self.raw = unsafe {
                INIT.get_or_init(|| asobi_net_init());
                let text = certificates().to_bytes_with_nul();
                std::ptr::NonNull::new(asobi_net_open(
                    text.as_ptr().cast(),
                    text.len(),
                    proxy.as_ref().map_or(std::ptr::null(), |p| p.as_ptr()),
                ))
            };
        }
        self.raw.map(|r| r.as_ptr()).ok_or_else(|| Error { kind: Kind::Connection, text: "curl did not start".into() })
    }

    /// Performs one request and waits. A read whose connection is lost is tried once more. `stop` is asked about 20 times a
    /// second.
    pub fn fetch(&mut self, request: &Request, stop: &dyn Fn() -> bool) -> Result<Response, Error> {
        self.fetch_telling(request, &|_| stop())
    }

    /// The same. `stop` hears how many bytes of the answer have come.
    pub fn fetch_telling(&mut self, request: &Request, stop: &dyn Fn(usize) -> bool) -> Result<Response, Error> {
        // The console knows without asking anyone. curl would look for each name first, and wait.
        if SETTINGS.get().and_then(|s| s.online).is_some_and(|online| !online()) {
            return Err(Error { kind: Kind::Offline, text: "no connection".into() });
        }
        let read = |r: &Request| matches!(r.method.as_str(), "" | "GET" | "HEAD");
        if names::names().is_none() {
            return Ok(self.again(request, stop, None, read(request))?.0);
        }
        // Step by step, because each may lead to another name.
        let mut step = Request { stay: true, ..request.clone() };
        for _ in 0..=10 {
            let resolved = names::resolved(&step.url, stop)?;
            let (answer, next) = self.again(&step, stop, resolved.as_deref(), read(&step))?;
            match next {
                Some(next) if !request.stay => onward(&mut step, answer.status, next),
                _ => return Ok(answer),
            }
        }
        Err(Error { kind: Kind::Connection, text: "too many redirects".into() })
    }

    /// The answer, and the address that it names instead, if it was asked to stay. `twice`: once more if the connection is lost.
    fn again(
        &mut self,
        request: &Request,
        stop: &dyn Fn(usize) -> bool,
        resolved: Option<&str>,
        twice: bool,
    ) -> Result<(Response, Option<String>), Error> {
        let result = self.once(request, stop, resolved, false);
        match &result {
            Err(e) if e.kind == Kind::Connection && twice => self.once(request, stop, resolved, true),
            _ => result,
        }
    }

    fn once(
        &mut self,
        request: &Request,
        stop: &dyn Fn(usize) -> bool,
        resolved: Option<&str>,
        fresh: bool,
    ) -> Result<(Response, Option<String>), Error> {
        extern "C" fn ask(data: *mut c_void, come: usize) -> c_int {
            // SAFETY: `data` is the pointer to `stop` below.
            c_int::from(unsafe { (*data.cast::<&dyn Fn(usize) -> bool>())(come) })
        }
        let c = |s: &str| {
            CString::new(s).map_err(|_| Error { kind: Kind::BadAddress, text: "a zero byte in the request".into() })
        };
        let method = c(if request.method.is_empty() { "GET" } else { &request.method })?;
        let url = c(&request.url)?;
        let resolved = resolved.map(c).transpose()?;
        let lines = request
            .headers
            .iter()
            // A line break would start another header. "Name;" is how curl sends one without a value.
            .map(|(k, v)| (k.replace(['\r', '\n'], ""), v.replace(['\r', '\n'], "")))
            .map(|(k, v)| if v.is_empty() { c(&format!("{k};")) } else { c(&format!("{k}: {v}")) })
            .collect::<Result<Vec<_>, _>>()?;
        let headers: Vec<_> = lines.iter().map(|l| l.as_ptr()).collect();
        let body = request.body.as_deref().unwrap_or_default();
        let limit = if request.limit == 0 { 64 << 20 } else { request.limit };
        let client = self.open()?;
        let mut stop = stop;
        let mut raw = std::mem::MaybeUninit::<Raw>::zeroed();
        // SAFETY: every pointer outlives the call, and asobi_net_fetch fills `raw` before it returns.
        let (code, mut raw) = unsafe {
            let code = asobi_net_fetch(
                client,
                method.as_ptr(),
                url.as_ptr(),
                headers.as_ptr(),
                headers.len(),
                body.as_ptr().cast(),
                body.len(),
                limit,
                fresh.into(),
                request.stay.into(),
                resolved.as_ref().map_or(std::ptr::null(), |r| r.as_ptr()),
                ask,
                (&raw mut stop).cast(),
                raw.as_mut_ptr(),
            );
            (code, raw.assume_init())
        };
        let result = if code == 0 {
            // SAFETY: a C string from strdup, or null.
            let next = unsafe { string(raw.next_url) };
            let answer = Response {
                status: raw.status as u16,
                headers: parse_headers(&String::from_utf8_lossy(bytes(&raw.headers))),
                body: bytes(&raw.body).to_vec(),
                // SAFETY: a C string from strdup, or null.
                final_url: unsafe { string(raw.final_url) },
            };
            Ok((answer, Some(next).filter(|next| !next.is_empty())))
        } else {
            // SAFETY: client.c ends it with a zero byte.
            let text = format!("{} (curl {code})", unsafe { string(raw.error.as_ptr()) }.trim().replace('\n', ", "));
            Err(Error { kind: if raw.body.full { Kind::TooLarge } else { kind(code) }, text })
        };
        self.last_used = SystemTime::now();
        // SAFETY: filled by asobi_net_fetch, and not used after this.
        unsafe { asobi_net_free(&mut raw) };
        result
    }
}

/// Makes the request for the next address, as curl and browsers do.
fn onward(r: &mut Request, status: u16, next: String) {
    if status == 303 && r.method != "HEAD" || matches!(status, 301 | 302) && r.method == "POST" {
        (r.method, r.body) = ("GET".into(), None);
    }
    let site = |url: &str| url.splitn(4, '/').take(3).collect::<Vec<_>>().join("/").to_ascii_lowercase();
    if site(&r.url) != site(&next) {
        // They are meant for the other site.
        r.headers.retain(|(name, _)| !name.eq_ignore_ascii_case("authorization") && !name.eq_ignore_ascii_case("cookie"));
    }
    r.url = next;
}

fn kind(code: c_int) -> Kind {
    let online = SETTINGS.get().and_then(|s| s.online).is_none_or(|online| online());
    match code {
        -1 => Kind::Cancelled,
        1 | 3 => Kind::BadAddress,
        5 | 6 if online => Kind::NoSuchSite,
        51 | 58 | 60 | 77 | 83 | 90 | 91 => {
            let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            // Before this was written: 1 December 2026.
            if now < 1_796_083_200 { Kind::Clock } else { Kind::Certificate }
        }
        _ if !online => Kind::Offline,
        28 => Kind::Timeout,
        _ => Kind::Connection,
    }
}

fn bytes(b: &Buffer) -> &[u8] {
    if b.data.is_null() {
        return &[];
    }
    // SAFETY: client.c keeps `length` bytes at `data` until asobi_net_free.
    unsafe { std::slice::from_raw_parts(b.data.cast(), b.length) }
}

unsafe fn string(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    CStr::from_ptr(p).to_string_lossy().into_owned()
}

fn parse_headers(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        // curl has unpacked the body already.
        .filter(|(k, _)| !k.eq_ignore_ascii_case("content-encoding") && !k.eq_ignore_ascii_case("content-length"))
        .collect()
}
