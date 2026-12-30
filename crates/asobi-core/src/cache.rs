//! Images on the SD card, so that a cover or page is fetched once. Files may vanish at any time: they can be fetched again.

use crate::lock;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

#[derive(Clone)]
pub struct Cache(Arc<Inner>);

struct Inner {
    folder: PathBuf,
    limit: u64,
    /// Bytes on the card, once they were counted.
    used: Mutex<Option<u64>>,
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
        Cache(Arc::new(Inner { folder: folder.into(), limit, used: Mutex::new(None) }))
    }

    /// Folders with thousands of files are slow on the card.
    fn path(&self, key: &str) -> PathBuf {
        self.0.folder.join(&key[..1]).join(key)
    }

    pub fn get(&self, key: &str) -> Option<Vec<u8>> {
        std::fs::read(self.path(key)).ok().filter(|b| !b.is_empty())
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
        let mut used = lock(&self.0.used);
        let now = used.map_or_else(|| self.files().iter().map(|f| f.2).sum(), |u| u + bytes.len() as u64);
        *used = Some(if now > self.0.limit { self.make_room() } else { now });
        Ok(())
    }

    pub fn used(&self) -> u64 {
        *lock(&self.0.used).get_or_insert_with(|| self.files().iter().map(|f| f.2).sum())
    }

    pub fn clear(&self) {
        let mut used = lock(&self.0.used);
        for (_, path, _) in self.files() {
            let _ = std::fs::remove_file(path);
        }
        *used = Some(0);
    }

    /// Removes the oldest until a fifth is free.
    fn make_room(&self) -> u64 {
        let mut files = self.files();
        files.sort();
        let mut used: u64 = files.iter().map(|f| f.2).sum();
        for (_, path, size) in files {
            if used <= self.0.limit / 5 * 4 {
                break;
            }
            if std::fs::remove_file(path).is_ok() {
                used -= size;
            }
        }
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
        again.clear();
        assert_eq!((again.used(), again.get(&key(&["page", "49"]))), (0, None));
        assert_ne!(key(&["ab", "c"]), key(&["a", "bc"]));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
