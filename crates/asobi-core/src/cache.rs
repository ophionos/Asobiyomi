//! Images on the SD card, so that a cover or page is fetched once. Files may vanish at any time: they can be fetched again.

use crate::{limits::MB, lock, log};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime};

#[derive(Clone)]
pub struct Cache(Arc<Inner>);

struct Inner {
    folder: PathBuf,
    limit: AtomicU64,
    /// Bytes on the card, once they were counted.
    used: Mutex<Option<u64>>,
    /// Bytes written since, by threads that found another one counting: that takes a while, and pictures must not wait for it.
    added: AtomicU64,
}

/// A file's name from what identifies the image.
pub fn key(parts: &[&str]) -> String {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update((part.len() as u64).to_le_bytes());
        hash.update(part);
    }
    hash.finalize()[..16].iter().map(|b| format!("{b:02x}")).collect()
}

impl Cache {
    pub fn new(folder: &Path, limit: u64) -> Cache {
        Cache(Arc::new(Inner { folder: folder.into(), limit: limit.into(), used: Mutex::new(None), added: AtomicU64::new(0) }))
    }

    /// Folders with thousands of files are slow on the card.
    fn path(&self, key: &str) -> PathBuf {
        self.0.folder.join(&key[..1]).join(key)
    }

    pub fn get(&self, key: &str) -> Option<Vec<u8>> {
        std::fs::read(self.path(key)).ok().filter(|b| !b.is_empty())
    }

    pub fn has(&self, key: &str) -> bool {
        self.path(key).metadata().is_ok_and(|m| m.len() > 0)
    }

    /// Never waits for the card to confirm: a damaged image is fetched again.
    pub fn put(&self, key: &str, bytes: &[u8]) -> std::io::Result<()> {
        let path = self.path(key);
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let new = path.with_extension("new");
        std::fs::write(&new, bytes)?;
        let _ = std::fs::remove_file(&path);
        std::fs::rename(&new, &path)?;
        self.0.added.fetch_add(bytes.len() as u64, Relaxed);
        if let Ok(mut used) = self.0.used.try_lock() {
            self.count(&mut used);
        }
        Ok(())
    }

    fn count(&self, used: &mut Option<u64>) -> u64 {
        let added = self.0.added.swap(0, Relaxed);
        let now = used.map_or_else(|| self.files().iter().map(|f| f.2).sum(), |u| u + added);
        let now = if now > self.0.limit.load(Relaxed) { self.make_room() } else { now };
        *used = Some(now);
        now
    }

    /// Removes the oldest at once if there is less room than before.
    pub fn set_limit(&self, limit: u64) {
        self.0.limit.store(limit, Relaxed);
        self.count(&mut lock(&self.0.used));
    }

    pub fn used(&self) -> u64 {
        self.count(&mut lock(&self.0.used))
    }

    pub fn clear(&self) {
        let mut used = lock(&self.0.used);
        for (_, path, _) in self.files() {
            let _ = std::fs::remove_file(path);
        }
        self.0.added.store(0, Relaxed);
        *used = Some(0);
    }

    /// Removes the oldest until a fifth is free.
    fn make_room(&self) -> u64 {
        let name = self.0.folder.file_name().unwrap_or_default().to_string_lossy();
        log::line(&format!("cache {name}: full, making room"));
        let start = Instant::now();
        let mut files = self.files();
        files.sort();
        let count = files.len();
        let mut used: u64 = files.iter().map(|f| f.2).sum();
        for (_, path, size) in files {
            if used <= self.0.limit.load(Relaxed) / 5 * 4 {
                break;
            }
            if std::fs::remove_file(path).is_ok() {
                used -= size;
            }
        }
        log::line(&format!("cache {name}: {} MB left of {count} files, {} ms", used / MB as u64, start.elapsed().as_millis()));
        used
    }

    fn files(&self) -> Vec<(SystemTime, PathBuf, u64)> {
        let entries = |folder: &Path| std::fs::read_dir(folder).into_iter().flatten().flatten();
        entries(&self.0.folder)
            .flat_map(|folder| entries(&folder.path()))
            .filter_map(|file| {
                let about = file.metadata().ok()?;
                Some((about.modified().unwrap_or(SystemTime::UNIX_EPOCH), file.path(), about.len()))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_keeps_within_its_limit() {
        let folder = std::env::temp_dir().join(format!("asobi-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let cache = Cache::new(&folder, 1000);
        for i in 0..50 {
            cache.put(&key(&["page", &i.to_string()]), &[i; 90]).unwrap();
            assert!(cache.used() <= 1000);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(cache.get(&key(&["page", "49"])).unwrap(), [49; 90]);
        assert!(cache.get(&key(&["page", "0"])).is_none());
        // As after a restart.
        let again = Cache::new(&folder, 1000);
        assert_eq!(again.used(), cache.used());
        // Less room: the oldest go at once.
        again.set_limit(400);
        assert!(again.used() <= 400 && again.used() > 0);
        assert!(again.get(&key(&["page", "49"])).is_some());
        again.clear();
        assert_eq!((again.used(), again.get(&key(&["page", "49"]))), (0, None));
        assert_ne!(key(&["ab", "c"]), key(&["a", "bc"]));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
