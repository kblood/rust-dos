//! `SELFTEST time [FILE]`: how fast this machine is, in small fixed pieces of work. Prints `name=value` lines, also to the
//! file, and a checksum with everything that could go wrong. Timed with the PC's timer chip; nothing waits for the display.
use crate::Report;
use dos::screen::Screen;
use std::fmt::Write;
use std::hint::black_box;
use std::time::{Duration, Instant};

fn crc(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |sum, &b| (0..8).fold(sum ^ b as u32, |s, _| s >> 1 ^ 0xEDB8_8320 & (s & 1).wrapping_neg()))
}
fn timed<T>(work: impl FnOnce() -> T) -> (T, f64) {
    let start = Instant::now();
    let result = work();
    (result, start.elapsed().as_secs_f64() * 1000.0)
}

/// Nothing but whole numbers, so it is the same picture everywhere.
fn paint(pixels: &mut [u8], width: usize, frame: usize) {
    for (y, row) in pixels.chunks_exact_mut(width).enumerate() {
        for (x, p) in row.iter_mut().enumerate() {
            *p = ((x + frame) * (y + 7) >> 6 ^ x ^ y) as u8;
        }
    }
}

pub fn run(r: &mut Report, checks: (u32, u32, Duration), file: Option<&String>) {
    let mut t = String::new();
    let build = option_env!("RUST_DOS_TARGET").unwrap_or("unknown");
    let _ = writeln!(t, "program=SELFTEST\nbuild={build}\npassed={}\nfailed={}\nchecks_ms={}", checks.0, checks.1, checks.2.as_millis());

    let (sum, ms) = timed(|| (0..black_box(1_000_000u32)).fold(1u32, |x, i| (x ^ x << 13).wrapping_mul(0x9E37_79B1).rotate_left(7) ^ i));
    let _ = writeln!(t, "integers_ms={ms:.1}\nintegers_sum={sum:08x}");
    r.same("a million rounds with whole numbers", sum, 0x6A26_7D77);
    let (pi, ms) = timed(|| (0..black_box(50_000)).map(|i| (i as f64 + 0.5) / 50_000.0).map(|x| 4.0 / (1.0 + x * x)).sum::<f64>() / 50_000.0);
    let _ = writeln!(t, "floats_ms={ms:.1}\npi={pi:.9}");
    r.same("pi from 50,000 pieces", format!("{pi:.9}"), "3.141592654".into());

    let from = vec![0x5Au8; 256 * 1024];
    let mut to = vec![0; from.len()];
    let ((), ms) = timed(|| (0..32).for_each(|_| to.copy_from_slice(black_box(&from))));
    let _ = writeln!(t, "memory_kb_per_s={:.0}", 8192.0 * 1000.0 / ms.max(0.001));

    let mut shown = Vec::new();
    for (width, height, frames) in [(320, 200, 60), (640, 480, 15)] {
        let screen = if width == 320 { Ok(Screen::vga()) } else { Screen::svga(width, height) };
        let mut screen = match screen {
            Ok(screen) => screen,
            Err(e) => {
                let _ = writeln!(t, "pictures={width}x{height}\nscreen={e}");
                continue;
            }
        };
        let (mut pixels, mut drawing, mut copying) = (vec![0; width * height], 0.0, 0.0);
        for frame in 0..frames {
            drawing += timed(|| paint(&mut pixels, width, frame)).1;
            copying += timed(|| screen.show(&pixels)).1;
        }
        let (sum, card) = (crc(&pixels), crc(&screen.read()));
        shown.push((width, card == sum));
        let _ = writeln!(t, "pictures={width}x{height}\nscreen={}\nframes={frames}\ndrawing_ms={drawing:.1}\ncopying_ms={copying:.1}", screen.mode().name());
        let _ = writeln!(t, "copy_kb_per_s={:.0}\nlast_drawn={sum:08x}\nlast_on_card={card:08x}", (width * height * frames) as f64 / 1.024 / f64::max(copying, 0.001));
    }
    // Back to text first, or the lines would land in the picture.
    dos::screen::text_mode();
    print!("{t}");
    if let Some(name) = file {
        r.check("write the log", std::fs::write(name, &t).is_ok());
    }
    shown.into_iter().for_each(|(width, good)| r.check(&format!("the last picture of {width} dots on the card"), good));
}
