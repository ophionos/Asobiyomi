//! The C interface. app/src/asobi_core.h describes it for C++.

use crate::{lock, log, Core, Platform};
use std::ffi::{c_char, c_int, CStr, CString};
use std::path::Path;
use std::sync::Mutex;

static CORE: Mutex<Option<Core>> = Mutex::new(None);
static PLATFORM: Mutex<Option<Platform>> = Mutex::new(None);

/// For switch/core, before `asobi_start`. Without it the core behaves as on a PC.
pub fn set_platform(platform: Platform) {
    *lock(&PLATFORM) = Some(platform);
}

/// # Safety
/// `text` is null or ends with a zero byte.
unsafe fn string(text: *const c_char) -> String {
    if text.is_null() { String::new() } else { CStr::from_ptr(text).to_string_lossy().into_owned() }
}

/// Returns 1 if the core runs.
///
/// # Safety
/// `dir` is null or ends with a zero byte.
#[no_mangle]
pub unsafe extern "C" fn asobi_start(dir: *const c_char) -> c_int {
    let dir = string(dir);
    let platform = lock(&PLATFORM).unwrap_or_default();
    let _ = std::fs::create_dir_all(&dir);
    crate::last_run::shorten_log(Path::new(&dir));
    log::open(&Path::new(&dir).join("log.txt"));
    log::line(&format!(
        "\nAsobiyomi {} on {}, clock {}, {} KB of {} MB in use",
        crate::VERSION,
        platform.name,
        asobi_db::now_ms() / 1000,
        (platform.memory_used)() >> 10,
        (platform.memory_total)() >> 20
    ));
    match Core::start(Path::new(&dir), platform) {
        Ok(core) => {
            *lock(&CORE) = Some(core);
            1
        }
        Err(e) => {
            log::line(&format!("FAILED the core could not start: {e}"));
            0
        }
    }
}

/// Cancels what is running, waits for it, and closes the log. Harmless when nothing runs.
#[no_mangle]
pub extern "C" fn asobi_stop() {
    let core = lock(&CORE).take();
    if core.is_some() {
        drop(core);
        let used = lock(&PLATFORM).unwrap_or_default().memory_used;
        log::line(&format!("core stopped, {} KB in use", used() >> 10));
        log::close();
    }
}

/// Returns the request's number, or 0 when the core doesn't run.
///
/// # Safety
/// `json` is null or ends with a zero byte.
#[no_mangle]
pub unsafe extern "C" fn asobi_request(json: *const c_char) -> u64 {
    lock(&CORE).as_ref().map_or(0, |core| core.request(&string(json)))
}

#[no_mangle]
pub extern "C" fn asobi_cancel(id: u64) {
    if let Some(core) = lock(&CORE).as_ref() {
        core.cancel(id);
    }
}

/// The next event as JSON, or null. Give it back with `asobi_free_event`.
#[no_mangle]
pub extern "C" fn asobi_next_event() -> *mut c_char {
    let event = lock(&CORE).as_ref().and_then(Core::next_event);
    // JSON writes a zero byte as \u0000, so this never fails.
    event.and_then(|e| CString::new(e).ok()).map_or(std::ptr::null_mut(), CString::into_raw)
}

/// # Safety
/// `event` is null or came from `asobi_next_event`, and is not used again.
#[no_mangle]
pub unsafe extern "C" fn asobi_free_event(event: *mut c_char) {
    if !event.is_null() {
        drop(CString::from_raw(event));
    }
}

/// The data that came with an event, or null. Its size is in the event. Give it back with `asobi_free_bytes`.
#[no_mangle]
pub extern "C" fn asobi_take_bytes(id: u64) -> *mut u8 {
    let bytes = lock(&CORE).as_ref().and_then(|core| core.take_bytes(id)).filter(|b| !b.is_empty());
    bytes.map_or(std::ptr::null_mut(), |b| Box::into_raw(b.into_boxed_slice()).cast())
}

/// # Safety
/// `bytes` is null or came from `asobi_take_bytes`, `size` is what its event said, and it is not used again.
#[no_mangle]
pub unsafe extern "C" fn asobi_free_bytes(bytes: *mut u8, size: usize) {
    if !bytes.is_null() {
        drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(bytes, size)));
    }
}

/// How far a login in a browser is: 0 before the browser has asked for anything, 1 while it is used, 2 after the end (login.rs).
#[no_mangle]
pub extern "C" fn asobi_login_state() -> c_int {
    crate::login::STATE.load(std::sync::atomic::Ordering::Relaxed)
}

/// A line from the interface for log.txt.
///
/// # Safety
/// `text` is null or ends with a zero byte.
#[no_mangle]
pub unsafe extern "C" fn asobi_log(text: *const c_char) {
    log::line(&string(text));
}
