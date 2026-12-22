//! MS-DOS, 32-bit protected mode through DPMI. One thread, no C library: the `dos-rt` crate does the work.
#![forbid(unsafe_op_in_unsafe_fn)]

pub mod abi;

use crate::io;

// SAFETY: must be called only once during runtime initialization.
pub unsafe fn init(_argc: isize, _argv: *const *const u8, _sigpipe: u8) {
    super::super::args::init(_argc, _argv);
}

// SAFETY: must be called only once during runtime cleanup.
pub unsafe fn cleanup() {}

pub fn unsupported<T>() -> io::Result<T> {
    Err(unsupported_err())
}

pub fn unsupported_err() -> io::Error {
    io::Error::UNSUPPORTED_PLATFORM
}

/// The status of a program that panicked, as on other systems.
pub fn abort_internal() -> ! {
    unsafe { abi::dosrt_exit(101) }
}

/// Turns a result of `dos-rt` into an `io::Result`.
pub fn cvt(code: i32) -> io::Result<i32> {
    if code < 0 { Err(io::Error::from_raw_os_error(-code)) } else { Ok(code) }
}
