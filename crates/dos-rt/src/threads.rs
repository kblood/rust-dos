//! DOS has no threads, and `std::thread::spawn` normally says so. Many programs only use them to divide work that could as
//! well be done piece by piece. After [`in_turn`] a spawned thread runs to its end inside `spawn`, and `join` finds it done.
//!
//! This is not for threads that wait for something the rest of the program does later: they would wait for ever.
//! Such a thread also shares its `thread_local!` values and `thread::current()` with whoever started it.
use crate::Global;

static IN_TURN: Global<bool> = Global::new(false);

pub fn in_turn(on: bool) {
    IN_TURN.write(on);
}
pub fn are_in_turn() -> bool {
    IN_TURN.read()
}
