//! Fills bevy-retro's polygons with a Glide 2.x card. `retro_draw::turn::Turn` has turned, lit and cut them.
//!
//! Numbers become floats by way of whole ones: some machines with such a card multiply those much faster.
use glide::{Card, Format, Vertex, fog_table};
use retro_draw::{gl::Texture, num::*, turn::{Fill, Haze, Point, Style}};
use std::collections::BTreeMap;

/// Glide's w is this many times the distance in metres; it has to stay between 1 and 65535.
const W: u32 = 16;

/// How fog gets onto the card.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FogBy {
    /// The card looks each pixel's distance up in a table.
    Table,
    /// The card's fog is not used at all: the corners of what is plain get colours with the fog in them, and what has a texture gets
    /// a veil of fog laid over it. Every card can do that.
    Corner,
}

/// The texture of a number: where it lies, and whether it has holes. No place if the card had no room for it.
struct Cloth {
    at: Option<glide::Texture>,
    holes: bool,
}

/// What the card was told last, so that it is told only what changes.
#[derive(Clone, Copy, PartialEq, Default)]
struct Told {
    texture: u32,
    holes: bool,
    mixed: bool,
    depth: bool,
    hides: bool,
    fog: bool,
    /// The corners' colours alone, though there is a texture for the holes.
    veil: bool,
}

pub struct Glide<C> {
    pub card: C,
    /// `None` until the first fog, when the card is asked how well its table works.
    pub fog_by: Option<FogBy>,
    /// Halvings that were left out because the card's memory is full.
    pub left_out: u32,
    cloths: BTreeMap<u32, Cloth>,
    /// Bytes to where pieces of that size are free again.
    free: BTreeMap<u32, Vec<u32>>,
    next: u32,
    told: Option<Told>,
    haze: Option<Haze>,
    /// What the card's own fog is set to.
    fogged: Option<Haze>,
    /// 1/w at `Point::near` = 1, as 0.32.
    one: i64,
    near: Fx,
    polygons: u32,
}

/// Tiles have numbers of their own, above those of the textures.
fn tile(id: u16) -> u32 {
    1 << 16 | id as u32
}

/// 0 to 255 as IEEE singles.
fn light(v: u32) -> u32 {
    float(v as i32, 0).to_bits()
}

impl<C: Card> Glide<C> {
    pub fn new(card: C) -> Glide<C> {
        let next = card.texture_room().0.next_multiple_of(8);
        Glide {
            card,
            fog_by: None,
            left_out: 0,
            cloths: BTreeMap::new(),
            free: BTreeMap::new(),
            next,
            told: None,
            haze: None,
            fogged: None,
            one: 0,
            near: ONE,
            polygons: 0,
        }
    }

    /// Room for so many bytes. No texture may cross a border of 2 MB.
    fn room(&mut self, bytes: u32) -> Option<u32> {
        if let Some(at) = self.free.get_mut(&bytes).and_then(Vec::pop) {
            return Some(at);
        }
        let mut at = self.next;
        if at >> 21 != (at + bytes - 1) >> 21 {
            at = (at >> 21) + 1 << 21;
        }
        if at + bytes > self.card.texture_room().1 {
            return None;
        }
        self.next = (at + bytes).next_multiple_of(8);
        Some(at)
    }

    fn forget(&mut self, id: u32) {
        if let Some(t) = self.cloths.remove(&id).and_then(|c| c.at) {
            let bytes = self.card.texture_bytes(t.large, t.small, t.format);
            self.free.entry(bytes).or_default().push(t.address);
        }
        self.told = None;
    }

    /// The largest halvings are left out until the rest fits.
    fn keep(&mut self, id: u32, format: Format, holes: bool, levels: &[&[u16]]) {
        let edge = |l: &&[u16]| (l.len() as u32).isqrt() as u16;
        let small = levels.last().map_or(1, edge);
        let mut at = None;
        for (i, level) in levels.iter().enumerate() {
            let large = edge(level);
            let bytes = self.card.texture_bytes(large, small, format);
            if let Some(address) = self.room(bytes) {
                let t = glide::Texture { address, large, small, format, smooth: false };
                for l in &levels[i..] {
                    self.card.download(&t, edge(l), l);
                }
                at = Some(t);
                break;
            }
            self.left_out += 1;
        }
        self.cloths.insert(id, Cloth { at, holes });
        self.told = None;
    }

    fn tell(&mut self, new: Told) {
        let old = self.told;
        let differs = |get: fn(&Told) -> u32| old.as_ref().map(get) != Some(get(&new));
        // Choosing a texture brings its colours back.
        if differs(|t| t.texture) || differs(|t| t.veil as u32) {
            let texture = self.cloths.get(&new.texture).and_then(|c| c.at);
            self.card.texture(texture.as_ref());
            if new.veil {
                self.card.veil();
            }
        }
        if differs(|t| t.holes as u32) {
            self.card.holes(new.holes);
        }
        if differs(|t| t.mixed as u32) {
            self.card.blend(new.mixed);
        }
        if differs(|t| t.depth as u32 * 2 + t.hides as u32) {
            self.card.depth(new.depth);
            if new.depth && !new.hides {
                self.card.hides(false);
            }
        }
        if differs(|t| t.fog as u32) {
            match &self.haze {
                Some(h) if new.fog => {
                    let (from, to) = ends(h);
                    self.card.fog(Some((h.colour, &fog_table(from, to))));
                }
                _ => self.card.fog(None),
            }
        }
        self.told = Some(new);
    }

    /// Paints black squares into white fog, a quarter, a half and three quarters deep, and looks what comes out: not every card reads
    /// its table as the book says.
    fn try_fog(&mut self) -> FogBy {
        let (from, to) = (20 * W, 80 * W);
        self.card.clear([0; 3]);
        self.card.texture(None);
        self.card.blend(false);
        self.card.holes(false);
        self.card.depth(false);
        self.card.fog(Some(([255; 3], &fog_table(from, to))));
        let single = |v: u32| float(v as i32, 0).to_bits();
        for i in 0..3 {
            let oow = float_long((1i64 << 40) / (from + (to - from) * (i + 1) / 4) as i64, 40).to_bits();
            let corner = |x, y| Vertex { x: single(x), y: single(y), oow, a: single(255), units: [[0, 0, oow]; 2], ..Default::default() };
            let x = i * 16;
            self.card.polygon(&[corner(x, 0), corner(x + 16, 0), corner(x + 16, 16), corner(x, 16)]);
        }
        let picture = self.card.read();
        self.told = None;
        let wide = self.card.size().0 as usize;
        let right = (0..3usize).all(|i| {
            // Green has six bits.
            let green = (picture[8 * wide + i * 16 + 8] >> 5 & 63) as i32;
            (green - (i as i32 + 1) * 16).abs() <= 5
        });
        if right { FogBy::Table } else { FogBy::Corner }
    }

    /// From 0 to 255, at so many metres.
    fn dense(h: &Haze, away: Fx) -> i32 {
        let long = (h.end - h.start).max(1) as i64;
        ((away as i64 - h.start as i64) * 255 / long).clamp(0, 255) as i32
    }
}

/// Of the fog, as w.
fn ends(h: &Haze) -> (u32, u32) {
    let w = |v: Fx| (v as u32 >> 12).clamp(1, 60_000);
    (w(h.start), w(h.end).max(w(h.start) + 1))
}

impl<C: Card> Fill for Glide<C> {
    fn size(&self) -> (i32, i32) {
        let (w, h) = self.card.size();
        (w as i32, h as i32)
    }

    fn texture(&mut self, id: u16, texture: Option<&Texture>) {
        self.forget(id as u32);
        let Some(t) = texture else { return };
        if t.holes {
            // 5-6-5 with 0 for a hole becomes 1-5-5-5.
            let new: Vec<Vec<u16>> =
                t.levels.iter().map(|l| l.iter().map(|&c| if c == 0 { 0 } else { 0x8000 | c >> 1 & 0x7FE0 | c & 31 }).collect()).collect();
            self.keep(id as u32, Format::Argb1555, true, &new.iter().map(Vec::as_slice).collect::<Vec<_>>());
        } else {
            self.keep(id as u32, Format::Rgb565, false, &t.levels.iter().map(Vec::as_slice).collect::<Vec<_>>());
        }
    }

    fn begin(&mut self, near: Fx, sky: &mut dyn FnMut(i32) -> [u8; 3], haze: Option<&Haze>) {
        if haze.is_some() && self.fog_by.is_none() {
            self.fog_by = Some(self.try_fog());
        }
        self.polygons = 0;
        self.near = near;
        // w = 16 * near metres, and 1/w has 32 bits after the point.
        self.one = (1i64 << 48) / (near as i64 * W as i64);
        self.haze = haze.copied();
        if self.fogged != self.haze {
            self.fogged = self.haze;
            self.told = None;
        }
        let (width, height) = self.size();
        let below = sky(height - 1);
        self.card.clear(below);
        // Clearing leaves the depth on.
        self.told = None;
        self.tell(Told::default());
        // Bands that change evenly from one edge to the next, as long as there is anything to see in them.
        let bands = 8;
        let single = |v: i32| float(v, 0).to_bits();
        for i in 0..bands {
            let (y0, y1) = (height * i / bands, height * (i + 1) / bands);
            let (upper, lower) = (sky(y0), sky((y1).min(height - 1)));
            if upper == below && lower == below {
                continue;
            }
            let corner = |x: i32, y: i32, c: [u8; 3]| Vertex {
                x: single(x),
                y: single(y),
                r: light(c[0] as u32),
                g: light(c[1] as u32),
                b: light(c[2] as u32),
                a: light(255),
                oow: single(1),
                units: [[0, 0, single(1)]; 2],
                ..Default::default()
            };
            self.card.polygon(&[corner(0, y0, upper), corner(width, y0, upper), corner(width, y1, lower), corner(0, y1, lower)]);
        }
    }

    fn polygon(&mut self, corners: &[Point], style: &Style) {
        let Some(h) = self.haze.filter(|_| style.fog && self.fog_by == Some(FogBy::Corner)) else { return self.one(corners, style) };
        // Even growth from corner to corner is wrong on something long: it is cut where the fog is so many quarters dense.
        let end = |f: fn(i32, i32) -> i32| Self::dense(&h, self.away(corners.iter().map(|p| p.near).reduce(f).unwrap_or(1)));
        if end(i32::min) - end(i32::max) < 32 {
            return self.one(corners, style);
        }
        let mut rest = [Point::default(); 20];
        rest[..corners.len()].copy_from_slice(corners);
        let mut count = corners.len();
        for quarters in [0, 1, 2, 4] {
            let away = h.start as i64 + (h.end as i64 - h.start as i64) * quarters / 4;
            let at = (((self.near as i64) << 30) / away.max(self.near as i64)) as i32;
            let (mut closer, mut closers) = ([Point::default(); 20], 0);
            let (mut farther, mut farthers) = ([Point::default(); 20], 0);
            for i in 0..count {
                let (a, b) = (rest[i], rest[(i + 1) % count]);
                if a.near >= at {
                    closer[closers] = a;
                    closers += 1;
                }
                if a.near <= at {
                    farther[farthers] = a;
                    farthers += 1;
                }
                if a.near > at && b.near < at || a.near < at && b.near > at {
                    let p = if a.near > at { between(&a, &b, at) } else { between(&b, &a, at) };
                    (closer[closers], farther[farthers]) = (p, p);
                    (closers, farthers) = (closers + 1, farthers + 1);
                }
            }
            if farthers < 3 {
                break;
            }
            if closers >= 3 {
                self.one(&closer[..closers], style);
            }
            (rest, count) = (farther, farthers);
        }
        self.one(&rest[..count], style);
    }

    fn flat(&mut self, id: u16, x: i32, y: i32, pixels: Option<&[u16]>) {
        let id = tile(id);
        if let Some(pixels) = pixels {
            // The card wants opacity highest.
            let texels: Vec<u16> = pixels.iter().map(|p| p.rotate_right(4)).collect();
            match self.cloths.get(&id).and_then(|c| c.at) {
                Some(t) => self.card.download(&t, 64, &texels),
                None => self.keep(id, Format::Argb4444, false, &[&texels]),
            }
        }
        if self.cloths.get(&id).is_none_or(|c| c.at.is_none()) {
            return;
        }
        self.tell(Told { texture: id, holes: false, mixed: true, ..Default::default() });
        let (width, height) = self.size();
        let (w, h) = ((width - x).min(64), (height - y).min(64));
        if w <= 0 || h <= 0 {
            return;
        }
        let (single, white) = (|v: i32| float(v, 0).to_bits(), light(255));
        let corner = |dx: i32, dy: i32| Vertex {
            x: single(x + dx),
            y: single(y + dy),
            r: white,
            g: white,
            b: white,
            a: white,
            oow: single(1),
            units: [[single(dx * 4), single(dy * 4), single(1)]; 2],
            ..Default::default()
        };
        self.card.polygon(&[corner(0, 0), corner(w, 0), corner(w, h), corner(0, h)]);
    }

    fn end(&mut self) {
        self.card.swap(false);
        self.told = None;
    }
    fn read(&mut self) -> Option<Vec<u16>> {
        Some(self.card.read())
    }
    fn told(&self) -> Vec<(&'static str, u32)> {
        vec![("card_polygons", self.polygons), ("card_fog_by_corner", (self.fog_by == Some(FogBy::Corner)) as u32), ("card_textures_halved", self.left_out)]
    }
}

/// On the edge from `a` to `b`, where the depth is `near`. On the screen that grows evenly, and the texture does so times it.
fn between(a: &Point, b: &Point, near: i32) -> Point {
    let (part, whole) = ((a.near - near) as i64, (a.near - b.near) as i64);
    let mix = |a: i32, b: i32| a + ((b - a) as i64 * part / whole) as i32;
    // How far along in the world.
    let along = ((part as i128 * b.near as i128) << 24) / (whole as i128 * near.max(1) as i128);
    let uv = |i: usize| a.uv[i] + ((b.uv[i] as i64 - a.uv[i] as i64) * along as i64 >> 24) as i32;
    Point { x: mix(a.x, b.x), y: mix(a.y, b.y), near, uv: [uv(0), uv(1)] }
}

impl<C: Card> Glide<C> {
    /// In metres.
    fn away(&self, near: i32) -> Fx {
        (((self.near as i64) << 30) / near.max(1) as i64).min(i32::MAX as i64) as i32
    }

    fn one(&mut self, corners: &[Point], style: &Style) {
        let (texture, holes) = match self.cloths.get(&(style.texture as u32)) {
            Some(c) if style.texture > 0 && c.at.is_some() => (style.texture as u32, c.holes),
            _ => (0, false),
        };
        let mixed = style.cover < 255;
        let by_corner = self.haze.filter(|_| style.fog && self.fog_by == Some(FogBy::Corner));
        let mut dense = [0; 20];
        if let Some(h) = &by_corner {
            for (d, p) in dense.iter_mut().zip(corners) {
                *d = Self::dense(h, self.away(p.near));
            }
        }
        let dense = &dense[..corners.len()];
        // Nothing is seen of a texture where the fog is full.
        let texture = if !holes && !mixed && dense.iter().all(|&d| d == 255) { 0 } else { texture };
        let first = Told { texture, holes, mixed, depth: true, hides: !mixed, fog: style.fog && by_corner.is_none() && self.haze.is_some(), veil: false };
        self.tell(first);
        let own = style.colour.map(|c| (c as i32 * style.light as i32 + 127) / 255);
        let fog = by_corner.map_or([0; 3], |h| h.colour.map(|c| c as i32));
        // Whole repeats make no difference, and small numbers are more exact.
        let whole = corners[0].uv.map(|v| v & !0xFFFF);
        let mut all = [Vertex::default(); 20];
        for ((v, p), &dense) in all.iter_mut().zip(corners).zip(dense) {
            let oow = p.near as i64 * self.one >> 30;
            let over = |uv: i32, whole: i32| float_long((uv - whole) as i64 * oow, 40).to_bits();
            let unit = [over(p.uv[0], whole[0]), over(p.uv[1], whole[1]), float_long(oow, 32).to_bits()];
            // See-through textures fade away in fog.
            let a = if mixed && texture > 0 { style.cover as i32 * (255 - dense) / 255 } else { style.cover as i32 };
            let in_fog = |i: usize| light((own[i] + if texture > 0 { 0 } else { (fog[i] - own[i]) * dense / 255 }) as u32);
            *v = Vertex {
                x: float(p.x, 4).to_bits(),
                y: float(p.y, 4).to_bits(),
                z: 0,
                r: in_fog(0),
                g: in_fog(1),
                b: in_fog(2),
                ooz: float_long(p.near as i64 * 65535, 30).to_bits(),
                a: light(a as u32),
                oow: unit[2],
                units: [unit; 2],
            };
        }
        self.polygons += 1;
        self.card.polygon(&all[..corners.len()]);
        if texture == 0 || mixed || dense.iter().all(|&d| d == 0) {
            return;
        }
        // The veil, at the same depth. The texture only matters for its holes.
        self.tell(Told { texture: if holes { texture } else { 0 }, mixed: true, depth: true, veil: holes, ..Default::default() });
        for (v, &dense) in all.iter_mut().zip(dense) {
            [v.r, v.g, v.b] = fog.map(|c| light(c as u32));
            v.a = light(dense as u32);
        }
        self.polygons += 1;
        self.card.polygon(&all[..corners.len()]);
    }
}
