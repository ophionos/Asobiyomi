//! How SQLite reaches files: through [`Disk`], the same code on a PC and on the Switch.
//!
//! SQLite's own file code needs file locks and memory-mapped files, which the Switch doesn't have. Ours leaves out both, so
//! **a database may be open only once at a time**; `lib.rs` opens it with the settings that need neither (D21). A test puts
//! another `Disk` below it and cuts the power at every possible moment.
//!
//! On the console each call to the card costs about a millisecond, for a page of 4 KB as for 64 KB. So [`Buffered`] puts what SQLite
//! writes in a row together, and reads ahead where it reads in a row.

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

/// The most that is written at once, and how much is read ahead.
const WRITE: usize = 256 << 10;
const AHEAD: usize = 64 << 10;
/// SQLite reads in several places at once: a table, its index, and the manga that a chapter belongs to.
const PLACES: usize = 4;

/// What was read ahead: where it starts, and the bytes.
type Window = (u64, Vec<u8>);

/// A file with one row of writes that wait, and what was read ahead. What waits is handed over before every sync, so nothing that
/// SQLite believes to be safe is still here.
struct Buffered {
    handle: Box<dyn Handle>,
    /// Where `waiting` belongs. If it is empty: where the last row ended.
    at: u64,
    waiting: Vec<u8>,
    /// One write shortly after that row. SQLite writes a page into the second file, and only then the 24 bytes before it.
    apart: Option<Window>,
    windows: [Window; PLACES],
    /// Where the last reads from the card ended.
    ends: [u64; PLACES],
    /// The ones to be replaced next.
    oldest: (usize, usize),
    /// A write failed, and only a read was there to say so. The next sync must fail, or a change would count as saved.
    lost: bool,
}

impl Buffered {
    fn new(handle: Box<dyn Handle>) -> Self {
        Buffered { handle, at: 0, waiting: Vec::new(), apart: None, windows: Default::default(), ends: [u64::MAX; PLACES], oldest: (0, 0), lost: false }
    }

    /// Hands over what waits. If that fails it is gone, and the caller must say so: SQLite then undoes the change.
    fn flush(&mut self) -> io::Result<()> {
        let mut done = Ok(());
        if !self.waiting.is_empty() {
            done = self.handle.write(self.at, &self.waiting);
            self.at = self.end();
            self.waiting.clear();
        }
        if let Some((at, bytes)) = self.apart.take() {
            done = done.and_then(|()| self.handle.write(at, &bytes));
            self.at = at + bytes.len() as u64;
        }
        done
    }

    /// Where the row ends.
    fn end(&self) -> u64 {
        self.at + self.waiting.len() as u64
    }

    /// From where on the card doesn't have everything yet.
    fn missing(&self) -> Option<u64> {
        if self.waiting.is_empty() { self.apart.as_ref().map(|a| a.0) } else { Some(self.at) }
    }

    /// Before a read up to `end` from the card.
    fn flush_before(&mut self, end: u64) -> io::Result<()> {
        if self.missing().is_some_and(|from| from < end) {
            self.flush().inspect_err(|_| self.lost = true)?;
        }
        Ok(())
    }

    fn write(&mut self, at: u64, data: &[u8]) -> io::Result<()> {
        let end = at + data.len() as u64;
        for (from, bytes) in &mut self.windows {
            if *from < end && at < *from + bytes.len() as u64 {
                bytes.clear();
            }
        }
        if self.apart.is_none() && at > self.end() && at - self.end() < data.len() as u64 {
            self.apart = Some((at, data.to_vec()));
            return Ok(());
        }
        // The same for the first page of a row.
        if end == self.at && !self.waiting.is_empty() && self.waiting.len() <= AHEAD {
            self.waiting.splice(..0, data.iter().copied());
            self.at = at;
            return Ok(());
        }
        let in_the_way = self.apart.as_ref().is_some_and(|a| end > a.0);
        if at != self.end() || in_the_way || self.waiting.len() + data.len() > WRITE {
            self.flush()?;
            self.at = at;
        }
        self.waiting.extend_from_slice(data);
        if let Some((_, bytes)) = self.apart.take_if(|a| a.0 == end) {
            self.waiting.extend_from_slice(&bytes);
        }
        Ok(())
    }

    fn read(&mut self, at: u64, into: &mut [u8]) -> io::Result<usize> {
        let end = at + into.len() as u64;
        if at >= self.at && end <= self.end() {
            into.copy_from_slice(&self.waiting[(at - self.at) as usize..][..into.len()]);
            return Ok(into.len());
        }
        self.flush_before(end)?;
        if let Some((from, bytes)) = self.windows.iter().find(|(from, bytes)| *from <= at && end <= *from + bytes.len() as u64) {
            into.copy_from_slice(&bytes[(at - from) as usize..][..into.len()]);
            return Ok(into.len());
        }
        // Only after a read shortly before this one: reading ahead for a single page would make it slower.
        let row = self.ends.iter().position(|e| *e <= at && at - *e < AHEAD as u64);
        let place = row.unwrap_or_else(|| {
            self.oldest.0 = (self.oldest.0 + 1) % PLACES;
            self.oldest.0
        });
        if row.is_none() || into.len() >= AHEAD {
            self.ends[place] = end;
            return self.handle.read(at, into);
        }
        // The card must have what is read ahead.
        self.flush_before(at + AHEAD as u64)?;
        self.oldest.1 = (self.oldest.1 + 1) % PLACES;
        let window = &mut self.windows[self.oldest.1];
        // Empty, if it fails.
        let mut bytes = std::mem::take(&mut window.1);
        bytes.resize(AHEAD, 0);
        let got = self.handle.read(at, &mut bytes)?;
        bytes.truncate(got);
        let n = got.min(into.len());
        into[..n].copy_from_slice(&bytes[..n]);
        *window = (at, bytes);
        self.ends[place] = at + got as u64;
        Ok(n)
    }

    fn set_len(&mut self, len: u64) -> io::Result<()> {
        self.windows.iter_mut().for_each(|w| w.1.clear());
        self.flush()?;
        self.handle.set_len(len)
    }

    fn len(&mut self) -> io::Result<u64> {
        let waiting = if self.waiting.is_empty() { 0 } else { self.end() };
        let apart = self.apart.as_ref().map_or(0, |(at, bytes)| at + bytes.len() as u64);
        Ok(self.handle.len()?.max(waiting).max(apart))
    }

    fn sync(&mut self) -> io::Result<()> {
        self.flush()?;
        if std::mem::take(&mut self.lost) {
            return Err(io::Error::other("an earlier write failed"));
        }
        self.handle.sync()
    }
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
    file: *mut Buffered,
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

unsafe fn handle<'a>(file: *mut sqlite3_file) -> &'a mut Buffered {
    &mut *(*file.cast::<OpenFile>()).file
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
            (*file.cast::<OpenFile>()).file = Box::into_raw(Box::new(Buffered::new(handle)));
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
    let mut buffered = Box::from_raw((*file.cast::<OpenFile>()).file);
    (*file).pMethods = std::ptr::null();
    code(buffered.flush(), SQLITE_IOERR_WRITE)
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// A file in memory that counts its calls, and fails when told to.
    #[derive(Clone, Default)]
    struct Memory(Arc<Mutex<(Vec<u8>, usize, bool)>>);
    impl Handle for Memory {
        fn read(&mut self, at: u64, into: &mut [u8]) -> io::Result<usize> {
            let mut file = self.0.lock().unwrap();
            file.1 += 1;
            let from = (at as usize).min(file.0.len());
            let n = into.len().min(file.0.len() - from);
            into[..n].copy_from_slice(&file.0[from..from + n]);
            Ok(n)
        }
        fn write(&mut self, at: u64, data: &[u8]) -> io::Result<()> {
            let mut file = self.0.lock().unwrap();
            file.1 += 1;
            if file.2 {
                return Err(io::Error::other("full"));
            }
            let end = at as usize + data.len();
            if file.0.len() < end {
                file.0.resize(end, 0);
            }
            file.0[at as usize..end].copy_from_slice(data);
            Ok(())
        }
        fn set_len(&mut self, len: u64) -> io::Result<()> {
            self.0.lock().unwrap().0.resize(len as usize, 0);
            Ok(())
        }
        fn len(&mut self) -> io::Result<u64> {
            Ok(self.0.lock().unwrap().0.len() as u64)
        }
        fn sync(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn it_reads_what_a_plain_file_would_have() {
        let (mut file, mut plain) = (Buffered::new(Box::new(Memory::default())), Memory::default());
        let mut dice = 7u64;
        let mut roll = |below: u64| {
            dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (dice >> 33) % below
        };
        let mut next = 0;
        for step in 0..100_000 {
            // Mostly where the last one ended, as SQLite does.
            let at = if roll(4) > 0 { next } else { roll(300) * 1000 };
            let size = [24, 1000, 4096][roll(3) as usize];
            let end = plain.len().unwrap();
            match roll(50) {
                0 => {
                    let len = roll(end + 1);
                    file.set_len(len).unwrap();
                    plain.set_len(len).unwrap();
                }
                1 => file.sync().unwrap(),
                2..8 => {
                    // A page, and then what belongs before it.
                    let at = at.min(end);
                    for (at, data) in [(at + 24, vec![step as u8; size]), (at, vec![!step as u8; 24])] {
                        file.write(at, &data).unwrap();
                        plain.write(at, &data).unwrap();
                        assert_eq!(file.len().unwrap(), plain.len().unwrap(), "step {step}");
                        if roll(4) == 0 {
                            let (mut a, mut b) = (vec![0; 1000], vec![0; 1000]);
                            assert_eq!(file.read(at, &mut a).unwrap(), plain.read(at, &mut b).unwrap(), "step {step}");
                            assert_eq!(a, b, "step {step}");
                        }
                    }
                }
                8..20 => {
                    // SQLite leaves no gaps.
                    let data = vec![step as u8; size];
                    file.write(at.min(end), &data).unwrap();
                    plain.write(at.min(end), &data).unwrap();
                }
                _ => {
                    let (mut a, mut b) = (vec![0; size], vec![0; size]);
                    assert_eq!(file.read(at, &mut a).unwrap(), plain.read(at, &mut b).unwrap(), "step {step}");
                    assert_eq!(a, b, "step {step}");
                }
            }
            assert_eq!(file.len().unwrap(), plain.len().unwrap(), "step {step}");
            next = if at > 400_000 { 0 } else { at + size as u64 };
        }
    }

    #[test]
    fn rows_need_few_calls_and_a_lost_write_is_told() {
        let memory = Memory::default();
        let mut file = Buffered::new(Box::new(memory.clone()));
        let calls = || std::mem::take(&mut memory.0.lock().unwrap().1);
        for start in (0..256).map(|i| i * 4120) {
            file.write(start + 24, &[1; 4096]).unwrap();
            file.write(start, &[1; 24]).unwrap();
        }
        file.sync().unwrap();
        let n = calls();
        assert!(n <= 12, "{n}");
        (0..256).for_each(|i| assert_eq!(file.read(i * 4096, &mut [0; 4096]).unwrap(), 4096));
        assert!(calls() <= 17);

        file.write(0, &[2; 4096]).unwrap();
        memory.0.lock().unwrap().2 = true;
        assert!(file.read(2048, &mut [0; 4096]).is_err());
        memory.0.lock().unwrap().2 = false;
        assert!(file.sync().is_err());
        assert!(file.sync().is_ok());
    }
}
