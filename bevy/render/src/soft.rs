//! The penware back end: 256 colours or 16 bits a pixel, drawn nearest first into the gaps still open in each row.
//!
//! Every pixel is written once and only what is seen is textured, so a frame costs about the same downtown as in a park.
//! Walls stand along x or z and floors lie flat, so a pixel's distance comes straight from its ray:
//! `t = plane / ray`. That needs one table reciprocal every 16 pixels and no setup at all. The inner loop is one
//! addition, two table reads and a store, without a branch or a multiply.

use crate::{
    city::*,
    fixed::*,
    front::*,
    models::{Hull, MODELS, OWN},
};
use alloc::{vec, vec::Vec};

const NEAR: Fx = ONE / 5;
/// Open gaps kept in one row. When a row needs more, its narrowest gap is given up.
const GAPS: usize = 40;
const PIECE: i32 = 16;

/// A pixel: a palette index, or 16 bits of colour.
pub trait Pixel: Copy + Default {}
impl Pixel for u8 {}
impl Pixel for u16 {}

/// How 16 bits hold a colour. `Swapped` is for cards that want the low byte first on a big-endian machine, and the
/// other way round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Rgb565,
    Rgb555,
    Rgb565Swapped,
}

/// The colours of one look in 16 bits, made once: twice the size of the look's own table.
pub struct Paint {
    shades: Vec<u16>,
    sky: [u16; 32],
}
impl Paint {
    pub fn new(look: &Look, format: Format) -> Paint {
        let colours = colours(look, format);
        Paint { shades: look.shades.iter().map(|&i| colours[i as usize]).collect(), sky: look.sky.map(|i| colours[i as usize]) }
    }
}

/// The palette in 16 bits, for whoever copies an 8-bit picture to a 16-bit screen.
pub fn colours(look: &Look, format: Format) -> [u16; 256] {
    core::array::from_fn(|i| {
        let [r, g, b] = [0, 1, 2].map(|k| look.palette[i * 3 + k] as u16);
        match format {
            Format::Rgb565 => r >> 3 << 11 | g >> 2 << 5 | b >> 3,
            Format::Rgb555 => r >> 3 << 10 | g >> 3 << 5 | b >> 3,
            Format::Rgb565Swapped => (r >> 3 << 11 | g >> 2 << 5 | b >> 3).swap_bytes(),
        }
    })
}

/// What is kept from row to row and from frame to frame.
struct Rows {
    gaps: Vec<[(i16, i16); GAPS]>,
    open: Vec<u8>,
    left: Vec<i32>,
    right: Vec<i32>,
    part: [i32; PIECE as usize + 1],
}

pub struct Soft<P = u8> {
    pub width: i32,
    pub height: i32,
    /// Row by row from the top, `width` to a row.
    pub pixels: Vec<P>,
    pub work: Work,
    /// Any counter that runs upwards. With one, `spent` tells the ticks of the last picture.
    pub clock: Option<fn() -> u32>,
    /// Turning, clipping and finding edges; then filling pixels.
    pub spent: [u32; 2],
    rows: Rows,
}

#[derive(Clone, Copy)]
struct Wall<'a, P> {
    /// The wall is at a constant x (else a constant z), `away` metres from the eye along that axis.
    across_x: bool,
    away: Fx,
    /// The eye relative to the texture's corner.
    along: Fx,
    up: Fx,
    texture: &'a Texture,
    /// Eight rows of 64, one for each step of haze.
    shades: &'a [P],
}

struct Frame<'a, P> {
    city: &'a City,
    view: &'a View,
    r: &'a Reciprocals,
    sines: &'a Sines,
    look: &'a Look,
    shades: &'a [P],
    sky: &'a [P; 32],
}
impl<'a, P> Frame<'a, P> {
    fn shades(&self, material: u8, light: u8) -> &'a [P] {
        &self.shades[material as usize * 2048 + light as usize * 512..][..512]
    }
    fn haze(&self, t: Fx) -> usize {
        (t >> (16 + self.view.detail.haze)).clamp(0, 7) as usize
    }
}

/// Draws one picture into somebody's pixels.
struct Pen<'a, P> {
    rows: &'a mut Rows,
    work: &'a mut Work,
    pixels: &'a mut [P],
    stride: usize,
    width: i32,
    height: i32,
    clock: Option<fn() -> u32>,
    filling: u32,
}

impl Soft {
    /// 256 colours, with the palette of the city's look.
    pub fn new(width: i32, height: i32) -> Soft {
        Soft::sized(width, height, vec![0; (width * height) as usize])
    }

    /// Draws what `front` found into `pixels`.
    pub fn draw(&mut self, city: &City, view: &View, front: &Front, r: &Reciprocals, sines: &Sines) {
        let look = &city.looks[view.eye.night as usize];
        let mut pixels = core::mem::take(&mut self.pixels);
        self.paint(&Frame { city, view, r, sines, look, shades: &look.shades, sky: &look.sky }, front, &mut pixels, self.width as usize);
        self.pixels = pixels;
    }

    /// The same straight into a screen whose rows are `stride` pixels apart. Every pixel is written once and none is
    /// read, so slow video memory does no harm.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_to(&mut self, out: &mut [u8], stride: usize, city: &City, view: &View, front: &Front, r: &Reciprocals, sines: &Sines) {
        let look = &city.looks[view.eye.night as usize];
        self.paint(&Frame { city, view, r, sines, look, shades: &look.shades, sky: &look.sky }, front, out, stride);
    }
}

impl Soft<u16> {
    pub fn new_16(width: i32, height: i32) -> Soft<u16> {
        Soft::sized(width, height, vec![0; (width * height) as usize])
    }

    /// `paint` belongs to the look of `view.eye.night`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_16(&mut self, paint: &Paint, city: &City, view: &View, front: &Front, r: &Reciprocals, sines: &Sines) {
        let mut pixels = core::mem::take(&mut self.pixels);
        self.draw_16_to(&mut pixels, self.width as usize, paint, city, view, front, r, sines);
        self.pixels = pixels;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_16_to(
        &mut self,
        out: &mut [u16],
        stride: usize,
        paint: &Paint,
        city: &City,
        view: &View,
        front: &Front,
        r: &Reciprocals,
        sines: &Sines,
    ) {
        let look = &city.looks[view.eye.night as usize];
        self.paint(&Frame { city, view, r, sines, look, shades: &paint.shades, sky: &paint.sky }, front, out, stride);
    }
}

impl<P: Pixel> Soft<P> {
    fn sized(width: i32, height: i32, pixels: Vec<P>) -> Soft<P> {
        let rows = height as usize;
        let mut part = [0; PIECE as usize + 1];
        for (n, p) in part.iter_mut().enumerate().skip(1) {
            *p = 65536 / n as i32;
        }
        let rows = Rows { gaps: vec![[(0, 0); GAPS]; rows], open: vec![0; rows], left: vec![0; rows], right: vec![0; rows], part };
        Soft { width, height, pixels, work: Work::default(), clock: None, spent: [0; 2], rows }
    }

    fn paint(&mut self, f: &Frame<P>, front: &Front, pixels: &mut [P], stride: usize) {
        let begin = self.clock.map_or(0, |c| c());
        for (gaps, open) in self.rows.gaps.iter_mut().zip(&mut self.rows.open) {
            gaps[0] = (0, self.width as i16);
            *open = 1;
        }
        let mut pen = Pen {
            rows: &mut self.rows,
            work: &mut self.work,
            pixels,
            stride,
            width: self.width,
            height: self.height,
            clock: self.clock,
            filling: 0,
        };
        pen.all(f, front);
        let filling = pen.filling;
        let whole = self.clock.map_or(0, |c| c()).wrapping_sub(begin);
        self.spent = [whole.wrapping_sub(filling), filling];
    }
}

impl<P: Pixel> Pen<'_, P> {
    fn all(&mut self, f: &Frame<P>, front: &Front) {
        for item in &front.items {
            match *item {
                Item::Object(i) => self.object(f, &f.city.objects[i as usize]),
                Item::Mover(i) => self.mover(f, &f.city.movers[i as usize]),
            }
        }
        for &g in &front.groups {
            let g = &f.city.groups[g as usize];
            for g in &f.city.grounds[g.first as usize..][..g.count as usize] {
                if f.view.sees(g.x0, g.z0, g.x1, g.z1, 0) {
                    self.floor(f, [g.x0, g.z0, g.x1, g.z1], 0, f.shades(g.material, f.look.light[4]));
                }
            }
        }
        self.timed(|pen| pen.rest(f));
    }

    fn timed(&mut self, fill: impl FnOnce(&mut Self)) {
        let Some(clock) = self.clock else { return fill(self) };
        let begin = clock();
        fill(self);
        self.filling = self.filling.wrapping_add(clock().wrapping_sub(begin));
    }

    fn object(&mut self, f: &Frame<P>, o: &Object) {
        let solids = &f.city.solids[o.first as usize..][..o.count as usize];
        // Pieces above the eye hide nothing of those below it, so go down from the eye, then up.
        let split = solids.iter().take_while(|s| s.y0 < f.view.eye.at.y).count();
        for s in solids[..split].iter().rev().chain(&solids[split..]) {
            self.solid(f, s);
        }
    }

    fn solid(&mut self, f: &Frame<P>, s: &Solid) {
        let (v, e) = (f.view, f.view.eye.at);
        let (dx, dz, dy) = ([s.x0 - e.x, s.x1 - e.x], [s.z0 - e.z, s.z1 - e.z], [s.y0 - e.y, s.y1 - e.y]);
        // Sixteen products make all eight corners.
        let px = dx.map(|d| V3 { x: mul_dir(d, v.right.x), y: mul_dir(d, v.up.x), z: mul_dir(d, v.ahead.x) });
        let pz = dz.map(|d| V3 { x: mul_dir(d, v.right.z), y: mul_dir(d, v.up.z), z: mul_dir(d, v.ahead.z) });
        let py = dy.map(|d| (mul_dir(d, v.up.y), mul_dir(d, v.ahead.y)));
        self.work.multiplies += 16;
        let corner =
            |x: usize, z: usize, y: usize| V3 { x: px[x].x + pz[z].x, y: px[x].y + pz[z].y + py[y].0, z: px[x].z + pz[z].z + py[y].1 };
        if self.hidden(f, |i| corner(i & 1, (i >> 1) & 1, i >> 2)) {
            self.work.hidden += 1;
            return;
        }
        if s.faces & TOP != 0 && dy[1] < 0 {
            let light = f.look.light[4];
            self.polygon(f, &[corner(0, 0, 1), corner(1, 0, 1), corner(1, 1, 1), corner(0, 1, 1)], |pen, f, y0, y1| {
                pen.level(f, y0, y1, dy[1], f.shades(s.roof, light));
            });
        }
        let sides = [(WEST, dx[0] > 0), (EAST, dx[1] < 0), (NORTH, dz[0] > 0), (SOUTH, dz[1] < 0)];
        for (i, (bit, facing)) in sides.into_iter().enumerate() {
            if s.faces & bit == 0 || !facing {
                continue;
            }
            let across_x = i < 2;
            let shades = f.shades(s.wall, f.look.light[i]);
            let ends = if across_x { [(i, 0), (i, 1)] } else { [(0, i - 2), (1, i - 2)] };
            let [a, b] = ends.map(|(x, z)| (corner(x, z, 0), corner(x, z, 1)));
            let away = if across_x { dx[i] } else { dz[i - 2] };
            let along = if across_x { -dz[0] } else { -dx[0] };
            if s.texture == NONE {
                self.polygon(f, &[a.0, b.0, b.1, a.1], |pen, f, y0, y1| {
                    let t = a.0.z.min(b.0.z).max(NEAR);
                    pen.even(f, y0, y1, shades[f.haze(t) * 64]);
                });
                continue;
            }
            let wall =
                |texture: u8, foot: Fx| Wall { across_x, away, along, up: e.y - foot, texture: &f.city.textures[texture as usize], shades };
            if s.shop == NONE || s.y1 - s.y0 <= SHOP {
                let w = wall(if s.shop == NONE { s.texture } else { s.shop }, s.y0);
                self.polygon(f, &[a.0, b.0, b.1, a.1], |pen, f, y0, y1| pen.wall(f, y0, y1, &w));
            } else {
                let foot = V3 { x: 0, y: mul_dir(SHOP, v.up.y), z: mul_dir(SHOP, v.ahead.y) };
                let lift = |p: V3| V3 { x: p.x, y: p.y + foot.y, z: p.z + foot.z };
                self.work.multiplies += 2;
                let (w, shop) = (wall(s.texture, s.y0 + SHOP), wall(s.shop, s.y0));
                self.polygon(f, &[lift(a.0), lift(b.0), b.1, a.1], |pen, f, y0, y1| pen.wall(f, y0, y1, &w));
                self.polygon(f, &[a.0, b.0, lift(b.0), lift(a.0)], |pen, f, y0, y1| pen.wall(f, y0, y1, &shop));
            }
        }
    }

    fn mover(&mut self, f: &Frame<P>, m: &Mover) {
        let (v, e, model) = (f.view, f.view.eye.at, &MODELS[m.kind as usize]);
        let yaw = (f.sines.sin(m.yaw), f.sines.cos(m.yaw));
        // The mover's own axes and place as the camera sees them.
        let world = |x: Dir, z: Dir| V3 {
            x: mul_dir(x, v.right.x) + mul_dir(z, v.right.z),
            y: mul_dir(x, v.up.x) + mul_dir(z, v.up.z),
            z: mul_dir(x, v.ahead.x) + mul_dir(z, v.ahead.z),
        };
        let (side, ahead) = (world(-yaw.1, yaw.0), world(yaw.0, yaw.1));
        let (dx, dy, dz) = (m.x - e.x, m.y - e.y, m.z - e.z);
        let at = V3 {
            x: mul_dir(dx, v.right.x) + mul_dir(dz, v.right.z),
            y: mul_dir(dx, v.up.x) + mul_dir(dy, v.up.y) + mul_dir(dz, v.up.z),
            z: mul_dir(dx, v.ahead.x) + mul_dir(dy, v.ahead.y) + mul_dir(dz, v.ahead.z),
        };
        self.work.multiplies += 24;
        let place = |x: i32, y: i32, z: i32| {
            let (x, y, z) = (x << 8, y << 8, z << 8);
            V3 {
                x: at.x + mul_dir(x, side.x) + mul_dir(z, ahead.x),
                y: at.y + mul_dir(x, side.y) + mul_dir(y, v.up.y) + mul_dir(z, ahead.y),
                z: at.z + mul_dir(x, side.z) + mul_dir(y, v.ahead.y) + mul_dir(z, ahead.z),
            }
        };
        let r = model.radius;
        self.work.multiplies += 64;
        if self.hidden(f, |i| {
            place(if i & 1 == 0 { -r } else { r }, if i & 4 == 0 { 0 } else { model.height }, if i & 2 == 0 { -r } else { r })
        }) {
            self.work.hidden += 1;
            return;
        }
        let step = f.haze(at.z);
        let colour = |material: u8, light: u8| f.shades(if material == OWN { m.material } else { material }, light)[step * 64];
        // Which of the four lights falls on a side that looks along (x, z): that of the nearest compass wall.
        let light = |x: Dir, z: Dir| {
            f.look.light[match (x.abs() > z.abs(), x > 0, z > 0) {
                (true, false, _) => 0,
                (true, true, _) => 1,
                (false, _, false) => 2,
                (false, _, true) => 3,
            }]
        };
        let lights = [light(yaw.1, -yaw.0), light(-yaw.1, yaw.0), light(-yaw.0, -yaw.1), light(yaw.0, yaw.1), f.look.light[4]];
        let first = &model.hulls[0];
        for p in model.patches {
            let quad = p.corners(first).map(|(x, y, z)| place(x, y, z));
            self.work.multiplies += 32;
            self.facet(f, &quad, colour(p.material, lights[p.side as usize]));
        }
        let split = model.hulls.iter().take_while(|h| m.y + (h.y0 << 8) < e.y).count();
        for h in model.hulls[..split].iter().rev().chain(&model.hulls[split..]) {
            let Hull { y0, y1, bottom: b, top: t, materials } = h;
            let c = [
                place(b[0], *y0, b[1]),
                place(b[2], *y0, b[1]),
                place(b[2], *y0, b[3]),
                place(b[0], *y0, b[3]),
                place(t[0], *y1, t[1]),
                place(t[2], *y1, t[1]),
                place(t[2], *y1, t[3]),
                place(t[0], *y1, t[3]),
            ];
            self.work.multiplies += 64;
            for (i, q) in [[3, 0, 4, 7], [1, 2, 6, 5], [0, 1, 5, 4], [2, 3, 7, 6], [4, 5, 6, 7]].into_iter().enumerate() {
                self.facet(f, &q.map(|k: usize| c[k]), colour(materials[i], lights[i]));
            }
        }
    }

    /// A small flat piece in one colour, if it faces the eye.
    fn facet(&mut self, f: &Frame<P>, p: &[V3; 4], colour: P) {
        // The eye is at the origin, so the sign of p0 . (p1-p0 x p2-p0) says which side it sees. 16.16 is cut to 22.10.
        let s = |a: i32, b: i32| ((a - b) >> 6) as i64;
        let (a, b) = ((s(p[1].x, p[0].x), s(p[1].y, p[0].y), s(p[1].z, p[0].z)), (s(p[2].x, p[0].x), s(p[2].y, p[0].y), s(p[2].z, p[0].z)));
        let n = (a.1 * b.2 - a.2 * b.1, a.2 * b.0 - a.0 * b.2, a.0 * b.1 - a.1 * b.0);
        self.work.multiplies += 9;
        if n.0 * (p[0].x >> 6) as i64 + n.1 * (p[0].y >> 6) as i64 + n.2 * (p[0].z >> 6) as i64 <= 0 {
            return;
        }
        self.polygon(f, p, |pen, f, y0, y1| pen.even(f, y0, y1, colour));
    }

    /// Whether no gap is left where these eight corners lie on screen.
    fn hidden(&mut self, f: &Frame<P>, corner: impl Fn(usize) -> V3) -> bool {
        let v = f.view;
        let (mut x0, mut x1, mut y0, mut y1) = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
        for i in 0..8 {
            let p = corner(i);
            if p.z < NEAR {
                return false;
            }
            // Whole pixels are enough here.
            let x = v.width / 2 + ((f.r.div(p.x, p.z, 12) as i64 * v.focal as i64) >> 12) as i32;
            let y = v.height / 2 - ((f.r.div(p.y, p.z, 12) as i64 * v.focal as i64) >> 12) as i32;
            (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
        }
        self.work.reciprocals += 8;
        self.work.multiplies += 40;
        let (x0, x1) = ((x0 - 1).max(0) as i16, (x1 + 2).min(v.width) as i16);
        for y in (y0 - 1).max(0)..(y1 + 2).min(v.height) {
            self.work.rows += 1;
            let y = y as usize;
            if self.rows.gaps[y][..self.rows.open[y] as usize].iter().any(|g| g.0 < x1 && g.1 > x0) {
                return false;
            }
        }
        true
    }

    fn floor(&mut self, f: &Frame<P>, [x0, z0, x1, z1]: [Fx; 4], y: Fx, shades: &[P]) {
        let (v, e) = (f.view, f.view.eye.at);
        let at = |x: Fx, z: Fx| {
            let (dx, dy, dz) = (x - e.x, y - e.y, z - e.z);
            V3 {
                x: mul_dir(dx, v.right.x) + mul_dir(dz, v.right.z),
                y: mul_dir(dx, v.up.x) + mul_dir(dy, v.up.y) + mul_dir(dz, v.up.z),
                z: mul_dir(dx, v.ahead.x) + mul_dir(dy, v.ahead.y) + mul_dir(dz, v.ahead.z),
            }
        };
        self.work.multiplies += 32;
        self.polygon(f, &[at(x0, z0), at(x1, z0), at(x1, z1), at(x0, z1)], |pen, f, y0, y1| pen.level(f, y0, y1, y - e.y, shades));
    }

    /// Clips a convex polygon, finds its edges in every row and hands the rows to `fill`.
    fn polygon(&mut self, f: &Frame<P>, corners: &[V3; 4], fill: impl FnOnce(&mut Self, &Frame<P>, usize, usize)) {
        self.work.faces += 1;
        let v = f.view;
        // Slopes of the screen's edges.
        let (sx, sy) = (f.r.div(v.width / 2, v.focal, 16), f.r.div(v.height / 2, v.focal, 16));
        let inside = |p: &V3, side: usize| {
            let (wide, high) = (mul(p.z, sx), mul(p.z, sy));
            match side {
                0 => p.z - NEAR,
                1 => wide + p.x,
                2 => wide - p.x,
                3 => high + p.y,
                _ => high - p.y,
            }
        };
        let code = |p: &V3| {
            let (wide, high) = (mul(p.z, sx), mul(p.z, sy));
            (p.z < NEAR) as u8
                | ((p.x < -wide) as u8) << 1
                | ((p.x > wide) as u8) << 2
                | ((p.y < -high) as u8) << 3
                | ((p.y > high) as u8) << 4
        };
        let codes = [code(&corners[0]), code(&corners[1]), code(&corners[2]), code(&corners[3])];
        self.work.multiplies += 10;
        if codes[0] & codes[1] & codes[2] & codes[3] != 0 {
            return;
        }
        let mut a = [V3 { x: 0, y: 0, z: 0 }; 10];
        a[..4].copy_from_slice(corners);
        let (mut n, mut b) = (4, a);
        let any = codes[0] | codes[1] | codes[2] | codes[3];
        if any != 0 {
            self.work.clipped += 1;
            for side in (0..5).filter(|s| any >> s & 1 != 0) {
                let mut out = 0;
                for i in 0..n {
                    let (p, q) = (a[i], a[if i + 1 == n { 0 } else { i + 1 }]);
                    let (dp, dq) = (inside(&p, side), inside(&q, side));
                    self.work.multiplies += 4;
                    if dp >= 0 {
                        b[out] = p;
                        out += 1;
                    }
                    if (dp >= 0) != (dq >= 0) {
                        let part = if dp > dq { f.r.div(dp, dp - dq, 16) } else { f.r.div(-dp, dq - dp, 16) };
                        self.work.reciprocals += 1;
                        self.work.multiplies += 5;
                        b[out] = V3 { x: p.x + mul(q.x - p.x, part), y: p.y + mul(q.y - p.y, part), z: p.z + mul(q.z - p.z, part) };
                        out += 1;
                    }
                }
                core::mem::swap(&mut a, &mut b);
                n = out;
                if n < 3 {
                    return;
                }
            }
        }
        // To the screen, in sixteenths of a pixel.
        let mut s = [(0i32, 0i32); 10];
        for (s, p) in s.iter_mut().zip(&a[..n]) {
            let z = p.z.max(NEAR / 2);
            s.0 = v.width * 8 + ((f.r.div(p.x, z, 16) as i64 * v.focal as i64) >> 12) as i32;
            s.1 = v.height * 8 - ((f.r.div(p.y, z, 16) as i64 * v.focal as i64) >> 12) as i32;
        }
        self.work.reciprocals += n as u32;
        self.work.multiplies += 4 * n as u32;
        let low = s[..n].iter().map(|p| p.1).min().unwrap_or(0);
        let high = s[..n].iter().map(|p| p.1).max().unwrap_or(0);
        let row = |y: i32| ((y + 7) >> 4).clamp(0, v.height) as usize;
        let (y0, y1) = (row(low), row(high));
        if y0 >= y1 {
            return;
        }
        self.work.triangles += n as u32 - 2;
        self.work.rows += (y1 - y0) as u32;
        self.rows.left[y0..y1].fill(v.width);
        self.rows.right[y0..y1].fill(0);
        for i in 0..n {
            let (p, q) = (s[i], s[if i + 1 == n { 0 } else { i + 1 }]);
            let (p, q) = if p.1 <= q.1 { (p, q) } else { (q, p) };
            let (from, to) = (row(p.1), row(q.1));
            if from >= to {
                continue;
            }
            let slope = f.r.div(q.0 - p.0, q.1 - p.1, 16);
            let down = from as i32 * 16 + 8 - p.1;
            let mut x = (p.0 << 12) + ((slope as i64 * down as i64) >> 4) as i32 + 0x7FFF;
            self.work.reciprocals += 1;
            self.work.multiplies += 4;
            for (l, r) in self.rows.left[from..to].iter_mut().zip(&mut self.rows.right[from..to]) {
                let at = x >> 16;
                *l = (*l).min(at);
                *r = (*r).max(at);
                x = x.wrapping_add(slope);
            }
        }
        self.timed(|pen| fill(pen, f, y0, y1));
    }

    /// The parts of row `y` between the polygon's edges that were still open; they are closed now.
    fn take(&mut self, y: usize, out: &mut [(i16, i16); GAPS]) -> usize {
        let (x0, x1) = (self.rows.left[y].max(0) as i16, self.rows.right[y].min(self.width) as i16);
        let mut open = self.rows.open[y] as usize;
        if x0 >= x1 || open == 0 {
            return 0;
        }
        let gaps = &mut self.rows.gaps[y];
        let (mut i, mut n) = (0, 0);
        while i < open {
            let (a, b) = gaps[i];
            if b <= x0 {
                i += 1;
                continue;
            }
            if a >= x1 {
                break;
            }
            out[n] = (a.max(x0), b.min(x1));
            n += 1;
            match (a < x0, b > x1) {
                (false, false) => {
                    gaps.copy_within(i + 1..open, i);
                    open -= 1;
                }
                (true, false) => {
                    gaps[i].1 = x0;
                    i += 1;
                }
                (false, true) => {
                    gaps[i].0 = x1;
                    i += 1;
                }
                (true, true) => {
                    if open < GAPS {
                        gaps.copy_within(i..open, i + 1);
                        open += 1;
                        gaps[i].1 = x0;
                        gaps[i + 1].0 = x1;
                    } else if x0 - a > b - x1 {
                        gaps[i].1 = x0;
                    } else {
                        gaps[i].0 = x1;
                    }
                    i += 2;
                }
            }
        }
        self.rows.open[y] = open as u8;
        self.work.runs += n as u32;
        n
    }

    fn even(&mut self, _: &Frame<P>, y0: usize, y1: usize, colour: P) {
        let mut runs = [(0, 0); GAPS];
        for y in y0..y1 {
            let n = self.take(y, &mut runs);
            self.flat(y, &runs[..n], colour);
        }
    }

    fn flat(&mut self, y: usize, runs: &[(i16, i16)], colour: P) {
        let row = y * self.stride;
        for &(a, b) in runs {
            self.pixels[row + a as usize..row + b as usize].fill(colour);
            self.work.flat += (b - a) as u32;
            self.work.written += (b - a) as u32;
        }
    }

    /// A level surface `below` metres from the eye (negative under it): one distance for a whole row.
    fn level(&mut self, f: &Frame<P>, y0: usize, y1: usize, below: Fx, shades: &[P]) {
        let mut runs = [(0, 0); GAPS];
        for y in y0..y1 {
            let n = self.take(y, &mut runs);
            if n > 0 {
                let t = f.r.div(below.abs(), row_slope(f.view, y).abs(), 24);
                self.work.reciprocals += 1;
                self.work.multiplies += 3;
                self.work.read += 1;
                self.flat(y, &runs[..n], shades[f.haze(t) * 64]);
            }
        }
    }

    fn wall(&mut self, f: &Frame<P>, y0: usize, y1: usize, w: &Wall<P>) {
        let v = f.view;
        let (ahead, up, right) = if w.across_x {
            ((v.ahead.x, v.ahead.z), (v.up.x, v.up.z), (v.right.x, v.right.z))
        } else {
            ((v.ahead.z, v.ahead.x), (v.up.z, v.up.x), (v.right.z, v.right.x))
        };
        // How the ray turns from one pixel to the next, 8.24.
        let step = (mul_dir(right.0, v.pixel), mul_dir(right.1, v.pixel));
        let first = -v.width / 2;
        let sign = if w.away < 0 { -1 } else { 1 };
        let away = w.away.abs();
        // Texels in a pixel are the distance times this, 16.16.
        let grain = f.r.div(w.texture.v_scale, v.focal, 7);
        self.work.multiplies += 5;
        self.work.reciprocals += 2;
        let (mut runs, none) = ([(0, 0); GAPS], [P::default(); 64]);
        for y in y0..y1 {
            let n = self.take(y, &mut runs);
            if n == 0 {
                continue;
            }
            let down = row_part(v, y);
            let to = ((ahead.0 + mul_dir(up.0, down)) + first * step.0 + step.0 / 2) * sign;
            let along = ahead.1 + mul_dir(up.1, down) + first * step.1 + step.1 / 2;
            let climb = v.ahead.y + mul_dir(v.up.y, down);
            self.work.multiplies += 6;
            let row = y * self.stride;
            // The place on the wall under pixel x, in 65536ths of the tile, and its distance.
            let hit = |x: i32| {
                let t = f.r.div(away, (to + x * step.0 * sign).max(1 << 14), 24).min(FAR);
                let u = mul(w.along + mul_dir(t, along + x * step.1), w.texture.u_scale);
                let v = mul(w.up + mul_dir(t, climb), w.texture.v_scale);
                (t, u, v)
            };
            for &(a, b) in &runs[..n] {
                let (mut x, end) = (a as i32, b as i32);
                self.work.textured += (end - x) as u32;
                let mut at = hit(x);
                self.work.reciprocals += 1;
                self.work.multiplies += 8;
                while x < end {
                    let count = (end - x).min(PIECE);
                    let next = hit(x + count - (x + count == end) as i32);
                    let steps = (count - (x + count == end) as i32).max(1);
                    let part = self.rows.part[steps as usize];
                    let (du, dv) = (mul(next.1 - at.1, part), mul(next.2 - at.2, part));
                    let shades: &[P; 64] = w.shades[f.haze(at.0) * 64..][..64].try_into().unwrap_or(&none);
                    // The larger of the two shrinkings, the sideways one at half weight so slanted walls keep some life.
                    let texels = mul(at.0, grain).max(du.abs() << 6);
                    let level = if texels < 2 * ONE { (texels >= ONE) as usize } else { (texels >> 16).ilog2() as usize + 1 }.min(5);
                    let bits = 7 - level as u32;
                    let map = &w.texture.texels[MIP_AT[level]..][..1 << (2 * bits)];
                    // Both coordinates in one word: v above, u below.
                    let mut uv = ((at.2 as u32) << 16) | (at.1 as u32 & 0xFFFF);
                    let duv = ((dv as u32) << 16).wrapping_add(du as u32);
                    let (hi, lo, mask) = (32 - bits, 16 - bits, (1usize << bits) - 1);
                    for p in &mut self.pixels[row + x as usize..][..count as usize] {
                        let texel = map[((uv >> hi) as usize) << bits | ((uv >> lo) as usize & mask)];
                        *p = shades[(texel & 63) as usize];
                        uv = uv.wrapping_add(duv);
                    }
                    self.work.pieces += 1;
                    self.work.reciprocals += 1;
                    self.work.multiplies += 11;
                    x += count;
                    at = next;
                }
                self.work.read += 2 * (b - a) as u32;
                self.work.written += (b - a) as u32;
            }
        }
    }

    /// What nothing covered: sky above, open ground below.
    fn rest(&mut self, f: &Frame<P>) {
        let below = f.view.eye.at.y;
        for y in 0..self.height as usize {
            let open = self.rows.open[y] as usize;
            if open == 0 {
                continue;
            }
            let slope = row_slope(f.view, y);
            // Every other row is half a step on, which hides the bands.
            let colour = if slope >= 0 {
                f.sky[((slope + ((y as i32 & 1) << 18)) >> 19).clamp(0, 31) as usize]
            } else {
                f.shades(f.look.base, f.look.light[4])[f.haze(f.r.div(below, -slope, 24)) * 64]
            };
            let row = y * self.stride;
            for g in &self.rows.gaps[y][..open] {
                self.pixels[row + g.0 as usize..row + g.1 as usize].fill(colour);
                self.work.sky += (g.1 - g.0) as u32;
                self.work.written += (g.1 - g.0) as u32;
            }
        }
    }
}

/// How far row `y` lies above the middle of the screen, as a slope in 8.24.
fn row_part(v: &View, y: usize) -> Dir {
    (v.height - 1 - 2 * y as i32) * (v.pixel / 2)
}

/// How steeply the rays of row `y` climb.
fn row_slope(v: &View, y: usize) -> Dir {
    v.ahead.y + mul_dir(v.up.y, row_part(v, y))
}
