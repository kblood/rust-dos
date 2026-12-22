//! Time. The BIOS tick (18.2 Hz) plus the counter of timer 0 gives a clock of 0.84 microseconds without hooking an
//! interrupt.
use crate::{Global, dpmi, port};

const HZ: u64 = 1_193_182;
const TICKS_PER_DAY: u32 = 0x1800B0;

static LAST_TICK: Global<u32> = Global::new(0);
static DAYS: Global<u32> = Global::new(0);
static LAST: Global<u64> = Global::new(0);

fn set_mode(command: u8) {
    // SAFETY: channel 0 keeps its divisor of 65536, so the BIOS clock keeps its rate.
    unsafe {
        port::outb(0x43, command);
        port::outb(0x40, 0);
        port::outb(0x40, 0);
    }
}

pub(crate) fn init() {
    // Mode 2 counts down by one through the whole period. The BIOS default, mode 3, counts by two, twice.
    set_mode(0x34);
    crate::exit::on_exit(|| set_mode(0x36));
    LAST_TICK.write(bios_ticks());
}

pub fn bios_ticks() -> u32 {
    // SAFETY: the BIOS data area is always mapped.
    unsafe { dpmi::linear_to_ptr(0x46C).cast::<u32>().read_volatile() }
}

fn counter() -> u32 {
    // SAFETY: latches and reads channel 0, which disturbs nothing.
    let count = unsafe {
        port::outb(0x43, 0);
        port::inb(0x40) as u32 | (port::inb(0x40) as u32) << 8
    };
    (0x10000 - count) & 0xFFFF
}

/// Timer counts (1 193 182 per second) since midnight of the day the program started. Never goes back.
pub fn counts() -> u64 {
    let (tick, part) = loop {
        let before = bios_ticks();
        let part = counter();
        // Just after the counter reloads the tick interrupt may still be on its way: look again.
        if bios_ticks() == before && part >= 64 {
            break (before, part);
        }
    };
    if tick < LAST_TICK.read() {
        DAYS.write(DAYS.read() + 1);
    }
    LAST_TICK.write(tick);
    let now = ((DAYS.read() as u64 * TICKS_PER_DAY as u64 + tick as u64) << 16) + part as u64;
    let now = now.max(LAST.read());
    LAST.write(now);
    now
}

pub fn now_nanos() -> u64 {
    let c = counts();
    c / HZ * 1_000_000_000 + c % HZ * 1_000_000_000 / HZ
}

/// Waits, giving the time slice back to a multitasker or emulator if there is one.
pub fn sleep_nanos(nanos: u64) {
    let end = now_nanos().saturating_add(nanos);
    loop {
        let now = now_nanos();
        if now >= end {
            return;
        }
        if end - now > 2_000_000 {
            let mut r = dpmi::RealRegs { eax: 0x1680, ..Default::default() };
            // SAFETY: "release time slice" takes no pointers.
            let _ = unsafe { dpmi::real_int(0x2F, &mut r) };
        }
    }
}

/// Seconds and nanoseconds since 1970, from the DOS clock. DOS keeps local time; this treats it as UTC.
pub fn unix_time() -> (u64, u32) {
    let (y, m, d) = crate::dos::date();
    let (h, min, s, hundredths) = crate::dos::time();
    (
        days_from_civil(y, m, d) as u64 * 86400 + h as u64 * 3600 + min as u64 * 60 + s as u64,
        hundredths as u32 * 10_000_000,
    )
}

/// Days from 1970-01-01, for years from 1980 on.
pub fn days_from_civil(y: u32, m: u32, d: u32) -> u32 {
    let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d - 1 - 719468
}
