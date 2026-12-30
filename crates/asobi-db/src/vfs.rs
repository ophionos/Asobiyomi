//! How SQLite reaches files: through [`Disk`], the same code on a PC and on the Switch.
//!
//! SQLite's own file code needs file locks and memory-mapped files, which the Switch doesn't have. Ours leaves out both, so
//! **a database may be open only once at a time**; `lib.rs` opens it with the settings that need neither (D21). A test puts
//! another `Disk` below it and cuts the power at every possible moment.

use rusqlite::ffi::*;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::Once;

/// An open file. Every offset is from its start.
pub trait Handle {
    /// Reads as much as there is, up to the buffer's length.
    fn read(&mut self, at: u64, into: &mut [u8]) -> io::Result<usize>;
    fn write(&mut self, at: u64, data: &[u8]) -> io::Result<()>;
    fn set_len(&mut self, len: u64) -> io::Result<()>;
    fn len(&mut self) -> io::Result<u64>;
    /// Returns once everything written is safe from a power cut.
    fn sync(&mut self) -> io::Result<()>;
}

pub trait Disk: Send + Sync {
    fn open(&self, path: &str, create: bool) -> io::Result<Box<dyn Handle>>;
    fn delete(&self, path: &str) -> io::Result<()>;
    fn exists(&self, path: &str) -> bool;
}

struct RealDisk;

impl Handle for std::fs::File {
    fn read(&mut self, at: u64, into: &mut [u8]) -> io::Result<usize> {
        self.seek(SeekFrom::Start(at))?;
        let mut done = 0;
        while done < into.len() {
            match Read::read(self, &mut into[done..]) {
                Ok(0) => break,
                Ok(n) => done += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(done)
    }
    fn write(&mut self, at: u64, data: &[u8]) -> io::Result<()> {
        self.seek(SeekFrom::Start(at))?;
        self.write_all(data)
    }
    fn set_len(&mut self, len: u64) -> io::Result<()> {
        std::fs::File::set_len(self, len)
    }
    fn len(&mut self) -> io::Result<u64> {
        self.seek(SeekFrom::End(0))
    }
    fn sync(&mut self) -> io::Result<()> {
        self.sync_all()
    }
}

impl Disk for RealDisk {
    fn open(&self, path: &str, create: bool) -> io::Result<Box<dyn Handle>> {
        let file = std::fs::OpenOptions::new().read(true).write(true).create(create).truncate(false).open(path)?;
        Ok(Box::new(file))
    }
    fn delete(&self, path: &str) -> io::Result<()> {
        std::fs::remove_file(path)
    }
    fn exists(&self, path: &str) -> bool {
        Path::new(path).exists()
    }
}

/// The name under which [`crate::Library`] asks for the real disk.
pub const NAME: &CStr = c"asobi";

#[cfg(target_os = "horizon")]
extern "C" {
    /// switch/sqlite_locks.c
    fn asobi_sqlite_locks() -> c_int;
}

/// SQLite calls this while it starts, instead of its own file code (`SQLITE_OS_OTHER`, set in switch/env.sh). It doesn't start
/// without a disk.
#[cfg(target_os = "horizon")]
#[no_mangle]
extern "C" fn sqlite3_os_init() -> c_int {
    register(NAME, Box::new(RealDisk));
    SQLITE_OK
}
#[cfg(target_os = "horizon")]
#[no_mangle]
extern "C" fn sqlite3_os_end() -> c_int {
    SQLITE_OK
}

pub(crate) fn register_real() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        #[cfg(target_os = "horizon")]
        // SAFETY: nothing has used SQLite yet: only `Library` does, and it comes through here first.
        assert_eq!(unsafe { asobi_sqlite_locks() }, SQLITE_OK);
        #[cfg(not(target_os = "horizon"))]
        register(NAME, Box::new(RealDisk));
    });
}

/// Adds a disk under a name, for good.
pub fn register(name: &CStr, disk: Box<dyn Disk>) {
    let vfs = Box::new(sqlite3_vfs {
        iVersion: 2,
        szOsFile: std::mem::size_of::<OpenFile>() as c_int,
        mxPathname: 512,
        pNext: std::ptr::null_mut(),
        zName: CString::from(name).into_raw(),
        pAppData: Box::into_raw(Box::new(disk)).cast(),
        xOpen: Some(open),
        xDelete: Some(delete),
        xAccess: Some(access),
        xFullPathname: Some(full_path),
        xDlOpen: None,
        xDlError: None,
        xDlSym: None,
        xDlClose: None,
        xRandomness: Some(randomness),
        xSleep: Some(sleep),
        xCurrentTime: Some(time_in_days),
        xGetLastError: Some(last_error),
        xCurrentTimeInt64: Some(time),
        xSetSystemCall: None,
        xGetSystemCall: None,
        xNextSystemCall: None,
    });
    // SAFETY: the structure stays in memory for good, as SQLite wants.
    let code = unsafe { sqlite3_vfs_register(Box::into_raw(vfs), 0) };
    assert_eq!(code, SQLITE_OK, "SQLite did not start");
}

/// SQLite reserves this much for each file and passes a pointer to it to every function below.
#[repr(C)]
struct OpenFile {
    base: sqlite3_file,
    handle: *mut Box<dyn Handle>,
}

static METHODS: sqlite3_io_methods = sqlite3_io_methods {
    // Version 1: no shared memory, no mapped files.
    iVersion: 1,
    xClose: Some(close),
    xRead: Some(read),
    xWrite: Some(write),
    xTruncate: Some(truncate),
    xSync: Some(sync),
    xFileSize: Some(size),
    xLock: Some(lock),
    xUnlock: Some(lock),
    xCheckReservedLock: Some(check_lock),
    xFileControl: Some(control),
    xSectorSize: Some(sector_size),
    xDeviceCharacteristics: Some(characteristics),
    xShmMap: None,
    xShmLock: None,
    xShmBarrier: None,
    xShmUnmap: None,
    xFetch: None,
    xUnfetch: None,
};

// SAFETY, for all functions below: SQLite calls them with the pointers it got from `register` and `open`, never after
// `close`, and with paths that end in a zero byte.

unsafe fn disk<'a>(vfs: *mut sqlite3_vfs) -> &'a dyn Disk {
    (*(*vfs).pAppData.cast::<Box<dyn Disk>>()).as_ref()
}

unsafe fn handle<'a>(file: *mut sqlite3_file) -> &'a mut dyn Handle {
    (*(*file.cast::<OpenFile>()).handle).as_mut()
}

unsafe fn path<'a>(name: *const c_char) -> Option<&'a str> {
    if name.is_null() { None } else { CStr::from_ptr(name).to_str().ok() }
}

fn code(result: io::Result<()>, failure: c_int) -> c_int {
    if result.is_ok() { SQLITE_OK } else { failure }
}

unsafe extern "C" fn open(
    vfs: *mut sqlite3_vfs,
    name: *const c_char,
    file: *mut sqlite3_file,
    flags: c_int,
    out_flags: *mut c_int,
) -> c_int {
    // Tells SQLite not to close it if this fails.
    (*file).pMethods = std::ptr::null();
    // No name means a temporary file. `lib.rs` keeps those in memory.
    let Some(path) = path(name) else { return SQLITE_CANTOPEN };
    match disk(vfs).open(path, flags & SQLITE_OPEN_CREATE != 0) {
        Ok(handle) => {
            (*file.cast::<OpenFile>()).handle = Box::into_raw(Box::new(handle));
            (*file).pMethods = &METHODS;
            if !out_flags.is_null() {
                *out_flags = flags;
            }
            SQLITE_OK
        }
        Err(_) => SQLITE_CANTOPEN,
    }
}

unsafe extern "C" fn close(file: *mut sqlite3_file) -> c_int {
    drop(Box::from_raw((*file.cast::<OpenFile>()).handle));
    (*file).pMethods = std::ptr::null();
    SQLITE_OK
}

unsafe extern "C" fn read(file: *mut sqlite3_file, into: *mut c_void, count: c_int, at: sqlite3_int64) -> c_int {
    let into = std::slice::from_raw_parts_mut(into.cast::<u8>(), count as usize);
    match handle(file).read(at as u64, into) {
        Ok(n) if n == into.len() => SQLITE_OK,
        Ok(n) => {
            // SQLite counts on zeroes behind the end of the file.
            into[n..].fill(0);
            SQLITE_IOERR_SHORT_READ
        }
        Err(_) => SQLITE_IOERR_READ,
    }
}

unsafe extern "C" fn write(file: *mut sqlite3_file, data: *const c_void, count: c_int, at: sqlite3_int64) -> c_int {
    let data = std::slice::from_raw_parts(data.cast::<u8>(), count as usize);
    code(handle(file).write(at as u64, data), SQLITE_IOERR_WRITE)
}

unsafe extern "C" fn truncate(file: *mut sqlite3_file, len: sqlite3_int64) -> c_int {
    code(handle(file).set_len(len as u64), SQLITE_IOERR_TRUNCATE)
}

unsafe extern "C" fn sync(file: *mut sqlite3_file, _: c_int) -> c_int {
    code(handle(file).sync(), SQLITE_IOERR_FSYNC)
}

unsafe extern "C" fn size(file: *mut sqlite3_file, out: *mut sqlite3_int64) -> c_int {
    match handle(file).len() {
        Ok(n) => {
            *out = n as sqlite3_int64;
            SQLITE_OK
        }
        Err(_) => SQLITE_IOERR_FSTAT,
    }
}

unsafe extern "C" fn lock(_: *mut sqlite3_file, _: c_int) -> c_int {
    SQLITE_OK
}
unsafe extern "C" fn check_lock(_: *mut sqlite3_file, out: *mut c_int) -> c_int {
    *out = 0;
    SQLITE_OK
}
unsafe extern "C" fn control(_: *mut sqlite3_file, _: c_int, _: *mut c_void) -> c_int {
    SQLITE_NOTFOUND
}
unsafe extern "C" fn sector_size(_: *mut sqlite3_file) -> c_int {
    4096
}
/// None: SQLite then expects the worst of the card.
unsafe extern "C" fn characteristics(_: *mut sqlite3_file) -> c_int {
    0
}

unsafe extern "C" fn delete(vfs: *mut sqlite3_vfs, name: *const c_char, _sync_folder: c_int) -> c_int {
    let Some(path) = path(name) else { return SQLITE_IOERR_DELETE };
    match disk(vfs).delete(path) {
        Ok(()) => SQLITE_OK,
        Err(e) if e.kind() == io::ErrorKind::NotFound => SQLITE_IOERR_DELETE_NOENT,
        Err(_) => SQLITE_IOERR_DELETE,
    }
}

unsafe extern "C" fn access(vfs: *mut sqlite3_vfs, name: *const c_char, _: c_int, out: *mut c_int) -> c_int {
    *out = c_int::from(path(name).is_some_and(|p| disk(vfs).exists(p)));
    SQLITE_OK
}

/// Paths are used as they are given.
unsafe extern "C" fn full_path(_: *mut sqlite3_vfs, name: *const c_char, room: c_int, out: *mut c_char) -> c_int {
    let bytes = CStr::from_ptr(name).to_bytes_with_nul();
    if bytes.len() > room as usize {
        return SQLITE_CANTOPEN;
    }
    std::ptr::copy_nonoverlapping(bytes.as_ptr().cast(), out, bytes.len());
    SQLITE_OK
}

/// For names and salts, not for secrets. The standard library seeds its hash tables from the system.
unsafe extern "C" fn randomness(_: *mut sqlite3_vfs, count: c_int, out: *mut c_char) -> c_int {
    use std::hash::{BuildHasher, Hasher};
    let out = std::slice::from_raw_parts_mut(out.cast::<u8>(), count as usize);
    for chunk in out.chunks_mut(8) {
        let random = std::collections::hash_map::RandomState::new().build_hasher().finish().to_ne_bytes();
        chunk.copy_from_slice(&random[..chunk.len()]);
    }
    count
}

unsafe extern "C" fn sleep(_: *mut sqlite3_vfs, microseconds: c_int) -> c_int {
    std::thread::sleep(std::time::Duration::from_micros(microseconds.max(0) as u64));
    microseconds
}

/// Milliseconds since noon of 24 November 4714 BC, SQLite's start of time.
fn now() -> i64 {
    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    unix + 210_866_760_000_000
}
unsafe extern "C" fn time(_: *mut sqlite3_vfs, out: *mut sqlite3_int64) -> c_int {
    *out = now();
    SQLITE_OK
}
unsafe extern "C" fn time_in_days(_: *mut sqlite3_vfs, out: *mut f64) -> c_int {
    *out = now() as f64 / 86_400_000.0;
    SQLITE_OK
}
unsafe extern "C" fn last_error(_: *mut sqlite3_vfs, _: c_int, _: *mut c_char) -> c_int {
    0
}
