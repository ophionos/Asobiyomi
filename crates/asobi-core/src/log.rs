//! log.txt: for us, not for the user, so it is in English and in the code (docs/specs/languages.md).

use crate::lock;
use std::collections::BTreeSet;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// While the user reads incognito, the log leaves out what is opened.
static WITHOUT_NAMES: AtomicBool = AtomicBool::new(false);

/// Extensions whose names are left out always.
static UNNAMED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

pub(crate) const HIDDEN: &str = "(incognito)";

static FILE: Mutex<Option<(File, PathBuf)>> = Mutex::new(None);

fn append(path: &Path) -> Option<(File, PathBuf)> {
    Some((OpenOptions::new().create(true).append(true).open(path).ok()?, path.into()))
}

/// Later lines go to the end of this file. Panics too.
pub fn open(path: &Path) {
    *lock(&FILE) = append(path);
    std::panic::set_hook(Box::new(|info| line(&format!("PANIC {info}"))));
}

pub fn close() {
    *lock(&FILE) = None;
}

/// The last bytes of a log. The console can't read a file that is open for writing, so the one in use is closed meanwhile, and lines wait.
pub(crate) fn last(path: &Path, most: u64) -> io::Result<Vec<u8>> {
    let mut open = lock(&FILE);
    let in_use = open.take_if(|(_, p)| p == path).is_some();
    let read = (|| {
        let mut file = File::open(path)?;
        let size = file.metadata()?.len();
        file.seek(SeekFrom::Start(size.saturating_sub(most)))?;
        let mut bytes = Vec::new();
        file.take(most).read_to_end(&mut bytes)?;
        Ok(bytes)
    })();
    if in_use {
        *open = append(path);
    }
    read
}

pub fn leave_names_out(on: bool) {
    WITHOUT_NAMES.store(on, Ordering::Relaxed);
}

pub(crate) fn leave_out(packages: impl Iterator<Item = String>) {
    *lock(&UNNAMED) = packages.collect();
}

/// A name of something that was opened, such as an extension's package, or words from a site: for a line, unless names are left out.
/// Words about an extension that is incognito by itself need `App::named_of`.
pub fn named(name: &str) -> &str {
    if WITHOUT_NAMES.load(Ordering::Relaxed) || lock(&UNNAMED).contains(name) { HIDDEN } else { name }
}

/// One line, written out at once so that a crash doesn't lose it.
pub fn line(text: &str) {
    println!("{text}");
    if let Some((f, _)) = lock(&FILE).as_mut() {
        let _ = writeln!(f, "{text}");
        let _ = f.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_on_after_it_was_read() {
        let path = std::env::temp_dir().join(format!("asobi-log-{}.txt", std::process::id()));
        *lock(&FILE) = append(&path);
        line("the first line");
        assert!(last(&path, 1000).unwrap().ends_with(b"the first line\n"));
        line("the second");
        assert!(last(&path, 11).unwrap().ends_with(b"the second\n"));
        close();
        std::fs::remove_file(&path).unwrap();
    }
}
