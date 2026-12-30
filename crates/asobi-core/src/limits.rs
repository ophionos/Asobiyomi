//! Every limit in one table (docs/ARCHITECTURE.md, Memory). W218 measures them on a console.

pub const MB: usize = 1 << 20;

/// Extensions kept open at once. The one used least recently is closed.
pub const OPEN_EXTENSIONS: usize = 4;
/// An extension cleans up after this much new memory.
pub const EXTENSION_GROWTH: usize = 48 * MB;
/// dexvm calls itself deeply.
pub const EXTENSION_STACK: usize = 16 * MB;
/// Decoded pages, and covers.
pub const PAGE_CACHE: usize = 256 * MB;
