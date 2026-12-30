//! Every limit in one table (docs/ARCHITECTURE.md, Memory). W218 measures them on a console. The images' own limits are in
//! app/suwayomi/core/RuntimeProfile.hpp.

pub const MB: usize = 1 << 20;

/// Less than this means that the app was started from the Album. The user hears how to do better.
pub const LITTLE_MEMORY: usize = 1024 * MB;
/// Extensions kept open at once. The one used least recently is closed.
pub const OPEN_EXTENSIONS: usize = 4;
/// An extension cleans up after this much new memory.
pub const EXTENSION_GROWTH: usize = 48 * MB;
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

/// Images on the SD card.
pub const COVERS_ON_CARD: u64 = 300 * MB as u64;
pub const PAGES_ON_CARD: u64 = 700 * MB as u64;
/// Chapters whose list of pages stays in memory.
pub const PAGE_LISTS: usize = 20;
/// History entries sent at once.
pub const HISTORY: usize = 100;
