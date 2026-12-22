//! 256-colour screens: VGA mode 13h, and VESA modes through a linear frame buffer or, on older cards, in banks.
use alloc::vec::Vec;
use core::fmt;
use dos_rt::dpmi::{self, RealRegs};
use dos_rt::{exit, port};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    NoVesa,
    /// The card or its BIOS does not offer this size in 256 colours.
    NoSuchMode,
    /// The BIOS refused to set the mode, or the DPMI host to map the memory.
    Refused,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Error::NoVesa => "no VESA BIOS",
            Error::NoSuchMode => "no such 256-colour mode",
            Error::Refused => "the video mode was refused",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mode {
    pub number: u16,
    pub width: usize,
    pub height: usize,
    /// Bytes from one row to the next.
    pub pitch: usize,
    /// Physical address of the linear frame buffer, if there is one.
    pub linear: Option<u32>,
    /// Bank size and step in bytes, for cards without one.
    bank: (usize, usize),
}
impl Mode {
    /// The same mode without the linear frame buffer, if the card can also show it piece by piece.
    pub fn in_banks(self) -> Option<Mode> {
        (self.bank.0 > 0 && self.bank.1 > 0).then_some(Mode { linear: None, ..self })
    }
}

pub struct Screen {
    mode: Mode,
    memory: *mut u8,
}

fn bios(eax: u32, set: impl FnOnce(&mut RealRegs)) -> RealRegs {
    let mut r = RealRegs { eax, ..Default::default() };
    set(&mut r);
    // SAFETY: video BIOS calls whose buffers, if any, are the transfer buffer.
    let _ = unsafe { dpmi::real_int(0x10, &mut r) };
    r
}

/// The 256-colour VESA modes the card can show.
pub fn vesa_modes() -> Result<Vec<Mode>, Error> {
    let (segment, buffer, _) = dpmi::transfer_buffer();
    // SAFETY: the transfer buffer is at least 2 KB; the BIOS fills 512 bytes, and 256 for each mode.
    unsafe {
        buffer.write_bytes(0, 1024);
        buffer.cast::<[u8; 4]>().write(*b"VBE2");
        if bios(0x4F00, |r| r.es = segment).eax & 0xFFFF != 0x004F || buffer.cast::<[u8; 4]>().read() != *b"VESA" {
            return Err(Error::NoVesa);
        }
        let list = (buffer.add(16).cast::<u16>().read(), buffer.add(14).cast::<u16>().read());
        // The list may lie in the buffer itself, so copy it before the next call.
        let numbers: Vec<u16> =
            (0..256u16).map(|i| dpmi::real_ptr(list.0, list.1 + i * 2).cast::<u16>().read()).take_while(|&n| n != 0xFFFF).collect();
        let mut modes = Vec::new();
        for number in numbers {
            buffer.write_bytes(0, 256);
            let r = bios(0x4F01, |r| (r.ecx, r.es) = (number as u32, segment));
            let word = |at: usize| buffer.add(at).cast::<u16>().read_unaligned();
            let attributes = word(0);
            // Supported, colour, graphics; 8 bits, one plane, packed pixels.
            if r.eax & 0xFFFF != 0x004F || attributes & 0x19 != 0x19 || buffer.add(25).read() != 8 || buffer.add(27).read() != 4 {
                continue;
            }
            let address = buffer.add(40).cast::<u32>().read_unaligned();
            modes.push(Mode {
                number,
                width: word(18) as usize,
                height: word(20) as usize,
                pitch: word(16) as usize,
                linear: (attributes & 0x80 != 0 && address != 0).then_some(address),
                bank: (word(6) as usize * 1024, word(4) as usize * 1024),
            });
        }
        Ok(modes)
    }
}

impl Screen {
    /// 320x200 on any VGA.
    pub fn vga() -> Screen {
        exit::on_exit(text_mode);
        bios(0x13, |_| ());
        let mode = Mode { number: 0x13, width: 320, height: 200, pitch: 320, linear: None, bank: (65536, 65536) };
        Screen { mode, memory: dpmi::real_ptr(0xA000, 0) }
    }

    /// A VESA mode of this size, with a linear frame buffer if the card has one.
    pub fn vesa(width: usize, height: usize) -> Result<Screen, Error> {
        let modes = vesa_modes()?;
        let fits = |m: &&Mode| (m.width, m.height) == (width, height);
        let mode = modes.iter().filter(fits).max_by_key(|m| m.linear.is_some()).copied().ok_or(Error::NoSuchMode)?;
        Self::set(mode)
    }

    pub fn set(mode: Mode) -> Result<Screen, Error> {
        let memory = match mode.linear {
            // SAFETY: the BIOS says that the frame buffer is there.
            Some(address) => dpmi::linear_to_ptr(
                unsafe { dpmi::map_physical(address, (mode.pitch * mode.height) as u32) }.map_err(|_| Error::Refused)?,
            ),
            None if mode.bank.0 == 0 || mode.bank.1 == 0 => return Err(Error::NoSuchMode),
            None => dpmi::real_ptr(0xA000, 0),
        };
        exit::on_exit(text_mode);
        let number = mode.number as u32 | if mode.linear.is_some() { 0x4000 } else { 0 };
        if bios(0x4F02, |r| r.ebx = number).eax & 0xFFFF != 0x004F {
            return Err(Error::Refused);
        }
        Ok(Screen { mode, memory })
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// 256 colours of three bytes, 0 to 255 each.
    pub fn palette(&mut self, rgb: &[u8]) {
        // SAFETY: the DAC's index and data registers. Every card keeps them, and starts with six bits a colour.
        unsafe {
            port::outb(0x3C8, 0);
            rgb.iter().take(768).for_each(|&c| port::outb(0x3C9, c >> 2));
        }
    }

    /// Waits for the start of the vertical retrace.
    pub fn wait_retrace(&self) {
        // SAFETY: reads the status register. The count ends the wait on cards that never report one.
        unsafe {
            let mut patience = 1_000_000;
            while port::inb(0x3DA) & 8 != 0 && patience > 0 {
                patience -= 1;
            }
            while port::inb(0x3DA) & 8 == 0 && patience > 0 {
                patience -= 1;
            }
        }
    }

    /// Copies a whole picture, `width * height` palette indices, to the screen.
    pub fn show(&mut self, pixels: &[u8]) {
        assert!(pixels.len() >= self.mode.width * self.mode.height);
        // SAFETY: the source was checked, and `runs` stays inside video memory.
        self.runs(|video, at, n| unsafe { video.copy_from_nonoverlapping(pixels.as_ptr().add(at), n) });
    }

    /// Reads the picture back from video memory: what a monitor would show, not what we meant to show.
    pub fn read(&self) -> Vec<u8> {
        let mut pixels = alloc::vec![0; self.mode.width * self.mode.height];
        let to = pixels.as_mut_ptr();
        // SAFETY: as in `show`, the other way round.
        self.runs(|video, at, n| unsafe { to.add(at).copy_from_nonoverlapping(video, n) });
        pixels
    }

    /// Calls `copy(video, place in the picture, length)` for pieces that are in one row and one bank, or for the
    /// whole picture when it is one piece.
    fn runs(&self, mut copy: impl FnMut(*mut u8, usize, usize)) {
        let Mode { width, height, pitch, linear, bank: (size, step), .. } = self.mode;
        let banked = linear.is_none() && self.mode.number != 0x13;
        if !banked && pitch == width {
            return copy(self.memory, 0, width * height);
        }
        let mut current = usize::MAX;
        for y in 0..height {
            let mut x = 0;
            while x < width {
                let at = y * pitch + x;
                let (offset, n) = if banked {
                    // Banks may start every `step` bytes and show `size` bytes.
                    let bank = at / size * (size / step);
                    if bank != current {
                        current = bank;
                        bios(0x4F05, |r| (r.ebx, r.edx) = (0, bank as u32));
                    }
                    (at % size, (size - at % size).min(width - x))
                } else {
                    (at, width - x)
                };
                copy(self.memory.wrapping_add(offset), y * width + x, n);
                x += n;
            }
        }
    }
}

fn text_mode() {
    bios(0x03, |_| ());
}
