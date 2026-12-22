//! Four voices of the sound chip on every AdLib and Sound Blaster: the OPL2 at port 388h, or one of its successors.
use dos_rt::{exit, port};

pub struct Opl(());

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Timbre {
    Square,
    Soft,
    Saw,
    Noise,
}

const INDEX: u16 = 0x388;
/// Modulator and carrier of the first four channels.
const SLOTS: [[u8; 2]; 4] = [[0, 3], [1, 4], [2, 5], [8, 11]];

/// The chip needs its time after each write; reading its status takes about a microsecond on every machine.
fn write(register: u8, value: u8) {
    // SAFETY: the ports of the sound chip. Without one nobody listens.
    unsafe {
        port::outb(INDEX, register);
        (0..6).for_each(|_| _ = port::inb(INDEX));
        port::outb(INDEX + 1, value);
        (0..35).for_each(|_| _ = port::inb(INDEX));
    }
}

fn silence() {
    (0..9).for_each(|channel| write(0xB0 + channel, 0));
}

impl Opl {
    /// `None` without such a chip. It is silent again when the program ends.
    pub fn new() -> Option<Opl> {
        let status = || unsafe { port::inb(INDEX) } & 0xE0;
        // As AdLib's own manual finds it: the first timer runs out within 80 microseconds, and says so.
        write(4, 0x60);
        write(4, 0x80);
        let before = status();
        write(2, 0xFF);
        write(4, 0x21);
        (0..200).for_each(|_| _ = status());
        let after = status();
        write(4, 0x60);
        write(4, 0x80);
        if before != 0 || after != 0xC0 {
            return None;
        }
        exit::on_exit(silence);
        silence();
        // Lets operators have other waves than a sine.
        write(1, 0x20);
        for [modulator, carrier] in SLOTS {
            for slot in [modulator, carrier] {
                // At once to full strength, and there until it is let go.
                write(0x60 + slot, 0xF0);
                write(0x80 + slot, 0x0F);
                write(0xE0 + slot, 0);
            }
        }
        Some(Opl(()))
    }

    /// Voice 0 to 3, volume 0 to 63.
    pub fn play(&mut self, voice: u8, hz: u16, volume: u8, timbre: Timbre) {
        let [modulator, carrier] = SLOTS[voice as usize & 3];
        // How many times the pitch the modulator swings, how quiet it is, and how much it feeds itself.
        let (times, quiet, feedback) = match timbre {
            Timbre::Soft => (1, 63, 0),
            Timbre::Square => (2, 26, 1),
            Timbre::Saw => (1, 24, 5),
            Timbre::Noise => (15, 0, 7),
        };
        write(0x20 + modulator, 0x20 | times);
        write(0x40 + modulator, quiet);
        write(0xC0 + (voice & 3), feedback << 1);
        write(0x20 + carrier, 0x21);
        write(0x40 + carrier, attenuation(volume));
        let (block, number) = pitch(hz);
        write(0xA0 + (voice & 3), number as u8);
        write(0xB0 + (voice & 3), 0x20 | block << 2 | (number >> 8) as u8);
    }
    pub fn stop(&mut self, voice: u8) {
        write(0xB0 + (voice & 3), 0);
    }
}
impl Drop for Opl {
    fn drop(&mut self) {
        silence();
    }
}

/// The chip counts how much quieter than full, in steps of which eight halve the sound.
fn attenuation(volume: u8) -> u8 {
    let v = volume.min(63) as u32;
    if v == 0 {
        return 63;
    }
    let halvings = (63 / v).ilog2();
    // Within one halving a straight line is near enough.
    let rest = (63 * 8 / (v << halvings)).saturating_sub(8);
    (halvings * 8 + rest).min(63) as u8
}

/// Octave and number: hz = number * 49716 / 2^(20 - octave), as exact as it goes.
fn pitch(hz: u16) -> (u8, u16) {
    let hz = hz.clamp(16, 6000) as u32;
    (0..8u8).map(|block| (block, (hz << (20 - block as u32 - 6)) / (49716 >> 6))).find(|p| p.1 < 1024).map_or((7, 1023), |(b, n)| (b, n as u16))
}
