//! Checks the keyboard, the mouse driver and the screens without a person: the keyboard controller sends the keys itself,
//! and pictures are read back from video memory. Results go to stdout; exit code 0 only if everything is right.
//!
//! `DEVICES [banked]`: with `banked`, a VESA mode without a linear frame buffer has to be among those tested.
use dos::keyboard::{Event, Key, Keyboard};
use dos::mouse::Mouse;
use dos::screen::{Mode, Screen, vesa_modes};
use dos_rt as _;
use std::process::ExitCode;
use std::time::{Duration, Instant};

struct Report {
    good: u32,
    bad: u32,
}
impl Report {
    fn check(&mut self, name: &str, right: bool, detail: impl std::fmt::Display) {
        println!("{} {name}: {detail}", if right { "ok  " } else { "FAIL" });
        *(if right { &mut self.good } else { &mut self.bad }) += 1;
    }
}

fn main() -> ExitCode {
    let mut r = Report { good: 0, bad: 0 };
    keyboard(&mut r);
    // A machine without a mouse driver is fine; asking must not crash.
    println!("     mouse driver: {}", if Mouse::new().is_some() { "found" } else { "none" });
    screens(&mut r, std::env::args().any(|a| a.eq_ignore_ascii_case("banked")));
    println!("{} passed, {} failed", r.good, r.bad);
    ExitCode::from((r.bad > 0) as u8)
}

fn keyboard(r: &mut Report) {
    let Some(mut keys) = Keyboard::new() else {
        return r.check("keyboard interrupt", false, "the DPMI host refused");
    };
    r.check("only one keyboard", Keyboard::new().is_none(), "a second one is refused");
    let a = Key::of(b'a').unwrap();
    let on = |key, repeat| Event { key, pressed: true, repeat };
    let off = |key| Event { key, pressed: false, repeat: false };
    // A pressed, held, released; the up arrow with its prefix pressed and released.
    let want = [on(a, false), on(a, true), off(a), on(Key::UP, false), off(Key::UP)];
    let mut got = Vec::new();
    let mut held = false;
    for bytes in [&[0x1E][..], &[0x1E], &[0x9E], &[0xE0, 0x48], &[0xE0, 0xC8]] {
        for &byte in bytes {
            keys.simulate(byte);
            std::thread::sleep(Duration::from_millis(20));
        }
        let end = Instant::now() + Duration::from_millis(500);
        let before = got.len();
        while got.len() == before && Instant::now() < end {
            got.extend(keys.poll());
        }
        held |= keys.is_down(a);
    }
    r.check("keys through interrupt 9", got == want, format_args!("{got:?}"));
    r.check("held keys", held && !keys.is_down(a) && !keys.is_down(Key::UP), "down while held, up afterwards");
    drop(keys);
    r.check("keyboard given back", Keyboard::new().is_some(), "can be taken again");
}

fn screens(r: &mut Report, need_banked: bool) {
    let mut results = vec![("mode 13h".to_string(), copy(Screen::vga()))];
    let modes = vesa_modes().unwrap_or_default();
    for (width, height) in [(640, 480), (800, 600)] {
        let fits = |m: &&Mode| (m.width, m.height) == (width, height);
        if let Some(m) = modes.iter().find(fits) {
            // The same mode twice where the card allows it: in one piece and in banks.
            for mode in [Some(*m), m.in_banks()].into_iter().flatten() {
                let name = format!("{width}x{height} {}", if mode.linear.is_some() { "linear" } else { "in banks" });
                if !results.iter().any(|(n, _)| *n == name) {
                    results.push((name, Screen::set(mode).map_or(Err("cannot be set".into()), copy)));
                }
            }
        }
    }
    let banked = results.iter().any(|(n, _)| n.ends_with("in banks"));
    for (name, result) in results {
        r.check(&name, result.is_ok(), result.unwrap_or_else(|e| e));
    }
    if need_banked {
        r.check("a mode in banks was tested", banked, format_args!("{} VESA modes", modes.len()));
    }
}

/// Shows a picture without any regularity that a wrong bank or row could hide, and reads it back.
fn copy(mut screen: Screen) -> Result<String, String> {
    let Mode { width, height, .. } = screen.mode();
    let mut x = 1u32;
    let picture: Vec<u8> = (0..width * height)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        })
        .collect();
    let start = Instant::now();
    screen.show(&picture);
    let took = start.elapsed();
    let back = screen.read();
    drop(screen);
    match back.iter().zip(&picture).position(|(a, b)| a != b) {
        None if back.len() == picture.len() => Ok(format!("{} bytes copied in {:.2} ms and read back", picture.len(), took.as_secs_f32() * 1000.0)),
        None => Err(format!("{} bytes instead of {}", back.len(), picture.len())),
        Some(at) => Err(format!("differs at column {}, row {}", at % width, at / width)),
    }
}
