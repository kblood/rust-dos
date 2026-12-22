//! The MiniGL back end. The city goes to the library once, as arrays of vertices in metres; a frame then names the runs
//! of quads to draw. The library turns the corners itself, because on both machines it runs as native ARM code while
//! ours is translated 68k code: a corner turned there costs a tenth of one turned here.
//!
//! Every quad runs counter-clockwise seen from outside, so the library can drop those that face away.
//!
//! [`Gl`] is what `c/oc_gl.h` says in C. Floats cross as their bits, so Rust needs no floating point.

use crate::{
    city::*,
    fixed::*,
    front::*,
    models::{MODELS, OWN},
};
use alloc::{vec, vec::Vec};

pub trait Gl {
    /// One size of a texture in RGB565; level 0 is the largest.
    fn texture(&mut self, id: u16, level: u8, size: u16, pixels: &[u16]);
    /// The one array everything is drawn from. It stays where it is.
    fn vertices(&mut self, all: &[Vertex]);
    fn begin(&mut self, projection: &Matrix, view: &Matrix, haze: [u8; 3]);
    /// The ground is painted bottom to top without depth, everything else with it.
    fn depth(&mut self, on: bool);
    fn skin(&mut self, id: u16);
    /// Places what follows, until `None`.
    fn model(&mut self, matrix: Option<&Matrix>);
    fn quads(&mut self, first: u32, vertices: u32);
    fn end(&mut self);
}

/// Column by column, as OpenGL wants it.
pub type Matrix = [u32; 16];

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Vertex {
    pub place: [u32; 3],
    pub uv: [u32; 2],
    pub rgba: [u8; 4],
}

#[derive(Clone, Copy)]
struct Run {
    skin: u16,
    first: u32,
    count: u32,
}
struct Chunk {
    bounds: [Fx; 4],
    top: Fx,
    far: Fx,
    runs: Vec<Run>,
}

/// The city as the library sees it.
pub struct Scene {
    ground: Vec<Chunk>,
    solid: Vec<Chunk>,
    /// First vertex and count of each model in each colour.
    movers: Vec<(u32, u32)>,
    materials: usize,
    haze: [u8; 3],
    near: Vec<(Fx, u16)>,
    pub skins: u32,
    pub texture_bytes: u32,
    pub vertices: u32,
}

const WHITE: u16 = 0;
/// Edge of a chunk of city in metres.
const CHUNK: i32 = 72;
/// How bright each of the four lights is by day, in 256ths; the converter uses the same.
pub const LIGHTS: [i32; 4] = [256, 214, 176, 146];

fn rgb565(c: &[u8]) -> u16 {
    ((c[0] as u16) >> 3) << 11 | ((c[1] as u16) >> 2) << 5 | (c[2] as u16) >> 3
}

struct Builder<'a> {
    city: &'a City,
    look: &'a Look,
    night: bool,
    all: Vec<Vertex>,
    skins: Vec<(u8, u8)>,
}

impl Builder<'_> {
    fn skin(&mut self, gl: &mut impl Gl, texture: u8, material: u8) -> u16 {
        if texture == NONE {
            return WHITE;
        }
        if let Some(i) = self.skins.iter().position(|&s| s == (texture, material)) {
            return i as u16 + 1;
        }
        self.skins.push((texture, material));
        let id = self.skins.len() as u16;
        let shades = &self.look.shades[material as usize * 2048 + if self.night { 1024 } else { 0 }..][..64];
        let texels = &self.city.textures[texture as usize].texels;
        for (level, &at) in MIP_AT.iter().enumerate() {
            let size = 128usize >> level;
            let pixels: Vec<u16> = texels[at..][..size * size]
                .iter()
                .map(|&t| rgb565(&self.look.palette[shades[(t & 63) as usize] as usize * 3..][..3]))
                .collect();
            gl.texture(id, level as u8, size as u16, &pixels);
        }
        id
    }

    fn colour(&self, material: Option<u8>, light: u8) -> [u8; 4] {
        let rgb = material.map_or([255; 3], |m| self.look.rgb[m as usize]);
        // The night's colours are already dark; a skin at night has its light baked in.
        let light = match (self.night, material) {
            (true, None) => 256,
            _ => LIGHTS[light as usize],
        };
        let c = rgb.map(|c| ((c as i32 * light) >> 8).min(255) as u8);
        [c[0], c[1], c[2], 255]
    }

    fn push(&mut self, p: V3, uv: (i32, i32), rgba: [u8; 4]) {
        let f = |v| float_bits(v, 16);
        self.all.push(Vertex { place: [f(p.x), f(p.y), f(p.z)], uv: [f(uv.0), f(uv.1)], rgba });
    }
}

impl Scene {
    /// Hands everything to the library. Needs no floating point and about a second on the slowest machine.
    pub fn new(city: &City, night: bool, gl: &mut impl Gl) -> Scene {
        let look = &city.looks[night as usize];
        let mut b = Builder { city, look, night, all: Vec::new(), skins: Vec::new() };
        gl.texture(WHITE, 0, 8, &[0xFFFF; 64]);
        // Ground: the groups in reverse, so that upper layers come later.
        let mut ground = Vec::new();
        for g in city.groups.iter().rev() {
            let first = b.all.len() as u32;
            for g in &city.grounds[g.first as usize..][..g.count as usize] {
                let c = b.colour(Some(g.material), look.light[4]);
                for (x, z) in [(g.x0, g.z0), (g.x0, g.z1), (g.x1, g.z1), (g.x1, g.z0)] {
                    b.push(V3 { x, y: 0, z }, (0, 0), c);
                }
            }
            let runs = vec![Run { skin: WHITE, first, count: b.all.len() as u32 - first }];
            ground.push(Chunk { bounds: [g.x0, g.z0, g.x1, g.z1], top: 0, far: g.far, runs });
        }
        // Solids: by chunk, whether they are small, and skin.
        let mut parts: Vec<(i32, i32, Fx, u16, u16, bool)> = Vec::new();
        for o in &city.objects {
            for i in o.first..o.first + o.count as u16 {
                let s = &city.solids[i as usize];
                let at = |a: Fx, b: Fx| ((a + b) / 2).div_euclid(metres(CHUNK));
                let (x, z) = (at(o.x0, o.x1), at(o.z0, o.z1));
                let main = b.skin(gl, s.texture, s.wall);
                parts.push((x, z, o.far, main, i, false));
                if s.shop != NONE && s.texture != NONE && s.y1 - s.y0 > SHOP {
                    let shop = b.skin(gl, s.shop, s.wall);
                    parts.push((x, z, o.far, shop, i, true));
                }
                if s.faces & TOP != 0 && main != WHITE {
                    parts.push((x, z, o.far, WHITE, i, true));
                }
            }
        }
        parts.sort_unstable();
        let mut solid: Vec<Chunk> = Vec::new();
        let mut last = None;
        for &(x, z, far, skin, i, extra) in &parts {
            let s = city.solids[i as usize];
            let first = b.all.len() as u32;
            let split = s.shop != NONE && s.texture != NONE && s.y1 - s.y0 > SHOP;
            let foot = if split && !extra { s.y0 + SHOP } else { s.y0 };
            let head = if split && extra { s.y0 + SHOP } else { s.y1 };
            let map = if extra { s.shop } else { s.texture };
            if skin != WHITE || s.texture == NONE {
                let scale = if skin == WHITE { (0, 0) } else { (city.textures[map as usize].u_scale, city.textures[map as usize].v_scale) };
                let sides = [
                    (WEST, (s.x0, s.z0), (s.x0, s.z1)),
                    (EAST, (s.x1, s.z1), (s.x1, s.z0)),
                    (NORTH, (s.x1, s.z0), (s.x0, s.z0)),
                    (SOUTH, (s.x0, s.z1), (s.x1, s.z1)),
                ];
                for (i, (bit, p, q)) in sides.into_iter().enumerate() {
                    if s.faces & bit == 0 {
                        continue;
                    }
                    let c = b.colour((skin == WHITE).then_some(s.wall), look.light[i]);
                    let u = mul((q.0 - p.0).abs() + (q.1 - p.1).abs(), scale.0);
                    let v = mul(head - foot, scale.1);
                    for ((x, z), y, uv) in [(p, foot, (0, 0)), (q, foot, (u, 0)), (q, head, (u, v)), (p, head, (0, v))] {
                        b.push(V3 { x, y, z }, uv, c);
                    }
                }
            }
            if skin == WHITE && s.faces & TOP != 0 {
                let c = b.colour(Some(s.roof), look.light[4]);
                for (x, z) in [(s.x0, s.z0), (s.x0, s.z1), (s.x1, s.z1), (s.x1, s.z0)] {
                    b.push(V3 { x, y: s.y1, z }, (0, 0), c);
                }
            }
            let count = b.all.len() as u32 - first;
            if last != Some((x, z, far)) {
                last = Some((x, z, far));
                solid.push(Chunk { bounds: [s.x0, s.z0, s.x1, s.z1], top: 0, far, runs: Vec::new() });
            }
            if let Some(chunk) = solid.last_mut() {
                let c = &mut chunk.bounds;
                *c = [c[0].min(s.x0), c[1].min(s.z0), c[2].max(s.x1), c[3].max(s.z1)];
                chunk.top = chunk.top.max(s.y1);
                match chunk.runs.last_mut() {
                    Some(run) if run.skin == skin => run.count += count,
                    _ => chunk.runs.push(Run { skin, first, count }),
                }
            }
        }
        // Every model in every colour it is used in: `city.movers` must hold each pair once when the scene is made.
        let materials = look.rgb.len();
        let mut movers = vec![(0, 0); MODELS.len() * materials];
        for m in &city.movers {
            let slot = m.kind as usize * materials + m.material as usize;
            if movers[slot].1 == 0 {
                let first = b.all.len() as u32;
                b.model(m.kind, m.material);
                movers[slot] = (first, b.all.len() as u32 - first);
            }
        }
        gl.vertices(&b.all);
        let mut haze = [0; 3];
        haze.copy_from_slice(&look.palette[look.sky[0] as usize * 3..][..3]);
        let skins = b.skins.len() as u32;
        Scene {
            ground,
            solid,
            movers,
            materials,
            haze,
            near: Vec::new(),
            skins,
            texture_bytes: skins * TEXTURE_BYTES as u32 * 2,
            vertices: b.all.len() as u32,
        }
    }

    /// One picture. The front half has already found the movers; chunks are found the same way.
    pub fn draw(&mut self, city: &City, view: &View, front: &Front, sines: &Sines, gl: &mut impl Gl) {
        gl.begin(&projection(view), &camera(view), self.haze);
        gl.depth(false);
        gl.skin(WHITE);
        for c in &self.ground {
            if c.seen(view) {
                gl.quads(c.runs[0].first, c.runs[0].count);
            }
        }
        gl.depth(true);
        // Near chunks first: the depth test then saves texturing what they cover.
        self.near.clear();
        for (i, c) in self.solid.iter().enumerate() {
            if c.seen(view) {
                let [x0, z0, x1, z1] = c.bounds;
                self.near.push((view.reach(x0, z0, x1, z1), i as u16));
            }
        }
        self.near.sort_unstable();
        for &(_, i) in &self.near {
            for run in &self.solid[i as usize].runs {
                gl.skin(run.skin);
                gl.quads(run.first, run.count);
            }
        }
        gl.skin(WHITE);
        for item in &front.items {
            if let Item::Mover(i) = *item {
                let m = &city.movers[i as usize];
                let (first, count) = self.movers[m.kind as usize * self.materials + m.material as usize];
                let (s, c) = (float_bits(sines.sin(m.yaw), 24), float_bits(sines.cos(m.yaw), 24));
                let one = float_bits(1, 0);
                // Right is (-cos, 0, sin), ahead is (sin, 0, cos).
                gl.model(Some(&[
                    c ^ SIGN,
                    0,
                    s,
                    0,
                    0,
                    one,
                    0,
                    0,
                    s,
                    0,
                    c,
                    0,
                    float_bits(m.x, 16),
                    float_bits(m.y, 16),
                    float_bits(m.z, 16),
                    one,
                ]));
                gl.quads(first, count);
            }
        }
        gl.model(None);
        gl.end();
    }
}

const SIGN: u32 = 1 << 31;

impl Chunk {
    fn seen(&self, view: &View) -> bool {
        let [x0, z0, x1, z1] = self.bounds;
        view.reach(x0, z0, x1, z1) < view.detail.reach(self.far) && view.sees(x0, z0, x1, z1, self.top)
    }
}

impl Builder<'_> {
    fn model(&mut self, kind: u8, own: u8) {
        let model = &MODELS[kind as usize];
        let pick = |m: u8| if m == OWN { own } else { m };
        let quad = |b: &mut Self, p: [(i32, i32, i32); 4], material: u8, light: u8| {
            let c = b.colour(Some(pick(material)), light);
            for (x, y, z) in p {
                b.push(V3 { x: x << 8, y: y << 8, z: z << 8 }, (0, 0), c);
            }
        };
        const SIDES: [u8; 5] = [2, 1, 2, 1, 0];
        for h in model.hulls {
            let (b, t) = (h.bottom, h.top);
            let c = [
                (b[0], h.y0, b[1]),
                (b[2], h.y0, b[1]),
                (b[2], h.y0, b[3]),
                (b[0], h.y0, b[3]),
                (t[0], h.y1, t[1]),
                (t[2], h.y1, t[1]),
                (t[2], h.y1, t[3]),
                (t[0], h.y1, t[3]),
            ];
            for (i, q) in [[3, 0, 4, 7], [1, 2, 6, 5], [0, 1, 5, 4], [2, 3, 7, 6], [4, 5, 6, 7]].into_iter().enumerate() {
                quad(self, q.map(|k: usize| c[k]), h.materials[i], SIDES[i]);
            }
        }
        for p in model.patches {
            quad(self, p.corners(&model.hulls[0]), p.material, SIDES[p.side as usize]);
        }
    }
}

fn projection(v: &View) -> Matrix {
    let one = float_bits(1, 0);
    let mut m = [0; 16];
    // The half screen over the focal length is a small fraction; its inverse is what OpenGL wants.
    m[0] = float_bits(((v.focal as i64) << 17).div_euclid(v.width as i64) as i32, 16);
    m[5] = float_bits(((v.focal as i64) << 17).div_euclid(v.height as i64) as i32, 16);
    // Near half a metre, far 640: 16 bits of depth then part 5 cm at 50 m and 4 m at the horizon.
    let (near, far) = (32768i64, FAR as i64);
    m[10] = float_bits(-(((far + near) << 24) / (far - near)) as i32, 24);
    m[14] = float_bits(-((2 * far * near / (far - near)) as i32), 16);
    m[11] = one | SIGN;
    m
}

fn camera(v: &View) -> Matrix {
    let e = v.eye.at;
    let mut m = [0; 16];
    let back = V3 { x: -v.ahead.x, y: -v.ahead.y, z: -v.ahead.z };
    for (row, a) in [v.right, v.up, back].into_iter().enumerate() {
        m[row] = float_bits(a.x, 24);
        m[4 + row] = float_bits(a.y, 24);
        m[8 + row] = float_bits(a.z, 24);
        m[12 + row] = float_bits(-(mul_dir(e.x, a.x) + mul_dir(e.y, a.y) + mul_dir(e.z, a.z)), 16);
    }
    m[15] = float_bits(1, 0);
    m
}
