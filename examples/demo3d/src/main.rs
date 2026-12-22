//! A ring and a cube over a tiled floor, drawn in software with a depth buffer and ordinary `f32` numbers.
//!
//! `DEMO3D [WIDTHxHEIGHT] [frames N] [dump FILE.BMP]`. 320x200 is VGA mode 13h, other sizes need VESA. Arrows turn the
//! camera, Escape ends. Without a frame limit it runs until Escape. The frame rate is on the screen, and on standard
//! output at the end.
use dos::draw::{Font, bmp};
use dos::keyboard::{Key, Keyboard};
use dos::screen::Screen;
use std::time::Instant;

type V3 = [f32; 3];
fn turn([x, y, z]: V3, (s, c): (f32, f32), (t, d): (f32, f32)) -> V3 {
    let (x, z) = (x * c + z * s, z * c - x * s);
    [x, y * d - z * t, z * d + y * t]
}

struct Mesh {
    points: Vec<V3>,
    normals: Vec<V3>,
    faces: Vec<[u16; 3]>,
    /// First of 32 palette entries, dark to bright.
    ramp: u8,
}

fn ring(around: u16, across: u16) -> Mesh {
    let mut m = Mesh { points: vec![], normals: vec![], faces: vec![], ramp: 32 };
    let part = |i: u16, n: u16| (i as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
    for i in 0..around {
        let (s, c) = part(i, around);
        for j in 0..across {
            let (t, d) = part(j, across);
            m.points.push([(1.3 + 0.5 * d) * c, 0.5 * t, (1.3 + 0.5 * d) * s]);
            m.normals.push([d * c, t, d * s]);
            let at = |i: u16, j: u16| (i % around) * across + j % across;
            let [a, b, c, d] = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            m.faces.extend([[a, c, b], [a, d, c]]);
        }
    }
    m
}

fn cube(size: f32) -> Mesh {
    let mut m = Mesh { points: vec![], normals: vec![], faces: vec![], ramp: 64 };
    for axis in 0..3 {
        for side in [-1.0f32, 1.0] {
            let first = m.points.len() as u16;
            for (u, v) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let (mut p, mut n) = ([0.0; 3], [0.0; 3]);
                p[axis] = side * size;
                p[(axis + 1) % 3] = u * size;
                p[(axis + 2) % 3] = v * side * size;
                n[axis] = side;
                m.points.push(p);
                m.normals.push(n);
            }
            m.faces.extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
        }
    }
    m
}

struct Picture {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
    /// One over the distance, larger is nearer.
    depth: Vec<f32>,
    drawn: u32,
}

impl Picture {
    fn sky_and_floor(&mut self, eye: V3, yaw: (f32, f32), pitch: (f32, f32), focal: f32) {
        let (w, h) = (self.width as f32 / 2.0, self.height as f32 / 2.0);
        for y in 0..self.height {
            let row = &mut self.pixels[y * self.width..][..self.width];
            let depth = &mut self.depth[y * self.width..][..self.width];
            // The camera only turns and tilts, so a row of the floor lies at one distance.
            let up = (h - y as f32 - 0.5) / focal;
            let down = -(up * pitch.1 + pitch.0);
            if down <= 0.02 {
                row.fill(96 + (31.0 * (1.0 - (-down * 1.5).min(1.0))) as u8);
                depth.fill(0.0);
                continue;
            }
            let distance = (eye[1] + 1.4) / down;
            let forward = (pitch.1 - up * pitch.0) * distance;
            let step = distance / focal;
            let (dx, dz) = (step * yaw.1, -step * yaw.0);
            let x = eye[0] + forward * yaw.0 - w * dx;
            let z = eye[2] + forward * yaw.1 - w * dz;
            // 16.16 along the row: the only place where an integer is worth it even on a Pentium.
            let fixed = |v: f32| (v * 65536.0) as i32;
            let (mut xi, mut zi, dxi, dzi) = (fixed(x), fixed(z), fixed(dx), fixed(dz));
            let shade = 128 + (15.0 / (1.0 + distance * 0.12)) as u8;
            for p in row {
                *p = shade + ((((xi ^ zi) >> 16) & 1) << 4) as u8;
                xi = xi.wrapping_add(dxi);
                zi = zi.wrapping_add(dzi);
            }
            depth.fill(1.0 / distance);
        }
    }

    /// Corners are x, y, one over the distance, brightness 0 to 31.
    fn triangle(&mut self, mut p: [[f32; 4]; 3], ramp: u8) {
        p.sort_by(|a, b| a[1].total_cmp(&b[1]));
        let [a, b, c] = p;
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
        if area.abs() < 0.01 {
            return;
        }
        let slope = |i: usize| ((b[i] - a[i]) * (c[1] - a[1]) - (c[i] - a[i]) * (b[1] - a[1])) / area;
        let (dz, dl) = (slope(2), slope(3));
        let light_step = (dl * 65536.0) as i32;
        let first = (a[1] - 0.5).ceil().max(0.0) as usize;
        let last = ((c[1] - 0.5).ceil().max(0.0) as usize).min(self.height);
        for y in first..last {
            let py = y as f32 + 0.5;
            let along = |p: [f32; 4], q: [f32; 4]| p[0] + (q[0] - p[0]) * (py - p[1]) / (q[1] - p[1]);
            let long = along(a, c);
            let short = if py < b[1] { along(a, b) } else { along(b, c) };
            let (left, right) = if long < short { (long, short) } else { (short, long) };
            let from = (left - 0.5).ceil().max(0.0) as usize;
            let to = ((right - 0.5).ceil().max(0.0) as usize).min(self.width);
            if from >= to {
                continue;
            }
            // Values at the first pixel, measured from the long edge.
            let t = (py - a[1]) / (c[1] - a[1]);
            let over = from as f32 + 0.5 - long;
            let mut z = a[2] + (c[2] - a[2]) * t + dz * over;
            let mut light = ((a[3] + (c[3] - a[3]) * t + dl * over) * 65536.0) as i32;
            let at = y * self.width;
            for (p, d) in self.pixels[at + from..at + to].iter_mut().zip(&mut self.depth[at + from..at + to]) {
                if z > *d {
                    *d = z;
                    *p = ramp + (light >> 16).clamp(0, 31) as u8;
                }
                z += dz;
                light += light_step;
            }
            self.drawn += (to - from) as u32;
        }
    }

    fn mesh(&mut self, m: &Mesh, place: V3, spin: f32, tilt: f32, eye: V3, yaw: (f32, f32), pitch: (f32, f32), focal: f32) -> u32 {
        let (own_yaw, own_pitch) = (spin.sin_cos(), tilt.sin_cos());
        let sun = [0.48f32, 0.72, -0.5];
        let corners: Vec<[f32; 4]> = m
            .points
            .iter()
            .zip(&m.normals)
            .map(|(&p, &n)| {
                let (p, n) = (turn(p, own_yaw, own_pitch), turn(n, own_yaw, own_pitch));
                let [x, y, z] = turn([p[0] + place[0] - eye[0], p[1] + place[1] - eye[1], p[2] + place[2] - eye[2]], (-yaw.0, yaw.1), pitch);
                let light = 6.0 + 25.0 * (n[0] * sun[0] + n[1] * sun[1] + n[2] * sun[2]).max(0.0);
                let near = if z > 0.2 { 1.0 / z } else { 0.0 };
                [self.width as f32 / 2.0 + x * near * focal, self.height as f32 / 2.0 - y * near * focal, near, light]
            })
            .collect();
        let mut count = 0;
        for face in &m.faces {
            let t = face.map(|i| corners[i as usize]);
            let turned = (t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[2][0] - t[0][0]) * (t[1][1] - t[0][1]);
            if t.iter().all(|c| c[2] > 0.0) && turned > 0.0 {
                self.triangle(t, m.ramp);
                count += 1;
            }
        }
        count
    }
}

fn palette() -> Vec<u8> {
    let mut rgb = vec![0u8; 768];
    let mut ramp = |first: usize, n: usize, from: V3, to: V3| {
        for i in 0..n {
            for c in 0..3 {
                rgb[(first + i) * 3 + c] = (from[c] + (to[c] - from[c]) * i as f32 / (n - 1) as f32) as u8;
            }
        }
    };
    ramp(1, 2, [255.0, 255.0, 160.0], [0.0; 3]);
    ramp(32, 32, [40.0, 14.0, 4.0], [255.0, 170.0, 60.0]);
    ramp(64, 32, [4.0, 22.0, 40.0], [120.0, 220.0, 255.0]);
    ramp(96, 32, [40.0, 70.0, 150.0], [200.0, 215.0, 235.0]);
    ramp(128, 16, [150.0, 160.0, 175.0], [60.0, 60.0, 66.0]);
    ramp(144, 16, [165.0, 175.0, 190.0], [205.0, 200.0, 185.0]);
    rgb
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let after = |word: &str| args.iter().position(|a| a.eq_ignore_ascii_case(word)).and_then(|i| args.get(i + 1));
    let limit: u32 = after("frames").map_or(Ok(u32::MAX), |n| n.parse()).map_err(|_| "frames N")?;
    let size = args.iter().find_map(|a| a.split_once(['x', 'X']).and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))));
    let (width, height) = size.unwrap_or((320, 200));
    let mut screen = if (width, height) == (320, 200) { Screen::vga() } else { Screen::vesa(width, height).map_err(|e| e.to_string())? };
    let rgb = palette();
    screen.palette(&rgb);
    let mut keys = Keyboard::new();
    let font = Font::rom();
    let focal = width as f32 * 0.9;
    let (ring, cube) = (ring(28, 14), cube(0.55));
    let mut picture = Picture { width, height, pixels: vec![0; width * height], depth: vec![0.0; width * height], drawn: 0 };

    let start = Instant::now();
    let (mut frames, mut copied, mut triangles, mut label) = (0u32, 0.0, 0u32, String::new());
    let (mut recent, mut recent_frames) = (start, 0);
    let mut look = 0.0f32;
    let mut last = start;
    while frames < limit {
        let now = Instant::now();
        // With a frame limit every run draws the same pictures, whatever the speed of the machine.
        let time = if limit < u32::MAX { frames as f32 / 30.0 } else { (now - start).as_secs_f32() };
        let step = (now - last).as_secs_f32();
        last = now;
        if let Some(keys) = &mut keys {
            while keys.poll().is_some() {}
            look += (keys.is_down(Key::RIGHT) as i32 - keys.is_down(Key::LEFT) as i32) as f32 * step * 1.5;
            if keys.is_down(Key::ESCAPE) {
                break;
            }
        }
        let angle = look + time * 0.3;
        let (yaw, pitch) = (angle.sin_cos(), (0.32f32).sin_cos());
        let eye = [-yaw.0 * 4.6, 1.5, -yaw.1 * 4.6];
        // Down is a negative tilt for the floor, and turns the other way for points.
        picture.sky_and_floor(eye, yaw, (-pitch.0, pitch.1), focal);
        triangles += picture.mesh(&ring, [0.0; 3], time, time * 0.7, eye, yaw, (-pitch.0, pitch.1), focal);
        triangles += picture.mesh(&cube, [0.0; 3], -time * 1.3, time * 0.9, eye, yaw, (-pitch.0, pitch.1), focal);
        frames += 1;
        if (now - recent).as_millis() >= 500 {
            label = format!("{:.1} fps", (frames - recent_frames) as f32 / (now - recent).as_secs_f32());
            (recent, recent_frames) = (now, frames);
        }
        font.text(&mut picture.pixels, width, 5, 5, 2, &label);
        font.text(&mut picture.pixels, width, 4, 4, 1, &label);
        let before = Instant::now();
        screen.show(&picture.pixels);
        copied += before.elapsed().as_secs_f32();
    }
    let seconds = start.elapsed().as_secs_f32();
    let (mode, shown) = (screen.mode(), screen.read());
    if let Some(file) = after("dump") {
        std::fs::write(file, bmp(width, height, &rgb, &shown)).map_err(|e| e.to_string())?;
    }
    // Back to text first, or the lines would land in the picture.
    dos_rt::exit::run_cleanups();
    println!("mode {:X}h, {width}x{height}, pitch {}, {}", mode.number, mode.pitch, mode.linear.map_or("banks or VGA memory".into(), |a| format!("linear at {a:X}h")));
    println!("{frames} frames in {seconds:.2} s: {:.1} frames a second", frames as f32 / seconds);
    println!("{} triangles and {} depth-tested pixels a frame, {:.2} ms to copy it to the screen", triangles / frames, picture.drawn / frames, copied * 1000.0 / frames as f32);
    // What the card holds must be what was drawn.
    if shown == picture.pixels { Ok(()) } else { Err("the screen does not hold the picture".into()) }
}
