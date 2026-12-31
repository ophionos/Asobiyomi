//! log.txt: for us, not for the user, so it is in English and in the code (docs/specs/languages.md).

use crate::lock;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

static FILE: Mutex<Option<File>> = Mutex::new(None);

/// Later lines go to the end of this file. Panics too.
pub fn open(path: &Path) {
    *lock(&FILE) = OpenOptions::new().create(true).append(true).open(path).ok();
    std::panic::set_hook(Box::new(|info| line(&format!("PANIC {info}"))));
}

pub fn close() {
    *lock(&FILE) = None;
}

/// One line, written out at once so that a crash doesn't lose it.
pub fn line(text: &str) {
    println!("{text}");
    if let Some(f) = lock(&FILE).as_mut() {
        let _ = writeln!(f, "{text}");
        let _ = f.flush();
    }
}
