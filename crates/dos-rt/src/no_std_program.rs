//! What `#![no_std]` programs miss: a panic handler and a global allocator.
use core::alloc::{GlobalAlloc, Layout};
use core::fmt::Write;

pub struct Heap;
// SAFETY: passes the calls on unchanged.
unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        unsafe { crate::heap::alloc(l.size(), l.align()) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { crate::heap::dealloc(p, l.size(), l.align()) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        unsafe { crate::heap::realloc(p, l.size(), l.align(), n) }
    }
}

pub fn panicked(info: &core::panic::PanicInfo) -> ! {
    crate::exit::run_cleanups();
    let _ = writeln!(crate::io::Out(2), "{info}");
    crate::exit::exit(101)
}

/// Once in a `#![no_std]` program: its heap and its panic handler. With std both come from std.
#[macro_export]
macro_rules! no_std_program {
    () => {
        #[global_allocator]
        static HEAP: $crate::no_std_program::Heap = $crate::no_std_program::Heap;
        #[panic_handler]
        fn panic(info: &core::panic::PanicInfo) -> ! {
            $crate::no_std_program::panicked(info)
        }
    };
}
