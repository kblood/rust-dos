//! What a game needs beyond the standard library. Everything here puts the machine back in order when the program
//! ends, also after a panic or a CPU fault.
#![no_std]
extern crate alloc;

pub mod draw;
pub mod joystick;
pub mod keyboard;
pub mod modex;
pub mod mouse;
pub mod opl;
pub mod screen;
