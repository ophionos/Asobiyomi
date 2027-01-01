//! Cuts the power while the database writes, at every moment, and looks at what is left.
//!
//! The simulated card may keep or lose any write since the last sync, and may keep half of one. That is worse than most
//! real cards. It doesn't cover a card that lies about syncing, or one that damages data it wasn't writing.

use asobi_db::{connect, vfs};
use std::collections::BTreeMap;
use std::io;
use std::sync::{Arc, Mutex};

/// A small random generator, the same in each run.
struct Random(u64);
impl Random {
    fn next(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as usize % below
    }
}

#[derive(Clone)]
enum Change {
    Write(u64, Vec<u8>),
    Length(u64),
}

fn apply(data: &mut Vec<u8>, change: &Change) {
    match change {
        Change::Write(at, bytes) => {
            let end = *at as usize + bytes.len();
            if data.len() < end {
                data.resize(end, 0);
            }
            data[*at as usize..end].copy_from_slice(bytes);
        }
        Change::Length(n) => data.resize(*n as usize, 0),
    }
}

#[derive(Clone, Default)]
struct Content {
    /// What the program sees.
    now: Vec<u8>,
    /// What is certainly on the card, and what may be.
    safe: Vec<u8>,
    waiting: Vec<Change>,
}

#[derive(Default)]
struct Card {
    files: BTreeMap<String, Content>,
    /// Writes and syncs left until the power goes.
    left: Option<usize>,
}

impl Card {
    fn step(&mut self) -> io::Result<()> {
        match &mut self.left {
            Some(0) => Err(io::Error::other("no power")),
            Some(n) => {
                *n -= 1;
                Ok(())
            }
            None => Ok(()),
        }
    }
    fn cut(&mut self, random: &mut Random) {
        for file in self.files.values_mut() {
            let keep = random.next(4);
            for change in std::mem::take(&mut file.waiting) {
                // Lose all, keep all, or any mixture.
                match (keep, random.next(3)) {
                    (0, _) | (2 | 3, 0) => {}
                    (2 | 3, 1) => match change {
                        Change::Write(at, mut bytes) => {
                            bytes.truncate(random.next(bytes.len() + 1));
                            apply(&mut file.safe, &Change::Write(at, bytes));
                        }
                        other => apply(&mut file.safe, &other),
                    },
                    _ => apply(&mut file.safe, &change),
                }
            }
            file.now = file.safe.clone();
        }
        self.left = None;
    }
}

#[derive(Clone)]
struct TestDisk(Arc<Mutex<Card>>);
struct TestFile(TestDisk, String);

impl TestFile {
    fn change(&mut self, change: Change) -> io::Result<()> {
        let mut card = self.0 .0.lock().unwrap();
        card.step()?;
        let file = card.files.get_mut(&self.1).ok_or(io::ErrorKind::NotFound)?;
        apply(&mut file.now, &change);
        file.waiting.push(change);
        Ok(())
    }
}

impl vfs::Handle for TestFile {
    fn read(&mut self, at: u64, into: &mut [u8]) -> io::Result<usize> {
        let card = self.0 .0.lock().unwrap();
        let data = &card.files[&self.1].now;
        let from = (at as usize).min(data.len());
        let n = into.len().min(data.len() - from);
        into[..n].copy_from_slice(&data[from..from + n]);
        Ok(n)
    }
    fn write(&mut self, at: u64, data: &[u8]) -> io::Result<()> {
        // The card takes a long write in parts: the power can go between two, and each can be lost by itself.
        let parts = data.chunks(4096).enumerate();
        parts.into_iter().try_for_each(|(i, part)| self.change(Change::Write(at + i as u64 * 4096, part.to_vec())))
    }
    fn set_len(&mut self, len: u64) -> io::Result<()> {
        self.change(Change::Length(len))
    }
    fn len(&mut self) -> io::Result<u64> {
        Ok(self.0 .0.lock().unwrap().files[&self.1].now.len() as u64)
    }
    fn sync(&mut self) -> io::Result<()> {
        let mut card = self.0 .0.lock().unwrap();
        card.step()?;
        let file = card.files.get_mut(&self.1).unwrap();
        file.safe = file.now.clone();
        file.waiting.clear();
        Ok(())
    }
}

impl vfs::Disk for TestDisk {
    fn open(&self, path: &str, create: bool) -> io::Result<Box<dyn vfs::Handle>> {
        let mut card = self.0.lock().unwrap();
        if !card.files.contains_key(path) {
            if !create {
                return Err(io::ErrorKind::NotFound.into());
            }
            card.files.insert(path.into(), Content::default());
        }
        Ok(Box::new(TestFile(self.clone(), path.into())))
    }
    fn delete(&self, path: &str) -> io::Result<()> {
        let mut card = self.0.lock().unwrap();
        card.step()?;
        card.files.remove(path).map(drop).ok_or(io::ErrorKind::NotFound.into())
    }
    fn exists(&self, path: &str) -> bool {
        self.0.lock().unwrap().files.contains_key(path)
    }
}

#[test]
fn no_power_cut_damages_the_database() {
    let disk = TestDisk(Arc::default());
    let name = c"test-card";
    vfs::register(name, Box::new(disk.clone()));
    let mut random = Random(0x1234_5678_9abc_def1);
    let (mut cuts, mut lost) = (0, 0);
    // The number of the last change that SQLite called done.
    let mut done = 0i64;
    for round in 0..3000 {
        disk.0.lock().unwrap().left = Some(random.next(400));
        let mut tried = done;
        // Any error is the power cut: every one below comes from `step`.
        let _ = (|| -> asobi_db::Result<()> {
            let mut db = connect("card/test.db", name)?;
            db.execute_batch(
                "CREATE TABLE IF NOT EXISTS log (n INTEGER PRIMARY KEY, text TEXT);
                 CREATE TABLE IF NOT EXISTS total (n INTEGER); ",
            )?;
            // Checkpoints often, so that cuts hit them too.
            db.pragma_update(None, "wal_autocheckpoint", 8)?;
            loop {
                tried = done + 1;
                let change = db.transaction()?;
                change.execute("INSERT INTO log VALUES (?1, ?2)", (tried, "x".repeat(random.next(9000))))?;
                change.execute("DELETE FROM log WHERE n < ?1", [tried - 30])?;
                change.execute("DELETE FROM total", [])?;
                change.execute("INSERT INTO total VALUES (?1)", [tried])?;
                change.commit()?;
                done = tried;
            }
        })();
        disk.0.lock().unwrap().cut(&mut random);
        cuts += 1;

        let db = connect("card/test.db", name).unwrap_or_else(|e| panic!("round {round}: {e}"));
        let state: String = db.query_row("PRAGMA integrity_check", [], |r| r.get(0)).unwrap();
        assert_eq!(state, "ok", "round {round}");
        let found = match db.query_row("SELECT (SELECT max(n) FROM log), (SELECT n FROM total)", [], |r| {
            Ok((r.get::<_, Option<i64>>(0)?.unwrap_or(0), r.get::<_, Option<i64>>(1)?.unwrap_or(0)))
        }) {
            Ok((log, total)) => {
                assert_eq!(log, total, "round {round}: half a change");
                log
            }
            // Cut before the tables were there.
            Err(_) if done == 0 => 0,
            Err(e) => panic!("round {round}: {e}"),
        };
        // What was called done is there. The one after it may be, if only the answer was cut off.
        assert!(found == done || found == tried, "round {round}: {done} was done, but {found} is there");
        lost += tried - found;
        done = found;
    }
    println!("{cuts} power cuts, {done} changes kept, {lost} unfinished ones undone");
    assert!(done > 1000);
}
