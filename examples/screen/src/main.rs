//! Copies the text screen to standard output: `PROGRAM`, then `SCREEN > SCREEN.TXT` shows what went past redirection.
#![no_std]
#![no_main]
use dos_rt::{dpmi, print, println};

dos_rt::no_std_program!();

#[unsafe(no_mangle)]
extern "C" fn main(_argc: i32, _argv: *const *const u8) -> i32 {
    for row in 0..25 {
        let mut line = [b' '; 80];
        for (column, c) in line.iter_mut().enumerate() {
            // SAFETY: colour text memory of page 0, always mapped.
            *c = unsafe { dpmi::real_ptr(0xB800, (row * 160 + column * 2) as u16).read_volatile() };
        }
        let end = line.iter().rposition(|&c| c != b' ' && c != 0).map_or(0, |n| n + 1);
        line[..end].iter().for_each(|&c| print!("{}", if (32..127).contains(&c) { c as char } else { '.' }));
        println!();
    }
    0
}
