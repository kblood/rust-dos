//! The renderer's `Gl` interface on a Glide 2.x card.
//!
//! Glide paints polygons that lie on the screen already, so this side turns the corners, drops faces that look away, cuts
//! at the edges of the picture and divides by the distance. It does so in whole numbers: the machines with such a card
//! that we know of multiply those faster than floats, and all of them get the same corners.
use glide::{Card, Format, Texture, Vertex as Point, fog_table};
use oc_amiga_render::{
    fixed::*,
    gl::{Gl, Matrix, Vertex},
};

/// Nothing nearer than this is painted: half a metre.
const NEAR: i32 = ONE / 2;
/// Glide's w is this many times the distance in metres; it has to stay between 1 and 65535.
const W: u32 = 16;

/// A corner of the city, in metres.
#[derive(Clone, Copy)]
struct Corner {
    place: [Fx; 3],
    uv: [Fx; 2],
    rgb: [u8; 3],
}
/// What a corner became: right, up and ahead, scaled so that the picture ends where the first two reach the third.
#[derive(Clone, Copy, Default)]
struct Seen {
    at: [Fx; 3],
    uv: [Fx; 2],
}
/// A turn and a shift.
#[derive(Clone, Copy, Default)]
struct Place {
    turn: [[Dir; 3]; 3],
    shift: [Fx; 3],
}
struct Skin {
    id: u16,
    /// Nothing for one that is all white.
    texture: Option<Texture>,
}
struct Halving {
    id: u16,
    size: u16,
    pixels: Vec<u16>,
}

/// Work done for the last picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Work {
    pub quads: u32,
    /// Quads that looked the other way.
    pub turned_away: u32,
    /// Quads cut at an edge of the picture.
    pub cut: u32,
    pub polygons: u32,
    pub triangles: u32,
}

pub struct Glide<C> {
    pub card: C,
    /// Where the haze begins and where it hides everything, in metres.
    pub haze: (u32, u32),
    /// Mix neighbouring texels. Nearer to a photo, farther from the software renderer.
    pub smooth: bool,
    pub work: Work,
    /// Halvings that were left out because the card has too little memory: 0, or 1 for half the usual size, and so on.
    pub left_out: u32,
    corners: Vec<Corner>,
    /// The direction each quad looks in.
    normals: Vec<[i16; 3]>,
    skins: Vec<Skin>,
    waiting: Vec<Halving>,
    fogged: Option<((u32, u32), [u8; 3])>,
    /// The camera, already scaled to the edges of the picture, and where it stands.
    camera: Place,
    eye: [Fx; 3],
    /// The same as seen by the model that is being placed.
    now: Place,
    now_eye: [Fx; 3],
    /// The model is a mirror image, so its quads run the other way round.
    mirrored: bool,
    textured: bool,
}

/// The whole number `f * 2^shift` nearest to an IEEE single, given as its bits.
pub fn fixed_of(bits: u32, shift: i32) -> i32 {
    let exponent = (bits >> 23 & 255) as i32;
    if exponent == 0 {
        return 0;
    }
    let size = (bits & 0x7F_FFFF | 0x80_0000) as i64;
    let up = exponent - 150 + shift;
    let v = match up {
        0..=8 => size << up,
        9.. => i32::MAX as i64,
        -31..0 => (size + (1 << (-up - 1))) >> -up,
        _ => 0,
    }
    .min(i32::MAX as i64) as i32;
    if bits >> 31 != 0 { -v } else { v }
}

/// `value / 2^shift` as the bits of an IEEE single.
fn float_of(value: i64, shift: i32) -> u32 {
    let spare = 33 - value.unsigned_abs().leading_zeros() as i32;
    if spare > 0 { float_bits((value >> spare) as i32, shift - spare) } else { float_bits(value as i32, shift) }
}

/// 0 to 255 as IEEE singles.
static LIGHT: [u32; 256] = {
    let mut all = [0; 256];
    let mut i = 1u32;
    while i < 256 {
        let top = 31 - i.leading_zeros();
        all[i as usize] = (127 + top) << 23 | (i << (23 - top) & 0x7F_FFFF);
        i += 1;
    }
    all
};

fn dot(a: [Dir; 3], b: [i32; 3]) -> i32 {
    ((a[0] as i64 * b[0] as i64 + a[1] as i64 * b[1] as i64 + a[2] as i64 * b[2] as i64) >> 24) as i32
}

impl Place {
    /// Column by column, with the turn in 8.24 and the shift in 16.16.
    fn of(m: &Matrix) -> Place {
        Place {
            turn: std::array::from_fn(|row| std::array::from_fn(|column| fixed_of(m[column * 4 + row], 24))),
            shift: std::array::from_fn(|row| fixed_of(m[12 + row], 16)),
        }
    }
    fn at(&self, p: [Fx; 3]) -> [Fx; 3] {
        std::array::from_fn(|row| dot(self.turn[row], p) + self.shift[row])
    }
    /// Undoes it for a point; `turn` must be a pure turn.
    fn back(&self, p: [Fx; 3]) -> [Fx; 3] {
        let d: [Fx; 3] = std::array::from_fn(|i| p[i] - self.shift[i]);
        std::array::from_fn(|c| dot(std::array::from_fn(|r| self.turn[r][c]), d))
    }
    /// First `inner`, then this.
    fn after(&self, inner: &Place) -> Place {
        let column = |c: usize| std::array::from_fn(|r| inner.turn[r][c]);
        Place {
            turn: std::array::from_fn(|row| std::array::from_fn(|c| dot(self.turn[row], column(c)))),
            shift: self.at(inner.shift),
        }
    }
    fn mirrors(&self) -> bool {
        let t = self.turn.map(|r| r.map(|v| (v >> 8) as i64));
        let minor = |a: usize, b: usize| (t[1][a] * t[2][b] - t[1][b] * t[2][a]) >> 16;
        t[0][0] * minor(1, 2) + t[0][1] * minor(2, 0) + t[0][2] * minor(0, 1) < 0
    }
}

fn normal(q: &[Corner]) -> [i16; 3] {
    let across = |a: usize, b: usize| -> [i64; 3] { std::array::from_fn(|i| (q[b].place[i] - q[a].place[i]) as i64) };
    let (a, b) = (across(0, 2), across(1, 3));
    let n: [i64; 3] = std::array::from_fn(|i| a[(i + 1) % 3] * b[(i + 2) % 3] - a[(i + 2) % 3] * b[(i + 1) % 3]);
    let most = n.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0);
    let down = (64 - most.leading_zeros()).saturating_sub(15);
    n.map(|v| (v >> down) as i16)
}

impl<C: Card> Glide<C> {
    pub fn new(card: C) -> Self {
        Glide {
            card,
            haze: (320, 640),
            smooth: true,
            work: Work::default(),
            left_out: 0,
            corners: Vec::new(),
            normals: Vec::new(),
            skins: Vec::new(),
            waiting: Vec::new(),
            fogged: None,
            camera: Place::default(),
            eye: [0; 3],
            now: Place::default(),
            now_eye: [0; 3],
            mirrored: false,
            textured: false,
        }
    }

    /// Sends the textures that came in, all of them in the largest size for which the card has room. Textures of
    /// earlier batches are forgotten.
    fn send(&mut self) {
        let waiting = std::mem::take(&mut self.waiting);
        if waiting.is_empty() {
            return;
        }
        // (id, largest, smallest)
        let mut chains: Vec<(u16, u16, u16)> = Vec::new();
        for h in &waiting {
            match chains.iter_mut().find(|c| c.0 == h.id) {
                Some(c) => (c.1, c.2) = (c.1.max(h.size), c.2.min(h.size)),
                None => chains.push((h.id, h.size, h.size)),
            }
        }
        let (from, to) = self.card.texture_room();
        self.left_out = 0;
        self.skins = loop {
            let mut free = from.next_multiple_of(8);
            let skins: Option<Vec<Skin>> = chains.iter().map(|&(id, large, small)| {
                if waiting.iter().all(|h| h.id != id || h.pixels.iter().all(|&p| p == 0xFFFF)) {
                    return Some(Skin { id, texture: None });
                }
                let large = (large >> self.left_out).max(small);
                let bytes = self.card.texture_bytes(large, small, Format::Rgb565).next_multiple_of(8);
                // Cards cannot follow a texture across a multiple of 2 MB.
                if free >> 21 != (free + bytes - 1) >> 21 {
                    free = free.next_multiple_of(1 << 21);
                }
                let texture = Texture { address: free, large, small, format: Format::Rgb565, smooth: self.smooth };
                free += bytes;
                (free <= to).then_some(Skin { id, texture: Some(texture) })
            }).collect();
            match skins {
                Some(skins) => break skins,
                None if self.left_out < 7 => self.left_out += 1,
                // Not even the smallest fit: paint without textures.
                None => break chains.iter().map(|&(id, ..)| Skin { id, texture: None }).collect(),
            }
        };
        for h in &waiting {
            let skin = self.skins.iter().find(|s| s.id == h.id).and_then(|s| s.texture);
            if let Some(t) = skin.filter(|t| h.size <= t.large) {
                self.card.download(&t, h.size, &h.pixels);
            }
        }
    }

    fn quad(&mut self, first: usize) {
        self.work.quads += 1;
        let q: &[Corner; 4] = self.corners[first..].first_chunk().unwrap_or_else(|| panic!("no quad at {first}"));
        let n = self.normals[first / 4];
        let side: i64 = (0..3).map(|i| n[i] as i64 * (self.now_eye[i] - q[0].place[i]) as i64).sum();
        if (side <= 0) != self.mirrored && n != [0; 3] {
            self.work.turned_away += 1;
            return;
        }
        // The edges a corner is beyond: near, left, right, bottom, top.
        let beyond = |[x, y, w]: [Fx; 3]| {
            (w < NEAR) as u32 | ((w + x < 0) as u32) << 1 | ((w - x < 0) as u32) << 2 | ((w + y < 0) as u32) << 3 | ((w - y < 0) as u32) << 4
        };
        let mut seen = [Seen::default(); 10];
        let (mut any, mut all) = (0, !0);
        for (s, c) in seen.iter_mut().zip(q) {
            s.at = self.now.at(c.place);
            s.uv = c.uv;
            let b = beyond(s.at);
            any |= b;
            all &= b;
        }
        if all != 0 {
            return;
        }
        let mut count = 4;
        if any != 0 {
            self.work.cut += 1;
            for edge in 0..5 {
                if any >> edge & 1 != 0 {
                    count = cut(&mut seen, count, edge);
                    if count < 3 {
                        return;
                    }
                }
            }
        }
        // Whole repeats of the texture mean nothing, but cost precision.
        let whole: [Fx; 2] = std::array::from_fn(|i| seen[..count].iter().map(|s| s.uv[i]).min().unwrap_or(0) & !0xFFFF);
        let (width, height) = self.card.size();
        let (half_x, half_y) = (width as i64 * 8, height as i64 * 8);
        let light = q[0].rgb.map(|c| LIGHT[c as usize]);
        let mut points = [Point::default(); 10];
        for ((p, s), i) in points.iter_mut().zip(&seen[..count]).zip(0..) {
            let [x, y, w] = s.at;
            // 1 / w with 46 bits after the point; w is at least NEAR.
            let over = ((1u64 << 46) / w.max(NEAR + 1) as u64) as i64;
            let pixel = |v: Fx, half: i64| ((v as i64 * over >> 20) * half + (1 << 25) >> 26).clamp(-half, half);
            let (sx, sy) = (half_x + pixel(x, half_x), half_y - pixel(y, half_y));
            p.x = float_bits(sx as i32, 4);
            p.y = float_bits(sy as i32, 4);
            // The corners of a quad have one colour, except where the city says otherwise.
            [p.r, p.g, p.b] = if i < 4 && any == 0 { q[i].rgb.map(|c| LIGHT[c as usize]) } else { light };
            p.a = LIGHT[255];
            p.ooz = float_bits(over.min(65535 << 15) as i32, 15);
            // 1 / (16 w), w itself having 16 bits after the point.
            p.oow = float_bits(over as i32, 30 + W.ilog2() as i32);
            if self.textured {
                let over_w = |v: Fx| float_of((v as i64) * over, 46 - 8 + W.ilog2() as i32);
                let unit = [over_w(s.uv[0] - whole[0]), over_w(s.uv[1] - whole[1]), p.oow];
                p.units = [unit; 2];
            }
        }
        self.work.polygons += 1;
        self.work.triangles += count as u32 - 2;
        self.card.polygon(&points[..count]);
    }
}

/// Cuts a polygon at one edge of the picture; it may gain a corner.
fn cut(seen: &mut [Seen; 10], count: usize, edge: u32) -> usize {
    let inside = |s: &Seen| -> Fx {
        let [x, y, w] = s.at;
        match edge {
            0 => w - NEAR,
            1 => w + x,
            2 => w - x,
            3 => w + y,
            _ => w - y,
        }
    };
    let old = *seen;
    let mut n = 0;
    for i in 0..count {
        let (a, b) = (&old[i], &old[(i + 1) % count]);
        let (da, db) = (inside(a), inside(b));
        if da >= 0 {
            seen[n] = *a;
            n += 1;
        }
        if (da < 0) != (db < 0) {
            // Always from the inside out, so that two faces with this edge get the same corner.
            let (a, b, da, db) = if da >= 0 { (a, b, da, db) } else { (b, a, db, da) };
            let part = ((da as i64) << 30) / (da as i64 - db as i64);
            let mix = |a: Fx, b: Fx| a + ((b as i64 - a as i64) * part >> 30) as Fx;
            seen[n] = Seen {
                at: std::array::from_fn(|i| mix(a.at[i], b.at[i])),
                uv: std::array::from_fn(|i| mix(a.uv[i], b.uv[i])),
            };
            n += 1;
        }
    }
    n
}

impl<C: Card> Gl for Glide<C> {
    fn texture(&mut self, id: u16, _level: u8, size: u16, pixels: &[u16]) {
        self.waiting.push(Halving { id, size, pixels: pixels.to_vec() });
    }

    fn vertices(&mut self, all: &[Vertex]) {
        self.corners.clear();
        self.corners.extend(all.iter().map(|v| Corner {
            place: v.place.map(|p| fixed_of(p, 16)),
            uv: v.uv.map(|p| fixed_of(p, 16)),
            rgb: [v.rgba[0], v.rgba[1], v.rgba[2]],
        }));
        self.normals.clear();
        self.normals.extend(self.corners.chunks_exact(4).map(normal));
    }

    fn begin(&mut self, projection: &Matrix, view: &Matrix, haze: [u8; 3]) {
        self.send();
        self.work = Work::default();
        let view = Place::of(view);
        self.eye = view.back([0; 3]);
        self.now_eye = self.eye;
        // Scale right and up to the edges of the picture; the last row looks back, and w counts ahead.
        let (sx, sy) = (fixed_of(projection[0], 24), fixed_of(projection[5], 24));
        let scale = |row: usize, by: Dir| (view.turn[row].map(|v| mul_dir(v, by)), mul_dir(view.shift[row], by));
        let ((x, dx), (y, dy), (w, dw)) = (scale(0, sx), scale(1, sy), scale(2, -UNIT));
        self.camera = Place { turn: [x, y, w], shift: [dx, dy, dw] };
        self.now = self.camera;
        self.mirrored = false;
        if self.fogged.replace((self.haze, haze)) != Some((self.haze, haze)) {
            self.card.fog(Some((haze, &fog_table(self.haze.0 * W, self.haze.1 * W))));
        }
        self.card.blend(false);
        self.card.clear(haze);
        self.skin(0);
    }

    fn depth(&mut self, on: bool) {
        self.card.depth(on);
    }

    fn skin(&mut self, id: u16) {
        let texture = self.skins.iter().find(|s| s.id == id).and_then(|s| s.texture);
        if texture.is_some() || self.textured || id == 0 {
            self.card.texture(texture.as_ref());
        }
        self.textured = texture.is_some();
    }

    fn model(&mut self, matrix: Option<&Matrix>) {
        let Some(m) = matrix else {
            (self.now, self.now_eye, self.mirrored) = (self.camera, self.eye, false);
            return;
        };
        let m = Place::of(m);
        self.now = self.camera.after(&m);
        self.now_eye = m.back(self.eye);
        self.mirrored = m.mirrors();
    }

    fn quads(&mut self, first: u32, vertices: u32) {
        for at in (first..first + vertices).step_by(4) {
            self.quad(at as usize);
        }
    }

    /// The picture is complete but not shown: it can be read first. `card.swap` shows it.
    fn end(&mut self) {}
}

#[test]
fn floats_become_whole_numbers_and_back() {
    for v in [0.0, 1.0, -1.0, 0.1, 639.75, -0.000_01, 1.428_571, 32767.0] {
        let v: f32 = v;
        assert!((fixed_of(v.to_bits(), 16) as f32 / 65536.0 - v).abs() < 1.0 / 65536.0, "{v}");
        assert_eq!(f32::from_bits(float_of((v as f64 * (1u64 << 46) as f64) as i64, 46)), v);
    }
    assert!((0..256).all(|i| f32::from_bits(LIGHT[i]) == i as f32));
}
