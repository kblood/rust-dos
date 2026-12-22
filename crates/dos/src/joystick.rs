//! The joystick at the game port, 201h: two directions with steps and four buttons.
use dos_rt::{clock, port};

const PORT: u16 = 0x201;
/// Timer counts (1.19 MHz) after which there is no stick: twice as long as one takes at its far end.
const PATIENCE: u32 = 3000;

pub struct Joystick {
    /// Where it stands when nobody touches it, and the farthest it went each way.
    middle: [u32; 2],
    low: [u32; 2],
    high: [u32; 2],
}
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Stick {
    /// Right and *down*, -127 to 127; 0 near the middle.
    pub x: i8,
    pub y: i8,
    pub buttons: [bool; 4],
}

/// How long each direction's bit stays up tells where the stick is.
fn measure() -> Option<([u32; 2], u8)> {
    // SAFETY: a write of anything starts the measurement; nothing else listens there.
    unsafe {
        let start = clock::counts();
        port::outb(PORT, 0);
        let mut found = [0; 2];
        loop {
            let (bits, now) = (port::inb(PORT), (clock::counts() - start) as u32);
            for (axis, f) in found.iter_mut().enumerate() {
                if *f == 0 && bits >> axis & 1 == 0 {
                    *f = now.max(1);
                }
            }
            if found[0] > 0 && found[1] > 0 {
                return Some((found, bits));
            }
            if now > PATIENCE {
                return None;
            }
        }
    }
}

impl Joystick {
    /// `None` if there is no stick. It should not be touched now.
    pub fn new() -> Option<Joystick> {
        let (middle, _) = measure()?;
        // An empty port may also answer at once.
        if middle.iter().any(|&m| m < 20) {
            return None;
        }
        Some(Joystick { middle, low: middle.map(|m| m * 2 / 5), high: middle.map(|m| m * 8 / 5) })
    }

    /// Takes up to a millisecond.
    pub fn read(&mut self) -> Stick {
        let Some((at, bits)) = measure() else { return Stick::default() };
        let axis = |i: usize, low: &mut [u32; 2], high: &mut [u32; 2]| {
            (low[i], high[i]) = (low[i].min(at[i]), high[i].max(at[i]));
            let way = at[i] as i32 - self.middle[i] as i32;
            let room = if way < 0 { self.middle[i] - low[i] } else { high[i] - self.middle[i] }.max(1) as i32;
            let v = way * 127 / room;
            if v.abs() < 20 { 0 } else { v.clamp(-127, 127) as i8 }
        };
        let x = axis(0, &mut self.low, &mut self.high);
        let y = axis(1, &mut self.low, &mut self.high);
        Stick { x, y, buttons: [4, 5, 6, 7].map(|b| bits >> b & 1 == 0) }
    }
}
