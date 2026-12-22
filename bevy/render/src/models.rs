//! Cars and people as a few flat-shaded hulls that stand on each other. Lengths are 1/256 metre.

/// Materials every district file begins with, in this order.
pub const GLASS: u8 = 0;
pub const DARK: u8 = 1;
pub const WHITE_LAMP: u8 = 2;
pub const RED_LAMP: u8 = 3;
pub const SKIN: u8 = 4;
pub const TROUSERS: u8 = 5;
pub const HAIR: u8 = 6;
/// The mover's own paint or shirt.
pub const OWN: u8 = 255;

pub const CAR: u8 = 0;
pub const VAN: u8 = 1;
pub const PERSON: u8 = 2;
pub const KINDS: u8 = 3;

/// A box whose top may be smaller than its bottom: `[x0, z0, x1, z1]`, x to the right, z ahead.
pub struct Hull {
    pub y0: i32,
    pub y1: i32,
    pub bottom: [i32; 4],
    pub top: [i32; 4],
    /// Left, right, back, front, top.
    pub materials: [u8; 5],
}

/// A flat piece on one side of the first hull, drawn before it. `side` counts as in `Hull::materials`.
pub struct Patch {
    pub side: u8,
    /// Along the side and up: `[a0, y0, a1, y1]`.
    pub at: [i32; 4],
    pub material: u8,
}

impl Patch {
    /// Its corners, counter-clockwise seen from outside, just off the hull's foot.
    pub fn corners(&self, hull: &Hull) -> [(i32, i32, i32); 4] {
        let ([a0, y0, a1, y1], b) = (self.at, hull.bottom);
        match self.side {
            0 => [(b[0] - 3, y0, a1), (b[0] - 3, y0, a0), (b[0] - 3, y1, a0), (b[0] - 3, y1, a1)],
            1 => [(b[2] + 3, y0, a0), (b[2] + 3, y0, a1), (b[2] + 3, y1, a1), (b[2] + 3, y1, a0)],
            2 => [(a0, y0, b[1] - 3), (a1, y0, b[1] - 3), (a1, y1, b[1] - 3), (a0, y1, b[1] - 3)],
            _ => [(a1, y0, b[3] + 3), (a0, y0, b[3] + 3), (a0, y1, b[3] + 3), (a1, y1, b[3] + 3)],
        }
    }
}

pub struct Model {
    pub hulls: &'static [Hull],
    pub patches: &'static [Patch],
    pub height: i32,
    pub radius: i32,
    /// Metres beyond which it is not drawn.
    pub far: i32,
}

const fn wheel(side: u8, z: i32) -> Patch {
    Patch { side, at: [z - 85, 0, z + 85, 165], material: DARK }
}

pub static MODELS: [Model; KINDS as usize] = [
    Model {
        hulls: &[
            Hull { y0: 50, y1: 235, bottom: [-225, -560, 225, 560], top: [-218, -545, 218, 530], materials: [OWN; 5] },
            Hull { y0: 235, y1: 375, bottom: [-205, -400, 205, 260], top: [-165, -310, 165, 100], materials: [GLASS, GLASS, GLASS, GLASS, OWN] },
        ],
        patches: &[
            wheel(0, -345),
            wheel(0, 345),
            wheel(1, -345),
            wheel(1, 345),
            Patch { side: 2, at: [-205, 150, -125, 200], material: RED_LAMP },
            Patch { side: 2, at: [125, 150, 205, 200], material: RED_LAMP },
            Patch { side: 3, at: [-205, 130, -125, 185], material: WHITE_LAMP },
            Patch { side: 3, at: [125, 130, 205, 185], material: WHITE_LAMP },
        ],
        height: 375,
        radius: 620,
        far: 260,
    },
    Model {
        hulls: &[
            Hull { y0: 60, y1: 300, bottom: [-245, -640, 245, 640], top: [-245, -640, 245, 560], materials: [OWN; 5] },
            Hull { y0: 300, y1: 560, bottom: [-245, -640, 245, 540], top: [-230, -630, 230, 330], materials: [OWN, OWN, OWN, GLASS, OWN] },
        ],
        patches: &[
            wheel(0, -400),
            wheel(0, 400),
            wheel(1, -400),
            wheel(1, 400),
            Patch { side: 2, at: [-235, 170, -170, 240], material: RED_LAMP },
            Patch { side: 2, at: [170, 170, 235, 240], material: RED_LAMP },
            Patch { side: 3, at: [-225, 150, -145, 210], material: WHITE_LAMP },
            Patch { side: 3, at: [145, 150, 225, 210], material: WHITE_LAMP },
        ],
        height: 560,
        radius: 700,
        far: 300,
    },
    Model {
        hulls: &[
            Hull { y0: 0, y1: 210, bottom: [-42, -30, 42, 34], top: [-46, -28, 46, 28], materials: [TROUSERS; 5] },
            Hull { y0: 210, y1: 375, bottom: [-50, -28, 50, 30], top: [-62, -30, 62, 30], materials: [OWN; 5] },
            Hull { y0: 375, y1: 450, bottom: [-24, -26, 24, 30], top: [-26, -26, 26, 28], materials: [SKIN, SKIN, HAIR, SKIN, HAIR] },
        ],
        patches: &[],
        height: 450,
        radius: 70,
        far: 110,
    },
];
