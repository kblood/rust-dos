//! A small city renderer for fast 68k Amigas (PiStorm with Emu68, BigMig on MiSTer).
//!
//! * `front` decides what is seen and in which order; it knows nothing of pixels.
//! * `soft` draws that into 8-bit pixels, front to back, touching every pixel once.
//! * `gl` hands the same city to a MiniGL library through the few calls of the `Gl` trait.
//!
//! Neither `core::f32` arithmetic nor atomics are used: LLVM's m68k back end has no FPU code and the bare target no
//! atomics. The file is big-endian, as the machine is, and is read byte by byte, so it also loads on a PC.
#![no_std]

extern crate alloc;

pub mod city;
pub mod fixed;
pub mod front;
pub mod gl;
pub mod models;
pub mod soft;
