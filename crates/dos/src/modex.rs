//! Mode X: 320x240 in 256 colours with square dots, on any VGA. Its memory is four planes, dot `x` in plane `x % 4`, and the whole
//! 256 KB of the card are there: several pages by turns, pictures wider than the screen that scroll dot by dot, and boxes that the
//! card copies within its own memory, four dots at a time. That is what a flat game wants from a VGA; [`crate::screen`] is for
//! pictures that are made anew every time.
use crate::screen::{self, Error};
use alloc::vec::Vec;
use dos_rt::{dpmi, exit, port};

/// Of the screen.
pub const WIDE: usize = 320;
pub const HIGH: usize = 240;
/// Bytes of a plane.
const PLANE: usize = 65536;

const SEQUENCER: u16 = 0x3C4;
const CRTC: u16 = 0x3D4;
const GRAPHICS: u16 = 0x3CE;
const ATTRIBUTES: u16 = 0x3C0;
const STATUS: u16 = 0x3DA;

pub struct ModeX {
    /// Bytes of a row in each plane.
    row: usize,
    video: *mut u8,
}

/// A register that is reached by its number.
fn set(port: u16, number: u8, value: u8) {
    // SAFETY: only the registers of the VGA that are named above; `ModeX` exists only when there is one.
    unsafe {
        port::outb(port, number);
        port::outb(port + 1, value);
    }
}

impl ModeX {
    /// Pages of `width` dots: a multiple of 8 from 320 to 1088, so that at least one page fits. All is black at first, page 0 is shown.
    /// The text mode comes back when the program ends.
    pub fn new(width: usize) -> Result<ModeX, Error> {
        if width % 8 != 0 || width < WIDE || width / 4 * HIGH > PLANE {
            return Err(Error::NoSuchMode);
        }
        // Which card there is: only a VGA answers.
        if screen::bios(0x1A00, |_| ()).eax & 0xFF != 0x1A {
            return Err(Error::NoSuchMode);
        }
        exit::on_exit(screen::text_mode);
        screen::bios(0x13, |_| ());
        if screen::bios(0x0F00, |_| ()).eax & 0x7F != 0x13 {
            return Err(Error::Refused);
        }
        let screen = ModeX { row: width / 4, video: dpmi::real_ptr(0xA000, 0) };
        set(SEQUENCER, 4, 0x06); // each plane by itself
        set(SEQUENCER, 0, 0x01); // the clock changes only while the sequencer stands still
        // SAFETY: the miscellaneous output register: 25 MHz and the signs that tell a monitor to show 480 lines.
        unsafe { port::outb(0x3C2, 0xE3) }
        set(SEQUENCER, 0, 0x03);
        set(CRTC, 0x11, 0x2C); // the first eight registers may be written
        // 480 lines, each row twice, and bytes instead of longs.
        for (number, value) in [(0x06, 0x0D), (0x07, 0x3E), (0x09, 0x41), (0x10, 0xEA), (0x11, 0xAC), (0x12, 0xDF), (0x14, 0x00), (0x15, 0xE7), (0x16, 0x06), (0x17, 0xE3)] {
            set(CRTC, number, value);
        }
        set(CRTC, 0x13, (width / 8) as u8);
        set(SEQUENCER, 2, 0x0F);
        for at in 0..PLANE {
            // SAFETY: inside the window of the VGA.
            unsafe { screen.video.add(at).write_volatile(0) }
        }
        Ok(screen)
    }

    pub fn width(&self) -> usize {
        self.row * 4
    }
    /// How many pages there are.
    pub fn pages(&self) -> usize {
        PLANE / (self.row * HIGH)
    }
    fn page(&self, page: usize) -> usize {
        assert!(page < self.pages(), "no such page");
        page * self.row * HIGH
    }

    /// 256 colours of three bytes, 0 to 255 each.
    pub fn palette(&mut self, rgb: &[u8]) {
        screen::palette(rgb);
    }

    /// Shows a page, with its dot `x` at the left rim, from the next picture on: waits for that, so the page that was shown can be drawn on
    /// then. A page that is wider than the screen scrolls so; what is right of it is never shown.
    pub fn show(&mut self, page: usize, x: usize) {
        let x = x.min(self.width() - WIDE);
        let from = self.page(page) + x / 4;
        // The card takes the place when a retrace begins, so it must not be half written then.
        // SAFETY: reads the status register, then writes the attribute controller's shift. The count ends the wait on cards that never report one.
        unsafe {
            let mut patience = 1_000_000;
            while port::inb(STATUS) & 8 != 0 && patience > 0 {
                patience -= 1;
            }
            set(CRTC, 0x0C, (from >> 8) as u8);
            set(CRTC, 0x0D, from as u8);
            while port::inb(STATUS) & 8 == 0 && patience > 0 {
                patience -= 1;
            }
            // The fine part, in half dots. Reading the status makes the next write a number.
            port::inb(STATUS);
            port::outb(ATTRIBUTES, 0x13 | 0x20);
            port::outb(ATTRIBUTES, (x % 4 * 2) as u8);
        }
    }

    /// The part of a box that is on a page: left, top, right, bottom, or `None`.
    fn clip(&self, x: i32, y: i32, w: usize, h: usize) -> Option<[usize; 4]> {
        let (right, bottom) = ((x + w as i32).min(self.width() as i32), (y + h as i32).min(HIGH as i32));
        let (left, top) = (x.max(0), y.max(0));
        (left < right && top < bottom).then_some([left as usize, top as usize, right as usize, bottom as usize])
    }

    /// Draws a picture of `w` dots a row, whatever of it is on the page. Dots of the colour `hole` are left out.
    pub fn draw(&mut self, page: usize, x: i32, y: i32, w: usize, pixels: &[u8], hole: Option<u8>) {
        let page = self.page(page);
        let Some([left, top, right, bottom]) = self.clip(x, y, w, pixels.len().checked_div(w).unwrap_or(0)) else { return };
        for plane in 0..4 {
            let first = left + (plane + 4 - left % 4) % 4;
            set(SEQUENCER, 2, 1 << plane);
            for row in top..bottom {
                let from = (row as i32 - y) as usize * w;
                let pixels = &pixels[from + (left as i32 - x) as usize..from + (right as i32 - x) as usize];
                let to = page + row * self.row + first / 4;
                for (i, &c) in pixels.iter().skip(first - left).step_by(4).enumerate() {
                    if Some(c) != hole {
                        // SAFETY: the box was cut to the page.
                        unsafe { self.video.add(to + i).write_volatile(c) }
                    }
                }
            }
        }
    }

    /// A box in one colour: four dots with each byte.
    pub fn fill(&mut self, page: usize, x: i32, y: i32, w: usize, h: usize, colour: u8) {
        let page = self.page(page);
        let Some([left, top, right, bottom]) = self.clip(x, y, w, h) else { return };
        let (first, last) = (left / 4, (right - 1) / 4);
        for at in first..=last {
            let from = if at == first { left % 4 } else { 0 };
            let to = if at == last { (right - 1) % 4 } else { 3 };
            set(SEQUENCER, 2, (0x0F << from) & (0x0F >> (3 - to)));
            for row in top..bottom {
                // SAFETY: the box was cut to the page.
                unsafe { self.video.add(page + row * self.row + at).write_volatile(colour) }
            }
        }
    }

    /// Copies a box from one page to the same place of another, four dots at a time, without the processor seeing them: the quick way to
    /// take away what was drawn. The box grows to whole groups of four dots.
    pub fn copy(&mut self, from: usize, to: usize, x: i32, y: i32, w: usize, h: usize) {
        let (from, to) = (self.page(from), self.page(to));
        let Some([left, top, right, bottom]) = self.clip(x, y, w, h) else { return };
        set(SEQUENCER, 2, 0x0F);
        set(GRAPHICS, 5, 0x41); // what was read last is written, whatever the processor says
        for row in top..bottom {
            for at in row * self.row + left / 4..row * self.row + right.div_ceil(4) {
                // SAFETY: the box was cut to the page. Byte by byte, for the card remembers only one of each plane.
                unsafe { self.video.add(to + at).write_volatile(self.video.add(from + at).read_volatile()) }
            }
        }
        set(GRAPHICS, 5, 0x40);
    }

    /// Reads a page back from video memory, all its dots.
    pub fn read(&self, page: usize) -> Vec<u8> {
        let page = self.page(page);
        let mut pixels = alloc::vec![0; self.width() * HIGH];
        for plane in 0..4 {
            set(GRAPHICS, 4, plane as u8);
            for (i, c) in pixels.iter_mut().skip(plane).step_by(4).enumerate() {
                // SAFETY: inside the page.
                *c = unsafe { self.video.add(page + i).read_volatile() };
            }
        }
        pixels
    }
}
