//! The core for the Switch: its network and memory numbers from ../nx.c, and the two C functions Rust's std needs that
//! newlib lacks. The interface (app/) links this library, and nx.c with it.

#[cfg(not(target_os = "horizon"))]
compile_error!("this library is for the Switch: run switch/build.sh");

use asobi_core::{ffi::set_platform, Platform};
use asobi_engine::{Host, HttpRequest, HttpResponse};
use core::ffi::{c_char, c_int, c_long, c_uint, c_void};
use std::ffi::{CStr, CString};

#[repr(C)]
struct Buffer {
    data: *mut c_char,
    length: usize,
    capacity: usize,
    limit: usize,
}

/// Must match nx.c. 256 is CURL_ERROR_SIZE.
#[repr(C)]
struct Response {
    status: c_long,
    body: Buffer,
    headers: Buffer,
    final_url: *mut c_char,
    error: [c_char; 256],
}

extern "C" {
    fn asobi_full_memory() -> c_int;
    fn asobi_heap_total() -> usize;
    fn asobi_heap_used() -> usize;
    fn asobi_random(out: *mut c_void, length: usize);
    fn asobi_http(
        method: *const c_char,
        url: *const c_char,
        headers: *const *const c_char,
        header_count: usize,
        body: *const c_char,
        body_length: usize,
        out: *mut Response,
    ) -> c_int;
    fn asobi_http_free(r: *mut Response);
}

/// Called by the interface before `asobi_start` (app/src/core.cpp).
#[no_mangle]
pub extern "C" fn asobi_switch_prepare() {
    set_platform(Platform {
        name: if unsafe { asobi_full_memory() } != 0 { "Switch, full memory" } else { "Switch, from the Album" },
        memory_used: || unsafe { asobi_heap_used() },
        memory_total: || unsafe { asobi_heap_total() },
        network: Some(|| Box::new(Network)),
    });
}

/// The real network, through the console's curl.
struct Network;

impl Host for Network {
    fn http(&mut self, request: &HttpRequest) -> Result<HttpResponse, String> {
        let c = |s: &str| CString::new(s).map_err(|_| "a request has a zero byte in it".to_string());
        let (method, url) = (c(&request.method)?, c(&request.url)?);
        let lines = request
            .headers
            .iter()
            // "Name;" is how curl sends a header without a value.
            .map(|(k, v)| if v.is_empty() { c(&format!("{k};")) } else { c(&format!("{k}: {v}")) })
            .collect::<Result<Vec<_>, _>>()?;
        let headers: Vec<_> = lines.iter().map(|l| l.as_ptr()).collect();
        let body = request.body.as_deref().unwrap_or_default();
        let mut raw = std::mem::MaybeUninit::<Response>::zeroed();
        // SAFETY: every pointer outlives the call, and asobi_http fills `raw` completely before it returns.
        let mut r = unsafe {
            let code = asobi_http(
                method.as_ptr(),
                url.as_ptr(),
                headers.as_ptr(),
                headers.len(),
                body.as_ptr().cast(),
                body.len(),
                raw.as_mut_ptr(),
            );
            (code, raw.assume_init())
        };
        let result = if r.0 == 0 {
            Ok(HttpResponse {
                status: r.1.status as u16,
                headers: parse_headers(&String::from_utf8_lossy(bytes(&r.1.headers))),
                body: bytes(&r.1.body).to_vec(),
                final_url: unsafe { string(r.1.final_url) },
            })
        } else {
            Err(format!("{} (curl {})", unsafe { string(r.1.error.as_ptr()) }, r.0))
        };
        unsafe { asobi_http_free(&mut r.1) };
        result
    }
}

fn bytes(b: &Buffer) -> &[u8] {
    if b.data.is_null() {
        return &[];
    }
    // SAFETY: nx.c keeps `length` bytes at `data` until asobi_http_free.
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

// ---- What std and the getrandom crate look for ----

#[no_mangle]
unsafe extern "C" fn getrandom(buf: *mut c_void, length: usize, _flags: c_uint) -> isize {
    asobi_random(buf, length);
    length as isize
}

/// `sysconf(3)` with newlib's numbers: the page size, and the cores an application may use.
#[no_mangle]
extern "C" fn sysconf(name: c_int) -> c_long {
    match name {
        8 => 0x1000,
        9 | 10 => 3,
        _ => -1,
    }
}

#[no_mangle]
unsafe extern "Rust" fn __getrandom_v03_custom(dest: *mut u8, length: usize) -> Result<(), getrandom::Error> {
    asobi_random(dest.cast(), length);
    Ok(())
}
