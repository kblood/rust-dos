//! Tries a Glide 2.x card: is there a driver, does it draw what it should, and how fast is it?
//!
//! `GLIDE1 [WIDTHxHEIGHT] [zbuffer] [log FILE] [dump FILE.BMP] [show SECONDS] [quick]`. The driver GLIDE2X.OVL has to lie in
//! the folder of this program. The log (GLIDE1.TXT if nothing else is asked for) is written step by step, so it tells how
//! far a machine came that stopped. Ends with 0 when the picture is right, 1 when it is not, 2 without a driver or a card.
use dos_rt as _;
use glide::{Card, Format, Texture, Vertex, dos::{Error, Glide, Setup, close}, trial};
use std::{fmt::Display, fs::File, io::Write, process::ExitCode, time::{Duration, Instant}};

struct Log(Option<File>, String);
impl Log {
    /// To the file at once; to the screen only when it shows text again.
    fn line(&mut self, name: &str, value: impl Display) {
        let line = format!("{name}={value}\r\n");
        if let Some(f) = &mut self.0 {
            let _ = f.write_all(line.as_bytes()).and_then(|()| f.sync_data());
        }
        self.1 += &line;
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |word: &str| args.iter().any(|a| a.eq_ignore_ascii_case(word));
    let after = |word: &str| args.iter().position(|a| a.eq_ignore_ascii_case(word)).and_then(|i| args.get(i + 1));
    let size = args.iter().find_map(|a| a.split_once(['x', 'X']).and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))).unwrap_or((640, 480));
    let name = after("log").map_or("GLIDE1.TXT", |s| s);
    let mut log = Log(File::create(name).ok(), String::new());
    log.line("program", "GLIDE1");
    log.line("size", format!("{}x{}", size.0, size.1));
    log.line("depth", if has("zbuffer") { "z" } else { "w" });
    // Without dithering the colours can be compared.
    let setup = Setup { size, w_buffer: !has("zbuffer"), dither: false };
    let result = Glide::open(setup, |step| log.line("step", step));
    let code = match result {
        Err(e) => {
            log.line("card", match e {
                Error::NoDriver => "no driver",
                Error::BadDriver(..) => "bad driver",
                Error::NoCard(_) => "no card",
                Error::NoSuchSize(..) => "no such size",
            });
            log.line("message", e);
            2
        }
        Ok(mut card) => {
            let good = trial(&mut card, &mut log, after("dump"));
            if let Some(seconds) = after("show").and_then(|s| s.parse().ok()) {
                std::thread::sleep(Duration::from_secs(seconds));
            }
            if !has("quick") {
                speed(&mut card, &mut log);
            }
            log.line("step", "closing");
            drop(card);
            close();
            dos::screen::text_mode();
            log.line("result", if good { "right" } else { "wrong" });
            !good as u8
        }
    };
    print!("{}", log.1);
    ExitCode::from(code)
}

/// Draws the trial picture and holds it against the one this program computes.
fn trial(card: &mut Glide, log: &mut Log, dump: Option<&String>) -> bool {
    log.line("card", "found");
    log.line("driver", card.file.display());
    let [cards, kind, memory, revision, units, pair] = card.hardware;
    log.line("hardware", format!("{cards} card, type {kind}, {memory} MB for pictures, revision {revision}, {units} texture units, pair {pair}"));
    let (from, to) = card.texture_room();
    log.line("texture_memory", format!("{from} to {to}"));
    log.line("step", "drawing");
    trial::draw(card);
    log.line("step", "reading back");
    let got = card.read();
    log.line("checksum", format!("{:08x}", crc(&got)));
    log.line("step", "showing");
    card.swap(true);
    if let Some(file) = dump {
        let _ = std::fs::write(file, trial::bmp(card.size(), &got));
    }
    log.line("step", "computing the same picture");
    let want = trial::expected(card.size());
    log.line("checksum_computed", format!("{:08x}", crc(&want)));
    let mut wrong = 0;
    for (name, x, y) in trial::POINTS {
        let i = y * card.size().0 as usize + x;
        let ([g, w], apart) = ([got[i], want[i]].map(trial::parts), trial::apart(got[i], want[i]));
        // Fog and see-through may be rounded in several places.
        let good = apart <= 24;
        wrong += !good as u32;
        log.line(if good { "ok  " } else { "FAIL" }, format!("{name}: {g:?}, computed {w:?}"));
    }
    let differ = |more: u8| got.iter().zip(&want).filter(|(a, b)| trial::apart(**a, **b) > more).count();
    log.line("pixels_not_equal", differ(0));
    log.line("pixels_far_apart", differ(24));
    log.line("points", format!("{} right, {wrong} wrong", trial::POINTS.len() as u32 - wrong));
    wrong == 0
}

/// Like the one in ZIP, over the bytes of all pixels.
fn crc(pixels: &[u16]) -> u32 {
    !pixels.iter().flat_map(|p| p.to_le_bytes()).fold(!0, |sum, b| (0..8).fold(sum ^ b as u32, |s, _| s >> 1 ^ 0xEDB8_8320 & (s & 1).wrapping_neg()))
}

fn corner(x: u32, y: u32, c: [f32; 3], s: f32, t: f32) -> Vertex {
    let w = 50.0f32;
    let unit = [s / w, t / w, 1.0 / w].map(f32::to_bits);
    let [r, g, b] = c.map(f32::to_bits);
    Vertex { x: (x as f32).to_bits(), y: (y as f32).to_bits(), z: 0, r, g, b, ooz: (65535.0 / w).to_bits(), a: 255f32.to_bits(), oow: unit[2], units: [unit; 2] }
}

fn speed(card: &mut Glide, log: &mut Log) {
    let (w, h) = card.size();
    let mut measure = |card: &mut Glide, name: &str, frames: u32, each: f64, draw: &mut dyn FnMut(&mut Glide)| {
        log.line("step", format!("timing {name}"));
        let start = Instant::now();
        for _ in 0..frames {
            card.clear([0; 3]);
            draw(card);
            card.swap(false);
        }
        card.finish();
        let took = start.elapsed().as_secs_f64();
        log.line(&format!("{name}_ms_per_frame"), format!("{:.2}", took * 1000.0 / frames as f64));
        if each > 0.0 {
            log.line(&format!("{name}_per_s"), format!("{:.0}", each * frames as f64 / took));
        }
    };
    card.texture(None);
    measure(card, "empty", 60, 0.0, &mut |_| {});
    let rows: Vec<[Vertex; 3]> = (0..2000)
        .map(|i| {
            let (x, y) = (i % 30 * 10, i / 30 % 18 * 10);
            let c = [(i % 255) as f32, 128.0, 60.0];
            [corner(x, y, c, 0.0, 0.0), corner(x + 9, y, c, 0.0, 0.0), corner(x, y + 9, c, 0.0, 0.0)]
        })
        .collect();
    measure(card, "small_triangles", 20, 2000.0, &mut |card| rows.iter().for_each(|t| card.polygon(t)));
    let (from, _) = card.texture_room();
    let t = Texture { address: from.next_multiple_of(8), large: 128, small: 128, format: Format::Rgb565, smooth: true };
    let texels: Vec<u16> = (0..128 * 128u32).map(|i| (i * 40503 >> 7) as u16).collect();
    measure(card, "texture_uploads", 20, 1.0, &mut |card| card.download(&t, 128, &texels));
    let whole = |s: f32| [corner(0, 0, [255.0; 3], 0.0, 0.0), corner(w, 0, [255.0; 3], s, 0.0), corner(w, h, [255.0; 3], s, s), corner(0, h, [255.0; 3], 0.0, s)];
    let pixels = (w * h * 5) as f64;
    measure(card, "flat_pixels", 10, pixels, &mut |card| (0..5).for_each(|_| card.polygon(&whole(0.0))));
    card.texture(Some(&t));
    measure(card, "textured_pixels", 10, pixels, &mut |card| (0..5).for_each(|_| card.polygon(&whole(1024.0))));
    card.texture(None);
    measure(card, "read_back", 3, 1.0, &mut |card| drop(card.read()));
}
