//! The allocator a compiled guest runs on: one arena per call.
//!
//! A host that reuses an instance copies the starting image back over its
//! memory after every call ([`export_modules!`](crate::export_modules) takes
//! the image after `amb_prepare`), and a host that does not throws the
//! instance away. Either way nothing a call allocates outlives it, so the
//! guest need not free: an allocation moves a pointer, and the restore takes
//! the arena back. Rust's default wasm allocator kept free lists the restore
//! erased anyway; in the scripting bake-off the sentry spent 43 379 fuel a call
//! on it and its own work, and 17 013 on this arena (25.8 → 21.1 µs a call).
//!
//! Within a call the most recent block is freed by moving the pointer back,
//! and grown or shrunk in place, so a `Vec` that grows by pushes does not
//! leave each old buffer behind. Any other freed block stays until the call
//! ends. A call that needs more than the image's memory grows it, exactly
//! as before: the host then drops that instance rather than keep the growth.
//!
//! wasm32-unknown-unknown has one thread, so the arena's state needs no lock.

use std::alloc::{GlobalAlloc, Layout};
use std::cell::UnsafeCell;

const PAGE: usize = 65_536;

struct Arena {
    /// The first free byte.
    next: usize,
    /// The end of linear memory: the arena grows it as it needs.
    end: usize,
    /// The start of the most recent block, while it is the last thing
    /// allocated; `usize::MAX` when that is not known.
    last: usize,
}

impl Arena {
    /// Grow linear memory so it reaches `stop`.
    fn reach(&mut self, stop: usize) -> bool {
        if stop <= self.end {
            return true;
        }
        let pages = (stop - self.end).div_ceil(PAGE);
        if core::arch::wasm32::memory_grow(0, pages) == usize::MAX {
            return false;
        }
        self.end += pages * PAGE;
        true
    }
}

/// See the [module](self) docs. Installed by `export_modules!`.
pub struct CallArena(UnsafeCell<Arena>);

// SAFETY: a wasm32-unknown-unknown guest has one thread.
unsafe impl Sync for CallArena {}

impl CallArena {
    pub const fn new() -> Self {
        Self(UnsafeCell::new(Arena { next: 0, end: 0, last: usize::MAX }))
    }
}

impl Default for CallArena {
    fn default() -> Self {
        Self::new()
    }
}

unsafe impl GlobalAlloc for CallArena {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: one thread, and no allocator call re-enters another.
        let arena = unsafe { &mut *self.0.get() };
        if arena.end == 0 {
            // Past the stack and the data: memory's end when first asked.
            arena.end = core::arch::wasm32::memory_size(0) * PAGE;
            arena.next = arena.end;
        }
        let start = match arena.next.checked_add(layout.align() - 1) {
            Some(raised) => raised & !(layout.align() - 1),
            None => return core::ptr::null_mut(),
        };
        let Some(stop) = start.checked_add(layout.size()) else {
            return core::ptr::null_mut();
        };
        if !arena.reach(stop) {
            return core::ptr::null_mut();
        }
        arena.next = stop;
        arena.last = start;
        start as *mut u8
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: as in `alloc`.
        let arena = unsafe { &mut *self.0.get() };
        if ptr as usize == arena.last && arena.last + layout.size() == arena.next {
            arena.next = arena.last;
            arena.last = usize::MAX;
        }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        {
            // SAFETY: as in `alloc`; the borrow ends before `alloc` below.
            let arena = unsafe { &mut *self.0.get() };
            let at = ptr as usize;
            if at == arena.last && at + layout.size() == arena.next {
                let Some(stop) = at.checked_add(new_size) else {
                    return core::ptr::null_mut();
                };
                if !arena.reach(stop) {
                    return core::ptr::null_mut();
                }
                arena.next = stop;
                return ptr;
            }
            if new_size <= layout.size() {
                return ptr;
            }
        }
        // SAFETY: `layout.align()` is a valid alignment and `new_size` is
        // nonzero and no larger than `isize::MAX` rounded, as `realloc`
        // requires of its caller.
        let grown = unsafe { self.alloc(Layout::from_size_align_unchecked(new_size, layout.align())) };
        if !grown.is_null() {
            // SAFETY: both blocks are live and distinct, and the old one holds
            // `layout.size()` bytes, fewer than the new one.
            unsafe { core::ptr::copy_nonoverlapping(ptr, grown, layout.size()) };
        }
        grown
    }
}
