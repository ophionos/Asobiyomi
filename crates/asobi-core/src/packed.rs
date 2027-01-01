//! A chapter in a RAR, 7z or tar file. None of them can be read from the middle as a zip can: to get to a page, all files before it are passed.
//! In some, passing a file means to unpack it. Then the pages on the way are kept on the card, so that nobody waits for them twice.

use crate::limits::{PACKED_FILES, UNPACKED, UNPACKED_KEPT};
use crate::epub::LOCKED;
use crate::local::{is_page, missing, UNREADABLE};
use crate::{log, network, Fail};
use asobi_archive::{kind, Archive, Fault, Kind};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::path::{Path, PathBuf};

pub(crate) struct Packed {
    path: PathBuf,
    kind: Kind,
    /// After `names`: each one's number among all files.
    pages: HashMap<String, usize>,
    /// Where pages are kept. None: nowhere.
    kept: Option<Kept>,
    /// What is being read, and the number of the file that comes next in it.
    now: Option<(Archive, usize)>,
}

struct Kept {
    folder: PathBuf,
    pages: HashSet<usize>,
    bytes: u64,
    /// No more: the limit is reached, or the card is full.
    full: bool,
}

fn fail(fault: Fault) -> Fail {
    match fault {
        Fault::Locked => LOCKED,
        Fault::Memory => "file_memory",
        Fault::Stopped => "cancelled",
        Fault::TooLarge | Fault::Broken => UNREADABLE,
    }
    .into()
}

impl Packed {
    /// Gives the file back if it is of another kind: the console can't have a second handle of one that is open (`try_clone`).
    /// Looks only at the first file in it: a RAR has no list, and the way through all of it takes time.
    pub fn open(path: &Path, mut file: File) -> Result<Result<Packed, File>, Fail> {
        let Some(kind) = kind(&mut file).map_err(|_| UNREADABLE)? else { return Ok(Err(file)) };
        let mut archive = Archive::new(file);
        let locked = archive.next().map_err(fail)?.ok_or(UNREADABLE)?.locked;
        if locked {
            return Err(LOCKED.into());
        }
        Ok(Ok(Packed { path: path.into(), kind, pages: HashMap::new(), kept: None, now: None }))
    }

    /// Keeps pages in a folder, which goes when this does.
    pub fn keep(&mut self, folder: PathBuf) {
        self.kept = (self.kind != Kind::Loose).then(|| Kept { folder, pages: HashSet::new(), bytes: 0, full: false });
    }

    /// The names of the pictures in it, as they come.
    pub fn names(&mut self) -> Result<Vec<String>, Fail> {
        let all = if self.kind == Kind::SolidRar {
            asobi_archive::names(self.file()?, PACKED_FILES).map_err(|_| UNREADABLE)?
        } else {
            let mut archive = Archive::new(self.file()?);
            let mut names = Vec::new();
            while let Some(entry) = archive.next().map_err(fail)? {
                names.push(entry.name.clone());
                if network::stopped() {
                    return Err("cancelled".into());
                }
                if names.len() > PACKED_FILES {
                    return Err(UNREADABLE.into());
                }
            }
            names
        };
        self.pages = all.into_iter().enumerate().filter(|(_, name)| is_page(name)).map(|(i, name)| (name, i)).collect();
        Ok(self.pages.keys().cloned().collect())
    }

    fn file(&self) -> Result<File, Fail> {
        File::open(&self.path).map_err(missing)
    }

    /// One of the pages. Those on the way to it are kept, if passing them means to unpack them.
    pub fn read(&mut self, name: &str, most: u64) -> Result<Vec<u8>, Fail> {
        let wanted = *self.pages.get(name).ok_or("not_found")?;
        if let Some(bytes) = self.kept.as_ref().and_then(|k| k.read(wanted)) {
            return Ok(bytes);
        }
        let (mut archive, mut next) = match self.now.take().filter(|(_, next)| *next <= wanted) {
            Some(now) => now,
            None => (Archive::new(self.file()?), 0),
        };
        let mut left = UNPACKED;
        loop {
            // Here, and not in the middle of a page, so that it can go on later.
            if network::stopped() {
                self.now = Some((archive, next));
                return Err("cancelled".into());
            }
            archive.next().map_err(fail)?.ok_or("not_found")?;
            let here = next;
            next += 1;
            if here == wanted {
                let mut bytes = Vec::new();
                archive.unpack(most, &|| true, |piece| bytes.extend_from_slice(piece)).map_err(fail)?;
                self.keep_page(here, &bytes);
                self.now = Some((archive, next));
                return Ok(bytes);
            }
            if self.kind == Kind::Loose {
                continue;
            }
            // Passed by hand: libarchive would do it without a limit, and without listening to anyone.
            let keeps = self.kept.as_ref().is_some_and(|k| !k.full && !k.pages.contains(&here)) && self.pages.values().any(|p| *p == here);
            let mut bytes = Vec::new();
            let passed = if keeps {
                archive.unpack(most.min(left), &|| true, |piece| bytes.extend_from_slice(piece))
            } else {
                archive.unpack(left, &|| !network::stopped(), |_| ())
            };
            match passed {
                Ok(size) => left -= size,
                // That is a matter for who wants that page.
                Err(Fault::Broken) => continue,
                Err(fault) => return Err(fail(fault)),
            }
            if keeps {
                self.keep_page(here, &bytes);
            }
        }
    }

    fn keep_page(&mut self, number: usize, bytes: &[u8]) {
        if let Some(kept) = self.kept.as_mut().filter(|k| !k.full) {
            kept.add(number, bytes);
        }
    }
}

impl Kept {
    fn file(&self, number: usize) -> PathBuf {
        self.folder.join(number.to_string())
    }

    fn read(&self, number: usize) -> Option<Vec<u8>> {
        self.pages.contains(&number).then(|| std::fs::read(self.file(number)).ok())?
    }

    /// If that fails, it goes on without.
    fn add(&mut self, number: usize, bytes: &[u8]) {
        let written = std::fs::create_dir_all(&self.folder).and_then(|()| std::fs::write(self.file(number), bytes));
        match written {
            Ok(()) => {
                self.pages.insert(number);
                self.bytes += bytes.len() as u64;
                self.full = self.bytes >= UNPACKED_KEPT;
            }
            Err(e) => {
                log::line(&format!("an unpacked page wasn't kept: {e}"));
                let _ = std::fs::remove_file(self.file(number));
                self.full = true;
            }
        }
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        for page in &self.pages {
            let _ = std::fs::remove_file(self.file(*page));
        }
        if !self.pages.is_empty() {
            let _ = std::fs::remove_dir(&self.folder);
        }
    }
}
