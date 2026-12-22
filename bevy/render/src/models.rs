//! What moves, as a few flat-shaded hulls that stand on each other. Lengths are 1/256 metre.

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
/// The same person with the legs apart; change between the two as they walk.
pub const STRIDE: u8 = 3;
pub const LYING: u8 = 4;
/// On two wheels, without and with somebody on it.
pub const BIKE: u8 = 5;
pub const RIDDEN: u8 = 6;
pub const TRUCK: u8 = 7;
pub const BOAT: u8 = 8;
pub const PLANE: u8 = 9;
pub const HELICOPTER: u8 = 10;
pub const KINDS: u8 = 11;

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

const WHEELS: Hull = Hull { y0: 0, y1: 160, bottom: [-14, -250, 14, 250], top: [-14, -230, 14, 230], materials: [DARK; 5] };
const FRAME: Hull = Hull { y0: 160, y1: 245, bottom: [-35, -190, 35, 150], top: [-28, -160, 28, 120], materials: [OWN; 5] };

pub static MODELS: [Model; KINDS as usize] = [
    Model {
        hulls: &[
            Hull { y0: 50, y1: 235, bottom: [-225, -560, 225, 560], top: [-218, -545, 218, 530], materials: [OWN; 5] },
            Hull {
                y0: 235,
                y1: 375,
                bottom: [-205, -400, 205, 260],
                top: [-165, -310, 165, 100],
                materials: [GLASS, GLASS, GLASS, GLASS, OWN],
            },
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
            Hull { y0: 300, y1: 560, bottom: [-245, -640, 245, 560], top: [-230, -630, 230, 330], materials: [OWN, OWN, OWN, GLASS, OWN] },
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
    Model {
        hulls: &[
            Hull { y0: 0, y1: 210, bottom: [-42, -95, 42, 100], top: [-46, -28, 46, 28], materials: [TROUSERS; 5] },
            Hull { y0: 210, y1: 375, bottom: [-50, -28, 50, 30], top: [-62, -30, 62, 30], materials: [OWN; 5] },
            Hull { y0: 375, y1: 450, bottom: [-24, -26, 24, 30], top: [-26, -26, 26, 28], materials: [SKIN, SKIN, HAIR, SKIN, HAIR] },
        ],
        patches: &[],
        height: 450,
        radius: 100,
        far: 110,
    },
    Model {
        hulls: &[
            Hull {
                y0: 0,
                y1: 40,
                bottom: [-50, -225, 50, 225],
                top: [-45, -220, 45, 220],
                materials: [TROUSERS, TROUSERS, DARK, HAIR, TROUSERS],
            },
            Hull { y0: 40, y1: 75, bottom: [-60, -20, 60, 160], top: [-50, -15, 50, 150], materials: [OWN; 5] },
        ],
        patches: &[],
        height: 75,
        radius: 230,
        far: 110,
    },
    Model { hulls: &[WHEELS, FRAME], patches: &[], height: 245, radius: 260, far: 160 },
    Model {
        hulls: &[
            WHEELS,
            FRAME,
            Hull { y0: 245, y1: 385, bottom: [-50, -70, 50, 10], top: [-60, -30, 60, 40], materials: [OWN; 5] },
            Hull { y0: 385, y1: 460, bottom: [-28, -20, 28, 45], top: [-28, -20, 28, 40], materials: [DARK; 5] },
        ],
        patches: &[],
        height: 460,
        radius: 260,
        far: 200,
    },
    Model {
        hulls: &[
            Hull { y0: 90, y1: 280, bottom: [-310, -950, 310, 950], top: [-310, -950, 310, 940], materials: [OWN; 5] },
            Hull { y0: 280, y1: 740, bottom: [-310, -950, 310, 940], top: [-305, -950, 305, 780], materials: [OWN, OWN, OWN, GLASS, OWN] },
        ],
        patches: &[
            wheel(0, -600),
            wheel(0, 620),
            wheel(1, -600),
            wheel(1, 620),
            Patch { side: 2, at: [-300, 190, -220, 250], material: RED_LAMP },
            Patch { side: 2, at: [220, 190, 300, 250], material: RED_LAMP },
            Patch { side: 3, at: [-290, 170, -200, 230], material: WHITE_LAMP },
            Patch { side: 3, at: [200, 170, 290, 230], material: WHITE_LAMP },
        ],
        height: 740,
        radius: 1000,
        far: 300,
    },
    Model {
        hulls: &[
            Hull { y0: 0, y1: 200, bottom: [-180, -760, 180, 560], top: [-290, -800, 290, 900], materials: [OWN; 5] },
            Hull {
                y0: 200,
                y1: 450,
                bottom: [-190, -420, 190, 220],
                top: [-180, -400, 180, 80],
                materials: [GLASS, GLASS, OWN, GLASS, OWN],
            },
        ],
        patches: &[],
        height: 450,
        radius: 900,
        far: 400,
    },
    Model {
        hulls: &[
            Hull { y0: 80, y1: 230, bottom: [-90, -500, 90, 800], top: [-140, -1100, 140, 900], materials: [OWN; 5] },
            Hull { y0: 230, y1: 250, bottom: [-1350, 0, 1350, 330], top: [-1350, 30, 1350, 310], materials: [OWN; 5] },
            Hull {
                y0: 250,
                y1: 400,
                bottom: [-140, -1100, 140, 420],
                top: [-110, -1050, 110, 180],
                materials: [GLASS, GLASS, OWN, GLASS, OWN],
            },
            Hull { y0: 400, y1: 620, bottom: [-15, -1150, 15, -850], top: [-10, -1150, 10, -1000], materials: [OWN; 5] },
        ],
        patches: &[],
        height: 620,
        radius: 1400,
        far: 600,
    },
    Model {
        hulls: &[
            Hull { y0: 60, y1: 260, bottom: [-170, -300, 170, 420], top: [-210, -350, 210, 480], materials: [OWN; 5] },
            Hull { y0: 260, y1: 330, bottom: [-60, -1450, 60, 400], top: [-50, -1450, 50, 380], materials: [OWN; 5] },
            Hull {
                y0: 330,
                y1: 470,
                bottom: [-200, -300, 200, 420],
                top: [-150, -250, 150, 200],
                materials: [GLASS, GLASS, OWN, GLASS, OWN],
            },
            Hull { y0: 520, y1: 530, bottom: [-1300, -35, 1300, 35], top: [-1300, -35, 1300, 35], materials: [DARK; 5] },
        ],
        patches: &[],
        height: 530,
        radius: 1450,
        far: 600,
    },
];
