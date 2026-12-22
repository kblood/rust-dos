//! Twenty pictures that must come out the same on every machine, pixel by pixel. The sums in [`CASES`] are from a PC; `CITY
//! check` draws the pictures again on DOS. The renderer uses whole numbers only, so there is no excuse for a difference.
use oc_amiga_render::{
    city::City,
    fixed::*,
    front::{Detail, Eye, Front, V3, View, Work},
    soft::{Format, Paint, Soft},
};

/// Metres, then degrees.
pub const VIEWS: [([f32; 3], f32, f32, bool); 5] = [
    ([120.0, 3.2, 251.0], 84.0, 2.0, false),
    ([300.0, 5.5, 262.0], 48.0, 8.0, false),
    ([322.0, 1.7, 252.0], 306.0, -18.0, false),
    ([60.0, 96.0, 40.0], 42.0, 22.0, false),
    ([336.0, 9.0, 246.0], 302.0, -6.0, true),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// 256 colours, all details.
    Full,
    /// 256 colours, the setting for slow machines.
    Low,
    /// 16 bits a pixel, 5-6-5.
    Deep,
}
pub struct Case {
    pub view: usize,
    pub size: (i32, i32),
    pub kind: Kind,
    pub sum: u32,
}
const fn five(size: (i32, i32), kind: Kind, sums: [u32; 5]) -> [Case; 5] {
    let mut all = [const { Case { view: 0, size: (0, 0), kind: Kind::Full, sum: 0 } }; 5];
    let mut view = 0;
    while view < 5 {
        all[view] = Case { view, size, kind, sum: sums[view] };
        view += 1;
    }
    all
}
pub const CASES: [[Case; 5]; 4] = [
    five((320, 200), Kind::Full, [0x929940e4, 0x95d0e7d5, 0xa19b30ce, 0x4b219e27, 0xc779d168]),
    five((320, 200), Kind::Low, [0x8532d19c, 0x703348de, 0x1b2d258b, 0xeebfad22, 0x0e7c376f]),
    five((320, 200), Kind::Deep, [0xe9c60f5f, 0x8facbd64, 0xa5372b90, 0xd6ae9826, 0xbe0e88be]),
    five((640, 480), Kind::Full, [0x05370ba2, 0x475b1278, 0x3e6ac717, 0x05224be5, 0xbd183204]),
];

/// CRC-32, as in ZIP and PNG.
pub fn crc(bytes: impl IntoIterator<Item = u8>) -> u32 {
    !bytes.into_iter().fold(!0, |sum, b| (0..8).fold(sum ^ b as u32, |s, _| s >> 1 ^ 0xEDB8_8320 & (s & 1).wrapping_neg()))
}

pub fn eye(view: usize) -> Eye {
    let (at, yaw, pitch, night) = VIEWS[view];
    let [x, y, z] = at.map(|v| (v * 65536.0) as i32);
    let turn = |degrees: f32| (degrees / 360.0 * 65536.0).round() as i32 as u16;
    Eye { at: V3 { x, y, z }, yaw: turn(yaw), pitch: turn(pitch), night }
}

/// Draws one picture and hands over its sum, and its pixels if they are bytes.
pub fn draw(city: &City, case: &Case) -> (u32, Option<Vec<u8>>) {
    let ((w, h), eye) = (case.size, eye(case.view));
    let (sines, r) = (Sines::default(), Reciprocals::default());
    let mut view = View::new(eye, w, h, &sines, &r);
    if case.kind == Kind::Low {
        view.detail = Detail::LOW;
    }
    let mut front = Front::default();
    front.look(city, &view, &mut Work::default());
    if case.kind == Kind::Deep {
        let mut soft = Soft::new_16(w, h);
        let paint = Paint::new(&city.looks[eye.night as usize], Format::Rgb565);
        soft.draw_16(&paint, city, &view, &front, &r, &sines);
        return (crc(soft.pixels.iter().flat_map(|p| p.to_le_bytes())), None);
    }
    let mut soft = Soft::new(w, h);
    soft.draw(city, &view, &front, &r, &sines);
    (crc(soft.pixels.iter().copied()), Some(soft.pixels))
}

#[test]
fn this_pc_draws_the_same() {
    let city = City::read(include_bytes!("../../render/data/downtown.oca")).unwrap();
    let sums: Vec<Vec<u32>> = CASES.iter().map(|five| five.iter().map(|c| draw(&city, c).0).collect()).collect();
    let want: Vec<Vec<u32>> = CASES.iter().map(|five| five.iter().map(|c| c.sum).collect()).collect();
    assert_eq!(crc(*b"123456789"), 0xCBF4_3926);
    assert_eq!(sums, want, "{sums:#010x?}");
}
