use crate::alloc::Layout;
use crate::sys::pal::abi;

#[inline]
pub unsafe fn alloc(layout: Layout) -> *mut u8 {
    unsafe { abi::dosrt_alloc(layout.size(), layout.align()) }
}
#[inline]
pub unsafe fn dealloc(ptr: *mut u8, layout: Layout) {
    unsafe { abi::dosrt_dealloc(ptr, layout.size(), layout.align()) }
}
#[inline]
pub unsafe fn realloc(ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
    unsafe { abi::dosrt_realloc(ptr, layout.size(), layout.align(), new_size) }
}
