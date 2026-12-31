//! The core for the Switch: its memory numbers and connection from ../nx.c, and the two C functions Rust's std needs that
//! newlib lacks. The interface (app/) links this library, and nx.c with it.

#[cfg(not(target_os = "horizon"))]
compile_error!("this library is for the Switch: run switch/build.sh");

use asobi_core::{ffi::set_platform, Platform};
use core::ffi::{c_char, c_int, c_long, c_uint, c_void, CStr};
use std::path::PathBuf;

extern "C" {
    fn asobi_full_memory() -> c_int;
    fn asobi_heap_total() -> usize;
    fn asobi_heap_used() -> usize;
    fn asobi_online() -> c_int;
    fn asobi_address() -> u32;
    fn asobi_own_file() -> *const c_char;
    fn asobi_free_space() -> i64;
    fn asobi_random(out: *mut c_void, length: usize);
}

/// Called by the interface before `asobi_start` (app/src/core.cpp).
#[no_mangle]
pub extern "C" fn asobi_switch_prepare() {
    set_platform(Platform {
        name: if unsafe { asobi_full_memory() } != 0 { "Switch, full memory" } else { "Switch, from the Album" },
        memory_used: || unsafe { asobi_heap_used() },
        memory_total: || unsafe { asobi_heap_total() },
        online: Some(|| unsafe { asobi_online() } != 0),
        address: || Some(unsafe { asobi_address() }.to_ne_bytes()).filter(|a| *a != [0; 4]),
        own_file: || {
            let name = unsafe { asobi_own_file() };
            (!name.is_null()).then(|| PathBuf::from(unsafe { CStr::from_ptr(name) }.to_string_lossy().into_owned()))
        },
        free_space: || u64::try_from(unsafe { asobi_free_space() }).ok(),
    });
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
