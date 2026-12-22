//! Everything a Rust program needs between DOS and `main`, with no C library.
//!
//! The Rust standard library for `target_os = "dos"` (see `std-overlay/`) calls the `dosrt_*` functions that this
//! crate exports. A program therefore only has to mention the crate: `use dos_rt as _;`.
#![no_std]

pub mod abi;
pub mod archive;
pub mod clock;
pub mod crash;
pub mod dos;
pub mod dpmi;
pub mod env;
pub mod exit;
pub mod heap;
pub mod io;
mod math;
mod mem;
pub mod no_std_program;
pub mod port;
pub mod start;
pub mod threads;


pub use dos::DosError;

/// A `static` that only the one thread of a DOS program touches. Interrupt handlers must not use it.
pub struct Global<T>(core::cell::UnsafeCell<T>);
// SAFETY: DOS programs have exactly one thread, and no interrupt handler of ours runs Rust code.
unsafe impl<T> Sync for Global<T> {}
impl<T> Global<T> {
    pub const fn new(value: T) -> Self {
        Self(core::cell::UnsafeCell::new(value))
    }
    pub const fn get(&self) -> *mut T {
        self.0.get()
    }
}
impl<T: Copy> Global<T> {
    pub fn read(&self) -> T {
        // SAFETY: one thread, and the value is copied out.
        unsafe { *self.0.get() }
    }
    pub fn write(&self, value: T) {
        // SAFETY: one thread, and no reference to the inside is ever handed out for `Copy` users.
        unsafe { *self.0.get() = value }
    }
}
