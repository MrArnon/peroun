#![allow(unsafe_code)]
//! The reader's global allocator: a counting cap that ends the program with a plain exit, never
//! an abort, so no crash report is written when a file asks for more than the cap.

use std::alloc::{GlobalAlloc, Layout, System};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};

use cap::Cap;
use peroun_reader_protocol::limits::READER_OOM_EXIT;

pub struct Bounded {
    cap: Cap<System>,
    ending: AtomicBool,
}

impl Bounded {
    pub const fn new() -> Bounded {
        Bounded {
            cap: Cap::new(System, usize::MAX),
            ending: AtomicBool::new(false),
        }
    }

    /// Refused when `bytes` is below what is allocated now; the cap's own answer.
    #[allow(clippy::result_unit_err)]
    pub fn set_limit(&self, bytes: usize) -> Result<(), ()> {
        self.cap.set_limit(bytes)
    }

    pub fn allocated(&self) -> usize {
        self.cap.allocated()
    }

    fn ending(&self) -> bool {
        self.ending.load(Ordering::Relaxed)
    }

    fn end(&self) -> ! {
        self.ending.store(true, Ordering::SeqCst);
        let _ = std::io::stderr().write_all(b"reader: out of memory\n");
        std::process::exit(READER_OOM_EXIT)
    }
}

impl Default for Bounded {
    fn default() -> Bounded {
        Bounded::new()
    }
}

// SAFETY: every call forwards the caller's layout and pointer unchanged to `Cap<System>`, which
// upholds `GlobalAlloc`'s contract over the system allocator; while ending, calls go straight to
// that same system allocator, so memory from either path is the system's.
unsafe impl GlobalAlloc for Bounded {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if self.ending() {
            // SAFETY: the caller's layout, as `GlobalAlloc::alloc` requires.
            return unsafe { System.alloc(layout) };
        }
        // SAFETY: the caller's layout, as `GlobalAlloc::alloc` requires.
        let p = unsafe { self.cap.alloc(layout) };
        if p.is_null() {
            self.end()
        }
        p
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if self.ending() {
            // SAFETY: the caller's layout, as `GlobalAlloc::alloc_zeroed` requires.
            return unsafe { System.alloc_zeroed(layout) };
        }
        // SAFETY: the caller's layout, as `GlobalAlloc::alloc_zeroed` requires.
        let p = unsafe { self.cap.alloc_zeroed(layout) };
        if p.is_null() {
            self.end()
        }
        p
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if self.ending() {
            // SAFETY: `ptr` came from the system allocator, directly or through the cap.
            return unsafe { System.dealloc(ptr, layout) };
        }
        // SAFETY: `ptr` and `layout` are the caller's, from an earlier allocation here.
        unsafe { self.cap.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if self.ending() {
            // SAFETY: `ptr` came from the system allocator, directly or through the cap.
            return unsafe { System.realloc(ptr, layout, new_size) };
        }
        // SAFETY: `ptr`, `layout` and `new_size` are the caller's, as `realloc` requires.
        let p = unsafe { self.cap.realloc(ptr, layout, new_size) };
        if p.is_null() {
            self.end()
        }
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn while_ending_calls_go_to_the_system() {
        let bounded = Bounded::default();
        let layout = Layout::from_size_align(64, 8).unwrap();
        for ending in [false, true] {
            bounded.ending.store(ending, Ordering::SeqCst);
            // SAFETY: a non-zero layout.
            let p = unsafe { bounded.alloc(layout) };
            assert!(!p.is_null());
            // SAFETY: `p` came from `bounded` with `layout` and is not used after.
            let p = unsafe { bounded.realloc(p, layout, 128) };
            assert!(!p.is_null());
            let grown = Layout::from_size_align(128, 8).unwrap();
            // SAFETY: `p` came from `bounded` with `grown` and is freed once.
            unsafe { bounded.dealloc(p, grown) };
            // SAFETY: a non-zero layout.
            let z = unsafe { bounded.alloc_zeroed(layout) };
            assert!(!z.is_null());
            // SAFETY: `z` came from `bounded` with `layout` and is freed once.
            unsafe { bounded.dealloc(z, layout) };
        }
    }
}
