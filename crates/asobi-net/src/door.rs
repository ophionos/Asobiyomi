//! A small web server for one page (door.c).

use core::ffi::{c_char, c_int, c_void};
use std::ptr::NonNull;

extern "C" {
    fn asobi_door_open(address: *const u8, port: *mut u16) -> *mut c_void;
    fn asobi_door_look(door: *mut c_void, text: *mut *const c_char, length: *mut usize) -> c_int;
    fn asobi_door_answer(door: *mut c_void, which: c_int, text: *const c_char, length: usize);
    fn asobi_door_close(door: *mut c_void);
}

pub struct Door {
    raw: NonNull<c_void>,
    pub port: u16,
}

// SAFETY: it belongs to no thread, and `&mut self` lets one at a time use it.
unsafe impl Send for Door {}

impl Door {
    /// Port 0: any that is free. The text says why it can't be opened.
    pub fn open(address: [u8; 4], mut port: u16) -> Result<Door, String> {
        // SAFETY: four bytes and a number, which it only uses during the call.
        let raw = NonNull::new(unsafe { asobi_door_open(address.as_ptr(), &mut port) });
        raw.map(|raw| Door { raw, port }).ok_or_else(|| std::io::Error::last_os_error().to_string())
    }

    /// Doesn't wait. Answers the next request that is there with what `answer` makes of it, the whole of what a browser sent.
    /// An error means that the door is of no use any more, as after sleep.
    pub fn look(&mut self, answer: impl FnOnce(&str) -> String) -> Result<(), ()> {
        let (mut text, mut length) = (std::ptr::null(), 0);
        // SAFETY: `raw` is from asobi_door_open. The text stays as it is until the answer.
        unsafe {
            match asobi_door_look(self.raw.as_ptr(), &mut text, &mut length) {
                -2 => Err(()),
                -1 => Ok(()),
                which => {
                    let said = answer(&String::from_utf8_lossy(std::slice::from_raw_parts(text.cast(), length)));
                    asobi_door_answer(self.raw.as_ptr(), which, said.as_ptr().cast(), said.len());
                    Ok(())
                }
            }
        }
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        // SAFETY: from asobi_door_open, and gone from here.
        unsafe { asobi_door_close(self.raw.as_ptr()) };
    }
}
