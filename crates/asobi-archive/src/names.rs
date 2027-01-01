//! The names in a solid RAR. libarchive unpacks each file that it passes there, which for a whole volume takes far too long only to count the
//! pages. But the headers say how far it is to the next one. For both formats: what is skipped here is not checked, as libarchive does that later.

use std::fs::File;
use std::io::{BufReader, Error, ErrorKind, Read, Result, Seek, SeekFrom};

struct Headers {
    file: BufReader<File>,
    /// Of the present header, from behind its checksum.
    bytes: Vec<u8>,
    at: usize,
}

fn wrong() -> Error {
    ErrorKind::InvalidData.into()
}

impl Headers {
    fn take(&mut self, count: usize) -> Result<&[u8]> {
        let end = self.at.checked_add(count).filter(|end| *end <= self.bytes.len()).ok_or_else(wrong)?;
        let start = std::mem::replace(&mut self.at, end);
        Ok(&self.bytes[start..end])
    }

    fn little(&mut self, count: usize) -> Result<u64> {
        Ok(self.take(count)?.iter().rev().fold(0, |all, byte| all << 8 | u64::from(*byte)))
    }

    /// A number of any length, seven bits in each byte.
    fn number(&mut self) -> Result<u64> {
        let mut value = 0;
        for shift in (0..63).step_by(7) {
            let byte = self.little(1)?;
            value |= (byte & 0x7f) << shift;
            if byte < 0x80 {
                return Ok(value);
            }
        }
        Err(wrong())
    }

    /// Reads the next one, or says that there is none.
    fn fill(&mut self, size: usize) -> Result<bool> {
        self.at = 0;
        self.bytes.resize(size, 0);
        match self.file.read_exact(&mut self.bytes) {
            Err(e) if e.kind() == ErrorKind::UnexpectedEof => Ok(false),
            result => result.map(|()| true),
        }
    }

    fn skip(&mut self, bytes: u64) -> Result<()> {
        self.file.seek_relative(i64::try_from(bytes).map_err(|_| wrong())?)
    }
}

/// All files and folders, at most `most`, in the order of `Archive::next`.
pub fn names(mut file: File, most: usize) -> Result<Vec<String>> {
    let mut start = [0; 8];
    file.seek(SeekFrom::Start(0))?;
    file.read_exact(&mut start)?;
    let new = start == *b"Rar!\x1a\x07\x01\x00";
    file.seek(SeekFrom::Start(if new { 8 } else { 7 }))?;
    let mut headers = Headers { file: BufReader::with_capacity(4096, file), bytes: Vec::new(), at: 0 };
    let mut names = Vec::new();
    loop {
        let found = if new { next_new(&mut headers)? } else { next_old(&mut headers)? };
        match found {
            Found::End => return Ok(names),
            Found::Other => {}
            Found::File(name) => names.push(name),
        }
        if names.len() > most {
            return Err(wrong());
        }
    }
}

enum Found {
    File(String),
    Other,
    End,
}

/// The format since 2013.
fn next_new(h: &mut Headers) -> Result<Found> {
    if !h.fill(4)? {
        return Ok(Found::End);
    }
    let mut size = 0;
    for shift in (0..21).step_by(7) {
        if !h.fill(1)? {
            return Ok(Found::End);
        }
        size |= usize::from(h.bytes[0] & 0x7f) << shift;
        if h.bytes[0] < 0x80 {
            break;
        }
    }
    if !h.fill(size)? {
        return Ok(Found::End);
    }
    let (kind, flags) = (h.number()?, h.number()?);
    if flags & 1 != 0 {
        h.number()?;
    }
    let data = if flags & 2 != 0 { h.number()? } else { 0 };
    h.skip(data)?;
    match kind {
        2 => {
            let about = h.number()?;
            let (_, _) = (h.number()?, h.number()?);
            h.take(if about & 2 != 0 { 4 } else { 0 } + if about & 4 != 0 { 4 } else { 0 })?;
            let (_, _, length) = (h.number()?, h.number()?, h.number()?);
            Ok(Found::File(String::from_utf8_lossy(h.take(usize::try_from(length).map_err(|_| wrong())?)?).into_owned()))
        }
        5 => Ok(Found::End),
        _ => Ok(Found::Other),
    }
}

/// The one before.
fn next_old(h: &mut Headers) -> Result<Found> {
    if !h.fill(7)? {
        return Ok(Found::End);
    }
    h.take(2)?;
    let (kind, flags, size) = (h.little(1)?, h.little(2)?, h.little(2)?);
    if !h.fill((size as usize).checked_sub(7).ok_or_else(wrong)?)? {
        return Ok(Found::End);
    }
    let mut data = if flags & 0x8000 != 0 || kind == 0x74 { h.little(4)? } else { 0 };
    let mut found = Found::Other;
    if kind == 0x74 {
        h.take(4 + 1 + 4 + 4 + 1 + 1)?;
        let length = h.little(2)? as usize;
        h.take(4)?;
        if flags & 0x100 != 0 {
            data |= h.little(4)? << 32;
            h.take(4)?;
        }
        // Behind a zero, letters that aren't Latin follow in a way of its own. In front of it, the numbers are right, and only the order matters.
        let name = h.take(length)?.split(|b| *b == 0).next().unwrap_or_default();
        found = Found::File(String::from_utf8_lossy(name).replace('\\', "/"));
    }
    h.skip(data)?;
    Ok(if kind == 0x7b { Found::End } else { found })
}
