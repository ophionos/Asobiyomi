//! The library: SQLite in one file, as docs/specs/library.md describes it. The core's thread owns it; nothing else opens it.

mod backups;
mod categories;
mod chromium;
mod downloads;
mod groups;
mod library;
mod moving;
mod personal;
pub mod proto;
mod tracking;
pub mod vfs;
pub use backups::*;
pub use categories::*;
pub use chromium::*;
pub use downloads::*;
pub use groups::*;
pub use library::*;
pub use moving::*;
pub use personal::*;
pub use tracking::*;

pub use rusqlite::Connection;
use rusqlite::OpenFlags;
use std::ffi::CStr;
use std::path::{Path, PathBuf};

/// The number of the source for the reader's own files, as in Mihon. No extension belongs to it, and nothing of it is downloaded.
pub const LOCAL: i64 = 0;

pub type Error = rusqlite::Error;
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Each step brings the tables from one version to the next. Never change one that was released: add another.
pub(crate) const MIGRATIONS: &[&str] = &[
    include_str!("v1.sql"),
    include_str!("v2.sql"),
    include_str!("v3.sql"),
    include_str!("v4.sql"),
    include_str!("v5.sql"),
    include_str!("v6.sql"),
    include_str!("v7.sql"),
    include_str!("v8.sql"),
];
/// The step that knows hidden groups.
const HIDDEN_GROUPS: usize = 7;
/// The step that knows notes.
const NOTES: usize = 8;

/// What happened while opening, if the user should hear of it.
#[derive(Debug, PartialEq)]
pub enum Opened {
    Normally,
    /// The old file couldn't be read. It is here now, and the library is empty.
    PutAside(PathBuf),
}

/// Opens a database through our file code, with the settings that keep it whole when the power goes (D21).
///
/// WAL: a change is first added to the end of a second file, each part with a checksum, and `synchronous=FULL` waits until it is
/// safely there. Exclusive: that file's index is in our memory, not shared with other programs.
pub fn connect(path: &str, vfs: &CStr) -> Result<Connection> {
    vfs::register_real();
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let db = Connection::open_with_flags_and_vfs(path, flags, vfs)?;
    db.execute_batch("PRAGMA locking_mode=EXCLUSIVE; PRAGMA temp_store=MEMORY; PRAGMA foreign_keys=ON; PRAGMA cache_size=-4096;")?;
    let mode: String = db.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
    debug_assert_eq!(mode, "wal");
    db.execute_batch("PRAGMA synchronous=FULL;")?;
    Ok(db)
}

fn version(db: &Connection) -> Result<usize> {
    db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0)).map(|v| v as usize)
}

fn beside(path: &Path, ending: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(ending);
    name.into()
}

impl Library {
    /// Opens the library, or makes an empty one. Brings an older one up to date, after copying it to `<path>.bak`.
    pub fn open(path: &Path) -> Result<(Library, Opened)> {
        Self::open_with(path, MIGRATIONS)
    }

    pub(crate) fn open_with(path: &Path, steps: &[&str]) -> Result<(Library, Opened)> {
        match Self::try_open(path, steps) {
            Ok(library) => Ok((library, Opened::Normally)),
            Err(e) if unreadable(&e) => {
                let stamp = now_ms() / 1000;
                let aside = beside(path, &format!(".broken-{stamp}"));
                std::fs::rename(path, &aside).map_err(|_| e)?;
                // Belongs to the broken file.
                let _ = std::fs::rename(beside(path, "-wal"), beside(&aside, "-wal"));
                Ok((Self::try_open(path, steps)?, Opened::PutAside(aside)))
            }
            Err(e) => Err(e),
        }
    }

    fn try_open(path: &Path, steps: &[&str]) -> Result<Library> {
        let name = path.to_string_lossy();
        let mut db = connect(&name, vfs::NAME)?;
        let found = version(&db)?;
        if found > steps.len() {
            return Err(Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CANTOPEN),
                Some(format!("made by a newer app: version {found}")),
            ));
        }
        if found < steps.len() {
            if found > 0 {
                // Closing writes everything into the one file. The console can't read a file that is open for writing.
                db.close().map_err(|(_, e)| e)?;
                let new = beside(path, ".bak.new");
                let copied = copy(path, &new)
                    .and_then(|_| {
                        let _ = std::fs::remove_file(beside(path, ".bak"));
                        std::fs::rename(&new, beside(path, ".bak"))
                    });
                if let Err(e) = copied {
                    return Err(Error::SqliteFailure(
                        rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL),
                        Some(format!("no copy before the update: {e}")),
                    ));
                }
                db = connect(&name, vfs::NAME)?;
            }
            migrate(&mut db, steps)?;
        }
        Ok(Library { db })
    }
}

/// `std::fs::copy` also copies the permissions, which the Switch can't: it fails there before the first byte.
fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    let (mut from, mut to) = (std::fs::File::open(from)?, std::fs::File::create(to)?);
    let expected = from.metadata()?.len();
    if std::io::copy(&mut from, &mut to)? != expected {
        return Err(std::io::ErrorKind::UnexpectedEof.into());
    }
    to.sync_all()
}

/// Runs the missing steps, all or none.
pub(crate) fn migrate(db: &mut Connection, steps: &[&str]) -> Result<()> {
    let found = version(db)?;
    let change = db.transaction()?;
    for step in &steps[found..] {
        change.execute_batch(step)?;
    }
    if found < HIDDEN_GROUPS && steps.len() >= HIDDEN_GROUPS {
        groups_from_leftovers(&change)?;
    }
    if found < NOTES && steps.len() >= NOTES {
        notes_from_leftovers(&change)?;
    }
    change.pragma_update(None, "user_version", steps.len() as i64)?;
    change.commit()
}

fn unreadable(e: &Error) -> bool {
    use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
    matches!(e.sqlite_error_code(), Some(DatabaseCorrupt | NotADatabase))
}

/// Milliseconds since 1970.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}
