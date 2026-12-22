//! Draws with a Glide 2.x card on MS-DOS.
//!
//! A program ships without any part of Glide. When it runs, [`dos::Glide::open`] looks for the driver, `GLIDE2X.OVL`,
//! which comes with the card and lies in the program's folder, in the current one or on the `PATH`, and loads it.
//! Without a driver or a card it says which of the two is missing, and the program can go on with another renderer.
//!
//! [`Card`] is the little of Glide that a game of flat and textured polygons needs. [`paper::Paper`] is a second, slow
//! implementation in plain Rust, so that what uses a card can be tested on any machine.
//!
//! Glide does not turn or clip anything: polygons arrive in pixels of the screen. `bevy/glide` does that part.
pub mod le;
pub mod paper;
pub mod trial;

#[cfg(target_os = "dos")]
mod driver;
#[cfg(target_os = "dos")]
pub mod dos;

/// A corner as Glide's `GrVertex` with room for two texture units. All fields are the bits of IEEE singles, so that
/// a program without floating point can fill them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Vertex {
    /// Pixels from the left and from the top, in whole sixteenths.
    pub x: u32,
    pub y: u32,
    /// Not used by Glide.
    pub z: u32,
    /// 0 to 255, like `a`.
    pub r: u32,
    pub g: u32,
    pub b: u32,
    /// 65535 / z, for a z buffer.
    pub ooz: u32,
    pub a: u32,
    /// 1 / w with w from 1 to 65535, for textures, fog and a w buffer.
    pub oow: u32,
    /// For each texture unit s / w, t / w and 1 / w; s and t go from 0 to 256 across the texture.
    pub units: [[u32; 3]; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// 5-6-5, no transparency.
    Rgb565,
    /// Four bits each, opacity highest.
    Argb4444,
    /// Five bits each and one, the highest, for what is there at all.
    Argb1555,
}

/// A square texture in the card's memory, with its halvings from `large` down to `small`. Edges are powers of two from
/// 1 to 256.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Texture {
    /// A multiple of 8.
    pub address: u32,
    pub large: u16,
    pub small: u16,
    pub format: Format,
    /// Mix neighbouring texels, or take the nearest.
    pub smooth: bool,
}

pub trait Card {
    /// Width and height of the picture.
    fn size(&self) -> (u32, u32);
    /// The first address for textures and the one past the last.
    fn texture_room(&self) -> (u32, u32);
    /// Bytes for a texture with all halvings from `large` to `small`.
    fn texture_bytes(&mut self, large: u16, small: u16, format: Format) -> u32;
    /// Sends one halving of `texture`, `edge` texels wide.
    fn download(&mut self, texture: &Texture, edge: u16, texels: &[u16]);
    /// What follows is painted with this texture times the corners' colours, or in the colours alone.
    fn texture(&mut self, texture: Option<&Texture>);
    /// Whether what follows hides and is hidden by distance.
    fn depth(&mut self, on: bool);
    /// Whether what follows is mixed with what is there by its opacity.
    fn blend(&mut self, on: bool);
    /// Whether what follows leaves its distance behind, where depth is on.
    fn hides(&mut self, on: bool);
    /// Whether texels of less than half opacity are left out.
    fn holes(&mut self, on: bool);
    /// Fog of this colour, as dense as the table says at the distances [`fog_w`]; or none.
    fn fog(&mut self, fog: Option<([u8; 3], &[u8; 64])>);
    /// What follows is painted in the corners' colours alone; the texture chosen last only gives its opacity. Until the next `texture`.
    fn veil(&mut self);
    fn clear(&mut self, colour: [u8; 3]);
    /// A flat, convex polygon inside the picture, in either direction.
    fn polygon(&mut self, corners: &[Vertex]);
    /// The picture being drawn, 5-6-5.
    fn read(&mut self) -> Vec<u16>;
    /// Shows it and begins the next; `wait` for the screen to come round.
    fn swap(&mut self, wait: bool);
}

/// The 16 times as fine w at which entry `i` of a fog table holds: 1, 8/7, 8/6, 8/5, 2 and so on up to 52428.
pub fn fog_w(i: usize) -> u32 {
    (16 << (3 + i / 4)) / (8 - (i as u32 & 3))
}

/// A table for fog that begins at `from` and hides everything at `to`, both as w. Cards want no step of 64 or more.
pub fn fog_table(from: u32, to: u32) -> [u8; 64] {
    let mut table = [255; 64];
    for (i, t) in table.iter_mut().enumerate() {
        let w = fog_w(i).clamp(from * 16, to * 16) - from * 16;
        *t = (w as u64 * 255 / (to - from).max(1) as u64 / 16) as u8;
    }
    for i in (0..63).rev() {
        table[i] = table[i].max(table[i + 1].saturating_sub(63));
    }
    table
}

#[test]
fn fog_rises_gently_from_nothing_to_everything() {
    let t = fog_table(2560, 5120);
    assert_eq!((fog_w(0), fog_w(4), fog_w(63)), (16, 32, 838860));
    let full = (0..64).find(|&i| fog_w(i) >= 5120 * 16).unwrap();
    assert!(t[..full - 8].iter().all(|&f| f == 0) && t[full..].iter().all(|&f| f == 255), "{t:?}");
    assert!(t.windows(2).all(|w| w[0] <= w[1] && w[1] - w[0] < 64), "{t:?}");
}
