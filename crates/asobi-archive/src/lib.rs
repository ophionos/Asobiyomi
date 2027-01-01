//! RAR, 7z and tar files, from the first file in them to the last: none of the three can be read from the middle as a zip can. libarchive does the
//! work (vendor/libarchive). The files come from strangers, so there are limits for memory (limit.c) and for what is unpacked.

mod names;

pub use names::names;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::ptr::null;

// So that it is linked.
use liblzma_sys as _;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fault {
    /// Needs a password.
    Locked,
    /// Needs more memory than allowed.
    Memory,
    /// What is in it is larger than allowed.
    TooLarge,
    /// `go_on` said no.
    Stopped,
    /// Damaged, or of a kind that libarchive doesn't know.
    Broken,
}

#[repr(C)]
struct Reader {
    _private: [u8; 0],
}
#[repr(C)]
struct Head {
    _private: [u8; 0],
}
type ReadMore = extern "C" fn(*mut Reader, *mut c_void, *mut *const c_void) -> isize;
type Skip = extern "C" fn(*mut Reader, *mut c_void, i64) -> i64;
type SeekTo = extern "C" fn(*mut Reader, *mut c_void, i64, c_int) -> i64;

extern "C" {
    fn archive_read_new() -> *mut Reader;
    fn archive_read_free(a: *mut Reader) -> c_int;
    fn archive_read_support_format_rar(a: *mut Reader) -> c_int;
    fn archive_read_support_format_rar5(a: *mut Reader) -> c_int;
    fn archive_read_support_format_7zip(a: *mut Reader) -> c_int;
    fn archive_read_support_format_tar(a: *mut Reader) -> c_int;
    fn archive_read_set_read_callback(a: *mut Reader, f: ReadMore) -> c_int;
    fn archive_read_set_skip_callback(a: *mut Reader, f: Skip) -> c_int;
    fn archive_read_set_seek_callback(a: *mut Reader, f: SeekTo) -> c_int;
    fn archive_read_set_callback_data(a: *mut Reader, data: *mut c_void) -> c_int;
    fn archive_read_open1(a: *mut Reader) -> c_int;
    fn archive_read_next_header(a: *mut Reader, head: *mut *mut Head) -> c_int;
    fn archive_read_data(a: *mut Reader, to: *mut c_void, size: usize) -> isize;
    fn archive_error_string(a: *mut Reader) -> *const c_char;
    fn archive_format(a: *mut Reader) -> c_int;
    fn archive_read_has_encrypted_entries(a: *mut Reader) -> c_int;
    fn archive_entry_pathname_utf8(head: *mut Head) -> *const c_char;
    fn archive_entry_pathname(head: *mut Head) -> *const c_char;
    fn archive_entry_size(head: *mut Head) -> i64;
    fn archive_entry_size_is_set(head: *mut Head) -> c_int;
    fn archive_entry_is_encrypted(head: *mut Head) -> c_int;
    fn asobi_archive_limit(bytes: usize);
    fn asobi_archive_refused() -> c_int;
}

const EOF: c_int = 1;
const WARN: c_int = -20;
const FATAL: i64 = -30;
/// A seek on the card costs about as much as reading so much.
const CHUNK: usize = 64 << 10;

struct Source {
    file: File,
    chunk: Vec<u8>,
}

/// # Safety: `data` is the `Source` that `open` gave, and nothing else uses it during a call.
unsafe fn source<'a>(data: *mut c_void) -> &'a mut Source {
    &mut *data.cast::<Source>()
}

extern "C" fn read_more(_: *mut Reader, data: *mut c_void, to: *mut *const c_void) -> isize {
    let source = unsafe { source(data) };
    let size = source.file.read(&mut source.chunk).map_or(FATAL as isize, |n| n as isize);
    unsafe { *to = source.chunk.as_ptr().cast() };
    size
}

extern "C" fn skip(_: *mut Reader, data: *mut c_void, bytes: i64) -> i64 {
    let file = unsafe { &mut source(data).file };
    // Not past the end: a file that was cut off must be noticed.
    let skipped = (|| {
        let (at, end) = (file.stream_position().ok()?, file.metadata().ok()?.len());
        let to = at.saturating_add(u64::try_from(bytes).ok()?).min(end.max(at));
        file.seek(SeekFrom::Start(to)).ok()?;
        Some((to - at) as i64)
    })();
    skipped.unwrap_or(0)
}

extern "C" fn seek_to(_: *mut Reader, data: *mut c_void, offset: i64, from: c_int) -> i64 {
    let to = match from {
        0 => u64::try_from(offset).ok().map(SeekFrom::Start),
        1 => Some(SeekFrom::Current(offset)),
        _ => Some(SeekFrom::End(offset)),
    };
    to.and_then(|to| unsafe { source(data) }.file.seek(to).ok()).map_or(FATAL, |at| at as i64)
}

/// The most memory for one dictionary, for all archives.
pub fn limit_memory(bytes: usize) {
    unsafe { asobi_archive_limit(bytes) };
}

/// What the first bytes of a file say. Names mean little: many a `.cbr` is a zip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// For page 50, the 49 before it must be unpacked.
    Solid,
    /// The same in a RAR, whose names `names` finds.
    SolidRar,
    /// Others can be passed over.
    Loose,
}

/// None if it is no RAR, 7z or tar.
pub fn kind(file: &mut File) -> std::io::Result<Option<Kind>> {
    let mut start = Vec::with_capacity(512);
    file.seek(SeekFrom::Start(0))?;
    Read::by_ref(file).take(512).read_to_end(&mut start)?;
    file.seek(SeekFrom::Start(0))?;
    let rar = |solid| Some(if solid { Kind::SolidRar } else { Kind::Loose });
    Ok(if let Some(rest) = start.strip_prefix(b"Rar!\x1a\x07\x01\x00") {
        // A checksum of four bytes, then numbers: size, kind, flags, if there is more its size, and the flags of the archive.
        let mut rest = rest.get(4..).unwrap_or_default().iter();
        let mut number = || {
            let mut value = 0u64;
            for shift in (0..63).step_by(7) {
                let byte = *rest.next()?;
                value |= u64::from(byte & 0x7f) << shift;
                if byte < 0x80 {
                    return Some(value);
                }
            }
            None
        };
        let flags = (|| {
            let (_, main, flags) = (number()?, number()?, number()?);
            if flags & 1 != 0 {
                number()?;
            }
            number().filter(|_| main == 1)
        })();
        rar(flags.is_none_or(|f| f & 4 != 0))
    } else if start.starts_with(b"Rar!\x1a\x07\x00") {
        rar(start.get(10).is_none_or(|flags| flags & 8 != 0))
    } else if start.starts_with(b"7z\xbc\xaf\x27\x1c") {
        Some(Kind::Solid)
    } else if start.get(257..262) == Some(b"ustar") {
        Some(Kind::Loose)
    } else {
        None
    })
}

/// A file in an archive.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub size: Option<u64>,
    pub locked: bool,
}

pub struct Archive {
    reader: *mut Reader,
    /// A `Source`, which the reader uses too.
    source: *mut Source,
    now: Option<Entry>,
}

// SAFETY: nothing in it belongs to a thread, and `&mut self` keeps others out.
unsafe impl Send for Archive {}

impl Archive {
    pub fn open(path: &Path) -> std::io::Result<Archive> {
        Ok(Archive::new(File::open(path)?))
    }

    /// Reads nothing yet: the first `next` tells whether it is an archive.
    pub fn new(file: File) -> Archive {
        let source = Box::into_raw(Box::new(Source { file, chunk: vec![0; CHUNK] }));
        // SAFETY: the callbacks get `source`, which lives until `drop`. A reader that is null is never used.
        unsafe {
            let reader = archive_read_new();
            if !reader.is_null() {
                archive_read_support_format_rar(reader);
                archive_read_support_format_rar5(reader);
                archive_read_support_format_7zip(reader);
                archive_read_support_format_tar(reader);
                archive_read_set_read_callback(reader, read_more);
                archive_read_set_skip_callback(reader, skip);
                archive_read_set_seek_callback(reader, seek_to);
                archive_read_set_callback_data(reader, source.cast());
                asobi_archive_refused();
                // If it fails, `next` does too.
                archive_read_open1(reader);
            }
            Archive { reader, source, now: None }
        }
    }

    fn message(&self) -> String {
        // SAFETY: `reader` is valid, and the text is copied before anything else happens.
        unsafe {
            let text = archive_error_string(self.reader);
            if text == null() { String::new() } else { CStr::from_ptr(text).to_string_lossy().into_owned() }
        }
    }

    fn fault(&self, locked: bool) -> Fault {
        // SAFETY: `reader` is valid, or null and not used.
        unsafe {
            if asobi_archive_refused() != 0 || self.reader.is_null() {
                Fault::Memory
            } else if locked || archive_format(self.reader) != 0 && archive_read_has_encrypted_entries(self.reader) > 0 {
                // Asked before it knows the format, libarchive 3.8.9 reads past its own memory.
                Fault::Locked
            } else {
                Fault::Broken
            }
        }
    }

    /// Goes to the next file, also if this one wasn't read.
    pub fn next(&mut self) -> Result<Option<&Entry>, Fault> {
        self.now = None;
        if self.reader.is_null() {
            return Err(Fault::Memory);
        }
        let mut head = std::ptr::null_mut();
        // SAFETY: `reader` is valid. `head` and its name are valid until the next call, and are copied before.
        unsafe {
            match archive_read_next_header(self.reader, &mut head) {
                EOF => return Ok(None),
                result if result < WARN || head.is_null() => return Err(self.fault(false)),
                _ => {}
            }
            let mut name = archive_entry_pathname_utf8(head);
            if name.is_null() {
                name = archive_entry_pathname(head);
            }
            let name = if name == null() { String::new() } else { CStr::from_ptr(name).to_string_lossy().into_owned() };
            let size = (archive_entry_size_is_set(head) != 0).then(|| archive_entry_size(head) as u64);
            self.now = Some(Entry { name, size, locked: archive_entry_is_encrypted(head) != 0 });
        }
        Ok(self.now.as_ref())
    }

    /// Unpacks the present file and gives `take` what is in it, piece by piece. Answers how much it was. More than `most` is an error.
    pub fn unpack(&mut self, most: u64, go_on: &dyn Fn() -> bool, mut take: impl FnMut(&[u8])) -> Result<u64, Fault> {
        let Some(entry) = self.now.take() else { return Err(Fault::Broken) };
        if entry.locked {
            return Err(Fault::Locked);
        }
        let mut piece = vec![0u8; CHUNK];
        let mut all = 0;
        loop {
            if !go_on() {
                return Err(Fault::Stopped);
            }
            // SAFETY: `reader` is valid, or `next` would have failed, and it writes at most the size of `piece`.
            let got = unsafe { archive_read_data(self.reader, piece.as_mut_ptr().cast(), piece.len()) };
            match usize::try_from(got) {
                Ok(0) if entry.size.is_some_and(|size| all < size) => return Err(Fault::Broken),
                Ok(0) => return Ok(all),
                Ok(got) => {
                    all += got as u64;
                    if all > most {
                        return Err(Fault::TooLarge);
                    }
                    take(&piece[..got]);
                }
                // libarchive 3.8.9 stumbles over the end of some files in solid RARs, when all of the file is there already.
                Err(_) if entry.size == Some(all) && self.message().starts_with("Unsupported block header size") => return Ok(all),
                Err(_) => return Err(self.fault(false)),
            }
        }
    }
}

impl Drop for Archive {
    fn drop(&mut self) {
        // SAFETY: both were made in `new`, and the reader goes first because it uses the source.
        unsafe {
            if !self.reader.is_null() {
                archive_read_free(self.reader);
            }
            drop(Box::from_raw(self.source));
        }
    }
}
