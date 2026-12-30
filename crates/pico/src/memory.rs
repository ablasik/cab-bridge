//! The heap of the C library. The SDK puts a lock around it for both cores.

use cab_bridge_firmware::platform::Memory;
use core::alloc::{GlobalAlloc, Layout};
use core::ffi::c_void;
use core::sync::atomic::{AtomicUsize, Ordering};

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn realloc(memory: *mut c_void, size: usize) -> *mut c_void;
    fn free(memory: *mut c_void);
}

/// What malloc guarantees on Arm.
const ALIGNMENT: usize = 8;
/// Its own notes for each piece.
const NOTES: usize = 8;

struct Heap;

#[global_allocator]
static HEAP: Heap = Heap;

static USED: AtomicUsize = AtomicUsize::new(0);

// SAFETY: malloc gives memory of this size and of every alignment up to ALIGNMENT, or null, and the SDK locks it.
unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.align() > ALIGNMENT {
            return core::ptr::null_mut();
        }
        // SAFETY: any size will do.
        let memory = unsafe { malloc(layout.size()) };
        if !memory.is_null() {
            USED.fetch_add(layout.size() + NOTES, Ordering::Relaxed);
        }
        memory.cast()
    }

    /// Grows in place, without a copy, where there is room behind it. Otherwise a growing page would need its
    /// memory twice.
    unsafe fn realloc(&self, memory: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // SAFETY: the memory is from malloc, which guarantees the same alignment again.
        let grown = unsafe { realloc(memory.cast(), size) };
        if !grown.is_null() {
            USED.fetch_add(size, Ordering::Relaxed);
            USED.fetch_sub(layout.size(), Ordering::Relaxed);
        }
        grown.cast()
    }

    unsafe fn dealloc(&self, memory: *mut u8, layout: Layout) {
        USED.fetch_sub(layout.size() + NOTES, Ordering::Relaxed);
        // SAFETY: the memory is from malloc.
        unsafe { free(memory.cast()) }
    }
}

pub fn memory() -> Memory {
    // SAFETY: only compares two addresses of the linker.
    let all = unsafe { crate::sdk::board_heap() } as usize;
    Memory {
        free: all.saturating_sub(USED.load(Ordering::Relaxed)),
        all,
    }
}
