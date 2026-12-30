//! Counts the memory of each thread. Every extension runs on a thread of its own, so this is the extension's memory.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    static USED: Cell<isize> = const { Cell::new(0) };
}

fn add(bytes: isize) {
    // A thread that is ending no longer has it.
    let _ = USED.try_with(|u| u.set(u.get() + bytes));
}

/// Bytes this thread asked for and has not given back. What it hands to another thread stays counted here, which only makes the
/// engine clean up a little earlier.
pub fn thread_memory() -> usize {
    USED.try_with(Cell::get).unwrap_or(0).max(0) as usize
}

/// The system's memory, counted. The app makes it Rust's `#[global_allocator]`.
pub struct Counting;

// SAFETY: passes everything on to `System` unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        add(l.size() as isize);
        System.alloc(l)
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        add(l.size() as isize);
        System.alloc_zeroed(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        add(-(l.size() as isize));
        System.dealloc(p, l);
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        add(size as isize - l.size() as isize);
        System.realloc(p, l, size)
    }
}
