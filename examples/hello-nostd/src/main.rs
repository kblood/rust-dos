//! The smallest program: no std, only `core`, `alloc` and the DOS runtime.
#![no_std]
#![no_main]
extern crate alloc;
use alloc::{format, vec::Vec};
use dos_rt::{dos, dpmi, println};

dos_rt::no_std_program!();

#[unsafe(no_mangle)]
extern "C" fn main(_argc: i32, _argv: *const *const u8) -> i32 {
    println!("Hello from Rust on DOS!");
    let (major, minor) = dos::version();
    let (dpmi_major, dpmi_minor) = dpmi::version();
    println!("DOS {major}.{minor}, DPMI {dpmi_major}.{dpmi_minor}, {} KB free", dpmi::free_memory() / 1024);
    let squares: Vec<u32> = (1..=10).map(|n| n * n).collect();
    println!("{}", format!("sum of ten squares: {}", squares.iter().sum::<u32>()));
    0
}
