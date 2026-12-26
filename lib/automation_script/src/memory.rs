//! What a session's thread holds: [`Allocator`] counts the bytes each
//! session thread allocates and frees, so the session can refuse to grow
//! past [`Limits::max_memory_bytes`](crate::Limits::max_memory_bytes).
//!
//! A failed allocation aborts the process, so the allocator never refuses
//! one: the session checks the count where the runtime can still throw (a
//! native call, an `ArrayBuffer` about to be allocated, the end of an
//! input). What crosses to another thread is moved [`paused`], so the
//! count is what the thread itself still holds.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};

thread_local! {
    /// The bytes the thread holds, while it counts.
    static HELD: Cell<Option<isize>> = const { Cell::new(None) };
}

/// Whether [`Allocator`] is the global allocator.
static INSTALLED: AtomicBool = AtomicBool::new(false);

/// The system allocator, counting what script sessions allocate. A binary
/// that runs scripts installs it:
///
/// ```ignore
/// #[global_allocator]
/// static ALLOCATOR: automation_script::Allocator = automation_script::Allocator;
/// ```
///
/// [`ScriptSession::spawn`](crate::ScriptSession::spawn) refuses to start
/// without it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Allocator;

/// Add `bytes` (negative: subtract) to the thread's count, if it counts.
fn count(bytes: isize) {
    // Never fails: the key needs no destructor.
    let _ = HELD.try_with(|held| {
        if let Some(now) = held.get() {
            held.set(Some(now.wrapping_add(bytes)));
        }
    });
}

/// `size` as a count, which a [`Layout`] keeps at most `isize::MAX`.
const fn signed(size: usize) -> isize {
    size.cast_signed()
}

// SAFETY: every call is passed on to `System` unchanged; only the count is
// added.
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if !INSTALLED.load(Ordering::Relaxed) {
            INSTALLED.store(true, Ordering::Relaxed);
        }
        // SAFETY: the caller's contract, passed on.
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() {
            count(signed(layout.size()));
        }
        pointer
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's contract, passed on.
        let pointer = unsafe { System.alloc_zeroed(layout) };
        if !pointer.is_null() {
            count(signed(layout.size()));
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        // SAFETY: the caller's contract, passed on.
        unsafe { System.dealloc(pointer, layout) };
        count(signed(layout.size()).wrapping_neg());
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: the caller's contract, passed on.
        let moved = unsafe { System.realloc(pointer, layout, new_size) };
        if !moved.is_null() {
            count(signed(new_size).wrapping_sub(signed(layout.size())));
        }
        moved
    }
}

/// Whether [`Allocator`] is the global allocator.
pub(crate) fn installed() -> bool {
    // Something was allocated before anyone asks.
    INSTALLED.load(Ordering::Relaxed)
}

/// Start counting on this thread, from nothing.
pub(crate) fn start() {
    HELD.set(Some(0));
}

/// The bytes this thread holds since [`start`].
pub(crate) fn held() -> usize {
    HELD.get()
        .map_or(0, |held| usize::try_from(held).unwrap_or(0))
}

/// Run `f` without counting: what it allocates or frees is not this
/// thread's to hold. It must not run the engine, which would leave the
/// engine's objects out of the count.
pub(crate) fn paused<T>(f: impl FnOnce() -> T) -> T {
    let held = HELD.replace(None);
    let value = f();
    HELD.set(held);
    value
}

/// `value` for another thread: a copy that was never counted, while
/// `value` itself is freed here, where it was counted.
pub(crate) fn hand_over<T: Clone>(value: T) -> T {
    let copy = paused(|| value.clone());
    drop(value);
    copy
}

/// Free `value`, which was allocated without counting.
pub(crate) fn release<T>(value: T) {
    paused(|| drop(value));
}

/// `value` of another thread, which was allocated without counting: a copy
/// this thread counts, while `value` itself is freed without counting.
pub(crate) fn adopt<T: Clone>(value: T) -> T {
    let copy = value.clone();
    release(value);
    copy
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thread_counts_what_it_holds_and_not_what_it_hands_over() {
        std::thread::spawn(|| {
            start();
            let kept = std::hint::black_box(vec![0_u8; 4096]);
            assert!(held() >= 4096);
            let sent = hand_over(kept);
            assert!(held() < 4096, "{}", held());
            let back = std::thread::spawn(move || std::hint::black_box(sent))
                .join()
                .unwrap();
            release(back);
            assert!(held() < 4096, "{}", held());
        })
        .join()
        .unwrap();
    }
}
