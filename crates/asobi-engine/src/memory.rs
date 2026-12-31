//! Memory for many threads at once.
//!
//! It counts what each thread uses. Every extension runs on a thread of its own, so this is the extension's memory.
//!
//! And it keeps a few small free blocks for each thread. The Switch's C library has one lock for all memory, and an extension asks for
//! memory all the time: four of them together needed 50 seconds in the emulator for what took 6 one after the other. Now a thread takes
//! the lock once for many blocks. Every block still comes from the system on its own and goes back there, so nothing is lost when an
//! extension closes: see [`give_back`].

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::{Cell, UnsafeCell};
use std::ptr::null_mut;

thread_local! {
    static USED: Cell<isize> = const { Cell::new(0) };
    static FREE: UnsafeCell<Lists> = const { UnsafeCell::new(Lists { first: [null_mut(); KINDS], count: [0; KINDS], over: false }) };
}

/// Blocks are multiples of this. The system aligns to it too.
const STEP: usize = 16;
/// Larger blocks are rarer. They come straight from the system.
const LARGEST: usize = 1024;
const KINDS: usize = LARGEST / STEP;
/// Taken from the system at once, and given back at once when there are more than twice as many. At most 1 MB for a thread.
const fn batch(kind: usize) -> usize {
    let blocks = 8192 / ((kind + 1) * STEP);
    if blocks > 32 {
        32
    } else {
        blocks
    }
}

/// Free blocks of each size. Each one holds the address of the next.
struct Lists {
    first: [*mut u8; KINDS],
    count: [usize; KINDS],
    /// The thread is ending.
    over: bool,
}

/// The system's lock for memory. A thread may take it again while it has it.
#[cfg(target_os = "horizon")]
struct Locked;
#[cfg(target_os = "horizon")]
extern "C" {
    fn __malloc_lock(unused: *mut u8);
    fn __malloc_unlock(unused: *mut u8);
}
#[cfg(target_os = "horizon")]
impl Locked {
    fn new() -> Locked {
        unsafe { __malloc_lock(null_mut()) };
        Locked
    }
}
#[cfg(target_os = "horizon")]
impl Drop for Locked {
    fn drop(&mut self) {
        unsafe { __malloc_unlock(null_mut()) };
    }
}
/// Other systems have no such trouble.
#[cfg(not(target_os = "horizon"))]
struct Locked;
#[cfg(not(target_os = "horizon"))]
impl Locked {
    fn new() -> Locked {
        Locked
    }
}

fn kind(l: &Layout) -> Option<usize> {
    (l.size() > 0 && l.size() <= LARGEST && l.align() <= STEP).then(|| (l.size() - 1) / STEP)
}

fn whole(kind: usize) -> Layout {
    // SAFETY: the alignment is a power of two, and the size is small.
    unsafe { Layout::from_size_align_unchecked((kind + 1) * STEP, STEP) }
}

impl Lists {
    unsafe fn take(&mut self, kind: usize) -> *mut u8 {
        if self.first[kind].is_null() {
            if self.over {
                return System.alloc(whole(kind));
            }
            let _locked = Locked::new();
            for _ in 0..batch(kind) {
                let block = System.alloc(whole(kind));
                if block.is_null() {
                    break;
                }
                self.put(kind, block);
            }
        }
        let block = self.first[kind];
        if !block.is_null() {
            self.first[kind] = *block.cast::<*mut u8>();
            self.count[kind] -= 1;
        }
        block
    }

    unsafe fn put(&mut self, kind: usize, block: *mut u8) {
        *block.cast::<*mut u8>() = self.first[kind];
        self.first[kind] = block;
        self.count[kind] += 1;
    }

    unsafe fn give(&mut self, kind: usize, block: *mut u8) {
        if self.over {
            return System.dealloc(block, whole(kind));
        }
        self.put(kind, block);
        if self.count[kind] > 2 * batch(kind) {
            self.shrink(kind, batch(kind));
        }
    }

    unsafe fn shrink(&mut self, kind: usize, keep: usize) {
        let _locked = Locked::new();
        while self.count[kind] > keep {
            let block = self.first[kind];
            self.first[kind] = *block.cast::<*mut u8>();
            self.count[kind] -= 1;
            System.dealloc(block, whole(kind));
        }
    }
}

/// For the end of a thread: gives its free blocks back to the system. From then on it keeps none.
pub fn give_back() {
    let _ = FREE.try_with(|f| {
        // SAFETY: only this thread has it, and nothing in here asks for memory through `Counting`.
        let lists = unsafe { &mut *f.get() };
        lists.over = true;
        for kind in 0..KINDS {
            unsafe { lists.shrink(kind, 0) };
        }
    });
}

fn add(bytes: isize) {
    // A thread that is ending no longer has it.
    let _ = USED.try_with(|u| u.set(u.get() + bytes));
}

/// For what this thread is about to give to another one, which will free it. Else it would stay counted here forever, and an
/// extension that has sent many pages would seem to need more memory than there is.
pub fn hand_over(bytes: usize) {
    add(-(bytes as isize));
}

/// The other side of [`hand_over`]: for what another thread asked for and this one will free.
pub(crate) fn take_over(bytes: usize) {
    add(bytes as isize);
}

/// Bytes this thread asked for and has neither given back nor handed over ([`hand_over`]).
pub fn thread_memory() -> usize {
    USED.try_with(Cell::get).unwrap_or(0).max(0) as usize
}

/// The app makes it Rust's `#[global_allocator]`.
pub struct Counting;

// SAFETY: a block is the system's, with its size rounded up to `whole`. `kind` depends on the layout alone, so a block is given back the way
// it was taken. The lists belong to one thread, and are never borrowed twice: the system doesn't call back.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        add(l.size() as isize);
        match kind(&l) {
            Some(k) => FREE.try_with(|f| (*f.get()).take(k)).unwrap_or_else(|_| System.alloc(whole(k))),
            None => System.alloc(l),
        }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        if kind(&l).is_none() {
            add(l.size() as isize);
            return System.alloc_zeroed(l);
        }
        let block = self.alloc(l);
        if !block.is_null() {
            block.write_bytes(0, l.size());
        }
        block
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        add(-(l.size() as isize));
        match kind(&l) {
            Some(k) => FREE.try_with(|f| (*f.get()).give(k, p)).unwrap_or_else(|_| System.dealloc(p, whole(k))),
            None => System.dealloc(p, l),
        }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        let new = Layout::from_size_align_unchecked(size, l.align());
        match (kind(&l), kind(&new)) {
            (None, None) => {
                add(size as isize - l.size() as isize);
                System.realloc(p, l, size)
            }
            (Some(a), Some(b)) if a == b => {
                add(size as isize - l.size() as isize);
                p
            }
            _ => {
                let block = self.alloc(new);
                if !block.is_null() {
                    block.copy_from_nonoverlapping(p, l.size().min(size));
                    self.dealloc(p, l);
                }
                block
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    /// Blocks of all sizes are taken, resized, filled, handed to other threads and freed there. None may overlap another.
    #[test]
    fn blocks_never_mix() {
        type Block = (usize, Layout, u8);
        fn check(b: &Block) {
            assert!((0..b.1.size()).all(|i| unsafe { *(b.0 as *const u8).add(i) } == b.2), "{:?}", b.1);
        }
        let (senders, inboxes): (Vec<_>, Vec<_>) = (0..4).map(|_| channel::<Block>()).unzip();
        let threads: Vec<_> = inboxes
            .into_iter()
            .enumerate()
            .map(|(n, inbox)| {
                let next = senders[(n + 1) % 4].clone();
                std::thread::spawn(move || unsafe {
                    let mut seed = n as u64 + 1;
                    let mut random = move |below: usize| {
                        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                        (seed >> 33) as usize % below
                    };
                    let mut mine: Vec<Block> = Vec::new();
                    for round in 0..60_000 {
                        match random(5) {
                            0 | 1 => {
                                let most = if random(4) == 0 { 5000 } else { 300 };
                                let size = 1 + random(most);
                                let l = Layout::from_size_align(size, 1 << random(8)).unwrap();
                                let fresh = random(2) == 0;
                                let p = if fresh { Counting.alloc_zeroed(l) } else { Counting.alloc(l) };
                                assert!(!p.is_null() && p as usize % l.align() == 0);
                                assert!(!fresh || (0..size).all(|i| *p.add(i) == 0));
                                p.write_bytes(round as u8, size);
                                mine.push((p as usize, l, round as u8));
                            }
                            2 if !mine.is_empty() => {
                                let at = random(mine.len());
                                let (p, l, with) = mine[at];
                                let size = 1 + random(2000);
                                let q = Counting.realloc(p as *mut u8, l, size);
                                assert!((0..size.min(l.size())).all(|i| *q.add(i) == with));
                                q.write_bytes(with, size);
                                mine[at] = (q as usize, Layout::from_size_align(size, l.align()).unwrap(), with);
                            }
                            3 if !mine.is_empty() => {
                                let _ = next.send(mine.swap_remove(random(mine.len())));
                            }
                            _ => {
                                if let Ok(b) = inbox.try_recv() {
                                    check(&b);
                                    Counting.dealloc(b.0 as *mut u8, b.1);
                                }
                            }
                        }
                        if round == 50_000 && n == 0 {
                            give_back();
                        }
                    }
                    drop(next);
                    for b in mine.into_iter().chain(inbox.try_iter()) {
                        check(&b);
                        Counting.dealloc(b.0 as *mut u8, b.1);
                    }
                    give_back();
                    FREE.with(|f| assert!((*f.get()).count.iter().all(|c| *c == 0)));
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
    }

    #[test]
    fn a_thread_keeps_little() {
        std::thread::spawn(|| unsafe {
            let l = Layout::from_size_align(100, 8).unwrap();
            let all: Vec<_> = (0..10_000).map(|_| Counting.alloc(l)).collect();
            all.into_iter().for_each(|p| Counting.dealloc(p, l));
            assert_eq!(thread_memory(), 0);
            FREE.with(|f| {
                let count = (*f.get()).count[6];
                assert!(count > 0 && count <= 64, "{count}");
            });
            let most: usize = (0..KINDS).map(|k| 2 * batch(k) * (k + 1) * STEP).sum();
            assert!(most <= 1 << 20, "{most}");
            give_back();
        })
        .join()
        .unwrap();
    }
}
