//! Key presses and releases, straight from the keyboard's interrupt. The BIOS sees no keys while a `Keyboard` lives.
use core::arch::global_asm;
use core::marker::PhantomData;
use dos_rt::{Global, dpmi, exit, port};

/// A key as its scan code of set 1. Keys that send an `E0` prefix, such as the arrows, have bit 7 set.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Key(pub u8);
#[rustfmt::skip]
impl Key {
    pub const ESCAPE: Key = Key(0x01);
    pub const ENTER: Key = Key(0x1C);
    pub const SPACE: Key = Key(0x39);
    pub const TAB: Key = Key(0x0F);
    pub const LEFT_CTRL: Key = Key(0x1D);
    pub const LEFT_SHIFT: Key = Key(0x2A);
    pub const LEFT_ALT: Key = Key(0x38);
    pub const UP: Key = Key(0xC8);
    pub const DOWN: Key = Key(0xD0);
    pub const LEFT: Key = Key(0xCB);
    pub const RIGHT: Key = Key(0xCD);
    /// The key that prints this letter or digit on a US keyboard.
    pub const fn of(c: u8) -> Option<Key> {
        const ROWS: [(u8, &[u8]); 4] = [(0x02, b"1234567890"), (0x10, b"QWERTYUIOP"), (0x1E, b"ASDFGHJKL"), (0x2C, b"ZXCVBNM")];
        let c = c.to_ascii_uppercase();
        let mut row = 0;
        while row < 4 {
            let mut i = 0;
            while i < ROWS[row].1.len() {
                if ROWS[row].1[i] == c {
                    return Some(Key(ROWS[row].0 + i as u8));
                }
                i += 1;
            }
            row += 1;
        }
        None
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Event {
    pub key: Key,
    pub pressed: bool,
    /// The key was down already and the keyboard says so again.
    pub repeat: bool,
}

const RING: usize = 128;
#[unsafe(no_mangle)]
static mut __dos_key_ring: [u8; RING] = [0; RING];
#[unsafe(no_mangle)]
static mut __dos_key_head: u32 = 0;

unsafe extern "C" {
    fn __dos_key_interrupt();
    static __dos_key_interrupt_end: u8;
    static __dosrt_ds: u32;
}
// Stores the byte and nothing more. `.byte 0x1E` is `push ds`, which the assembler would make 16 bits wide.
global_asm!(
    ".globl __dos_key_interrupt, __dos_key_interrupt_end",
    "__dos_key_interrupt:",
    ".byte 0x1E",
    "push eax",
    "push ebx",
    "mov ds, word ptr cs:[__dosrt_ds]",
    "in al, 0x60",
    "mov ebx, [__dos_key_head]",
    "and ebx, 127",
    "mov [__dos_key_ring + ebx], al",
    "inc dword ptr [__dos_key_head]",
    // An XT keyboard waits for this answer; later ones do not mind.
    "in al, 0x61",
    "mov bl, al",
    "or al, 0x80",
    "out 0x61, al",
    "mov al, bl",
    "out 0x61, al",
    "mov al, 0x20",
    "out 0x20, al",
    "pop ebx",
    "pop eax",
    ".byte 0x1F",
    "sti",
    "iretd",
    "__dos_key_interrupt_end:",
);

static OLD: Global<Option<(u16, u32)>> = Global::new(None);

/// Undoes itself when dropped and when the program ends.
pub struct Keyboard {
    tail: u32,
    extended: bool,
    /// Bytes of the Pause key still to skip.
    skip: u8,
    down: [bool; 256],
    not_send: PhantomData<*mut ()>,
}

const IRQ1: u8 = 9;

impl Keyboard {
    /// `None` if the DPMI host refuses, or if there is a `Keyboard` already.
    pub fn new() -> Option<Keyboard> {
        if OLD.read().is_some() {
            return None;
        }
        let start = __dos_key_interrupt as *const u8;
        // SAFETY: everything the handler touches is locked before it is hooked, and it follows the DPMI rules.
        unsafe {
            dpmi::lock(start, (&raw const __dos_key_interrupt_end as u32) - start as u32).ok()?;
            dpmi::lock((&raw const __dos_key_ring).cast(), RING as u32).ok()?;
            dpmi::lock((&raw const __dos_key_head).cast(), 4).ok()?;
            dpmi::lock((&raw const __dosrt_ds).cast(), 4).ok()?;
            let old = dpmi::interrupt_vector(IRQ1).ok()?;
            dpmi::set_interrupt_vector(IRQ1, (dpmi::code_selector(), start as u32)).ok()?;
            OLD.write(Some(old));
            exit::on_exit(unhook);
            Some(Keyboard { tail: head(), extended: false, skip: 0, down: [false; 256], not_send: PhantomData })
        }
    }

    /// The next key event, if there is one.
    pub fn poll(&mut self) -> Option<Event> {
        loop {
            let head = head();
            if self.tail == head {
                return None;
            }
            if head.wrapping_sub(self.tail) > RING as u32 {
                self.tail = head.wrapping_sub(RING as u32);
            }
            // SAFETY: inside the ring; the handler only writes at `head`.
            let byte = unsafe { (&raw const __dos_key_ring[self.tail as usize % RING]).read_volatile() };
            self.tail = self.tail.wrapping_add(1);
            match byte {
                _ if self.skip > 0 => self.skip -= 1,
                0xE0 => self.extended = true,
                0xE1 => self.skip = 2,
                // Answers of the keyboard to commands, and "too many keys".
                0x00 | 0xFA | 0xFE | 0xFF => {}
                _ => {
                    let extended = core::mem::take(&mut self.extended);
                    let code = byte & 0x7F;
                    // `E0 2A` and `E0 36` are shifts the keyboard makes up around the arrows.
                    if extended && (code == 0x2A || code == 0x36) {
                        continue;
                    }
                    let (key, pressed) = (Key(code | (extended as u8) << 7), byte & 0x80 == 0);
                    let before = core::mem::replace(&mut self.down[key.0 as usize], pressed);
                    return Some(Event { key, pressed, repeat: pressed && before });
                }
            }
        }
    }

    /// Whether the key is held, as of the last `poll` that returned `None`.
    pub fn is_down(&self, key: Key) -> bool {
        self.down[key.0 as usize]
    }

    /// Makes the keyboard controller send a byte as if a key had sent it. For tests: AT and later, not XT.
    pub fn simulate(&self, byte: u8) {
        // SAFETY: command D2h of the 8042.
        unsafe {
            let ready = || (0..100_000).any(|_| port::inb(0x64) & 2 == 0);
            ready();
            port::outb(0x64, 0xD2);
            ready();
            port::outb(0x60, byte);
            ready();
        }
    }
}
impl Drop for Keyboard {
    fn drop(&mut self) {
        unhook();
    }
}

fn head() -> u32 {
    // SAFETY: an aligned read, which an interrupt cannot split.
    unsafe { (&raw const __dos_key_head).read_volatile() }
}

fn unhook() {
    if let Some(old) = OLD.read() {
        OLD.write(None);
        // SAFETY: puts back what was there.
        let _ = unsafe { dpmi::set_interrupt_vector(IRQ1, old) };
    }
}
