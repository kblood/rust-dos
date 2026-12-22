//! The half both back ends share: where the camera is, what can be seen, and in which order.

use crate::{
    city::{City, NO_OBJECT, Node},
    fixed::*,
    models::MODELS,
};
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct V3 {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

/// The camera. Yaw is the game's `atan2(x, z)`; a positive pitch looks down. There is no roll, which keeps ground and
/// roofs at one distance along a row of pixels.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Eye {
    pub at: V3,
    pub yaw: u16,
    pub pitch: u16,
    pub night: bool,
}

/// How much is drawn. A `View` begins with `FULL`; put in another before `Front::look`.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Detail {
    /// Nothing at all beyond this.
    pub far: Fx,
    /// Eighths of the distance to which trees, posts, markings, cars and people are usually drawn.
    pub small: i32,
    /// One of the eight steps of haze is 2^this metres deep.
    pub haze: i32,
}
impl Detail {
    pub const FULL: Detail = Detail { far: FAR, small: 8, haze: 6 };
    /// For slow machines: half as far, in haze twice as thick.
    pub const LOW: Detail = Detail { far: metres(320), small: 4, haze: 5 };

    pub(crate) fn reach(&self, usual: Fx) -> Fx {
        ((usual >> 3) * self.small).min(self.far)
    }
}

pub struct View {
    pub eye: Eye,
    pub detail: Detail,
    pub width: i32,
    pub height: i32,
    /// Pixels to a unit of slope.
    pub focal: i32,
    /// The slope of one pixel.
    pub pixel: Dir,
    pub right: V3,
    pub up: V3,
    pub ahead: V3,
    /// Normals of the left, right, bottom and top planes, pointing inwards.
    planes: [V3; 4],
}

/// Nothing is farther than this.
pub const FAR: Fx = metres(640);

impl View {
    /// About 70 degrees across, whatever the size.
    pub fn new(eye: Eye, width: i32, height: i32, sines: &Sines, r: &Reciprocals) -> View {
        let focal = width * 5 / 7;
        let (sy, cy, sp, cp) = (sines.sin(eye.yaw), sines.cos(eye.yaw), sines.sin(eye.pitch), sines.cos(eye.pitch));
        let right = V3 { x: -cy, y: 0, z: sy };
        let ahead = V3 { x: mul_dir(sy, cp), y: -sp, z: mul_dir(cy, cp) };
        let up = V3 { x: mul_dir(sy, sp), y: cp, z: mul_dir(cy, sp) };
        let slope = |half: i32| r.div(half, focal, 24);
        let (sx, sv) = (slope(width / 2), slope(height / 2));
        let plane = |axis: V3, sign: i32, slope: i32| V3 {
            x: mul_dir(ahead.x, slope) + sign * axis.x,
            y: mul_dir(ahead.y, slope) + sign * axis.y,
            z: mul_dir(ahead.z, slope) + sign * axis.z,
        };
        let planes = [plane(right, 1, sx), plane(right, -1, sx), plane(up, 1, sv), plane(up, -1, sv)];
        View { eye, detail: Detail::FULL, width, height, focal, pixel: UNIT / focal, right, up, ahead, planes }
    }

    /// Whether an upright box from the ground to `y1` may be on screen. Twelve multiplies at most.
    pub fn sees(&self, x0: Fx, z0: Fx, x1: Fx, z1: Fx, y1: Fx) -> bool {
        self.holds(V3 { x: x0, y: 0, z: z0 }, V3 { x: x1, y: y1, z: z1 })
    }

    fn holds(&self, lo: V3, hi: V3) -> bool {
        let e = self.eye.at;
        let [lo, hi] = [lo, hi].map(|p| V3 { x: p.x - e.x, y: p.y - e.y, z: p.z - e.z });
        self.planes.iter().all(|p| {
            let far = |n: i32, lo: i32, hi: i32| mul_dir(if n >= 0 { hi } else { lo }, n);
            far(p.x, lo.x, hi.x) + far(p.y, lo.y, hi.y) + far(p.z, lo.z, hi.z) >= 0
        })
    }

    /// How far a rectangle is along the nearer axis; cheap, and never more than the true distance.
    pub fn reach(&self, x0: Fx, z0: Fx, x1: Fx, z1: Fx) -> Fx {
        let e = self.eye.at;
        (x0 - e.x).max(e.x - x1).max((z0 - e.z).max(e.z - z1)).max(0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Object(u16),
    Mover(u16),
}

/// Work done on the way to one picture.
#[derive(Clone, Copy, Debug, Default)]
pub struct Work {
    pub nodes: u32,
    pub objects: u32,
    pub hidden: u32,
    pub movers: u32,
    pub faces: u32,
    pub clipped: u32,
    pub triangles: u32,
    pub rows: u32,
    pub runs: u32,
    pub pieces: u32,
    pub textured: u32,
    pub flat: u32,
    pub sky: u32,
    pub multiplies: u32,
    pub reciprocals: u32,
    pub read: u32,
    pub written: u32,
}

/// Finds what is seen. It keeps its lists, so a frame allocates nothing once they have grown.
#[derive(Default)]
pub struct Front {
    pub items: Vec<Item>,
    pub groups: Vec<u16>,
    first: Vec<u16>,
    next: Vec<u16>,
    here: Vec<u16>,
    behind: Vec<u16>,
    /// Leaves with movers in them, to be emptied for the next picture.
    used: Vec<u16>,
}

const END: u16 = u16::MAX;

impl Front {
    /// Fills `items`, nearest first in the sense that nothing covers what comes before it, and `groups`, top layer first.
    pub fn look(&mut self, city: &City, view: &View, work: &mut Work) {
        self.items.clear();
        self.groups.clear();
        // Movers wait in the leaf they stand in.
        if self.first.len() != city.leaves.len() {
            self.first.clear();
            self.first.resize(city.leaves.len(), END);
        }
        for leaf in self.used.drain(..) {
            self.first[leaf as usize] = END;
        }
        let mut lift = 0;
        self.next.clear();
        self.next.resize(city.movers.len(), END);
        for (i, m) in city.movers.iter().enumerate() {
            let model = &MODELS[m.kind as usize];
            let r = model.radius << 8;
            let top = m.y + (model.height << 8);
            if view.reach(m.x, m.z, m.x, m.z) > view.detail.reach(metres(model.far))
                || !view.holds(V3 { x: m.x - r, y: m.y, z: m.z - r }, V3 { x: m.x + r, y: top, z: m.z + r })
            {
                continue;
            }
            // What flies must not vanish with the low houses under it.
            lift = lift.max(top);
            let leaf = city.leaf(m.x, m.z);
            self.next[i] = self.first[leaf];
            self.first[leaf] = i as u16;
            self.used.push(leaf as u16);
            work.movers += 1;
            work.nodes += 9;
        }
        let e = view.eye.at;
        let mut stack = [0i16; 64];
        let mut depth = 1;
        while depth > 0 {
            depth -= 1;
            let at = stack[depth];
            if at < 0 {
                self.leaf(city, view, !at as usize, work);
                continue;
            }
            let n: &Node = &city.nodes[at as usize];
            work.nodes += 1;
            work.multiplies += 9;
            if view.reach(n.x0, n.z0, n.x1, n.z1) > view.detail.far || !view.sees(n.x0, n.z0, n.x1, n.z1, n.y1.max(lift)) {
                continue;
            }
            let near_lo = (if n.along_z { e.z } else { e.x }) < n.split;
            let (near, far) = if near_lo { (n.lo, n.hi) } else { (n.hi, n.lo) };
            if depth + 2 > stack.len() {
                continue; // the converter keeps trees far shallower than this
            }
            stack[depth] = far;
            stack[depth + 1] = near;
            depth += 2;
        }
        for (i, g) in city.groups.iter().enumerate() {
            if view.reach(g.x0, g.z0, g.x1, g.z1) < view.detail.reach(g.far) && view.sees(g.x0, g.z0, g.x1, g.z1, 0) {
                self.groups.push(i as u16);
            }
        }
    }

    fn leaf(&mut self, city: &City, view: &View, leaf: usize, work: &mut Work) {
        let e = view.eye.at;
        let object = city.leaves[leaf];
        let mut top = 0;
        let shown = object != NO_OBJECT && {
            let o = &city.objects[object as usize];
            work.multiplies += 9;
            top = city.solids[o.first as usize + o.count as usize - 1].y1;
            view.reach(o.x0, o.z0, o.x1, o.z1) < view.detail.reach(o.far) && view.sees(o.x0, o.z0, o.x1, o.z1, top)
        };
        if self.first[leaf] == END {
            if shown {
                work.objects += 1;
                self.items.push(Item::Object(object));
            }
            return;
        }
        // The movers here, nearest first, with the object where it belongs among them.
        self.here.clear();
        let mut at = self.first[leaf];
        while at != END {
            self.here.push(at);
            at = self.next[at as usize];
        }
        let away = |i: u16| {
            let m = &city.movers[i as usize];
            mul_dir(m.x - e.x, view.ahead.x) + mul_dir(m.z - e.z, view.ahead.z)
        };
        self.here.sort_unstable_by_key(|&i| (away(i), i));
        self.behind.clear();
        for &i in &self.here {
            let covered = shown && {
                let (o, m) = (&city.objects[object as usize], &city.movers[i as usize]);
                // On or above it: hidden by it only from below. Else behind it if the camera is not on the mover's side
                // of the face that parts them best.
                let sides = [(o.x0 - m.x, o.x0 - e.x), (m.x - o.x1, e.x - o.x1), (o.z0 - m.z, o.z0 - e.z), (m.z - o.z1, e.z - o.z1)];
                match m.y >= top - ONE / 2 {
                    true => e.y < top,
                    false => sides.iter().max_by_key(|s| s.0).is_some_and(|s| s.1 < 0),
                }
            };
            if covered {
                self.behind.push(i);
            } else {
                self.items.push(Item::Mover(i));
            }
        }
        if shown {
            work.objects += 1;
            self.items.push(Item::Object(object));
        }
        self.items.extend(self.behind.iter().map(|&i| Item::Mover(i)));
    }
}
