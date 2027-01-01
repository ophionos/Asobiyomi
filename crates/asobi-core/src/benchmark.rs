//! What the benchmarks measure without a screen (docs/TESTING.md): the card, the database, a large invented library, the user's own, and
//! files of pages. The interface adds decoding and drawing (app/src/benchmark.cpp) and gives all lines back for the report.
//!
//! The report is made to be sent to someone: it has numbers, and no name of a manga, a source, an extension or a file. Its lines are
//! log lines, so they are English and not in the label files.

use crate::app::{replace_file, App};
use crate::diagnostics::Run;
use crate::limits::{MB, RESTORE_MANGA};
use crate::local::Opened;
use crate::network::TestSites;
use crate::searching::Search;
use crate::{chapter_file, found_downloads, log, web, Fail, Reply, VERSION};
use asobi_db::{ChapterInfo, Library, MangaInfo, Restored, RestoredChapter};
use asobi_engine::{set_host, Extension};
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// The invented library: as large as a large one, and one manga with very many chapters.
const MANGA: usize = 1000;
const CHAPTERS: usize = 50;
const LONGEST: usize = 5000;
/// Small changes to a database, such as one for each page that is read.
const CHANGES: u32 = 300;
/// Files as large as a cover.
const SMALL_FILES: usize = 100;
const SMALL_FILE: usize = 40 << 10;
/// Megabytes written and read in one go.
const LARGE_FILE: usize = 64;
/// It needs about this much of the card for a moment.
const SPACE: u64 = 400 * MB as u64;
/// No page of a file of the user's further back than this is jumped to: it can take long.
const JUMP: usize = 50;
/// Lines of earlier use that go into the report, of each kind.
const FROM_LOG: usize = 3;
/// So much fits into a QR code of 101 squares in a row, whose squares are five points wide on the screen. Smaller ones are hard to read.
const CODE: usize = 920;
const CODE_SQUARES: i32 = 101;

/// What only the core's thread can see of what the user has.
#[derive(Default)]
pub(crate) struct Own {
    lines: Vec<String>,
    /// Where the interface keeps its invented pages.
    files: PathBuf,
    downloads: PathBuf,
}

/// For a manga of a list and its text. The same each time.
struct Dice(u64);

impl Dice {
    fn next(&mut self, most: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize % most
    }
    fn words(&mut self, count: usize) -> String {
        const WORDS: [&str; 12] = ["river", "sword", "the", "quiet", "School", "of", "winter", "and", "a", "Dragon", "letters", "night"];
        (0..count).map(|_| WORDS[self.next(WORDS.len())]).collect::<Vec<_>>().join(" ")
    }
}

fn took(started: Instant) -> String {
    let ms = started.elapsed().as_secs_f64() * 1000.0;
    if ms < 10.0 { format!("{ms:.1} ms") } else { format!("{ms:.0} ms") }
}

fn speed(bytes: usize, started: Instant) -> String {
    format!("{:.1} MB/s", bytes as f64 / MB as f64 / started.elapsed().as_secs_f64().max(0.000_001))
}

fn invented(n: usize, dice: &mut Dice) -> Restored {
    let chapters = if n == 0 { LONGEST } else { CHAPTERS };
    Restored {
        source: 1 + (n % 7) as i64,
        info: MangaInfo {
            url: format!("/manga/{n}"),
            title: format!("{} {n}", dice.words(4)),
            author: dice.words(2),
            description: dice.words(100),
            genre: "Action, Drama, Fantasy".into(),
            ..MangaInfo::default()
        },
        favorite_at: Some(n as i64),
        initialized: true,
        chapters: (0..chapters)
            .map(|c| RestoredChapter {
                info: ChapterInfo {
                    url: format!("/manga/{n}/{c}"),
                    name: format!("Chapter {}", chapters - c),
                    scanlators: "A group".into(),
                    number: (chapters - c) as f64,
                    date_upload: 1_700_000_000_000 - c as i64 * 86_400_000,
                    memo: None,
                },
                order: c as i64,
                read: c % 3 == 0,
                bookmark: false,
                last_page: 0,
                date_fetch: 0,
                leftovers: Vec::new(),
            })
            .collect(),
        ..Restored::default()
    }
}

/// How fast a search of a library is: words that are nowhere are looked for everywhere, also in the descriptions.
fn search(library: &Library, query: &str) -> asobi_db::Result<usize> {
    let (search, all) = (Search::new(query), library.library()?);
    let descriptions = library.descriptions()?;
    let text = |id| descriptions.get(&id).map(String::as_str).unwrap_or_default();
    Ok(all.iter().filter(|e| search.fits(&e.manga, text(e.manga.id), "A source", "en")).count())
}

/// Lines of the log that say how long something took while the app was used. None of them has a name in it.
fn from_log(log: &str) -> Vec<&str> {
    const KINDS: [&str; 7] = [" turns, ", " files among the downloads, ", "cache ", "steps of a manga, ", "steps of page ", "steps of an answer of ", "a manga on the card, "];
    let mut counts = [0; KINDS.len()];
    let mut last: Vec<_> = log
        .lines()
        .rev()
        // Those are of an earlier report.
        .filter(|l| !l.starts_with("earlier: "))
        .filter(|l| {
            let kind = KINDS.iter().position(|k| if k.starts_with(' ') { l.contains(k) } else { l.starts_with(k) });
            let Some(kind) = kind.filter(|k| *k > 0 || l.starts_with("reader: ")) else { return false };
            // The smallest answers only say that something else was going on.
            counts[kind] += usize::from(!l.contains("an answer of 0 KB"));
            !l.contains("an answer of 0 KB") && counts[kind] <= FROM_LOG
        })
        .collect();
    last.reverse();
    last
}

/// Parts of a text that are at most so long, cut between lines.
fn parts(lines: &[String], most: usize) -> Vec<String> {
    let mut parts = vec![String::new()];
    for line in lines {
        let mut end = line.len().min(most - 1);
        while !line.is_char_boundary(end) {
            end -= 1;
        }
        if parts.last().is_some_and(|p| p.len() + end + 1 > most) {
            parts.push(String::new());
        }
        if let Some(part) = parts.last_mut() {
            part.push_str(&line[..end]);
            part.push('\n');
        }
    }
    parts
}

impl App {
    /// Measured here because the library belongs to this thread. Opening the library's screen takes it as long.
    pub(crate) fn own(&mut self, r: &Value) -> Own {
        let mut lines = Vec::new();
        for (what, query) in [("list", ""), ("search", "-zzqx"), ("sorted by latest chapter", "")] {
            let sort = if what.starts_with("sorted") { json!("latest") } else { Value::Null };
            let started = Instant::now();
            let Ok(facts) = self.library_facts(&json!({ "query": query, "sort": sort })) else { continue };
            let size = facts.to_string().len();
            lines.push(format!("your library, {} manga, {what}: {}, {} KB", facts["total"], took(started), size / 1024));
        }
        let longest = self.library(|l| l.library()).ok().and_then(|all| all.into_iter().map(|e| (e.manga.chapters, e.manga.id)).max());
        if let Some((_, id)) = longest {
            let started = Instant::now();
            if let Ok(chapters) = self.library(|l| l.chapters(id)) {
                lines.push(format!("your longest manga, {} chapters: {}", chapters.len(), took(started)));
            }
        }
        Own { lines, files: r["files"].as_str().unwrap_or_default().into(), downloads: self.downloads.folder.clone() }
    }

    /// Keeps the lines in a file of their own, and makes QR codes of them.
    pub(crate) fn report(&self, reply: Reply, r: &Value) {
        let name: String = r["name"].as_str().unwrap_or_default().chars().filter(|c| c.is_ascii_digit() || *c == '-').collect();
        let lines: Vec<String> = r["lines"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
        let file = format!("benchmark-{name}.txt");
        let kept = replace_file(&self.dir.join(&file), (lines.join("\n") + "\n").as_bytes());
        let codes: Vec<_> = parts(&lines, CODE).iter().map(|p| web::code(p, CODE_SQUARES)).collect();
        match kept {
            Ok(()) => reply.send("report", json!({ "file": file, "codes": codes })),
            Err(e) => {
                crate::log::line(&format!("the report was not kept: {e}"));
                reply.error("storage");
            }
        }
    }
}

type Done = Result<(), String>;

fn code(fail: Fail) -> String {
    fail.code
}

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl Run {
    pub(crate) fn measure(&self) -> Done {
        let folder = self.dir.join("out/benchmark");
        let _ = fs::remove_dir_all(&folder);
        self.line(&format!("Asobiyomi {VERSION}, {}, {} of {} MB in use", self.platform.name, self.memory(), (self.platform.memory_total)() / MB));
        if let Some(free) = (self.platform.free_space)() {
            self.line(&format!("free on the card: {} MB", free / MB as u64));
            if free < SPACE {
                return Err(format!("the benchmarks need {} MB on the card", SPACE / MB as u64));
            }
        }
        let parts: [(&str, &dyn Fn(&Path) -> Done); 7] = [
            ("the card", &|f| self.card(f).map_err(text)),
            ("the database", &|f| self.small_changes(f).map_err(text)),
            ("the invented library", &|f| self.large_library(f).map_err(text)),
            ("files of pages", &|f| self.packed(f)),
            ("what is yours", &|_| self.yours()),
            ("extensions", &|_| self.opening()),
            ("the log", &|_| self.earlier()),
        ];
        let mut failed = Vec::new();
        for (what, measure) in parts {
            if self.reply.cancelled() {
                break;
            }
            // One that fails doesn't take the others with it.
            if let Err(e) = fs::create_dir_all(&folder).map_err(text).and_then(|()| measure(&folder)) {
                self.line(&format!("FAILED {what}: {e}"));
                failed.push(what);
            }
            let _ = fs::remove_dir_all(&folder);
        }
        if failed.is_empty() { Ok(()) } else { Err(failed.join(", ")) }
    }

    fn card(&self, folder: &Path) -> std::io::Result<()> {
        let (large, block) = (folder.join("large"), vec![7u8; MB]);
        let started = Instant::now();
        let mut file = File::create(&large)?;
        for _ in 0..LARGE_FILE {
            if self.reply.cancelled() {
                return Ok(());
            }
            file.write_all(&block)?;
        }
        file.sync_all()?;
        drop(file);
        let written = speed(LARGE_FILE * MB, started);
        let (started, mut block) = (Instant::now(), block);
        let mut file = File::open(&large)?;
        for _ in 0..LARGE_FILE {
            file.read_exact(&mut block)?;
        }
        self.line(&format!("card, {LARGE_FILE} MB: written {written}, read {}", speed(LARGE_FILE * MB, started)));
        let (started, mut dice) = (Instant::now(), Dice(1));
        for _ in 0..200 {
            file.seek(SeekFrom::Start(dice.next(LARGE_FILE * MB - 4096) as u64))?;
            file.read_exact(&mut block[..4096])?;
        }
        self.line(&format!("card, 200 places in a file: {}", took(started)));
        drop(file);
        fs::remove_file(&large)?;

        let small = folder.join("small");
        fs::create_dir_all(&small)?;
        let name = |i: usize| small.join(format!("{i}.jpg"));
        let started = Instant::now();
        for i in 0..SMALL_FILES {
            fs::write(name(i), &block[..SMALL_FILE])?;
        }
        let written = took(started);
        let started = Instant::now();
        let found = fs::read_dir(&small)?.count();
        let listed = took(started);
        let started = Instant::now();
        for i in 0..SMALL_FILES {
            fs::read(name(i))?;
        }
        self.line(&format!("card, {found} files of 40 KB: written {written}, listed {listed}, read {}", took(started)));
        Ok(())
    }

    fn small_changes(&self, folder: &Path) -> asobi_db::Result<()> {
        let db = asobi_db::connect(&folder.join("speed.db").to_string_lossy(), asobi_db::vfs::NAME)?;
        db.execute_batch("CREATE TABLE log (n INTEGER PRIMARY KEY, text TEXT)")?;
        for (safe, what) in [("FULL", "each safe before the next"), ("NORMAL", "without waiting")] {
            db.execute_batch(&format!("PRAGMA synchronous={safe}; DELETE FROM log;"))?;
            let (started, mut longest) = (Instant::now(), 0);
            for n in 0..CHANGES {
                if self.reply.cancelled() {
                    return Ok(());
                }
                let one = Instant::now();
                db.execute("INSERT INTO log VALUES (?1, 'page 12 of 20')", [n])?;
                longest = longest.max(one.elapsed().as_millis());
            }
            let each = started.elapsed().as_secs_f64() * 1000.0 / f64::from(CHANGES);
            self.line(&format!("database, {CHANGES} changes: {each:.2} ms each, {longest} ms at most, {what}"));
        }
        Ok(())
    }

    fn large_library(&self, folder: &Path) -> asobi_db::Result<()> {
        let started = Instant::now();
        let (mut library, _) = Library::open(&folder.join("library.db"))?;
        self.line(&format!("library, made empty: {}", took(started)));
        let (started, mut dice) = (Instant::now(), Dice(2));
        for from in (0..MANGA).step_by(RESTORE_MANGA) {
            if self.reply.cancelled() {
                return Ok(());
            }
            library.restore(&(from..from + RESTORE_MANGA).map(|n| invented(n, &mut dice)).collect::<Vec<_>>())?;
        }
        self.line(&format!("library, {MANGA} manga with {} chapters restored: {}", (MANGA - 1) * CHAPTERS + LONGEST, took(started)));

        let started = Instant::now();
        let all = library.library()?;
        self.line(&format!("library, list of {MANGA}: {}", took(started)));
        let started = Instant::now();
        library.latest_chapters()?;
        self.line(&format!("library, latest chapter of each: {}", took(started)));
        for (query, what) in [("quiet zzqx", "two words"), ("winter -zzqx", "one word, one excluded")] {
            let started = Instant::now();
            let found = search(&library, query)?;
            self.line(&format!("library, search with descriptions, {what}: {}, {found} found", took(started)));
        }
        let Some(longest) = all.iter().max_by_key(|e| e.manga.chapters).map(|e| e.manga.id) else { return Ok(()) };
        let started = Instant::now();
        let chapters = library.chapters(longest)?;
        self.line(&format!("library, {} chapters of one manga: {}", chapters.len(), took(started)));
        let started = Instant::now();
        for (page, chapter) in chapters.iter().take(20).enumerate() {
            library.save_progress(chapter.id, page as i64, page % 5 == 4, 1000)?;
        }
        self.line(&format!("library, 20 pages read: {}", took(started)));
        let ids: Vec<_> = all.iter().filter(|e| e.manga.id != longest).take(500).map(|e| e.manga.id).collect();
        let started = Instant::now();
        library.set_manga_read(&ids, true)?;
        self.line(&format!("library, {} manga marked as read: {}", ids.len(), took(started)));
        let started = Instant::now();
        for id in library.to_back_up()? {
            if self.reply.cancelled() {
                return Ok(());
            }
            library.whole(id)?;
        }
        self.line(&format!("library, all of it read for a backup: {}", took(started)));
        Ok(())
    }

    /// The same pages as RAR, 7z and zip, opened as the reader does.
    fn packed(&self, folder: &Path) -> Done {
        let manga = folder.join("manga");
        fs::create_dir_all(&manga).map_err(text)?;
        let (mut single, kept) = (Vec::new(), folder.join("unpacked"));
        for name in ["pages.rar", "pages.7z", "pages.cbz"] {
            let started = Instant::now();
            if name.ends_with("cbz") {
                let size = chapter_file::pack(&single, "", &manga.join(name)).map_err(text)?;
                self.line(&format!("cbz, {} pages packed: {}", single.len(), speed(size as usize, started)));
            } else {
                fs::write(manga.join(name), fs::read(self.own.files.join(name)).map_err(text)?).map_err(text)?;
            }
            let chapter = format!("manga/{name}");
            let started = Instant::now();
            let mut file = Opened::new(folder, &chapter, Some(kept.clone())).map_err(code)?;
            let first = file.page(0).map_err(code)?;
            let opened = took(started);
            let (started, mut bytes, mut pages) = (Instant::now(), 0, Vec::new());
            for i in 1..file.names().len() {
                let page = file.page(i).map_err(code)?;
                bytes += page.len();
                pages.push(page);
            }
            let others = speed(bytes, started);
            // For the cbz. Not in the time above: to write these takes longer than to unpack them.
            if name.ends_with("rar") {
                for (i, page) in pages.iter().enumerate() {
                    single.push(folder.join(format!("{}.jpg", i + 1)));
                    fs::write(&single[i], page).map_err(text)?;
                }
            }
            drop(file);
            let started = Instant::now();
            let mut file = Opened::new(folder, &chapter, Some(kept.clone())).map_err(code)?;
            let last = file.names().len() - 1;
            file.page(last).map_err(code)?;
            let ending = name.rsplit('.').next().unwrap_or_default();
            self.line(&format!("{ending}, first page of {} KB: {opened}, others {others}, last one at once: {}", first.len() / 1024, took(started)));
        }
        Ok(())
    }

    fn yours(&self) -> Done {
        self.own.lines.iter().for_each(|l| self.line(l));
        let started = Instant::now();
        if let Ok(files) = found_downloads::files(&self.own.downloads, &self.reply.stop) {
            let listed = took(started);
            let some: Vec<_> = files.iter().step_by((files.len() / 50).max(1)).take(50).collect();
            let started = Instant::now();
            let ours = some.iter().filter(|f| chapter_file::origin(&self.own.downloads.join(f)).is_some()).count();
            self.line(&format!("your downloads, {} files: listed {listed}, {} of them opened {}, {ours} are ours", files.len(), some.len(), took(started)));
        }
        // One of each kind among the local files, as the reader opens it.
        let base = self.dir.join("local");
        let kept = self.dir.join("out/benchmark/unpacked");
        let names = |folder: &Path| fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).collect::<Vec<_>>();
        let mut seen: Vec<String> = Vec::new();
        for manga in names(&base).into_iter().filter(|m| base.join(m).is_dir()).take(200) {
            for file in names(&base.join(&manga)) {
                let kind = file.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
                if !["cbz", "zip", "cbr", "rar", "cb7", "7z", "cbt", "epub"].contains(&kind.as_str()) || seen.contains(&kind) {
                    continue;
                }
                if self.reply.cancelled() {
                    return Ok(());
                }
                let size = fs::metadata(base.join(&manga).join(&file)).map_or(0, |m| m.len()) / MB as u64;
                let measured = (|| {
                    let started = Instant::now();
                    let mut open = Opened::new(&base, &format!("{manga}/{file}"), Some(kept.clone()))?;
                    open.page(0)?;
                    let (first, started) = (took(started), Instant::now());
                    let (count, to) = (open.names().len(), (open.names().len() - 1).min(JUMP - 1));
                    open.page(to)?;
                    Ok::<_, Fail>(format!("{count} pages: first page {first}, then page {} {}", to + 1, took(started)))
                })();
                self.line(&format!("your {kind} of {size} MB, {}", measured.unwrap_or_else(|f| format!("can't be opened: {}", f.code))));
                seen.push(kind);
            }
        }
        Ok(())
    }

    /// How long installed extensions take to start, without asking their sites.
    fn opening(&self) -> Done {
        set_host(Box::<TestSites>::default());
        for path in self.extensions().into_iter().filter(|p| self.allows(p)).take(4) {
            if self.reply.cancelled() {
                break;
            }
            let apk = fs::read(&path).map_err(text)?;
            let started = Instant::now();
            let opened = Extension::open(&apk, crate::network::USER_AGENT).and_then(|e| {
                let (opened, started) = (took(started), Instant::now());
                let count = e.sources()?.len();
                Ok(format!("opened {opened}, {count} sources {}", took(started)))
            });
            self.line(&format!("an extension of {} KB: {}", apk.len() / 1024, opened.unwrap_or_else(|e| format!("failed, {}", e.kind))));
        }
        self.line(&format!("memory after that: {} MB", self.memory()));
        Ok(())
    }

    fn earlier(&self) -> Done {
        let log = match log::last(&self.dir.join("log.txt"), MB as u64) {
            Ok(log) => String::from_utf8_lossy(&log).into_owned(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(text(e)),
        };
        from_log(&log).into_iter().for_each(|l| self.line(&format!("earlier: {l}")));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_lines_without_names_leave_the_log() {
        let log = "screen manga: A Secret Title\nreader: 20 turns, 19 to pages that were ready, 30 ms at most\nreader: A Secret Title\n\
            steps of a manga, 12 chapters: site 3 ms\nsteps of A Secret Title\n5 files among the downloads, 0 unknown to the library, 0 not ours or damaged, 3 ms\n\
            earlier: 7 files among the downloads, 0 unknown to the library, 0 not ours or damaged, 4 ms";
        let found = from_log(log);
        assert_eq!(found.len(), 3, "{found:?}");
        assert!(!found.join(" ").contains("Secret"));
    }

    #[test]
    fn parts_end_between_lines() {
        let lines: Vec<String> = ["abcd", "efg", "çççççç"].map(String::from).into();
        assert_eq!(parts(&lines, 10), ["abcd\nefg\n", "çççç\n"]);
    }
}
