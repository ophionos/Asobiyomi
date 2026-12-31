//! Every limit in one table (docs/ARCHITECTURE.md, Memory). Issue #3 measures them on a console. The images' own limits are in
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

/// How many bytes of covers and of pages, together `all`. Covers are small and needed without a network.
pub fn covers_and_pages(all: u64) -> (u64, u64) {
    let covers = (all / 10 * 3).min(300 * MB as u64);
    (covers, all - covers)
}
/// Chapters whose list of pages stays in memory.
pub const PAGE_LISTS: usize = 20;
/// History entries sent at once.
pub const HISTORY: usize = 100;
/// One manga of a backup with its chapters, and all the rest of it together. 10,000 chapters are about 3 MB.
pub const BACKUP_PART: u64 = 32 * MB as u64;
/// One page of a chapter on the card, and what a file says about a manga.
pub const LOCAL_PAGE: u64 = 64 * MB as u64;
pub const LOCAL_ABOUT: u64 = MB as u64;
/// The app's own file, unpacked. It has about 30 MB.
pub const APP_FILE: u64 = 128 * MB as u64;
