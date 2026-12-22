//! `Timer` without a reactor thread: it is ready once its time has passed, and until then asks to be polled again.
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

/// Ready at a point in time.
#[derive(Debug, Clone, Copy)]
pub struct Timer(Option<Instant>);

impl Timer {
    pub fn after(duration: Duration) -> Self {
        Self(Instant::now().checked_add(duration))
    }
    pub fn at(instant: Instant) -> Self {
        Self(Some(instant))
    }
    pub fn never() -> Self {
        Self(None)
    }
}

impl Future for Timer {
    type Output = Instant;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Instant> {
        match self.0 {
            Some(at) if Instant::now() >= at => Poll::Ready(at),
            Some(_) => {
                cx.waker().wake_by_ref();
                Poll::Pending
            }
            None => Poll::Pending,
        }
    }
}
