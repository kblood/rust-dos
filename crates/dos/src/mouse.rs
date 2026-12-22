//! The mouse through its driver, INT 33h.
use dos_rt::dpmi::{self, RealRegs};

pub struct Mouse(());

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Motion {
    /// Mickeys since the last call, about 200 to the inch.
    pub x: i16,
    pub y: i16,
    pub left: bool,
    pub right: bool,
    pub middle: bool,
}

fn call(eax: u32) -> RealRegs {
    let mut r = RealRegs { eax, ..Default::default() };
    // SAFETY: these functions take no pointers. Without a driver the vector points to an IRET, or is null: checked.
    let _ = unsafe { dpmi::real_int(0x33, &mut r) };
    r
}

impl Mouse {
    /// `None` without a mouse driver.
    pub fn new() -> Option<Mouse> {
        // SAFETY: the vector table is always mapped.
        let vector = unsafe { dpmi::linear_to_ptr(0x33 * 4).cast::<u32>().read_volatile() };
        (vector != 0 && call(0).eax & 0xFFFF == 0xFFFF).then_some(Mouse(()))
    }

    pub fn motion(&mut self) -> Motion {
        let (moved, buttons) = (call(0x0B), call(0x03).ebx);
        Motion {
            x: moved.ecx as i16,
            y: moved.edx as i16,
            left: buttons & 1 != 0,
            right: buttons & 2 != 0,
            middle: buttons & 4 != 0,
        }
    }
}
