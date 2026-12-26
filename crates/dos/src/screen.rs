//! 256-colour screens: VGA mode 13h, VESA modes through a linear frame buffer or, on older cards, in banks, and the modes
//! of the Tseng ET4000, with or without a VESA BIOS.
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
    /// Which of the card's two windows to write through and which to read through, each with its segment.
    windows: [(u8, u16); 2],
    way: Way,
}
/// How the memory of the card is reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// All of it at once.
    Whole,
    /// One bank at a time, asked of the VESA BIOS.
    Vesa,
    /// One bank at a time, through the ET4000's own register.
    Tseng,
}
impl Mode {
    /// The same mode without the linear frame buffer, if the card can also show it piece by piece.
    pub fn in_banks(self) -> Option<Mode> {
        (self.bank.0 > 0 && self.bank.1 > 0).then_some(Mode { linear: None, way: Way::Vesa, ..self })
    }
    /// For a log: `vga`, `vesa-linear`, `vesa-banks` or `et4000`.
    pub fn name(&self) -> &'static str {
        match self.way {
            Way::Whole if self.linear.is_none() => "vga",
            Way::Whole => "vesa-linear",
            Way::Vesa => "vesa-banks",
            Way::Tseng => "et4000",
        }
    }
}

pub struct Screen {
    mode: Mode,
    /// Where to write and where to read.
    memory: [*mut u8; 2],
}

pub(crate) fn bios(eax: u32, set: impl FnOnce(&mut RealRegs)) -> RealRegs {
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
            // Many cards write through window A and read through window B, at the same address.
            let window = |able: u8| {
                let has = |w: usize| buffer.add(2 + w).read() & (1 | able) == 1 | able;
                let w = if has(0) || !has(1) { 0 } else { 1 };
                (w as u8, word(8 + 2 * w))
            };
            let linear = (attributes & 0x80 != 0 && address != 0).then_some(address);
            modes.push(Mode {
                number,
                width: word(18) as usize,
                height: word(20) as usize,
                pitch: word(16) as usize,
                linear,
                way: if linear.is_some() { Way::Whole } else { Way::Vesa },
                bank: (word(6) as usize * 1024, word(4) as usize * 1024),
                windows: [window(4), window(2)],
            });
        }
        Ok(modes)
    }
}

/// Looks for the ET4000's bank register and one that its predecessor lacks.
fn is_et4000() -> bool {
    // SAFETY: the first two writes are the chip's key; on other cards they choose text attributes and a light pen that
    // nobody has. Both registers get their old value back.
    unsafe {
        port::outb(0x3BF, 3);
        port::outb(0x3D8, 0xA0);
        let old = port::inb(0x3CD);
        let keeps = |value: u8| {
            port::outb(0x3CD, value);
            port::inb(0x3CD) == value
        };
        let banks = keeps(0x55) && keeps(0x2A);
        port::outb(0x3CD, old);
        let index = port::inb(0x3D4);
        port::outb(0x3D4, 0x33);
        let old = port::inb(0x3D5);
        let keeps = |value: u8| {
            port::outb(0x3D5, value);
            port::inb(0x3D5) & 15 == value & 15
        };
        let start = keeps(old ^ 15) && keeps(old);
        port::outb(0x3D4, index);
        banks && start
    }
}

impl Screen {
    /// The quickest way to a picture of this size: a linear frame buffer, the ET4000's own banks, or VESA's.
    pub fn svga(width: usize, height: usize) -> Result<Screen, Error> {
        match Self::vesa(width, height) {
            Ok(screen) if screen.mode.linear.is_some() => Ok(screen),
            other => Self::et4000(width, height).or(other),
        }
    }

    /// A mode of the ET4000's own BIOS, which does not need VESA.
    pub fn et4000(width: usize, height: usize) -> Result<Screen, Error> {
        let number = match (width, height) {
            (640, 400) => 0x2F,
            (640, 480) => 0x2E,
            (800, 600) => 0x30,
            (1024, 768) => 0x38,
            _ => return Err(Error::NoSuchMode),
        };
        if !is_et4000() {
            return Err(Error::NoSuchMode);
        }
        exit::on_exit(text_mode);
        bios(number, |_| ());
        if bios(0x0F00, |_| ()).eax & 0x7F != number {
            return Err(Error::Refused);
        }
        let mode = Mode { number: number as u16, width, height, pitch: width, linear: None, bank: (65536, 65536), windows: [(0, 0xA000); 2], way: Way::Tseng };
        Ok(Screen { mode, memory: [dpmi::real_ptr(0xA000, 0); 2] })
    }

    /// 320x200 on any VGA.
    pub fn vga() -> Screen {
        exit::on_exit(text_mode);
        bios(0x13, |_| ());
        let mode = Mode { number: 0x13, width: 320, height: 200, pitch: 320, linear: None, bank: (65536, 65536), windows: [(0, 0xA000); 2], way: Way::Whole };
        Screen { mode, memory: [dpmi::real_ptr(0xA000, 0); 2] }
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
            Some(address) => {
                let at = unsafe { dpmi::map_physical(address, (mode.pitch * mode.height) as u32) };
                [dpmi::linear_to_ptr(at.map_err(|_| Error::Refused)?); 2]
            }
            None if mode.bank.0 == 0 || mode.bank.1 == 0 => return Err(Error::NoSuchMode),
            None => mode.windows.map(|(_, segment)| dpmi::real_ptr(segment, 0)),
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
        palette(rgb);
    }

    /// Waits for the start of the vertical retrace.
    pub fn wait_retrace(&self) {
        wait_retrace();
    }

    /// Copies a whole picture, `width * height` palette indices, to the screen.
    pub fn show(&mut self, pixels: &[u8]) {
        assert!(pixels.len() >= self.mode.width * self.mode.height);
        // SAFETY: the source was checked, and `runs` stays inside video memory.
        self.runs(0, |video, at, n| unsafe { video.copy_from_nonoverlapping(pixels.as_ptr().add(at), n) });
    }

    /// Reads the picture back from video memory: what a monitor would show, not what we meant to show.
    pub fn read(&self) -> Vec<u8> {
        let mut pixels = alloc::vec![0; self.mode.width * self.mode.height];
        let to = pixels.as_mut_ptr();
        // SAFETY: as in `show`, the other way round.
        self.runs(1, |video, at, n| unsafe { to.add(at).copy_from_nonoverlapping(video, n) });
        pixels
    }

    /// Calls `copy(video, place in the picture, length)` for pieces that are in one row and one bank, or in
    /// one bank if the rows follow each other without a gap. `use_as`: 0 to write, 1 to read.
    fn runs(&self, use_as: usize, mut copy: impl FnMut(*mut u8, usize, usize)) {
        let Mode { width, height, pitch, way, bank: (size, step), windows, .. } = self.mode;
        // Rows without a gap between them are one long row.
        let (width, height) = if pitch == width { (width * height, 1) } else { (width, height) };
        let mut current = usize::MAX;
        for y in 0..height {
            let mut x = 0;
            while x < width {
                let at = y * pitch + x;
                let (offset, n) = if way != Way::Whole {
                    // Banks may start every `step` bytes and show `size` bytes.
                    let bank = at / size * (size / step);
                    if bank != current {
                        current = bank;
                        match way {
                            // SAFETY: the register of the card that was found; the same bank for writing and reading.
                            Way::Tseng => unsafe { port::outb(0x3CD, bank as u8 * 0x11) },
                            _ => drop(bios(0x4F05, |r| (r.ebx, r.edx) = (windows[use_as].0 as u32, bank as u32))),
                        }
                    }
                    (at % size, (size - at % size).min(width - x))
                } else {
                    (at, width - x)
                };
                copy(self.memory[use_as].wrapping_add(offset), y * width + x, n);
                x += n;
            }
        }
    }
}

pub(crate) fn palette(rgb: &[u8]) {
    // SAFETY: the DAC's index and data registers. Every card keeps them, and starts with six bits a colour.
    unsafe {
        port::outb(0x3C8, 0);
        rgb.iter().take(768).for_each(|&c| port::outb(0x3C9, c >> 2));
    }
}
pub(crate) fn wait_retrace() {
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

/// Back to text, before printing results. Happens by itself when the program ends.
pub fn text_mode() {
    bios(0x03, |_| ());
}
