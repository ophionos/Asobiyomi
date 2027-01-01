//! Mihon's backups: reads and writes the file (docs/specs/backups.md). What to do with the library is not decided here.
//!
//! A large library has 500,000 chapters, so one manga is in memory at a time. The categories come after the manga in the file:
//! read it once with [`summary`], then again for the manga.

use crate::limits::BACKUP_PART;
use asobi_db::proto::{Message, Write as _};
use asobi_db::{GROUPS_IN_BACKUP as GROUPS, NOTES_IN_BACKUP as NOTES};
use crate::tracking::KNOWN_SERVICES;
use crate::Fail;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use std::io::{BufRead, BufReader, Read, Write};

/// Not a backup, or a damaged one.
const BROKEN: &str = "not_a_backup";
/// From before 2022, as JSON. Mihon doesn't read them either.
const TOO_OLD: &str = "old_backup";
/// The field of a manga with its links.
const LINK: u64 = 18;
/// Ours, not Mihon's: the file is from a version of this app that translates `reader_flags`. Mihon skips what it doesn't know.
const TRANSLATED: u64 = 9103;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Manga {
    pub source: i64,
    pub url: String,
    pub title: String,
    pub artist: String,
    pub author: String,
    pub description: String,
    pub genres: Vec<String>,
    pub status: i64,
    pub cover: String,
    /// When it came into the library, 0 if nobody knows. `None`: it isn't in the library, only read.
    pub favorite_at: Option<i64>,
    /// In Mihon's numbers (reading_mode.rs).
    pub reader_flags: i64,
    pub chapter_flags: i64,
    pub fetch_once: bool,
    pub initialized: bool,
    pub memo: Option<String>,
    /// The `order` of its categories, not their `id`.
    pub categories: Vec<i64>,
    pub chapters: Vec<Chapter>,
    pub history: Vec<History>,
    /// Only those at services that we know.
    pub links: Vec<Link>,
    /// Groups whose chapters the user doesn't want to see.
    pub hidden_groups: Vec<String>,
    pub notes: String,
    /// What we don't know or don't keep, to be written back: links at other services, notes, and what newer versions add.
    pub rest: Vec<u8>,
}

/// A manga in the user's list at a tracking service. `status` and `score` are the service's own in Mihon (`tracking/mod.rs`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Link {
    pub service: i64,
    pub entry: i64,
    pub id: i64,
    pub url: String,
    pub title: String,
    pub read: f64,
    pub total: i64,
    pub score: f64,
    pub status: i64,
    pub started_at: i64,
    pub finished_at: i64,
    pub private: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chapter {
    pub url: String,
    pub name: String,
    pub scanlators: String,
    pub read: bool,
    pub bookmark: bool,
    pub last_page: i64,
    pub fetched_at: i64,
    pub uploaded_at: i64,
    pub number: f64,
    pub order: i64,
    pub memo: Option<String>,
    pub rest: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct History {
    /// The chapter's.
    pub url: String,
    pub read_at: i64,
    pub duration: i64,
}

/// Everything but the manga.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Others {
    pub categories: Vec<Category>,
    pub sources: Vec<Source>,
    pub stores: Vec<asobi_db::Store>,
    pub source_settings: Vec<SourceSettings>,
    /// Mihon's own settings, unread. They can hold passwords, if the user chose that in Mihon.
    pub app_settings: Vec<u8>,
    /// Made here, with reading modes in Mihon's numbers. Older backups of ours have them in our own.
    pub translated: bool,
    pub rest: Vec<u8>,
}

impl Others {
    /// As they are in the file, to be kept.
    pub fn to_bytes(&self) -> Vec<u8> {
        others_bytes(self)
    }

    /// `None` if [`Others::to_bytes`] didn't write this.
    pub fn from_bytes(bytes: &[u8]) -> Option<Others> {
        others(bytes)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Category {
    pub name: String,
    pub order: i64,
    pub id: i64,
    pub flags: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Source {
    pub id: i64,
    pub name: String,
    pub language: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SourceSettings {
    /// `source_` and the source's id.
    pub key: String,
    pub values: Vec<(String, Setting)>,
}

/// Android keeps the kind of number, and an extension that asks for another kind than was stored fails.
#[derive(Clone, Debug, PartialEq)]
pub enum Setting {
    Int(i32),
    Long(i64),
    Float(f32),
    Text(String),
    Switch(bool),
    Texts(Vec<String>),
}

// ---- Reading ----

/// Reads all of a backup without keeping its manga: how many there are, and the rest. If this succeeds, the file is whole.
pub fn summary(from: impl Read) -> Result<(usize, Others), Fail> {
    let mut reader = Reader::new(from)?;
    let mut count = 0;
    while reader.next_manga()?.is_some() {
        count += 1;
    }
    Ok((count, reader.others()?))
}

pub struct Reader<R: Read> {
    from: BufReader<Unpacked<BufReader<R>>>,
    others: Vec<u8>,
}

enum Unpacked<R: BufRead> {
    Gzip(GzDecoder<R>),
    Plain(R),
}

impl<R: BufRead> Read for Unpacked<R> {
    fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Unpacked::Gzip(from) => from.read(to),
            Unpacked::Plain(from) => from.read(to),
        }
    }
}

impl<R: Read> Reader<R> {
    pub fn new(from: R) -> Result<Reader<R>, Fail> {
        let mut from = BufReader::new(from);
        let start = from.fill_buf().map_err(|_| BROKEN)?;
        let from = match start {
            [0x1f, 0x8b, ..] => Unpacked::Gzip(GzDecoder::new(from)),
            [b'{', b'}' | b'"' | b'\n' | b'\r', ..] => return Err(TOO_OLD.into()),
            [] => return Err(BROKEN.into()),
            _ => Unpacked::Plain(from),
        };
        Ok(Reader { from: BufReader::new(from), others: Vec::new() })
    }

    /// The next one, or `None` at the end of the file.
    pub fn next_manga(&mut self) -> Result<Option<Manga>, Fail> {
        while !self.from.fill_buf().map_err(|_| BROKEN)?.is_empty() {
            let tag = self.varint()?;
            if tag == 1 << 3 | 2 {
                let length = self.varint()?;
                let mut bytes = Vec::new();
                self.take(length, &mut bytes)?;
                return Ok(Some(manga(&bytes).ok_or(BROKEN)?));
            }
            let mut field = Vec::new();
            field.varint(tag);
            match tag & 7 {
                0 => field.varint(self.varint()?),
                1 => self.take(8, &mut field)?,
                2 => {
                    let length = self.varint()?;
                    field.varint(length);
                    self.take(length, &mut field)?;
                }
                5 => self.take(4, &mut field)?,
                _ => return Err(BROKEN.into()),
            }
            if tag >> 3 == 0 || (self.others.len() + field.len()) as u64 > BACKUP_PART {
                return Err(BROKEN.into());
            }
            self.others.append(&mut field);
        }
        Ok(None)
    }

    /// Everything but the manga. Complete only after the last one.
    pub fn others(&self) -> Result<Others, Fail> {
        others(&self.others).ok_or_else(|| BROKEN.into())
    }

    fn varint(&mut self) -> Result<u64, Fail> {
        let mut value = 0;
        for i in 0..10 {
            let mut byte = [0];
            self.from.read_exact(&mut byte).map_err(|_| BROKEN)?;
            value |= u64::from(byte[0] & 0x7f) << (7 * i);
            if byte[0] & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(BROKEN.into())
    }

    /// `length` is the file's word: memory is taken only for what is really there.
    fn take(&mut self, length: u64, to: &mut Vec<u8>) -> Result<(), Fail> {
        match self.from.by_ref().take(length.min(BACKUP_PART)).read_to_end(to) {
            Ok(got) if got as u64 == length => Ok(()),
            _ => Err(BROKEN.into()),
        }
    }
}

/// What this field of a manga says, unless we don't know the service.
fn link(bytes: &[u8]) -> Option<Link> {
    let l = Message::read(bytes)?;
    // By way of text, as for a chapter's number.
    let float = |number| l.float(number).filter(|n| n.is_finite()).map_or(0.0, |n| n.to_string().parse().unwrap_or(0.0));
    let link = Link {
        service: l.number(1),
        entry: l.number(2),
        // The first is the old place for it.
        id: l.number_if_there(3).filter(|id| *id != 0).unwrap_or_else(|| l.number(100)),
        url: l.text(4),
        title: l.text(5),
        read: float(6),
        total: l.number(7),
        score: float(8),
        status: l.number(9),
        started_at: l.number(10),
        finished_at: l.number(11),
        private: l.number(12) != 0,
    };
    (KNOWN_SERVICES.contains(&link.service) && link.id != 0).then_some(link)
}

/// `rest` of a manga without links at these services. Before we knew any, all links were in there.
pub(crate) fn without_links(rest: &[u8], services: &[i64]) -> Vec<u8> {
    let Some(m) = Message::read(rest).filter(|_| !services.is_empty()) else { return rest.to_vec() };
    let mut kept = m.without(&[LINK]);
    let others = m.bytes(LINK).filter(|b| !link(b).is_some_and(|l| services.contains(&l.service)));
    others.for_each(|b| kept.put_bytes(LINK, b));
    kept
}

fn link_bytes(l: &Link) -> Vec<u8> {
    let mut out = Vec::new();
    // Mihon refuses a file without these two.
    out.put_number(1, l.service);
    out.put_number(2, l.entry);
    put_some_text(&mut out, 4, &l.url);
    put_some_text(&mut out, 5, &l.title);
    out.put_float(6, l.read as f32);
    put_some_number(&mut out, 7, l.total);
    out.put_float(8, l.score as f32);
    put_some_number(&mut out, 9, l.status);
    put_some_number(&mut out, 10, l.started_at);
    put_some_number(&mut out, 11, l.finished_at);
    put_some_number(&mut out, 12, l.private.into());
    out.put_number(100, l.id);
    out
}

fn manga(bytes: &[u8]) -> Option<Manga> {
    let m = Message::read(bytes)?;
    let mut rest = m.without(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 13, 14, 16, 17, LINK, 100, 101, 103, 104, 105, GROUPS, NOTES, 111, 112]);
    m.bytes(LINK).filter(|b| link(b).is_none()).for_each(|b| rest.put_bytes(LINK, b));
    let int = |number| m.number(number) as i32 as i64;
    // Libraries from before "added" was kept have only this, in seconds.
    let changed = m.number(107).saturating_mul(1000);
    let added = Some(m.number(13)).filter(|t| *t != 0).unwrap_or(changed);
    Some(Manga {
        source: m.number_if_there(1)?,
        url: m.text(2),
        title: m.text(3),
        artist: m.text(4),
        author: m.text(5),
        description: m.text(6),
        genres: m.texts(7),
        status: int(8),
        cover: m.text(9),
        // Left out, it means yes.
        favorite_at: (m.number_if_there(100) != Some(0)).then_some(added),
        reader_flags: m.number_if_there(103).unwrap_or_else(|| m.number(14)) as i32 as i64,
        chapter_flags: int(101),
        fetch_once: m.number(105) == 1,
        initialized: m.number(111) != 0,
        memo: memo(&m, 112),
        categories: m.numbers(17),
        chapters: m.bytes(16).map(chapter).collect::<Option<_>>()?,
        history: m.bytes(104).map(history).collect::<Option<_>>()?,
        links: m.bytes(LINK).filter_map(link).collect(),
        hidden_groups: m.texts(GROUPS),
        notes: m.text(NOTES),
        rest,
    })
}

fn chapter(bytes: &[u8]) -> Option<Chapter> {
    let c = Message::read(bytes)?;
    Some(Chapter {
        url: c.text(1),
        name: c.text(2),
        scanlators: c.text(3),
        read: c.number(4) != 0,
        bookmark: c.number(5) != 0,
        last_page: c.number(6).clamp(0, i32::MAX.into()),
        fetched_at: c.number(7),
        uploaded_at: c.number(8),
        // By way of text: 10.1 is stored as 10.10000038, which would be another chapter than the source's 10.1.
        number: Some(c.float(9).unwrap_or_default()).filter(|n| n.is_finite()).map_or(-1.0, |n| n.to_string().parse().unwrap_or(-1.0)),
        order: c.number(10),
        memo: memo(&c, 13),
        rest: c.without(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 13]),
    })
}

fn history(bytes: &[u8]) -> Option<History> {
    let h = Message::read(bytes)?;
    Some(History { url: h.text(1), read_at: h.number(2), duration: h.number(3) })
}

/// JSON. "{}" is what Mihon writes for none.
fn memo(m: &Message, number: u64) -> Option<String> {
    Some(m.text(number)).filter(|t| is_memo(t))
}

fn is_memo(text: &str) -> bool {
    text != "{}" && serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(text).is_ok()
}

fn others(bytes: &[u8]) -> Option<Others> {
    let all = Message::read(bytes)?;
    let messages = |number| all.bytes(number).map(Message::read).collect::<Option<Vec<_>>>();
    let mut app_settings = Vec::new();
    all.bytes(104).for_each(|b| app_settings.put_bytes(104, b));
    Some(Others {
        categories: messages(2)?
            .iter()
            .map(|c| Category { name: c.text(1), order: c.number(2), id: c.number(3), flags: c.number(100) })
            .collect(),
        sources: messages(101)?.iter().map(|s| Source { name: s.text(1), id: s.number(2), language: s.text(3) }).collect(),
        stores: messages(106)?.iter().map(store).collect(),
        source_settings: messages(105)?
            .iter()
            .map(|s| SourceSettings {
                key: s.text(1),
                values: s.messages(2).iter().filter_map(|v| Some((v.text(1), setting(&v.message(2)?)?))).collect(),
            })
            .collect(),
        app_settings,
        translated: all.number(TRANSLATED) != 0,
        rest: all.without(&[2, 101, 104, 105, 106, TRANSLATED]),
    })
}

fn store(s: &Message) -> asobi_db::Store {
    let name = s.text(2);
    asobi_db::Store {
        index_url: s.text(1),
        badge_label: Some(s.text(3)).filter(|b| !b.is_empty()).unwrap_or_else(|| name.clone()),
        name,
        contact_website: s.text(4),
        signing_key: s.text(5),
        contact_discord: s.text(6),
        // Left out, it means yes: only new versions know the other kind.
        legacy: s.number_if_there(7) != Some(0),
        list_url: s.text(8),
        icon_url: s.text(9),
    }
}

/// Mihon writes the name of its class for the kind.
const KINDS: &str = "eu.kanade.tachiyomi.data.backup.models.";

fn setting(v: &Message) -> Option<Setting> {
    let kind = v.text(1);
    let value = v.message(2)?;
    Some(match kind.strip_prefix(KINDS)?.strip_suffix("PreferenceValue")? {
        "Int" => Setting::Int(value.number(1) as i32),
        "Long" => Setting::Long(value.number(1)),
        "Float" => Setting::Float(value.float(1)?),
        "String" => Setting::Text(value.text(1)),
        "Boolean" => Setting::Switch(value.number(1) != 0),
        "StringSet" => Setting::Texts(value.texts(1)),
        _ => return None,
    })
}

// ---- Writing ----

/// Mihon refuses the whole file if a field without a default is missing, even one that is empty. Those are always written.
pub struct Writer<W: Write>(GzEncoder<W>);

impl<W: Write> Writer<W> {
    pub fn new(to: W) -> Writer<W> {
        Writer(GzEncoder::new(to, flate2::Compression::default()))
    }

    pub fn manga(&mut self, m: &Manga) -> std::io::Result<()> {
        let mut out = Vec::new();
        out.put_bytes(1, &manga_bytes(m));
        self.0.write_all(&out)
    }

    /// After the last manga.
    pub fn finish(mut self, others: &Others) -> std::io::Result<W> {
        self.0.write_all(&others_bytes(others))?;
        self.0.finish()
    }
}

fn put_some_text(out: &mut Vec<u8>, number: u64, text: &str) {
    if !text.is_empty() {
        out.put_bytes(number, text.as_bytes());
    }
}

fn put_some_number(out: &mut Vec<u8>, number: u64, value: i64) {
    if value != 0 {
        out.put_number(number, value);
    }
}

fn put_memo(out: &mut Vec<u8>, number: u64, memo: &Option<String>) {
    if let Some(memo) = memo.as_ref().filter(|m| is_memo(m)) {
        out.put_bytes(number, memo.as_bytes());
    }
}

fn manga_bytes(m: &Manga) -> Vec<u8> {
    let mut out = Vec::new();
    out.put_number(1, m.source);
    out.put_bytes(2, m.url.as_bytes());
    put_some_text(&mut out, 3, &m.title);
    put_some_text(&mut out, 4, &m.artist);
    put_some_text(&mut out, 5, &m.author);
    put_some_text(&mut out, 6, &m.description);
    m.genres.iter().for_each(|g| out.put_bytes(7, g.as_bytes()));
    put_some_number(&mut out, 8, m.status);
    put_some_text(&mut out, 9, &m.cover);
    put_some_number(&mut out, 13, m.favorite_at.unwrap_or_default());
    // The reading mode alone, for old versions.
    put_some_number(&mut out, 14, m.reader_flags & 7);
    for c in &m.chapters {
        out.put_bytes(16, &chapter_bytes(c));
    }
    m.categories.iter().for_each(|c| out.put_number(17, *c));
    m.links.iter().for_each(|l| out.put_bytes(LINK, &link_bytes(l)));
    out.put_number(100, m.favorite_at.is_some().into());
    put_some_number(&mut out, 101, m.chapter_flags);
    out.put_number(103, m.reader_flags);
    for h in &m.history {
        let mut one = Vec::new();
        one.put_bytes(1, h.url.as_bytes());
        one.put_number(2, h.read_at);
        put_some_number(&mut one, 3, h.duration);
        out.put_bytes(104, &one);
    }
    put_some_number(&mut out, 105, m.fetch_once.into());
    m.hidden_groups.iter().for_each(|g| out.put_bytes(GROUPS, g.as_bytes()));
    put_some_text(&mut out, NOTES, &m.notes);
    put_some_number(&mut out, 111, m.initialized.into());
    put_memo(&mut out, 112, &m.memo);
    out.extend_from_slice(&m.rest);
    out
}

fn chapter_bytes(c: &Chapter) -> Vec<u8> {
    let mut out = Vec::new();
    out.put_bytes(1, c.url.as_bytes());
    out.put_bytes(2, c.name.as_bytes());
    put_some_text(&mut out, 3, &c.scanlators);
    put_some_number(&mut out, 4, c.read.into());
    put_some_number(&mut out, 5, c.bookmark.into());
    put_some_number(&mut out, 6, c.last_page);
    put_some_number(&mut out, 7, c.fetched_at);
    put_some_number(&mut out, 8, c.uploaded_at);
    out.put_float(9, c.number as f32);
    put_some_number(&mut out, 10, c.order);
    put_memo(&mut out, 13, &c.memo);
    out.extend_from_slice(&c.rest);
    out
}

fn others_bytes(all: &Others) -> Vec<u8> {
    let mut out = Vec::new();
    for c in &all.categories {
        let mut one = Vec::new();
        one.put_bytes(1, c.name.as_bytes());
        put_some_number(&mut one, 2, c.order);
        put_some_number(&mut one, 3, c.id);
        put_some_number(&mut one, 100, c.flags);
        out.put_bytes(2, &one);
    }
    for s in &all.sources {
        let mut one = Vec::new();
        put_some_text(&mut one, 1, &s.name);
        one.put_number(2, s.id);
        put_some_text(&mut one, 3, &s.language);
        out.put_bytes(101, &one);
    }
    out.extend_from_slice(&all.app_settings);
    for s in &all.source_settings {
        let mut one = Vec::new();
        one.put_bytes(1, s.key.as_bytes());
        for (key, value) in &s.values {
            let mut entry = Vec::new();
            entry.put_bytes(1, key.as_bytes());
            entry.put_bytes(2, &setting_bytes(value));
            one.put_bytes(2, &entry);
        }
        out.put_bytes(105, &one);
    }
    for s in &all.stores {
        let mut one = Vec::new();
        one.put_bytes(1, s.index_url.as_bytes());
        one.put_bytes(2, s.name.as_bytes());
        put_some_text(&mut one, 3, &s.badge_label);
        one.put_bytes(4, s.contact_website.as_bytes());
        one.put_bytes(5, s.signing_key.as_bytes());
        put_some_text(&mut one, 6, &s.contact_discord);
        one.put_number(7, s.legacy.into());
        put_some_text(&mut one, 8, &s.list_url);
        put_some_text(&mut one, 9, &s.icon_url);
        out.put_bytes(106, &one);
    }
    put_some_number(&mut out, TRANSLATED, all.translated.into());
    out.extend_from_slice(&all.rest);
    out
}

fn setting_bytes(value: &Setting) -> Vec<u8> {
    let mut inner = Vec::new();
    let kind = match value {
        Setting::Int(n) => {
            inner.put_number(1, (*n).into());
            "Int"
        }
        Setting::Long(n) => {
            inner.put_number(1, *n);
            "Long"
        }
        Setting::Float(f) => {
            inner.put_float(1, *f);
            "Float"
        }
        Setting::Text(t) => {
            inner.put_bytes(1, t.as_bytes());
            "String"
        }
        Setting::Switch(on) => {
            inner.put_number(1, (*on).into());
            "Boolean"
        }
        Setting::Texts(all) => {
            all.iter().for_each(|t| inner.put_bytes(1, t.as_bytes()));
            "StringSet"
        }
    };
    let mut out = Vec::new();
    out.put_bytes(1, format!("{KINDS}{kind}PreferenceValue").as_bytes());
    out.put_bytes(2, &inner);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_among_what_was_kept() {
        let mut rest = Vec::new();
        for service in [1, 2, 3] {
            let mut one = Vec::new();
            one.put_number(1, service);
            // The old place for the manga's number.
            one.put_number(3, 50 + service);
            rest.put_bytes(LINK, &one);
        }
        rest.put_bytes(114, b"Something else");
        let ids = |rest: &[u8]| Message::read(rest).unwrap().bytes(LINK).map(|b| Message::read(b).unwrap().number(1)).collect::<Vec<_>>();
        assert_eq!(manga(&[&b"\x08\x01"[..], &rest].concat()).unwrap().links.iter().map(|l| l.id).collect::<Vec<_>>(), [51, 52]);
        assert_eq!((ids(&without_links(&rest, &[2])), ids(&without_links(&rest, &[]))), (vec![1, 3], vec![1, 2, 3]));
        assert_eq!(Message::read(&without_links(&rest, &[1, 2])).unwrap().text(114), "Something else");
    }
}
