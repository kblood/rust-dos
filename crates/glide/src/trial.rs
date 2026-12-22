//! A picture that uses everything a [`Card`] can do, and a comparison with what [`Paper`](crate::paper::Paper) makes of
//! it. All of it lies in the upper left 320 by 200 pixels.
use crate::{Card, Format, Texture, Vertex, fog_table, paper::Paper};

const WHITE: [u8; 3] = [255; 3];

/// A corner at a pixel with a depth, a colour and a place in the texture.
fn corner(x: f32, y: f32, w: f32, c: [u8; 3], s: f32, t: f32) -> Vertex {
    let unit = [s / w, t / w, 1.0 / w].map(f32::to_bits);
    let [r, g, b] = c.map(|c| (c as f32).to_bits());
    let ooz = (65535.0 / w).to_bits();
    Vertex { x: x.to_bits(), y: y.to_bits(), z: 0, r, g, b, ooz, a: 255f32.to_bits(), oow: (1.0 / w).to_bits(), units: [unit; 2] }
}

/// A rectangle 30 by 30 at one depth; the texture covers it `repeat` / 256 times.
fn square(card: &mut dyn Card, x: f32, y: f32, w: f32, c: [u8; 3], repeat: f32) {
    let (x1, y1) = (x + 30.0, y + 30.0);
    card.polygon(&[corner(x, y, w, c, 0.0, 0.0), corner(x1, y, w, c, repeat, 0.0), corner(x1, y1, w, c, repeat, repeat), corner(x, y1, w, c, 0.0, repeat)]);
}

/// What to look at: a name and a pixel.
pub const POINTS: [(&str, usize, usize); 27] = [
    ("background", 315, 5),
    ("red", 25, 25),
    ("green", 65, 25),
    ("blue", 105, 25),
    ("colours that run into each other", 145, 25),
    ("a triangle", 180, 34),
    ("beside the triangle", 204, 14),
    ("texture, upper left", 17, 57),
    ("texture, upper right", 32, 57),
    ("texture, lower left", 17, 72),
    ("texture, lower right", 32, 72),
    ("texture in half light", 57, 57),
    ("texture of 256, largest", 105, 65),
    ("texture of 256, half", 145, 65),
    ("texture of 256, quarter", 185, 65),
    ("texture that goes away, near", 214, 72),
    ("texture that goes away, far", 236, 55),
    ("near, then far", 32, 112),
    ("far, then near", 72, 112),
    ("without depth", 112, 112),
    ("fog, none", 25, 145),
    ("fog, half", 65, 145),
    ("fog, all", 105, 145),
    ("see-through, not at all", 148, 145),
    ("see-through, half", 158, 145),
    ("see-through, wholly", 168, 145),
    ("a texture sent again", 225, 145),
];

/// Two textures to begin with, then the picture. It is not shown yet.
pub fn draw(card: &mut dyn Card) {
    let (from, _) = card.texture_room();
    let four = Texture { address: from.next_multiple_of(8), large: 64, small: 64, format: Format::Rgb565, smooth: false };
    let next = |card: &mut dyn Card, t: &Texture| t.address + card.texture_bytes(t.large, t.small, t.format).next_multiple_of(8);
    let quarters = |c: [u16; 4]| -> Vec<u16> { (0..64 * 64).map(|i| c[i / 2048 * 2 + i % 64 / 32]).collect() };
    card.download(&four, 64, &quarters([0xF800, 0x07E0, 0x001F, 0xFFE0]));
    // Each halving in its own colour, to see which one the card takes.
    let big = Texture { address: next(card, &four), large: 256, small: 1, ..four };
    for i in 0..9 {
        let edge = 256usize >> i;
        card.download(&big, edge as u16, &vec![[0xF81F, 0x07FF, 0xFD20, 0xFFFF][i.min(3)]; edge * edge]);
    }
    let clear = Texture { address: next(card, &big), large: 64, small: 64, format: Format::Argb4444, smooth: false };
    card.download(&clear, 64, &(0..64 * 64).map(|i| [0xF0F0, 0x80F0, 0x00F0][(i % 64 / 21).min(2)]).collect::<Vec<u16>>());
    let again = Texture { address: next(card, &clear), ..four };
    card.download(&again, 64, &quarters([0xFFFF; 4]));

    card.fog(None);
    card.blend(false);
    card.clear([20, 30, 60]);
    card.depth(true);
    card.texture(None);
    for (x, c) in [(10.0, [200, 0, 0]), (50.0, [0, 200, 0]), (90.0, [0, 0, 200])] {
        square(card, x, 10.0, 50.0, c, 0.0);
    }
    let c = |x, y, c| corner(x, y, 50.0, c, 0.0, 0.0);
    card.polygon(&[c(130.0, 10.0, [255, 0, 0]), c(160.0, 10.0, [255, 0, 0]), c(160.0, 40.0, [0, 0, 255]), c(130.0, 40.0, [0, 0, 255])]);
    card.polygon(&[c(170.0, 10.0, WHITE), c(210.0, 40.0, WHITE), c(170.0, 40.0, WHITE)]);

    card.texture(Some(&four));
    square(card, 10.0, 50.0, 50.0, WHITE, 256.0);
    square(card, 50.0, 50.0, 50.0, [128; 3], 256.0);
    card.texture(Some(&big));
    // One texel to a pixel, then a little more than two and four.
    for (x, step) in [(90.0, 1.0), (130.0, 2.3), (170.0, 4.6)] {
        square(card, x, 50.0, 50.0, WHITE, 30.0 * step);
    }
    card.texture(Some(&four));
    let far = |x, y, w, s, t| corner(x, y, w, WHITE, s, t);
    card.polygon(&[far(210.0, 50.0, 20.0, 0.0, 0.0), far(240.0, 50.0, 200.0, 256.0, 0.0), far(240.0, 80.0, 200.0, 256.0, 256.0), far(210.0, 80.0, 20.0, 0.0, 256.0)]);

    card.texture(None);
    let (red, green) = ([200, 0, 0], [0, 200, 0]);
    square(card, 10.0, 90.0, 20.0, red, 0.0);
    square(card, 20.0, 100.0, 100.0, green, 0.0);
    square(card, 50.0, 90.0, 100.0, green, 0.0);
    square(card, 60.0, 100.0, 20.0, red, 0.0);
    square(card, 90.0, 90.0, 20.0, red, 0.0);
    card.depth(false);
    square(card, 100.0, 100.0, 100.0, green, 0.0);
    card.depth(true);

    card.fog(Some(([192, 192, 208], &fog_table(1000, 4000))));
    for (x, w) in [(10.0, 500.0), (50.0, 2560.0), (90.0, 6000.0)] {
        square(card, x, 135.0, w, [0, 80, 0], 0.0);
    }
    card.fog(None);
    square(card, 140.0, 135.0, 50.0, [0, 0, 200], 0.0);
    card.depth(false);
    card.blend(true);
    card.texture(Some(&clear));
    square(card, 143.0, 135.0, 50.0, WHITE, 256.0);
    card.blend(false);
    card.depth(true);
    card.download(&again, 64, &quarters([0xF81F, 0xF81F, 0xF81F, 0xF81F]));
    card.texture(Some(&again));
    square(card, 210.0, 135.0, 50.0, WHITE, 256.0);
    card.texture(None);
}

/// What the picture should look like.
pub fn expected(size: (u32, u32)) -> Vec<u16> {
    let mut paper = Paper::new(size.0, size.1, 1 << 20);
    draw(&mut paper);
    paper.read()
}

/// Red, green and blue from 0 to 255.
pub fn parts(p: u16) -> [u8; 3] {
    // The casts drop the bits of the colours further up.
    [(p >> 11 << 3) as u8, (p >> 5 << 2) as u8, (p << 3) as u8]
}
/// The largest difference of a colour.
pub fn apart(a: u16, b: u16) -> u8 {
    parts(a).into_iter().zip(parts(b)).map(|(a, b)| a.abs_diff(b)).max().unwrap_or(0)
}

/// A picture as a BMP file of 24 bits.
pub fn bmp(size: (u32, u32), pixels: &[u16]) -> Vec<u8> {
    let (w, h) = size;
    let row = (w * 3).next_multiple_of(4);
    let mut f = vec![0u8; 54];
    f[..2].copy_from_slice(b"BM");
    for (at, v) in [(2, 54 + row * h), (10, 54), (14, 40), (18, w), (22, h.wrapping_neg()), (26, 24 << 16 | 1), (34, row * h)] {
        f[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    for line in pixels.chunks_exact(w as usize) {
        f.extend(line.iter().flat_map(|&p| parts(p).into_iter().rev()));
        f.resize(f.len() + (row - w * 3) as usize, 0);
    }
    f
}

#[test]
fn the_picture_shows_what_the_names_say() {
    let p = expected((320, 200));
    let at = |name: &str| POINTS.iter().find(|p| p.0 == name).map(|&(_, x, y)| parts(p[y * 320 + x])).unwrap();
    let near = |name: &str, want: [u8; 3]| assert!(at(name).into_iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 12), "{name}: {:?}", at(name));
    near("background", [20, 30, 60]);
    near("beside the triangle", [20, 30, 60]);
    near("a triangle", [255; 3]);
    near("colours that run into each other", [124, 0, 132]);
    for (name, c) in [("upper left", [255, 0, 0]), ("upper right", [0, 255, 0]), ("lower left", [0, 0, 255]), ("lower right", [255, 255, 0])] {
        near(&format!("texture, {name}"), c);
    }
    near("texture in half light", [128, 0, 0]);
    near("texture of 256, largest", [255, 0, 255]);
    near("texture of 256, half", [0, 255, 255]);
    near("texture of 256, quarter", [255, 165, 0]);
    near("texture that goes away, near", [0, 0, 255]);
    // Without the division by w this would be the green half.
    near("texture that goes away, far", [255, 0, 0]);
    near("near, then far", [200, 0, 0]);
    near("far, then near", [200, 0, 0]);
    near("without depth", [0, 200, 0]);
    near("fog, none", [0, 80, 0]);
    near("fog, half", [100, 138, 108]);
    near("fog, all", [192, 192, 208]);
    near("see-through, not at all", [0, 255, 0]);
    near("see-through, half", [0, 136, 93]);
    near("see-through, wholly", [0, 0, 200]);
    near("a texture sent again", [255, 0, 255]);
    let file = bmp((6, 2), &[0xF800; 12]);
    assert_eq!((file.len(), &file[54..57], file.len() as u32), (54 + 2 * 20, &[0, 0, 248][..], u32::from_le_bytes(file[2..6].try_into().unwrap())));
    if let Some(dir) = std::env::var_os("PICTURES") {
        std::fs::write(std::path::Path::new(&dir).join("trial.bmp"), bmp((320, 200), &p)).unwrap();
    }
}
