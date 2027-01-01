use crate::{now_ms, DownloadState, Result};
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::collections::HashMap;

pub struct Library {
    pub(crate) db: Connection,
}

/// What a source says about a manga. Stored exactly as given.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MangaInfo {
    pub url: String,
    pub title: String,
    pub author: String,
    pub artist: String,
    pub description: String,
    pub genre: String,
    pub status: i64,
    pub cover: String,
    pub update_strategy: String,
    pub memo: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Manga {
    pub id: i64,
    pub source: i64,
    pub info: MangaInfo,
    /// When it was added to the library.
    pub favorite_at: Option<i64>,
    pub reader_flags: i64,
    pub chapter_flags: i64,
    /// The source has told us the details, not only what a list shows.
    pub initialized: bool,
    /// Without those by hidden groups, and so is `unread`.
    pub chapters: i64,
    pub unread: i64,
    /// How many are by groups that the user hid.
    pub hidden: i64,
    /// What the user wrote about it.
    pub notes: String,
    /// The name of the picture that the user chose as its cover. Empty: it has the source's.
    pub own_cover: String,
    /// When the source last told us about it. 0: never, or before version 0.2.
    pub asked_at: i64,
}

impl Manga {
    /// The source has listed some, whether they are shown or not.
    pub fn has_chapters(&self) -> bool {
        self.chapters + self.hidden > 0
    }

    /// The source says so: its chapters are asked for only once.
    pub fn never_changes(&self) -> bool {
        self.has_chapters() && self.info.update_strategy == "ONLY_FETCH_ONCE"
    }
}

/// A manga as lists show it.
#[derive(Clone, Debug, PartialEq)]
pub struct Listed {
    pub id: i64,
    pub title: String,
    pub favorite: bool,
}

fn listed(r: &Row) -> Result<Listed> {
    Ok(Listed { id: r.get(0)?, title: r.get(1)?, favorite: r.get(2)? })
}

const LISTED: &str = "SELECT id, remote_title, user_favorite_at IS NOT NULL FROM manga";

#[derive(Clone, Debug, PartialEq)]
pub struct ChapterInfo {
    pub url: String,
    pub name: String,
    pub scanlators: String,
    /// Negative: nobody knows.
    pub number: f64,
    pub date_upload: i64,
    pub memo: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chapter {
    pub id: i64,
    pub manga: i64,
    pub info: ChapterInfo,
    /// Its place in the source's list: 0 is the first there, usually the newest.
    pub order: i64,
    pub read: bool,
    pub bookmark: bool,
    pub last_page: i64,
    pub date_fetch: i64,
    pub download: Option<DownloadState>,
    /// By a group that the user hid.
    pub hidden: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LibraryEntry {
    pub manga: Manga,
    pub last_read_at: Option<i64>,
    /// The name of the chapter that was read last.
    pub last_read: Option<String>,
    pub bookmarked: bool,
    /// How many of its chapters are on the card.
    pub downloaded: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HistoryEntry {
    pub manga: i64,
    pub chapter: i64,
    pub source: i64,
    pub title: String,
    pub cover: String,
    pub chapter_name: String,
    pub chapter_number: f64,
    pub last_page: i64,
    pub read: bool,
    pub read_at: i64,
}

/// What [`Library::merge_chapters`] did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Merged {
    pub added: usize,
    pub removed: usize,
    /// Of the added ones, how many took over from a removed one.
    pub moved: usize,
    /// The added ones that took over from nobody and aren't hidden.
    pub new: Vec<i64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Store {
    pub index_url: String,
    pub name: String,
    pub badge_label: String,
    pub signing_key: String,
    pub contact_website: String,
    pub contact_discord: String,
    pub legacy: bool,
    pub list_url: String,
    pub icon_url: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extension {
    pub package: String,
    pub name: String,
    pub version_code: i64,
    pub version_name: String,
    pub lib_version: String,
    /// Empty when the user put the file on the card.
    pub store_url: String,
    /// SHA-256 of its certificate.
    pub signing_key: String,
    pub file: String,
    pub sources: String,
    pub preferences: String,
}

const MANGA: &str = "m.id, m.source_id, m.remote_url, m.remote_title, m.remote_author, m.remote_artist, m.remote_description, \
    m.remote_genre, m.remote_status, m.remote_cover, m.remote_update_strategy, m.remote_memo, m.user_favorite_at, \
    m.user_reader_flags, m.user_chapter_flags, m.state_initialized, m.state_chapters, m.state_unread, m.state_asked_at, m.state_hidden, \
    m.user_notes, m.user_cover";

fn manga(r: &Row) -> Result<Manga> {
    Ok(Manga {
        id: r.get(0)?,
        source: r.get(1)?,
        info: MangaInfo {
            url: r.get(2)?,
            title: r.get(3)?,
            author: r.get(4)?,
            artist: r.get(5)?,
            description: r.get(6)?,
            genre: r.get(7)?,
            status: r.get(8)?,
            cover: r.get(9)?,
            update_strategy: r.get(10)?,
            memo: r.get(11)?,
        },
        favorite_at: r.get(12)?,
        reader_flags: r.get(13)?,
        chapter_flags: r.get(14)?,
        initialized: r.get(15)?,
        chapters: r.get(16)?,
        unread: r.get(17)?,
        asked_at: r.get(18)?,
        hidden: r.get(19)?,
        notes: r.get(20)?,
        own_cover: r.get(21)?,
    })
}

const CHAPTER: &str = "id, manga_id, remote_url, remote_name, remote_scanlators, remote_number, remote_date_upload, remote_memo, \
    remote_order, user_read, user_bookmark, user_last_page_read, state_date_fetch, \
    (SELECT d.state FROM download d WHERE d.chapter_id = chapter.id), state_hidden";

fn chapter(r: &Row) -> Result<Chapter> {
    Ok(Chapter {
        id: r.get(0)?,
        manga: r.get(1)?,
        info: ChapterInfo {
            url: r.get(2)?,
            name: r.get(3)?,
            scanlators: r.get(4)?,
            number: r.get(5)?,
            date_upload: r.get(6)?,
            memo: r.get(7)?,
        },
        order: r.get(8)?,
        read: r.get(9)?,
        bookmark: r.get(10)?,
        last_page: r.get(11)?,
        date_fetch: r.get(12)?,
        download: r.get::<_, Option<i64>>(13)?.map(DownloadState::from),
        hidden: r.get(14)?,
    })
}

impl Library {
    // ---- Manga ----

    /// Remembers manga from a source's list and returns them, in the same order. What a list says is often short, so a
    /// manga whose details we have keeps them.
    pub fn remember(&mut self, source: i64, list: &[MangaInfo]) -> Result<Vec<Listed>> {
        let change = self.db.transaction()?;
        let mut found = Vec::with_capacity(list.len());
        {
            let mut add = change.prepare_cached(
                "INSERT INTO manga (source_id, remote_url, remote_title, remote_author, remote_artist, remote_description,
                    remote_genre, remote_status, remote_cover, remote_update_strategy, remote_memo)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                 ON CONFLICT DO UPDATE SET remote_title = excluded.remote_title,
                    remote_cover = iif(excluded.remote_cover = '', remote_cover, excluded.remote_cover),
                    remote_memo = coalesce(excluded.remote_memo, remote_memo)
                 WHERE state_initialized = 0 AND (remote_title <> excluded.remote_title
                    OR excluded.remote_cover NOT IN ('', remote_cover)
                    OR coalesce(excluded.remote_memo, remote_memo) IS NOT remote_memo)",
            )?;
            let mut get = change.prepare_cached(&format!("{LISTED} WHERE source_id = ?1 AND remote_url = ?2"))?;
            for m in list {
                add.execute(params![
                    source, m.url, m.title, m.author, m.artist, m.description, m.genre, m.status, m.cover, m.update_strategy, m.memo
                ])?;
                found.push(get.query_row(params![source, m.url], listed)?);
            }
        }
        change.commit()?;
        Ok(found)
    }

    /// The manga with these numbers, in this order. None if one of them is gone.
    pub fn listed(&mut self, ids: &[i64]) -> Result<Option<Vec<Listed>>> {
        // One transaction, or each of them would lock the file.
        let look = self.db.transaction()?;
        let mut get = look.prepare_cached(&format!("{LISTED} WHERE id = ?1"))?;
        ids.iter().map(|id| get.query_row([id], listed).optional()).collect()
    }

    pub fn manga(&self, id: i64) -> Result<Option<Manga>> {
        self.db.prepare_cached(&format!("SELECT {MANGA} FROM manga m WHERE id = ?1"))?.query_row([id], manga).optional()
    }

    /// The source's details. They replace the earlier ones, except that an empty title or cover doesn't, and the address stays:
    /// it is what identifies the manga.
    pub fn set_details(&self, id: i64, m: &MangaInfo) -> Result<()> {
        self.db
            .prepare_cached(
                "UPDATE manga SET remote_title = iif(?2 = '', remote_title, ?2), remote_author = ?3, remote_artist = ?4,
                    remote_description = ?5, remote_genre = ?6, remote_status = ?7,
                    remote_cover = iif(?8 = '', remote_cover, ?8), remote_update_strategy = ?9, remote_memo = ?10,
                    state_initialized = 1, state_asked_at = ?11
                 WHERE id = ?1",
            )?
            .execute(params![
                id, m.title, m.author, m.artist, m.description, m.genre, m.status, m.cover, m.update_strategy, m.memo, now_ms()
            ])?;
        Ok(())
    }

    /// Puts a manga into the library or takes it out. Its chapters and progress stay either way.
    pub fn set_favorite(&mut self, id: i64, favorite: bool) -> Result<()> {
        self.set_favorites(&[id], favorite)
    }

    /// The same for several, all or none.
    pub fn set_favorites(&mut self, ids: &[i64], favorite: bool) -> Result<()> {
        let at = favorite.then(now_ms);
        let change = self.db.transaction()?;
        for id in ids {
            // A second "add" keeps the first date.
            change
                .prepare_cached("UPDATE manga SET user_favorite_at = iif(?2 IS NULL, NULL, coalesce(user_favorite_at, ?2)) WHERE id = ?1")?
                .execute(params![id, at])?;
        }
        change.commit()
    }

    pub fn set_reader_flags(&self, id: i64, flags: i64) -> Result<()> {
        self.db.execute("UPDATE manga SET user_reader_flags = ?2 WHERE id = ?1", [id, flags]).map(drop)
    }

    pub fn set_chapter_flags(&self, id: i64, flags: i64) -> Result<()> {
        self.db.execute("UPDATE manga SET user_chapter_flags = ?2 WHERE id = ?1", [id, flags]).map(drop)
    }

    /// The same order and filter of chapters for every manga outside the library, and if wanted for those in it. Only the bits in `mask`
    /// change: the others are kept for backups.
    pub fn set_all_chapter_flags(&self, flags: i64, mask: i64, library: bool) -> Result<()> {
        self.db
            .execute(
                "UPDATE manga SET user_chapter_flags = (user_chapter_flags & ~?2) | (?1 & ?2)
                 WHERE (?3 OR user_favorite_at IS NULL) AND user_chapter_flags & ?2 <> ?1 & ?2",
                params![flags, mask, library],
            )
            .map(drop)
    }

    /// Every manga is read as the settings say.
    pub fn reset_reader_flags(&self) -> Result<()> {
        self.db.execute("UPDATE manga SET user_reader_flags = 0 WHERE user_reader_flags <> 0", []).map(drop)
    }

    /// Everything in the library, by title.
    pub fn library(&self) -> Result<Vec<LibraryEntry>> {
        // The description isn't on that screen, and it is most of the data.
        let columns = MANGA.replace("m.remote_description", "''");
        self.db
            .prepare_cached(&format!(
                "SELECT {columns}, (SELECT max(read_at) FROM history h WHERE h.manga_id = m.id),
                    EXISTS (SELECT 1 FROM chapter c WHERE c.manga_id = m.id AND c.user_bookmark <> 0 AND NOT c.state_hidden),
                    coalesce(there.count, 0),
                    (SELECT c.remote_name FROM history h JOIN chapter c ON c.id = h.chapter_id WHERE h.manga_id = m.id
                        ORDER BY h.read_at DESC, h.id DESC LIMIT 1)
                 FROM manga m LEFT JOIN (SELECT c.manga_id, count(*) AS count FROM download d JOIN chapter c ON c.id = d.chapter_id
                    WHERE d.state = 2 GROUP BY c.manga_id) there ON there.manga_id = m.id
                 WHERE user_favorite_at IS NOT NULL ORDER BY remote_title COLLATE NOCASE, id"
            ))?
            .query_map([], |r| {
                Ok(LibraryEntry {
                    manga: manga(r)?,
                    last_read_at: r.get(22)?,
                    bookmarked: r.get(23)?,
                    downloaded: r.get(24)?,
                    last_read: r.get(25)?,
                })
            })?
            .collect()
    }

    /// The descriptions of everything in the library, by the manga's id. Without those that are empty.
    pub fn descriptions(&self) -> Result<HashMap<i64, String>> {
        self.db
            .prepare_cached("SELECT id, remote_description FROM manga WHERE user_favorite_at IS NOT NULL AND remote_description <> ''")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect()
    }

    /// Of each manga in the library that has chapters: when its latest one was published, and when one was last found. Apart from
    /// [`Library::library`], because it looks at every chapter.
    pub fn latest_chapters(&self) -> Result<HashMap<i64, (i64, i64)>> {
        // One manga at a time. As one question, SQLite looks at the chapters of all manga that were ever opened, also outside the library.
        let mut times = self.db.prepare_cached(
            "SELECT max(remote_date_upload), max(state_date_fetch) FROM chapter WHERE manga_id = ?1 AND NOT state_hidden",
        )?;
        let mut found = HashMap::new();
        for id in self.db.prepare_cached("SELECT id FROM manga WHERE user_favorite_at IS NOT NULL")?.query_map([], |r| r.get(0))? {
            let id = id?;
            if let (Some(latest), Some(fetched)) = times.query_row([id], |r| Ok((r.get(0)?, r.get(1)?)))? {
                found.insert(id, (latest, fetched));
            }
        }
        Ok(found)
    }

    // ---- Chapters ----

    /// In the source's order, also those by hidden groups.
    pub fn chapters(&self, manga: i64) -> Result<Vec<Chapter>> {
        self.db
            .prepare_cached(&format!("SELECT {CHAPTER} FROM chapter WHERE manga_id = ?1 ORDER BY remote_order, id"))?
            .query_map([manga], chapter)?
            .collect()
    }

    pub fn chapter(&self, id: i64) -> Result<Option<Chapter>> {
        self.db.prepare_cached(&format!("SELECT {CHAPTER} FROM chapter WHERE id = ?1"))?.query_row([id], chapter).optional()
    }

    /// Brings the stored chapters in line with the source's new list. An empty list changes nothing: it is far more often a
    /// broken site than a manga that lost every chapter. A downloaded chapter stays when the source no longer lists it.
    pub fn merge_chapters(&mut self, manga: i64, list: &[ChapterInfo]) -> Result<Merged> {
        let mut merged = Merged::default();
        if list.is_empty() {
            return Ok(merged);
        }
        let mut gone: HashMap<String, Chapter> = self.chapters(manga)?.into_iter().map(|c| (c.info.url.clone(), c)).collect();
        let hidden = self.hidden_groups(manga)?;
        let now = now_ms();
        // The first time, all of them are new, so none is.
        let new_at = if gone.is_empty() { 0 } else { now };
        let change = self.db.transaction()?;
        {
            let mut update = change.prepare_cached(
                "UPDATE chapter SET remote_name = ?2, remote_scanlators = ?3, remote_number = ?4, remote_date_upload = ?5,
                    remote_order = ?6, remote_memo = ?7 WHERE id = ?1",
            )?;
            let mut add = change.prepare_cached(
                "INSERT INTO chapter (manga_id, remote_url, remote_name, remote_scanlators, remote_number, remote_date_upload,
                    remote_order, remote_memo, state_date_fetch, state_new_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) ON CONFLICT DO NOTHING",
            )?;
            let mut new = Vec::new();
            for (order, c) in list.iter().enumerate() {
                let order = order as i64;
                if let Some(old) = gone.remove(&c.url) {
                    // Most lists change little: don't write what is the same.
                    if old.info != *c || old.order != order {
                        update.execute(params![old.id, c.name, c.scanlators, c.number, c.date_upload, order, c.memo])?;
                    }
                } else if add.execute(params![
                    manga, c.url, c.name, c.scanlators, c.number, c.date_upload, order, c.memo, now, new_at
                ])? == 1
                {
                    merged.added += 1;
                    new.push((change.last_insert_rowid(), c));
                }
            }
            for (id, c) in new {
                let number = c.number;
                // Several groups may have made the same chapter: any of them being read counts, as in Mihon.
                let same: Vec<&Chapter> = gone.values().filter(|o| number >= 0.0 && o.info.number == number).collect();
                if same.is_empty() {
                    if !hidden.contains(&c.scanlators) {
                        merged.new.push(id);
                    }
                    continue;
                }
                merged.moved += 1;
                change.execute(
                    "UPDATE chapter SET user_read = ?2, user_bookmark = ?3, state_date_fetch = ?4,
                        state_new_at = 0 WHERE id = ?1",
                    params![
                        id,
                        same.iter().any(|o| o.read),
                        same.iter().any(|o| o.bookmark),
                        same.iter().map(|o| o.date_fetch).min()
                    ],
                )?;
                for old in same {
                    // Keeps "last read" and "continue". Only one row for each chapter fits.
                    change.execute("UPDATE OR IGNORE history SET chapter_id = ?2 WHERE chapter_id = ?1", [old.id, id])?;
                    // The same pictures at another address.
                    if old.download == Some(DownloadState::There) && c.scanlators == old.info.scanlators {
                        change.execute("UPDATE OR IGNORE download SET chapter_id = ?2 WHERE chapter_id = ?1", [old.id, id])?;
                    }
                }
            }
            for old in gone.values() {
                merged.removed += change.execute(
                    "DELETE FROM chapter WHERE id = ?1 AND id NOT IN (SELECT chapter_id FROM download WHERE state = 2)",
                    [old.id],
                )?;
            }
        }
        change.commit()?;
        Ok(merged)
    }

    /// Marks chapters. Marking one as unread also forgets the page.
    pub fn set_read(&mut self, chapters: &[i64], read: bool) -> Result<()> {
        let change = self.db.transaction()?;
        for id in chapters {
            change.prepare_cached("UPDATE chapter SET user_read = ?2, user_last_page_read = 0 WHERE id = ?1")?.execute(params![id, read])?;
        }
        change.commit()
    }

    /// The same for every chapter of these manga.
    pub fn set_manga_read(&mut self, manga: &[i64], read: bool) -> Result<()> {
        // In the order in which they were added, as their chapters mostly lie in the file: the card is much faster in a row.
        let mut manga = manga.to_vec();
        manga.sort_unstable();
        let change = self.db.transaction()?;
        for id in manga {
            change
                .prepare_cached(
                    "UPDATE chapter SET user_read = ?2, user_last_page_read = 0
                     WHERE manga_id = ?1 AND (user_read <> ?2 OR user_last_page_read <> 0)",
                )?
                .execute(params![id, read])?;
        }
        change.commit()
    }

    pub fn set_bookmark(&mut self, chapters: &[i64], bookmark: bool) -> Result<()> {
        let change = self.db.transaction()?;
        for id in chapters {
            change.prepare_cached("UPDATE chapter SET user_bookmark = ?2 WHERE id = ?1")?.execute(params![id, bookmark])?;
        }
        change.commit()
    }

    /// Where the reader is, and that it was read now. A chapter that was finished once stays read.
    pub fn save_progress(&mut self, chapter: i64, page: i64, finished: bool, duration: i64) -> Result<()> {
        let change = self.db.transaction()?;
        change.execute(
            "UPDATE chapter SET user_last_page_read = iif(?3, 0, ?2), user_read = user_read OR ?3 WHERE id = ?1",
            params![chapter, page, finished],
        )?;
        change.execute(
            "INSERT INTO history (manga_id, chapter_id, read_at, read_duration)
             SELECT manga_id, id, ?2, ?3 FROM chapter WHERE id = ?1
             ON CONFLICT (chapter_id) DO UPDATE SET read_at = excluded.read_at, read_duration = read_duration + excluded.read_duration",
            params![chapter, now_ms(), duration],
        )?;
        change.commit()
    }

    // ---- History ----

    /// The last chapter read of each manga that `fits`, newest first. `before` continues an earlier list.
    pub fn history(&self, before: i64, count: usize, fits: impl Fn(&HistoryEntry) -> bool) -> Result<Vec<HistoryEntry>> {
        self.db
            .prepare_cached(
                "SELECT h.manga_id, h.chapter_id, m.source_id, m.remote_title, m.remote_cover, c.remote_name, c.remote_number,
                    c.user_last_page_read, c.user_read, h.read_at
                 FROM history h JOIN manga m ON m.id = h.manga_id JOIN chapter c ON c.id = h.chapter_id
                 WHERE h.read_at < ?1 AND NOT EXISTS (SELECT 1 FROM history later WHERE later.manga_id = h.manga_id
                    AND (later.read_at, later.id) > (h.read_at, h.id))
                 ORDER BY h.read_at DESC",
            )?
            .query_map([before], |r| {
                Ok(HistoryEntry {
                    manga: r.get(0)?,
                    chapter: r.get(1)?,
                    source: r.get(2)?,
                    title: r.get(3)?,
                    cover: r.get(4)?,
                    chapter_name: r.get(5)?,
                    chapter_number: r.get(6)?,
                    last_page: r.get(7)?,
                    read: r.get(8)?,
                    read_at: r.get(9)?,
                })
            })?
            .filter(|h| h.as_ref().map_or(true, &fits))
            .take(count)
            .collect()
    }

    /// How long all that is in the history was read, in milliseconds.
    pub fn reading_time(&self) -> Result<i64> {
        self.db.query_row("SELECT coalesce(sum(read_duration), 0) FROM history", [], |r| r.get(0))
    }

    /// Forgets when a manga was read, not what was read. `None` means all manga.
    pub fn forget_history(&self, manga: Option<i64>) -> Result<()> {
        self.db.execute("DELETE FROM history WHERE ?1 IS NULL OR manga_id = ?1", [manga]).map(drop)
    }

    /// Forgets when one chapter was read. The one read before it is then its manga's last.
    pub fn forget_reading(&self, chapter: i64) -> Result<()> {
        self.db.execute("DELETE FROM history WHERE chapter_id = ?1", [chapter]).map(drop)
    }

    // ---- Sources, stores and extensions ----

    pub fn remember_source(&self, id: i64, name: &str, language: &str) -> Result<()> {
        self.db.execute("INSERT OR REPLACE INTO source VALUES (?1, ?2, ?3)", params![id, name, language]).map(drop)
    }

    /// Name and language, also of a source whose extension is gone.
    pub fn source_name(&self, id: i64) -> Result<Option<(String, String)>> {
        self.db.query_row("SELECT name, language FROM source WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()
    }

    pub fn save_store(&self, s: &Store) -> Result<()> {
        self.db
            .execute(
                "INSERT OR REPLACE INTO extension_store (index_url, name, badge_label, signing_key, contact_website, contact_discord,
                    is_legacy, extension_list_url, icon_url) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    s.index_url, s.name, s.badge_label, s.signing_key, s.contact_website, s.contact_discord, s.legacy, s.list_url,
                    s.icon_url
                ],
            )
            .map(drop)
    }

    pub fn remove_store(&self, index_url: &str) -> Result<()> {
        self.db.execute("DELETE FROM extension_store WHERE index_url = ?1", [index_url]).map(drop)
    }

    pub fn stores(&self) -> Result<Vec<Store>> {
        self.db
            .prepare(
                "SELECT index_url, name, badge_label, signing_key, contact_website, contact_discord, is_legacy, extension_list_url,
                    icon_url FROM extension_store ORDER BY name COLLATE NOCASE",
            )?
            .query_map([], |r| {
                Ok(Store {
                    index_url: r.get(0)?,
                    name: r.get(1)?,
                    badge_label: r.get(2)?,
                    signing_key: r.get(3)?,
                    contact_website: r.get(4)?,
                    contact_discord: r.get(5)?,
                    legacy: r.get(6)?,
                    list_url: r.get(7)?,
                    icon_url: r.get(8)?,
                })
            })?
            .collect()
    }

    /// Adds an extension, or replaces an older version of it. The user's settings stay.
    pub fn save_extension(&self, e: &Extension) -> Result<()> {
        self.db
            .execute(
                "INSERT INTO extension (package, name, version_code, version_name, lib_version, store_url, signing_key, file, sources)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT DO UPDATE SET name = excluded.name, version_code = excluded.version_code,
                    version_name = excluded.version_name, lib_version = excluded.lib_version, store_url = excluded.store_url,
                    signing_key = excluded.signing_key, file = excluded.file, sources = excluded.sources",
                params![
                    e.package, e.name, e.version_code, e.version_name, e.lib_version, e.store_url, e.signing_key, e.file, e.sources
                ],
            )
            .map(drop)
    }

    pub fn save_preferences(&self, package: &str, preferences: &str) -> Result<()> {
        self.db.execute("UPDATE extension SET user_preferences = ?2 WHERE package = ?1", [package, preferences]).map(drop)
    }

    pub fn remove_extension(&self, package: &str) -> Result<()> {
        self.db.execute("DELETE FROM extension WHERE package = ?1", [package]).map(drop)
    }

    pub fn extensions(&self) -> Result<Vec<Extension>> {
        self.db
            .prepare(
                "SELECT package, name, version_code, version_name, lib_version, store_url, signing_key, file, sources, user_preferences
                 FROM extension ORDER BY name COLLATE NOCASE",
            )?
            .query_map([], |r| {
                Ok(Extension {
                    package: r.get(0)?,
                    name: r.get(1)?,
                    version_code: r.get(2)?,
                    version_name: r.get(3)?,
                    lib_version: r.get(4)?,
                    store_url: r.get(5)?,
                    signing_key: r.get(6)?,
                    file: r.get(7)?,
                    sources: r.get(8)?,
                    preferences: r.get(9)?,
                })
            })?
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::*;

    fn titles(path: &Path) -> i64 {
        connect(&path.to_string_lossy(), vfs::NAME).unwrap().query_row("SELECT count(*) FROM manga", [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn the_library_of_0_1_opens() {
        let dir = std::env::temp_dir().join(format!("asobi-db-0-1-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("library.db");
        let (old, _) = Library::open_with(&path, &MIGRATIONS[..1]).unwrap();
        old.db.execute_batch(
            "INSERT INTO manga (source_id, remote_url, remote_title, user_favorite_at, state_initialized) VALUES (1, '/a', 'A', 5, 1);
             INSERT INTO chapter (manga_id, remote_url, remote_name, user_read) VALUES (1, '/1', 'One', 1), (1, '/2', 'Two', 0);",
        ).unwrap();
        drop(old);
        let (library, opened) = Library::open(&path).unwrap();
        assert_eq!(opened, Opened::Normally);
        let m = library.manga(1).unwrap().unwrap();
        assert_eq!((m.favorite_at, m.initialized, m.chapters, m.unread, m.asked_at), (Some(5), true, 2, 1, 0));
        assert!(library.chapters(1).unwrap()[0].read);
        assert!(library.download_queue().unwrap().is_empty() && library.new_chapters((i64::MAX, 0), 9, |_| true).unwrap().is_empty());
        assert_eq!(titles(&dir.join("library.db.bak")), 1);
        drop(library);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A backup restored with version 6 left the hidden groups and notes among what we didn't know.
    #[test]
    fn what_an_earlier_restore_left_is_taken_over() {
        use crate::proto::{Message, Write};
        let dir = std::env::temp_dir().join(format!("asobi-db-groups-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("library.db");
        let (old, _) = Library::open_with(&path, &MIGRATIONS[..6]).unwrap();
        old.db.execute_batch(
            "INSERT INTO manga (id, source_id, remote_url, remote_title) VALUES (1, 1, '/a', 'A'), (2, 1, '/b', 'B'), (3, 1, '/c', 'C');
             INSERT INTO chapter (manga_id, remote_url, remote_name, remote_scanlators, user_read) VALUES
                (1, '/1', '1', 'Bad', 0), (1, '/2', '2', 'Bad', 1), (1, '/3', '3', 'Good', 0), (2, '/1', '1', 'Bad', 0);",
        ).unwrap();
        let (mut both, mut only) = (Vec::new(), Vec::new());
        both.put_bytes(GROUPS_IN_BACKUP, b"Bad");
        both.put_bytes(114, b"Else");
        both.put_bytes(NOTES_IN_BACKUP, b"A note");
        both.put_bytes(GROUPS_IN_BACKUP, b"Worse");
        only.put_bytes(GROUPS_IN_BACKUP, b"Worse");
        for (manga, bytes) in [(1, both), (2, only), (3, b"\xff".to_vec())] {
            old.db.execute("INSERT INTO manga_leftovers VALUES (?1, ?2)", rusqlite::params![manga, bytes]).unwrap();
        }
        drop(old);
        let (library, _) = Library::open(&path).unwrap();
        assert_eq!(library.hidden_groups(1).unwrap(), ["Bad", "Worse"]);
        let m = library.manga(1).unwrap().unwrap();
        assert_eq!((m.chapters, m.unread, m.hidden, m.notes.as_str()), (1, 1, 2, "A note"));
        let left = |manga| library.whole(manga).unwrap().unwrap().leftovers;
        let kept = left(1);
        let kept = Message::read(&kept).unwrap();
        assert_eq!((kept.text(114).as_str(), kept.texts(GROUPS_IN_BACKUP).len(), kept.texts(NOTES_IN_BACKUP).len()), ("Else", 0, 0));
        assert_eq!((left(2), left(3), library.manga(2).unwrap().unwrap().chapters), (vec![], b"\xff".to_vec(), 1));
        drop(library);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_older_library_is_copied_and_then_updated() {
        let dir = std::env::temp_dir().join(format!("asobi-db-old-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("library.db");
        let copy = dir.join("library.db.bak");
        let mut newer = MIGRATIONS.to_vec();
        newer.push("ALTER TABLE manga ADD COLUMN test TEXT;");

        let (library, _) = Library::open(&path).unwrap();
        library.db.execute("INSERT INTO manga (source_id, remote_url, remote_title) VALUES (1, '/a', 'A')", []).unwrap();
        drop(library);
        assert!(!copy.exists());

        let (library, opened) = Library::open_with(&path, &newer).unwrap();
        assert_eq!(opened, Opened::Normally);
        assert_eq!(library.db.query_row("SELECT count(*) FROM manga WHERE test IS NULL", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
        assert_eq!(titles(&copy), 1);

        // A step that fails halfway leaves nothing behind.
        let mut bad = newer.clone();
        bad.push("CREATE TABLE half (id); SELECT nonsense;");
        drop(library);
        assert!(Library::open_with(&path, &bad).is_err());
        let (library, _) = Library::open_with(&path, &newer).unwrap();
        assert!(library.db.prepare("SELECT * FROM half").is_err());
        drop(library);

        // Made by a newer app: refused, and left where it is.
        assert!(Library::open(&path).is_err());
        assert_eq!(titles(&path), 1);
    }
}
