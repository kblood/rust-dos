use crate::io;
use crate::num::NonZero;
use crate::sys::pal::abi;
use crate::thread::ThreadInit;
use crate::time::Duration;

pub fn available_parallelism() -> io::Result<NonZero<usize>> {
    Ok(NonZero::<usize>::MIN)
}

pub fn sleep(dur: Duration) {
    unsafe { abi::dosrt_sleep_nanos(dur.as_nanos().try_into().unwrap_or(u64::MAX)) }
}

/// A thread that has already ended: DOS cannot run two things at once.
pub struct Thread(());

impl Thread {
    /// An error, unless the program asked `dos_rt::threads::in_turn` for threads that run to their end right here.
    ///
    /// # Safety
    /// See `thread::Builder::spawn_unchecked`. Nothing outlives this call.
    pub unsafe fn new(_stack: usize, init: Box<ThreadInit>) -> io::Result<Thread> {
        if !unsafe { abi::dosrt_threads_in_turn() } {
            return Err(io::Error::UNSUPPORTED_PLATFORM);
        }
        // Not `init.init()`: this stays the main thread.
        let ThreadInit { handle, rust_start } = *init;
        drop(handle);
        rust_start();
        Ok(Thread(()))
    }

    pub fn join(self) {}
}
