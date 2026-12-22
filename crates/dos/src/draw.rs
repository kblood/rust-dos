//! Small helpers for pictures in ordinary memory: text and a file format every PC can open.
use alloc::vec::Vec;
use dos_rt::dpmi::{self, RealRegs};

/// The 8x8 letters in the ROM of every VGA.
pub struct Font(*const u8);

impl Font {
    pub fn rom() -> Font {
        let mut r = RealRegs { eax: 0x1130, ebx: 0x0300, ..Default::default() };
        // SAFETY: asks the BIOS where the letters are.
        let _ = unsafe { dpmi::real_int(0x10, &mut r) };
        Font(dpmi::real_ptr(r.es, r.ebp as u16))
    }

    /// Writes ASCII text into a picture `width` pixels wide, clipped at its edges.
    pub fn text(&self, pixels: &mut [u8], width: usize, x: usize, y: usize, colour: u8, text: &str) {
        for (i, c) in text.bytes().filter(|c| c.is_ascii()).enumerate() {
            for row in 0..8 {
                // SAFETY: 128 letters of 8 bytes.
                let bits = unsafe { self.0.add(c as usize * 8 + row).read_volatile() };
                for column in (0..8).filter(|column| bits & 0x80 >> column != 0) {
                    let x = x + i * 8 + column;
                    if let Some(p) = pixels.get_mut((y + row) * width + x).filter(|_| x < width) {
                        *p = colour;
                    }
                }
            }
        }
    }
}

/// A 256-colour picture as a `.BMP` file.
pub fn bmp(width: usize, height: usize, palette: &[u8], pixels: &[u8]) -> Vec<u8> {
    let row = width.next_multiple_of(4);
    let start = 14 + 40 + 1024;
    let mut out = Vec::with_capacity(start + row * height);
    let mut word = |v: u32| out.extend_from_slice(&v.to_le_bytes());
    // "BM", then the size; written as words from two bytes in.
    let size = (start + row * height) as u32;
    let head = [size, 0, start as u32, 40, width as u32, height as u32, 1 | 8 << 16, 0, (row * height) as u32, 2835, 2835, 256, 0];
    head.into_iter().for_each(&mut word);
    palette.chunks_exact(3).take(256).for_each(|c| word(u32::from_be_bytes([0, c[0], c[1], c[2]])));
    out.splice(0..0, *b"BM");
    out.resize(start, 0);
    for line in pixels.chunks_exact(width).take(height).rev() {
        out.extend_from_slice(line);
        out.resize(out.len() + row - width, 0);
    }
    out
}
