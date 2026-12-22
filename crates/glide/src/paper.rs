//! A card made of Rust: slow, simple, and good enough to see whether a program uses a card as it should.
//!
//! It compares depth by w with 16 whole bits, takes the nearest texel of the nearest halving, and computes fog for every
//! pixel. Real cards differ in the last bits and at edges.
use crate::{Card, Format, Texture, Vertex, fog_w};

pub struct Paper {
    size: (u32, u32),
    room: (u32, u32),
    /// Red, green and blue from 0 to 255.
    pixels: Vec<[f32; 3]>,
    depths: Vec<f32>,
    /// Texture memory, in texels.
    memory: Vec<u16>,
    texture: Option<Texture>,
    depth: bool,
    blend: bool,
    hides: bool,
    holes: bool,
    /// Fog by the corners.
    corners: Option<[u8; 3]>,
    /// As dense as fog gets by a table: 1 is as it should be, and a test can make it wrong.
    pub fog_strength: f32,
    fog: Option<([u8; 3], [u8; 64])>,
    /// Polygons and pixels since the last `swap`, seen and hidden.
    pub polygons: u32,
    pub painted: u32,
    pub hidden: u32,
    /// The picture shown last.
    pub shown: Vec<u16>,
}

impl Paper {
    /// With `room` bytes for textures.
    pub fn new(width: u32, height: u32, room: u32) -> Paper {
        let n = (width * height) as usize;
        Paper {
            size: (width, height),
            room: (0, room),
            pixels: vec![[0.0; 3]; n],
            depths: vec![65535.0; n],
            memory: vec![0; room as usize / 2],
            texture: None,
            depth: true,
            blend: false,
            hides: true,
            holes: false,
            corners: None,
            fog_strength: 1.0,
            fog: None,
            polygons: 0,
            painted: 0,
            hidden: 0,
            shown: Vec::new(),
        }
    }

    /// Red, green, blue and opacity from 0 to 1 at s and t, with `step` texels of the largest halving to a pixel.
    fn texel(&self, texture: &Texture, s: f32, t: f32, step: f32) -> [f32; 4] {
        let halvings = (texture.large / texture.small).ilog2() as f32;
        let edge = texture.large >> step.max(1.0).log2().round().min(halvings) as u32;
        let at = |v: f32| (v * edge as f32 / 256.0).floor().rem_euclid(edge as f32) as usize;
        let c = self.memory[self.start(texture, edge) + at(t) * edge as usize + at(s)] as u32;
        let part = |shift: u32, bits: u32| (c >> shift & ((1 << bits) - 1)) as f32 / ((1 << bits) - 1) as f32;
        match texture.format {
            Format::Rgb565 => [part(11, 5), part(5, 6), part(0, 5), 1.0],
            Format::Argb4444 => [part(8, 4), part(4, 4), part(0, 4), part(12, 4)],
            Format::Argb1555 => [part(10, 5), part(5, 5), part(0, 5), part(15, 1)],
        }
    }
    /// Where the halving `edge` lies, in texels.
    fn start(&self, t: &Texture, edge: u16) -> usize {
        let before: usize = (0..8).map(|i| t.large as usize >> i).take_while(|&e| e > edge as usize).map(|e| e * e).sum();
        t.address as usize / 2 + before
    }
}

fn f(bits: u32) -> f32 {
    f32::from_bits(bits)
}

impl Card for Paper {
    fn size(&self) -> (u32, u32) {
        self.size
    }
    fn texture_room(&self) -> (u32, u32) {
        self.room
    }
    fn texture_bytes(&mut self, large: u16, small: u16, _: Format) -> u32 {
        let texels: u32 = (0..=(large / small).ilog2()).map(|i| (large as u32 >> i).pow(2)).sum();
        (texels * 2).next_multiple_of(8)
    }
    fn download(&mut self, t: &Texture, edge: u16, texels: &[u16]) {
        assert!(t.address % 8 == 0 && t.large <= 256 && (t.small..=t.large).contains(&edge));
        let end = t.address + self.texture_bytes(t.large, t.small, t.format);
        assert!(end <= self.room.1 && t.address >> 21 == (end - 1) >> 21, "a texture must lie within 2 MB");
        let start = self.start(t, edge);
        let n = edge as usize * edge as usize;
        self.memory[start..][..n].copy_from_slice(&texels[..n]);
    }
    fn texture(&mut self, texture: Option<&Texture>) {
        self.texture = texture.copied();
    }
    fn depth(&mut self, on: bool) {
        self.depth = on;
        self.hides = on;
    }
    fn blend(&mut self, on: bool) {
        self.blend = on;
    }
    fn hides(&mut self, on: bool) {
        self.hides = on;
    }
    fn holes(&mut self, on: bool) {
        self.holes = on;
    }
    fn fog_by_corner(&mut self, colour: [u8; 3]) {
        self.fog = None;
        self.corners = Some(colour);
    }
    fn fog(&mut self, fog: Option<([u8; 3], &[u8; 64])>) {
        self.fog = fog.map(|(c, t)| (c, *t));
        self.corners = None;
    }
    fn clear(&mut self, colour: [u8; 3]) {
        self.pixels.fill(colour.map(|c| c as f32));
        self.depths.fill(65535.0);
    }
    fn polygon(&mut self, corners: &[Vertex]) {
        assert!((3..=16).contains(&corners.len()));
        self.polygons += 1;
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        for c in corners {
            let (x, y, deep) = (f(c.x), f(c.y), 1.0 / f(c.oow));
            assert!((0.0..=w).contains(&x) && (0.0..=h).contains(&y), "a corner at {x}, {y}");
            assert!(x * 16.0 % 1.0 == 0.0 && y * 16.0 % 1.0 == 0.0, "a corner between sixteenths");
            assert!((1.0..=65535.0).contains(&deep) && (0.0..65536.0).contains(&f(c.ooz)), "w {deep}, ooz {}", f(c.ooz));
        }
        for i in 1..corners.len() - 1 {
            let three = [&corners[0], &corners[i], &corners[i + 1]];
            let [a, b, c] = three.map(|v| (f(v.x), f(v.y)));
            let area = (b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1);
            if area == 0.0 {
                continue;
            }
            let bound = |v: [f32; 3]| (v[0].min(v[1]).min(v[2]).floor() as u32, v[0].max(v[1]).max(v[2]).ceil() as u32);
            let ((x0, x1), (y0, y1)) = (bound([a.0, b.0, c.0]), bound([a.1, b.1, c.1]));
            for y in y0..y1 {
                for x in x0..x1 {
                    let p = (x as f32 + 0.5, y as f32 + 0.5);
                    // Shares of the three corners. A centre on an edge belongs to the side where the edge runs up or left.
                    let share = |a: (f32, f32), b: (f32, f32)| {
                        let v = ((b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)) / area;
                        let (dx, dy) = ((b.0 - a.0) * area.signum(), (b.1 - a.1) * area.signum());
                        (v, v > 0.0 || v == 0.0 && (dy < 0.0 || dy == 0.0 && dx > 0.0))
                    };
                    let shares = [share(b, c), share(c, a), share(a, b)];
                    if shares.iter().all(|s| s.1) {
                        self.pixel(x, y, three, shares.map(|s| s.0), area);
                    }
                }
            }
        }
    }
    fn read(&mut self) -> Vec<u16> {
        let bits = |c: f32, n: u32| (c.clamp(0.0, 255.0) as u16) >> (8 - n);
        self.pixels.iter().map(|c| bits(c[0], 5) << 11 | bits(c[1], 6) << 5 | bits(c[2], 5)).collect()
    }
    fn swap(&mut self, _: bool) {
        self.shown = self.read();
        (self.polygons, self.painted, self.hidden) = (0, 0, 0);
    }
}

impl Paper {
    fn pixel(&mut self, x: u32, y: u32, corners: [&Vertex; 3], shares: [f32; 3], area: f32) {
        let at = (y * self.size.0 + x) as usize;
        let mix = |get: fn(&Vertex) -> u32| (0..3).map(|i| shares[i] * f(get(corners[i]))).sum::<f32>();
        let oow = mix(|v| v.oow);
        let deep = 1.0 / oow;
        if self.depth && deep.floor() > self.depths[at] {
            self.hidden += 1;
            return;
        }
        let mut colour = [mix(|v| v.r), mix(|v| v.g), mix(|v| v.b)];
        let own = mix(|v| v.a) / 255.0;
        let mut opaque = own;
        if let Some(texture) = self.texture {
            let (s, t) = (mix(|v| v.units[0][0]) * deep, mix(|v| v.units[0][1]) * deep);
            // How s and t change from pixel to pixel: the slopes of s/w, t/w and 1/w, then the quotient rule.
            let [a, b, c] = corners.map(|v| (f(v.x), f(v.y)));
            let slope = |get: fn(&Vertex) -> u32| {
                let [p, q, r] = corners.map(|v| f(get(v)));
                let (q, r) = (q - p, r - p);
                ((q * (c.1 - a.1) - r * (b.1 - a.1)) / area, (r * (b.0 - a.0) - q * (c.0 - a.0)) / area)
            };
            let (ds, dt, dw) = (slope(|v| v.units[0][0]), slope(|v| v.units[0][1]), slope(|v| v.oow));
            let across = ((ds.0 - s * dw.0) * deep).hypot((dt.0 - t * dw.0) * deep);
            let down = ((ds.1 - s * dw.1) * deep).hypot((dt.1 - t * dw.1) * deep);
            let texel = self.texel(&texture, s, t, across.max(down) * texture.large as f32 / 256.0);
            for (c, t) in colour.iter_mut().zip(texel) {
                *c *= t;
            }
            if self.holes && texel[3] < 0.5 {
                return;
            }
            opaque = texel[3] * if self.blend { own } else { 1.0 };
        }
        if self.depth && self.hides {
            self.depths[at] = deep.floor();
        }
        self.painted += 1;
        if let Some(fog) = self.corners {
            for (c, fog) in colour.iter_mut().zip(fog) {
                *c += (fog as f32 - *c) * own;
            }
        }
        if let Some((fog, table)) = &self.fog {
            let w = (deep * 16.0) as u32;
            let i = (0..63).rev().find(|&i| fog_w(i) <= w).unwrap_or(0);
            let (from, to) = (fog_w(i) as f32, fog_w(i + 1) as f32);
            let part = ((w as f32 - from) / (to - from)).clamp(0.0, 1.0);
            let dense = (table[i] as f32 + part * (table[i + 1] as f32 - table[i] as f32)) / 255.0 * self.fog_strength;
            for (c, &fog) in colour.iter_mut().zip(fog) {
                *c += (fog as f32 - *c) * dense;
            }
        }
        let old = &mut self.pixels[at];
        for (o, c) in old.iter_mut().zip(colour) {
            *o = if self.blend { *o + (c - *o) * opaque } else { c };
        }
    }
}
