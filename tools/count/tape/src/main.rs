//! The last picture of a tape, as `GAME --frames 40 --check --tape FILE` makes it, drawn without DOS for `count.py`, which runs this
//! instruction by instruction. `TAPE=<file>` when it is compiled.
#![no_std]
#![no_main]
extern crate alloc;
// As in every program for DOS.
#[path = "../../../../crates/dos-rt/src/mem.rs"]
mod mem;
use core::alloc::{GlobalAlloc, Layout};
use retro_draw::{gl::Gl, soft::Soft, tape::Player, turn::Turn};

struct Bump;
static mut FREE: usize = 0x0200_0000;
// SAFETY: one thread, and memory from 32 MB up belongs to nobody else.
unsafe impl GlobalAlloc for Bump {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        unsafe {
            let at = (FREE + l.align() - 1) & !(l.align() - 1);
            FREE = at + l.size();
            at as *mut u8
        }
    }
    unsafe fn dealloc(&self, _: *mut u8, _: Layout) {}
}
#[global_allocator]
static HEAP: Bump = Bump;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    // SAFETY: stops the run.
    unsafe { core::arch::asm!("ud2", options(noreturn)) }
}

#[repr(align(4))]
struct Aligned<T: ?Sized>(T);
static TAPE: &Aligned<[u8]> = &Aligned(*include_bytes!(env!("TAPE")));

#[inline(never)]
#[unsafe(no_mangle)]
extern "C" fn count_begin() {
    core::hint::black_box(());
}
#[inline(never)]
#[unsafe(no_mangle)]
extern "C" fn count_end(pixels: *const u8) {
    core::hint::black_box(pixels);
}

#[unsafe(no_mangle)]
extern "C" fn _start(width: i32, height: i32, coarse: i32) -> ! {
    // SAFETY: any four bytes are a number, and they are aligned.
    let (_, words, _) = unsafe { TAPE.0.align_to::<u32>() };
    let mut tape = Player::new(words);
    let mut gl = Turn::new(Soft::coarse(width, height, [1 + (coarse > 0) as i32, 1 + (coarse > 1) as i32]));
    let last = tape.left() - 1;
    for i in 0..=last {
        // The two before fill the lists, the palette and the cache.
        let draw = i + 2 >= last;
        if i + 1 >= last {
            count_begin();
        }
        tape.picture(Some(&mut gl), draw);
        if draw {
            gl.end();
        }
        if i + 1 >= last {
            count_end(gl.fill.shown().as_ptr());
        }
    }
    // SAFETY: stops the run.
    unsafe { core::arch::asm!("hlt", options(noreturn)) }
}
