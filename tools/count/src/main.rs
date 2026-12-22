//! One picture of the renderer without DOS, for `count.py`, which runs it instruction by instruction.
#![no_std]
#![no_main]
extern crate alloc;
use core::alloc::{GlobalAlloc, Layout};
use oc_amiga_render::{
    city::City,
    fixed::*,
    front::{Detail, Eye, Front, V3, View, Work},
    soft::Soft,
};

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

static CITY: &[u8] = include_bytes!("../../../bevy/render/data/downtown.oca");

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

/// Everything in whole numbers, as `pictures` has it: the eye, and which picture.
#[unsafe(no_mangle)]
extern "C" fn _start(width: i32, height: i32, low: i32, x: i32, y: i32, z: i32, yaw: u32, pitch: u32, night: i32) -> ! {
    let city = City::read(CITY).unwrap_or_else(|_| panic!());
    let (sines, r) = (Sines::default(), Reciprocals::default());
    let eye = Eye { at: V3 { x, y, z }, yaw: yaw as u16, pitch: pitch as u16, night: night != 0 };
    let (mut front, mut soft) = (Front::default(), Soft::new(width, height));
    // Twice: the first fills the lists and the cache.
    for _ in 0..2 {
        count_begin();
        let mut view = View::new(eye, width, height, &sines, &r);
        if low != 0 {
            view.detail = Detail::LOW;
        }
        let mut work = Work::default();
        front.look(&city, &view, &mut work);
        soft.work = work;
        soft.draw(&city, &view, &front, &r, &sines);
        count_end(soft.pixels.as_ptr());
    }
    // SAFETY: stops the run.
    unsafe { core::arch::asm!("hlt", options(noreturn)) }
}
