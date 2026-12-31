//! log.txt: for us, not for the user, so it is in English and in the code (docs/specs/languages.md).

use crate::lock;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// While the user reads incognito, the log leaves out what is opened.
static WITHOUT_NAMES: AtomicBool = AtomicBool::new(false);

static FILE: Mutex<Option<File>> = Mutex::new(None);

/// Later lines go to the end of this file. Panics too.
pub fn open(path: &Path) {
    *lock(&FILE) = OpenOptions::new().create(true).append(true).open(path).ok();
    std::panic::set_hook(Box::new(|info| line(&format!("PANIC {info}"))));
}

pub fn close() {
    *lock(&FILE) = None;
}

pub fn leave_names_out(on: bool) {
    WITHOUT_NAMES.store(on, Ordering::Relaxed);
}

/// A name of something that was opened, or words from a site: for a line, unless names are left out.
pub fn named(name: &str) -> &str {
    if WITHOUT_NAMES.load(Ordering::Relaxed) { "(incognito)" } else { name }
}

/// One line, written out at once so that a crash doesn't lose it.
pub fn line(text: &str) {
    println!("{text}");
    if let Some(f) = lock(&FILE).as_mut() {
        let _ = writeln!(f, "{text}");
        let _ = f.flush();
    }
}
