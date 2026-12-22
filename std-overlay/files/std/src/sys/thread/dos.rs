use crate::io;
use crate::num::NonZero;
use crate::sys::pal::abi;
use crate::time::Duration;

pub fn available_parallelism() -> io::Result<NonZero<usize>> {
    Ok(NonZero::<usize>::MIN)
}

pub fn sleep(dur: Duration) {
    unsafe { abi::dosrt_sleep_nanos(dur.as_nanos().try_into().unwrap_or(u64::MAX)) }
}
