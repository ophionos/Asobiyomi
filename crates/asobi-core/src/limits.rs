//! Every limit in one table (docs/ARCHITECTURE.md, Memory). Issue #13 measures them on a console. The images' own limits are in
//! app/suwayomi/core/RuntimeProfile.hpp.

pub const MB: usize = 1 << 20;

/// Less than this means that the app was started from the Album. The user hears how to do better.
pub const LITTLE_MEMORY: usize = 1024 * MB;
/// Extensions kept open at once. The one used least recently is closed.
pub const OPEN_EXTENSIONS: usize = 4;
/// An extension cleans up after this much new memory.
pub const EXTENSION_GROWTH: usize = 48 * MB;
/// The most one extension may use of `all` the app's memory. A request that needs more ends with an error instead of the app.
pub fn extension_most(all: usize) -> usize {
    if all == 0 { usize::MAX } else { all / 2 }
}
/// dexvm calls itself deeply.
pub const EXTENSION_STACK: usize = 16 * MB;
/// Decoded pages, and covers.
pub const PAGE_CACHE: usize = 256 * MB;
/// The largest extension that is installed.
pub const EXTENSION_FILE: usize = 20 * MB;

/// Threads for covers, stores and files.
pub const POOL_THREADS: usize = 4;
/// Enough for HTTPS and for unpacking a store's list.
pub const POOL_STACK: usize = 512 << 10;

/// Images on the SD card, unless the user chose something else.
pub const ON_CARD: u64 = 1000 * MB as u64;

/// Downloaded chapters, unless the user chose something else. Beside the images above.
pub const DOWNLOADS: u64 = 5000 * MB as u64;
/// A page of a download that failed is tried again after so many seconds, once for each.
pub const DOWNLOAD_AGAIN: [u64; 2] = [2, 6];
/// Without a network, downloads try again after this.
pub const DOWNLOADS_WAIT: std::time::Duration = std::time::Duration::from_secs(60);

/// The page for a phone (door.rs) needs little: it only passes on what was sent.
pub const DOOR_STACK: usize = 128 << 10;

/// Without a network, tracking services are told after this.
pub const TRACKING_WAIT: std::time::Duration = std::time::Duration::from_secs(5 * 60);
/// The same when a service has a problem, or says that it was asked too often. AniList then wants a minute.
pub const TRACKING_BUSY: std::time::Duration = std::time::Duration::from_secs(61);
/// MangaUpdates takes one change in five seconds.
pub const TRACKING_SPACE: std::time::Duration = std::time::Duration::from_secs(5);

/// How many bytes of covers and of pages, together `all`. Covers are small and needed without a network.
pub fn covers_and_pages(all: u64) -> (u64, u64) {
    let covers = (all / 10 * 3).min(300 * MB as u64);
    (covers, all - covers)
}
/// Pages fetched at once, each held in memory until its extension has finished it.
pub fn pages_at_once(all: usize) -> usize {
    if (1..LITTLE_MEMORY).contains(&all) { 2 } else { 5 }
}
/// So many of a chapter come before more are fetched at once than this.
pub const PAGES_AT_FIRST: usize = 3;
/// When a page fails, an older list than this may be to blame: some sources give addresses that end after a while.
pub const PAGE_LIST_OLD: std::time::Duration = std::time::Duration::from_secs(5 * 60);
/// Chapters whose list of pages stays in memory.
pub const PAGE_LISTS: usize = 20;
/// A list of manga is asked for again after this.
pub const LIST_OLD: std::time::Duration = std::time::Duration::from_secs(60 * 60);
/// The same for what is new.
pub const LATEST_OLD: std::time::Duration = std::time::Duration::from_secs(10 * 60);
/// Lists of manga kept in memory, besides the card.
pub const LISTS_IN_MEMORY: usize = 10;
/// So many manga or chapters go to the interface at once. It draws between two parts.
pub const LIST_PART: usize = 250;
/// A visit to a manga asks its source again after this.
pub const MANGA_OLD: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);
/// After so many failures in a row of a site that doesn't answer, an update of the library gives up on it.
pub const SITE_IS_GONE: usize = 3;
/// Manga that are looked for at other sources at once. Someone who searches by hand meanwhile waits for so many questions at most.
pub const MATCHES_AT_ONCE: usize = 3;
/// A source may have several manga of one title. So many are looked at.
pub const SAME_TITLE: usize = 3;
/// New chapters sent at once.
pub const NEW_CHAPTERS: usize = 100;
/// History entries sent at once.
pub const HISTORY: usize = 100;
/// One manga of a backup with its chapters, and all the rest of it together. 10,000 chapters are about 3 MB.
pub const BACKUP_PART: u64 = 32 * MB as u64;
/// One page of a chapter on the card, and what a file says about a manga.
pub const LOCAL_PAGE: u64 = 64 * MB as u64;
pub const LOCAL_ABOUT: u64 = MB as u64;
/// An EPUB with more than so many bytes of text for each picture is a novel. The text around a picture has about 1 KB.
pub const BOOK_TEXT: usize = 10 << 10;
/// Its documents. A page of manga has one.
pub const BOOK_DOCUMENTS: usize = 5000;
/// Files in a RAR, 7z or tar, and how much is unpacked to get to one page. More is no manga.
pub const PACKED_FILES: usize = 10_000;
pub const UNPACKED: u64 = 4096 * MB as u64;
/// Unpacked pages kept on the card for each open chapter.
pub const UNPACKED_KEPT: u64 = 1000 * MB as u64;
/// The most memory for unpacking one: what was packed with more can't be read. Most take 1 to 64 MB, and two can be open.
pub fn unpack_memory(all: usize) -> usize {
    if (1..LITTLE_MEMORY).contains(&all) { all / 6 } else { 256 * MB }
}
/// Chapters on the card whose file stays open: the one being read, and the next.
pub const LOCAL_OPEN: usize = 2;
/// The app's own file, unpacked. It has about 30 MB.
pub const APP_FILE: u64 = 128 * MB as u64;
/// A restore gives the core's thread so much at once. In between, it does other things.
pub const RESTORE_MANGA: usize = 100;
pub const RESTORE_CHAPTERS: usize = 5000;
/// Pages, pictures and scripts of a site that are fetched at once while someone logs in to it, and connections of the browser that wait.
pub const LOGIN_THREADS: usize = 4;
pub const LOGIN_CONNECTIONS: usize = 24;
/// What the browser may send at once.
pub const LOGIN_REQUEST: usize = 8 * MB;
/// The app makes a backup by itself when the last one is so old, unless the user chose something else, and keeps so many. As Mihon.
pub const BACKUP_HOURS: i64 = 12;
pub const BACKUPS_KEPT: usize = 4;
/// It looks whether it is time for one so long after the start, when the first screens are there, and then again and again.
pub const BACKUP_FIRST_LOOK: std::time::Duration = std::time::Duration::from_secs(60);
pub const BACKUP_LOOK: std::time::Duration = std::time::Duration::from_secs(10 * 60);
/// It looks so often whether it is time to ask for new chapters. Short, because a console that was asleep is soon put away again.
pub const UPDATE_LOOK: std::time::Duration = std::time::Duration::from_secs(60);
/// The same after the user stopped an update, or when nobody answered.
pub const UPDATE_LATER: std::time::Duration = std::time::Duration::from_secs(60 * 60);
/// Manga whose chapters are looked at before others get an answer.
pub const GUESSES_AT_ONCE: usize = 20;
