//! A flat picture in Mode X that scrolls dot by dot, with balls that bounce in front of it, on two pages by turns.
//!
//! `MODEX`: until a key is pressed. `MODEX frames 200`: so many pictures, then how long they took. `MODEX check`: draws in every way
//! there is, reads the video memory back, compares, and keeps the picture as MODEX.BMP.
use dos::{
    keyboard::Keyboard,
    modex::{HIGH, ModeX, WIDE},
};
use dos_rt as _;
use std::time::Instant;

/// Two pages of this width fit into the card.
const WORLD: usize = 400;
const BALL: usize = 32;
const GROUND: usize = 200;

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    match words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["check"] => check(),
        ["frames", n] => play(n.parse().expect("a number of pictures")),
        _ => play(usize::MAX),
    }
}

/// 0 to 127 the sky, 128 to 191 the ground, 192 to 255 the ball.
fn palette() -> Vec<u8> {
    let mix = |a: [i32; 3], b: [i32; 3], i: i32, n: i32| (0..3).map(move |c| (a[c] + (b[c] - a[c]) * i / n) as u8);
    let mut all = vec![];
    (0..128).for_each(|i| all.extend(mix([16, 20, 70], [255, 170, 90], i, 127)));
    (0..64).for_each(|i| all.extend(mix([70, 110, 60], [12, 28, 24], i, 63)));
    (0..64).for_each(|i| all.extend(mix([90, 10, 24], [255, 200, 160], i, 63)));
    all
}

fn world() -> Vec<u8> {
    let dot = |x: usize, y: usize| {
        let hill = GROUND - 35 - (15.0 + (x as f32 / 37.0).sin() * 12.0 + (x as f32 / 13.0).sin() * 3.0) as usize;
        if y >= hill {
            (128 + (y - hill)).min(191) as u8
        } else if (x as i32 - 300).pow(2) + (y as i32 - 90).pow(2) < 30 * 30 {
            127
        } else {
            (y * 127 / GROUND) as u8
        }
    };
    (0..HIGH).flat_map(|y| (0..WORLD).map(move |x| dot(x, y))).collect()
}

/// 0 where there is nothing.
fn ball() -> Vec<u8> {
    let r = BALL as f32 / 2.0;
    let dot = |x: usize, y: usize| {
        let (dx, dy) = ((x as f32 + 0.5 - r) / r, (y as f32 + 0.5 - r) / r);
        if dx * dx + dy * dy >= 1.0 { 0 } else { 255 - (((dx + 0.35).powi(2) + (dy + 0.4).powi(2)).sqrt() * 32.0) as u8 }
    };
    (0..BALL).flat_map(|y| (0..BALL).map(move |x| dot(x, y))).collect()
}

/// The part of the world under a ball, for drawing it again.
fn under(world: &[u8], x: usize, y: usize) -> Vec<u8> {
    (y..y + BALL).flat_map(|y| &world[y * WORLD + x..][..BALL]).copied().collect()
}

fn play(frames: usize) {
    let (world, ball) = (world(), ball());
    let mut keys = Keyboard::new().expect("a keyboard");
    let mut screen = ModeX::new(WORLD).expect("Mode X needs a VGA");
    screen.palette(&palette());
    for page in 0..2 {
        screen.draw(page, 0, 0, WORLD, &world, None);
    }
    // Place and speed in sixteenths of a dot, and where each was drawn on each page.
    let mut balls = [(600, 400, 21, 0), (3000, 900, -30, 0), (4600, 200, 40, 0)];
    let mut drawn = [[(0usize, 0usize); 3]; 2];
    let (start, mut n, mut page) = (Instant::now(), 0, 1);
    while n < frames && keys.poll().is_none() {
        for (x, y) in drawn[page] {
            screen.draw(page, x as i32, y as i32, BALL, &under(&world, x, y), None);
        }
        for (b, at) in balls.iter_mut().zip(&mut drawn[page]) {
            b.3 += 3;
            (b.0, b.1) = (b.0 + b.2, b.1 + b.3);
            if b.0 < 0 || b.0 > ((WORLD - BALL) * 16) as i32 {
                b.2 = -b.2;
                b.0 = b.0.clamp(0, ((WORLD - BALL) * 16) as i32);
            }
            if b.1 > ((GROUND - BALL) * 16) as i32 {
                (b.1, b.3) = (((GROUND - BALL) * 16) as i32, -b.3);
            }
            *at = ((b.0 / 16) as usize, (b.1.max(0) / 16) as usize);
            screen.draw(page, at.0 as i32, at.1 as i32, BALL, &ball, Some(0));
        }
        let turn = n % (2 * (WORLD - WIDE));
        screen.show(page, turn.min(2 * (WORLD - WIDE) - turn));
        (page, n) = (1 - page, n + 1);
    }
    let took = start.elapsed();
    dos::screen::text_mode();
    println!("{n} frames in {} ms", took.as_millis());
}

fn check() {
    let (world, ball) = (world(), ball());
    let (mut good, mut bad) = (0, vec![]);
    let mut test = |name: &'static str, ok: bool| if ok { good += 1 } else { bad.push(name) };

    let mut screen = ModeX::new(WORLD).expect("Mode X needs a VGA");
    screen.palette(&palette());
    test("two pages of 400 dots", screen.pages() == 2);
    test("black at first", screen.read(0).iter().chain(&screen.read(1)).all(|c| *c == 0));
    screen.draw(0, 0, 0, WORLD, &world, None);
    test("a whole page", screen.read(0) == world);
    test("the other one is as it was", screen.read(1).iter().all(|c| *c == 0));
    // The same by hand, for places inside, at every shift, and over every edge.
    let mut want = world.clone();
    let mut by_hand = |x: i32, y: i32, w: usize, h: usize, colour: &dyn Fn(usize, usize) -> u8| {
        for (i, j) in (0..h).flat_map(|j| (0..w).map(move |i| (i, j))) {
            let (x, y, c) = (x + i as i32, y + j as i32, colour(i, j));
            if c != 0 && (0..WORLD as i32).contains(&x) && (0..HIGH as i32).contains(&y) {
                want[y as usize * WORLD + x as usize] = c;
            }
        }
    };
    for (x, y) in [(40, 60), (81, 61), (122, 62), (163, 63), (-9, 100), (385, 101), (200, -7), (241, 225), (-32, 0), (400, 0)] {
        screen.draw(0, x, y, BALL, &ball, Some(0));
        by_hand(x, y, BALL, BALL, &|i, j| ball[j * BALL + i]);
    }
    for (x, y, w, h) in [(40, 10, 1, 9), (50, 10, 2, 9), (61, 10, 3, 9), (71, 10, 30, 9), (-5, 20, 9, 5), (390, 20, 50, 5), (5, 236, 100, 9)] {
        screen.fill(0, x, y, w, h, 200);
        by_hand(x, y, w, h, &|_, _| 200);
    }
    test("balls and boxes, cut at the edges", screen.read(0) == want);
    screen.copy(0, 1, 0, 0, WORLD, HIGH);
    test("a page copied by the card", screen.read(1) == want);
    screen.fill(1, 0, 0, WORLD, HIGH, 9);
    screen.copy(0, 1, 42, 30, 10, 7);
    let part = |i: usize| (30..37).contains(&(i / WORLD)) && (40..52).contains(&(i % WORLD));
    test("a box copied by the card", screen.read(1).iter().enumerate().all(|(i, c)| *c == if part(i) { want[i] } else { 9 }));
    test("the first page is still there", screen.read(0) == want);
    screen.show(0, 37);
    test("showing changes nothing", screen.read(0) == want);
    drop(screen);

    let mut screen = ModeX::new(WIDE).expect("Mode X again");
    test("three pages of 320 dots", screen.pages() == 3);
    screen.fill(2, 319, 239, 1, 1, 7);
    test("the last dot of the last page", screen.read(2)[WIDE * HIGH - 1] == 7 && screen.read(1).iter().all(|c| *c == 0));
    test("widths that can not be", ModeX::new(321).is_err() && ModeX::new(312).is_err() && ModeX::new(1096).is_err());
    dos::screen::text_mode();
    std::fs::write("MODEX.BMP", bmp(&want)).expect("the picture is kept");
    for name in &bad {
        println!("FAILED {name}");
    }
    println!("{good} passed, {} failed", bad.len());
    std::process::exit(!bad.is_empty() as i32);
}

/// What the screen shows with its corner at dot 37, as a file.
fn bmp(page: &[u8]) -> Vec<u8> {
    let mut out = b"BM".to_vec();
    for n in [54 + 1024 + WIDE * HIGH, 0, 54 + 1024, 40, WIDE, HIGH, 1 | 8 << 16, 0, WIDE * HIGH, 0, 0, 256, 0] {
        out.extend((n as u32).to_le_bytes());
    }
    palette().chunks(3).for_each(|c| out.extend([c[2], c[1], c[0], 0]));
    (0..HIGH).rev().for_each(|y| out.extend(&page[y * WORLD + 37..][..WIDE]));
    out
}
