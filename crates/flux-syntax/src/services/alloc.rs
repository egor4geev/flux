//! The memory tree-sitter holds (release 0.9.0, the memory report): its syntax trees, parsers and
//! queries. The heap profile of 2026-12-18 found the trees the largest holder of Flux's heap — about
//! 28 bytes for a byte of source, 132 MB with 40 tabs open, hidden tabs included.
//!
//! tree-sitter allocates through four C functions it lets the application replace
//! ([`tree_sitter::set_allocator`]): [`count_tree_sitter_memory`] puts in wrappers of the C
//! library's own functions that add up the usable size of every block (`malloc_size` on macOS,
//! `_msize` on Windows) — exact, and a few nanoseconds a block.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

/// What tree-sitter holds, in bytes. Signed: a block allocated before counting began and freed
/// after would take away more than was ever added (the switch comes before anything parses, so it
/// doesn't happen; the report shows no less than zero all the same).
static BYTES: AtomicI64 = AtomicI64::new(0);

/// The wrappers are in.
static COUNTING: AtomicBool = AtomicBool::new(false);

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn calloc(count: usize, size: usize) -> *mut c_void;
    fn realloc(ptr: *mut c_void, size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
    #[cfg(target_vendor = "apple")]
    fn malloc_size(ptr: *const c_void) -> usize;
    #[cfg(windows)]
    fn _msize(ptr: *mut c_void) -> usize;
    #[cfg(all(unix, not(target_vendor = "apple")))]
    fn malloc_usable_size(ptr: *mut c_void) -> usize;
}

/// The bytes a block really takes (at least what was asked for).
unsafe fn usable(ptr: *mut c_void) -> i64 {
    #[cfg(target_vendor = "apple")]
    let size = unsafe { malloc_size(ptr) };
    #[cfg(windows)]
    let size = unsafe { _msize(ptr) };
    #[cfg(all(unix, not(target_vendor = "apple")))]
    let size = unsafe { malloc_usable_size(ptr) };
    size as i64
}

/// tree-sitter takes a null for a non-empty block as impossible: like its own default, give up.
fn out_of_memory(size: usize) -> ! {
    eprintln!("tree-sitter failed to allocate {size} bytes");
    std::process::abort()
}

unsafe extern "C" fn counted_malloc(size: usize) -> *mut c_void {
    let ptr = unsafe { malloc(size) };
    if ptr.is_null() {
        if size != 0 {
            out_of_memory(size);
        }
        return ptr;
    }
    BYTES.fetch_add(unsafe { usable(ptr) }, Ordering::Relaxed);
    ptr
}

unsafe extern "C" fn counted_calloc(count: usize, size: usize) -> *mut c_void {
    let ptr = unsafe { calloc(count, size) };
    if ptr.is_null() {
        if count != 0 && size != 0 {
            out_of_memory(count.saturating_mul(size));
        }
        return ptr;
    }
    BYTES.fetch_add(unsafe { usable(ptr) }, Ordering::Relaxed);
    ptr
}

unsafe extern "C" fn counted_realloc(ptr: *mut c_void, size: usize) -> *mut c_void {
    let old = if ptr.is_null() {
        0
    } else {
        unsafe { usable(ptr) }
    };
    let moved = unsafe { realloc(ptr, size) };
    if moved.is_null() {
        if size != 0 {
            out_of_memory(size);
        }
        // `realloc(ptr, 0)` may free the block and give back null.
        BYTES.fetch_sub(old, Ordering::Relaxed);
        return moved;
    }
    BYTES.fetch_add(unsafe { usable(moved) } - old, Ordering::Relaxed);
    moved
}

unsafe extern "C" fn counted_free(ptr: *mut c_void) {
    if ptr.is_null() {
        return;
    }
    BYTES.fetch_sub(unsafe { usable(ptr) }, Ordering::Relaxed);
    unsafe { free(ptr) };
}

/// Counts what tree-sitter holds from now on ([`tree_sitter_memory`]). Call it once, first thing in
/// `main`: before anything parses or compiles a query, and before other threads start.
pub fn count_tree_sitter_memory() {
    if COUNTING.swap(true, Ordering::SeqCst) {
        return;
    }
    // SAFETY: the wrappers allocate and free with the C library's functions, the ones tree-sitter
    // uses by default (a block of either kind is freed right); they never return null for a
    // non-empty block (they abort, as tree-sitter's own do); this runs before any tree-sitter call
    // and before other threads (see above), and only once.
    unsafe {
        tree_sitter::set_allocator(Some(tree_sitter::Allocator {
            malloc: counted_malloc,
            calloc: counted_calloc,
            realloc: counted_realloc,
            free: counted_free,
        }));
    }
}

/// What tree-sitter's trees, parsers and queries hold now; `None` when nobody turned the counting on
/// ([`count_tree_sitter_memory`]).
pub fn tree_sitter_memory() -> Option<u64> {
    COUNTING
        .load(Ordering::Relaxed)
        .then(|| BYTES.load(Ordering::Relaxed).max(0) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The wrappers count a block's whole usable size in and out (called directly: switching
    /// tree-sitter's allocator in a test binary would race the other tests' parsers).
    #[test]
    fn blocks_are_counted_in_and_out() {
        let before = BYTES.load(Ordering::Relaxed);
        unsafe {
            let a = counted_malloc(100);
            let b = counted_calloc(10, 30);
            assert!(BYTES.load(Ordering::Relaxed) - before >= 400);
            let a = counted_realloc(a, 5000);
            assert!(BYTES.load(Ordering::Relaxed) - before >= 5300);
            counted_free(a);
            counted_free(b);
            counted_free(std::ptr::null_mut());
        }
        assert_eq!(BYTES.load(Ordering::Relaxed), before);
    }
}
