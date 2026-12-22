use crate::ffi::{CStr, OsStr, OsString};
use crate::sync::atomic::{AtomicIsize, AtomicPtr, Ordering};

pub use super::common::Args;

static ARGC: AtomicIsize = AtomicIsize::new(0);
static ARGV: AtomicPtr<*const u8> = AtomicPtr::new(crate::ptr::null_mut());

pub fn init(argc: isize, argv: *const *const u8) {
    ARGC.store(argc, Ordering::Relaxed);
    ARGV.store(argv.cast_mut(), Ordering::Relaxed);
}

pub fn args() -> Args {
    let argv = ARGV.load(Ordering::Relaxed);
    let argc = ARGC.load(Ordering::Relaxed) as usize;
    let args: Vec<OsString> = (0..argc)
        .map(|i| {
            // SAFETY: `dos-rt` hands over `argc` zero-terminated strings that live until exit.
            let arg = unsafe { CStr::from_ptr((*argv.add(i)).cast()) };
            unsafe { OsStr::from_encoded_bytes_unchecked(arg.to_bytes()) }.to_os_string()
        })
        .collect();
    Args::new(args)
}
