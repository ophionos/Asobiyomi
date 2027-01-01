//! Pictures that the user keeps, and what else makes a manga their own: its cover and notes.
//!
//! | Request | Events |
//! |---|---|
//! | `save_page` with `chapter`, `index` | `saved` with `file`: where it is, below the app's folder |
//! | `save_cover` with `manga` | the same |
//! | `pictures` with `manga` | `pictures` with `files`: those in its folder and those in none, that can be its cover |
//! | `set_cover` with `manga` and `file`, one of these, or with `chapter` and `index`; `manga` alone: the source's cover again | `done` |
//! | `notes` with `manga`, `text` | `done` |
//!
//! Saved pictures are in `pictures`, as the site sent them, and are the user's: the app never deletes one. Own covers are copies in
//! `own-covers`, named by what is in them. They are not in the cache, which is emptied and makes room by itself.

use crate::app::{replace_file, App};
use crate::chapter_file::{ending, name};
use crate::limits::LOCAL_PAGE;
use crate::local::{entries, inside, is_picture};
use crate::reading::{picture, strange_start};
use crate::{log, Fail, Reply};
use asobi_db::Manga;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};

const SAVED: &str = "pictures";
const COVERS: &str = "own-covers";

fn storage(e: std::io::Error) -> Fail {
    Fail { code: "storage".into(), detail: e.to_string() }
}

/// Writes a picture under this name, without an ending, and says what it is called. One that is there already is not written twice, and
/// another one of this name stays as well.
fn save(folder: &Path, name: &str, bytes: &[u8]) -> std::io::Result<String> {
    std::fs::create_dir_all(folder)?;
    let mut count = 1;
    loop {
        let more = if count > 1 { format!(" ({count})") } else { String::new() };
        let file = format!("{name}{more}.{}", ending(bytes));
        let path = folder.join(&file);
        match path.metadata() {
            Ok(there) if there.len() == bytes.len() as u64 && std::fs::read(&path)? == bytes => return Ok(file),
            Ok(_) => count += 1,
            Err(_) => return replace_file(&path, bytes).map(|()| file),
        }
    }
}

/// The pictures of a folder, in the order of their names. None if it isn't there.
fn list(folder: &Path) -> Vec<String> {
    entries(folder).into_iter().flatten().filter(|e| !e.folder && is_picture(&e.name)).map(|e| e.name).collect()
}

fn read(file: &Path) -> Result<Vec<u8>, Fail> {
    let mut bytes = Vec::new();
    let gone = |_| Fail::new("not_found");
    std::fs::File::open(file).map_err(gone)?.take(LOCAL_PAGE + 1).read_to_end(&mut bytes).map_err(gone)?;
    if bytes.len() as u64 > LOCAL_PAGE || strange_start(&bytes).is_some() { Err(Fail::new("not_shown")) } else { Ok(bytes) }
}

fn folder_of(m: &Manga) -> String {
    name(&m.info.title, 70)
}

impl App {
    /// Gives the request back when it isn't one of these.
    pub(crate) fn pictures_request(&mut self, request: &str, reply: Reply, r: &Value) -> Option<Reply> {
        let id = |key: &str| r[key].as_i64().unwrap_or_default();
        match request {
            "save_page" => match self.stored_chapter(id("chapter")) {
                Ok((c, m)) => {
                    let (group, chapter) = (&c.info.scanlators, &c.info.name);
                    let chapter = if group.is_empty() { chapter.clone() } else { format!("{group} {chapter}") };
                    self.save_picture(reply, r, &m, format!("{} {:03}", name(&chapter, 70), id("index") + 1));
                }
                Err(fail) => reply.fail(&fail),
            },
            "save_cover" => match self.stored_manga(id("manga")) {
                Ok(m) => self.save_picture(reply, r, &m, format!("{} cover", folder_of(&m))),
                Err(fail) => reply.fail(&fail),
            },
            "pictures" => match self.stored_manga(id("manga")) {
                Ok(m) => {
                    let (folder, own) = (self.dir.join(SAVED), folder_of(&m));
                    self.pool.run(reply.stop.clone(), move |_| {
                        let mut files: Vec<String> = list(&folder.join(&own)).into_iter().map(|f| format!("{own}/{f}")).collect();
                        files.extend(list(&folder));
                        reply.send("pictures", json!({ "files": files }));
                    });
                }
                Err(fail) => reply.fail(&fail),
            },
            "set_cover" => match self.stored_manga(id("manga")) {
                Err(fail) => reply.fail(&fail),
                Ok(m) => self.set_cover(reply, r, m.id),
            },
            "notes" => {
                let text = r["text"].as_str().unwrap_or_default().trim();
                let set = self.stored_manga(id("manga")).and_then(|m| self.library(|l| l.set_notes(m.id, text)));
                reply.end("done", set.map(|()| json!({})));
            }
            _ => return Some(reply),
        }
        None
    }

    fn save_picture(&mut self, reply: Reply, r: &Value, m: &Manga, name: String) {
        let (folder, below, pool) = (self.dir.join(SAVED), folder_of(m), self.pool.clone());
        self.picture_of(r, reply.with_bytes(move |reply, bytes| {
            // Even if nobody waits for the answer any more.
            pool.run(Default::default(), move |_| {
                let saved = save(&folder.join(&below), &name, &bytes).map_err(storage);
                log::line(if saved.is_ok() { "a picture was saved" } else { "a picture was not saved" });
                reply.end("saved", saved.map(|file| json!({ "file": format!("{SAVED}/{below}/{file}") })));
            });
        }));
    }

    /// The page or cover that a request names.
    fn picture_of(&mut self, r: &Value, reply: Reply) {
        let kind = if r["chapter"].is_i64() { "page" } else { "cover" };
        self.image(reply, &json!({ "kind": kind, "manga": r["manga"], "chapter": r["chapter"], "index": r["index"] }));
    }

    fn set_cover(&mut self, reply: Reply, r: &Value, manga: i64) {
        let (folder, pool, back) = (self.dir.join(COVERS), self.pool.clone(), self.back.clone());
        let keep = move |reply: Reply, bytes: Vec<u8>| {
            let hash: String = Sha256::digest(&bytes)[..16].iter().map(|b| format!("{b:02x}")).collect();
            let file = format!("{hash}.{}", ending(&bytes));
            let kept = std::fs::create_dir_all(&folder).and_then(|()| replace_file(&folder.join(&file), &bytes)).map_err(storage);
            back.run(move |app| {
                let set = kept.and_then(|()| app.choose_cover(manga, file));
                reply.end("done", set.map(|()| json!({})));
            });
        };
        if let Some(file) = r["file"].as_str() {
            let parts = file.split('/').count();
            let path = if parts <= 2 { inside(&self.dir.join(SAVED), file, parts) } else { Err(Fail::new("not_found")) };
            pool.run(reply.stop.clone(), move |_| match path.and_then(|p| read(&p)) {
                Ok(bytes) => keep(reply, bytes),
                Err(fail) => reply.fail(&fail),
            });
        } else if r["chapter"].is_i64() {
            self.picture_of(r, reply.with_bytes(move |reply, bytes| {
                pool.run(Default::default(), move |_| keep(reply, bytes));
            }));
        } else {
            let set = self.choose_cover(manga, String::new());
            reply.end("done", set.map(|()| json!({})));
        }
    }

    /// Empty: the source's.
    fn choose_cover(&mut self, manga: i64, file: String) -> Result<(), Fail> {
        let before = self.stored_manga(manga)?.own_cover;
        self.library(|l| l.set_own_cover(manga, &file))?;
        self.drop_own_cover(before);
        Ok(())
    }

    /// Deletes one that no manga has any more.
    pub(crate) fn drop_own_cover(&mut self, file: String) {
        if !file.is_empty() && self.library(|l| l.uses_cover(&file)).is_ok_and(|used| !used) {
            let _ = std::fs::remove_file(self.own_cover_file(&file));
        }
    }

    fn own_cover_file(&self, file: &str) -> PathBuf {
        self.dir.join(COVERS).join(file)
    }

    /// If someone deleted the file, there is still the source's.
    pub(crate) fn own_cover(&mut self, reply: Reply, m: Manga, fresh: bool) {
        let (file, back) = (self.own_cover_file(&m.own_cover), self.back.clone());
        self.pool.run(reply.stop.clone(), move |_| match std::fs::read(file).map_err(storage).and_then(picture) {
            Ok(bytes) => reply.data("image", bytes),
            Err(_) => back.run(move |app| app.cover_of_source(reply, m, fresh)),
        });
    }
}
