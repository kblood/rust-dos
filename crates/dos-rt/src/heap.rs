//! The heap: `dlmalloc` on blocks from DPMI 0501h.
use crate::{Global, dpmi};
use dlmalloc::{Allocator, Dlmalloc};

pub struct DpmiMemory;

const PAGE: usize = 4096;
const CHUNK: usize = 1 << 20;

// SAFETY: every block comes from the host, belongs to us until exit and is never moved.
unsafe impl Allocator for DpmiMemory {
    fn alloc(&self, size: usize) -> (*mut u8, usize, u32) {
        // Ask for a comfortable amount first, and settle for exactly what is needed on a small machine.
        let mut want = size.max(CHUNK);
        loop {
            if let Some((linear, handle)) = u32::try_from(want).ok().and_then(dpmi::alloc_linear) {
                let _ = handle;
                TAKEN.write(TAKEN.read() + want);
                return (dpmi::linear_to_ptr(linear), want, 0);
            }
            if want <= size {
                return (core::ptr::null_mut(), 0, 0);
            }
            want = (want / 2).max(size);
        }
    }
    fn remap(&self, _: *mut u8, _: usize, _: usize, _: bool) -> *mut u8 {
        core::ptr::null_mut()
    }
    fn free_part(&self, _: *mut u8, _: usize, _: usize) -> bool {
        false
    }
    fn free(&self, _: *mut u8, _: usize) -> bool {
        false
    }
    fn can_release_part(&self, _: u32) -> bool {
        false
    }
    fn allocates_zeros(&self) -> bool {
        false
    }
    fn page_size(&self) -> usize {
        PAGE
    }
}

static TAKEN: Global<usize> = Global::new(0);
static HEAP: Global<Dlmalloc<DpmiMemory>> = Global::new(Dlmalloc::new_with_allocator(DpmiMemory));

/// Bytes taken from the DPMI host so far.
pub fn taken() -> usize {
    TAKEN.read()
}

/// # Safety
/// The rules of `GlobalAlloc::alloc`.
pub unsafe fn alloc(size: usize, align: usize) -> *mut u8 {
    unsafe { (*HEAP.get()).malloc(size, align) }
}
/// # Safety
/// The rules of `GlobalAlloc::dealloc`.
pub unsafe fn dealloc(ptr: *mut u8, size: usize, align: usize) {
    unsafe { (*HEAP.get()).free(ptr, size, align) }
}
/// # Safety
/// The rules of `GlobalAlloc::realloc`.
pub unsafe fn realloc(ptr: *mut u8, old: usize, align: usize, new: usize) -> *mut u8 {
    unsafe { (*HEAP.get()).realloc(ptr, old, align, new) }
}
