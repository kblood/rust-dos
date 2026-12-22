//! A real card, through its driver.
use crate::{
    Card, Format, Texture, Vertex,
    driver::{Driver, F},
};
use dos_rt::{Global, dpmi::ptr_to_linear, exit};
use std::{fmt, path::PathBuf};

/// Why there is no picture from a card.
#[derive(Debug)]
pub enum Error {
    NoDriver,
    /// The file is there but cannot be used.
    BadDriver(PathBuf, String),
    /// The driver found no card.
    NoCard(PathBuf),
    /// The card does not show this size.
    NoSuchSize(u32, u32),
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::NoDriver => write!(f, "No GLIDE2X.OVL. Copy the one that came with your 3D card to this program's folder."),
            Error::BadDriver(file, why) => write!(f, "{} cannot be used: it {why}.", file.display()),
            Error::NoCard(file) => write!(f, "{} finds no 3D card.", file.display()),
            Error::NoSuchSize(w, h) => write!(f, "The 3D card does not show {w}x{h}. Try 640x480."),
        }
    }
}
impl std::error::Error for Error {}

/// How a picture is set up. `Default` suits most cards.
#[derive(Clone, Copy, Debug)]
pub struct Setup {
    pub size: (u32, u32),
    /// Compare depth by w, or by z.
    pub w_buffer: bool,
    /// Sprinkle the lost bits of colour over neighbouring pixels.
    pub dither: bool,
}
impl Default for Setup {
    fn default() -> Self {
        Setup { size: (640, 480), w_buffer: true, dither: true }
    }
}

pub struct Glide {
    driver: &'static Driver,
    setup: Setup,
    pub file: PathBuf,
    /// The first words of the driver's answer about the hardware: number of cards, type, and for the usual types frame
    /// memory in MB, revision, texture units, whether two cards share the lines.
    pub hardware: [u32; 6],
    textured: bool,
    mixed: bool,
}

const SIZES: [((u32, u32), u32); 7] =
    [((320, 200), 0), ((320, 240), 1), ((400, 256), 2), ((512, 384), 3), ((640, 400), 6), ((640, 480), 7), ((800, 600), 8)];

/// The open driver, for the way out. `true` when the card shows our picture.
static OPEN: Global<Option<(&'static Driver, bool)>> = Global::new(None);

/// Gives the screen back to the ordinary card. Also runs when the program ends, even by a fault.
pub fn close() {
    if let Some((driver, shows)) = OPEN.read() {
        OPEN.write(None);
        // SAFETY: neither takes arguments, and nothing uses the card any more.
        unsafe {
            if shows {
                driver.call(F::Close, &[]);
            }
            let _ = driver.call_with_dos(F::Shutdown, &[]);
        }
    }
}

fn find() -> Option<PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_owned()));
    let path = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default();
    let mut folders = beside.into_iter().chain([PathBuf::new()]).chain(path);
    folders.find_map(|f| Some(f.join("GLIDE2X.OVL")).filter(|f| f.is_file()))
}

fn lod(edge: u16) -> u32 {
    8 - edge.ilog2()
}
fn code(format: Format) -> u32 {
    match format {
        Format::Rgb565 => 0xA,
        Format::Argb4444 => 0xC,
        Format::Argb1555 => 0xB,
    }
}
fn colour([r, g, b]: [u8; 3]) -> u32 {
    u32::from_be_bytes([255, r, g, b])
}

impl Glide {
    /// `say` hears what is about to happen, so that a log shows where a machine stopped.
    pub fn open(setup: Setup, mut say: impl FnMut(&str)) -> Result<Glide, Error> {
        assert!(OPEN.read().is_none(), "the card is open already");
        let file = find().ok_or(Error::NoDriver)?;
        let bad = |why: String| Error::BadDriver(file.clone(), why);
        let number = SIZES.iter().find(|s| s.0 == setup.size).ok_or(Error::NoSuchSize(setup.size.0, setup.size.1))?.1;
        say("reading the driver");
        let bytes = std::fs::read(&file).map_err(|e| bad(format!("does not open: {e}")))?;
        // It stays in memory to the end of the program, and there is only one.
        let driver: &'static Driver = Box::leak(Box::new(Driver::load(&bytes).map_err(bad)?));
        let mut hardware = [0u32; 64];
        // SAFETY: arguments as the Glide 2.x reference lists them; `hardware` is larger than the structure for the
        // most cards that Glide knows (four of nine words and one more, for two texture units).
        unsafe {
            say("asking the driver for a card");
            if driver.call_with_dos(F::Start, &[]).map_err(bad)? == 0 {
                return Err(Error::NoCard(file));
            }
            say("grGlideInit");
            driver.call_with_dos(F::Init, &[]).map_err(bad)?;
            OPEN.write(Some((driver, false)));
            exit::on_exit(close);
            say("grSstQueryHardware");
            if driver.call(F::Query, &[ptr_to_linear(hardware.as_mut_ptr())]) == 0 {
                close();
                return Err(Error::NoCard(file));
            }
            hardware = core::hint::black_box(hardware);
            driver.call(F::Select, &[0]);
            say("grSstWinOpen");
            // Window, size, 60 Hz, colours as ARGB, origin at the top, two colour buffers, one for depth.
            if driver.call_with_dos(F::Open, &[0, number, 0, 0, 0, 2, 1]).map_err(bad)? == 0 {
                close();
                return Err(Error::NoSuchSize(setup.size.0, setup.size.1));
            }
            OPEN.write(Some((driver, true)));
            say("setting up");
            for (function, arguments) in [
                (F::RenderBuffer, &[1][..]),
                (F::ColourMask, &[1, 0]),
                (F::Cull, &[0]),
                (F::Dither, &[if setup.dither { 2 } else { 0 }]),
                (F::DepthMode, &[if setup.w_buffer { 2 } else { 1 }]),
                // Unit 0 passes its texture on.
                (F::TexCombine, &[0, 1, 0, 1, 0, 0, 0]),
                (F::TexClamp, &[0, 0, 0]),
                (F::TexMipMap, &[0, 1, 0]),
                (F::AlphaTestValue, &[127]),
                (F::AlphaTest, &[7]),
            ] {
                driver.call(function, arguments);
            }
        }
        let first = std::array::from_fn(|i| hardware[i]);
        let mut card = Glide { driver, setup, file, hardware: first, textured: false, mixed: false };
        card.depth(true);
        card.blend(false);
        card.fog(None);
        card.texture(None);
        Ok(card)
    }

    fn call(&mut self, function: F, arguments: &[u32]) -> u32 {
        // SAFETY: only called from `Card` below, with the arguments of the Glide 2.x reference; pointers are to memory
        // that lives through the call, and the driver reads or fills only as much as the other arguments say.
        unsafe { self.driver.call(function, arguments) }
    }

    /// Waits until the card has done everything it was told.
    pub fn finish(&mut self) {
        self.call(F::Idle, &[]);
    }

    /// Where a pixel's opacity comes from: the texture, times the corners' when it is mixed; or the corners alone.
    fn opacity(&mut self) {
        let from = match (self.textured, self.mixed) {
            (true, false) => [3, 8, 0, 1, 0],
            (true, true) => [3, 1, 0, 1, 0],
            _ => [1, 0, 0, 2, 0],
        };
        self.call(F::AlphaCombine, &from);
    }

    fn info(texture: &Texture) -> [u32; 5] {
        // Smallest and largest halving, square, format, no data.
        [lod(texture.small), lod(texture.large), 3, code(texture.format), 0]
    }
}

impl Card for Glide {
    fn size(&self) -> (u32, u32) {
        self.setup.size
    }
    fn texture_room(&self) -> (u32, u32) {
        // SAFETY: asks for two numbers of unit 0.
        unsafe { (self.driver.call(F::TexMin, &[0]), self.driver.call(F::TexMax, &[0])) }
    }
    fn texture_bytes(&mut self, large: u16, small: u16, format: Format) -> u32 {
        self.call(F::TexNeeds, &[lod(small), lod(large), 3, code(format)])
    }
    fn download(&mut self, t: &Texture, edge: u16, texels: &[u16]) {
        assert!(texels.len() >= edge as usize * edge as usize);
        // Even and odd halvings both.
        let data = ptr_to_linear(texels.as_ptr());
        self.call(F::TexDownload, &[0, t.address, lod(edge), lod(t.large), 3, code(t.format), 3, data]);
    }
    fn texture(&mut self, texture: Option<&Texture>) {
        if let Some(t) = texture {
            let info = Self::info(t);
            self.call(F::TexSource, &[0, t.address, 3, ptr_to_linear(info.as_ptr())]);
            core::hint::black_box(&info);
            self.call(F::TexFilter, &[0, t.smooth as u32, t.smooth as u32]);
            // Texture times the corners' colour.
            self.call(F::ColourCombine, &[3, 1, 0, 1, 0]);
        } else {
            self.call(F::ColourCombine, &[1, 0, 0, 2, 0]);
        }
        self.textured = texture.is_some();
        self.opacity();
    }
    fn depth(&mut self, on: bool) {
        // Not farther by w is `less or equal`, by 1/z `greater or equal`.
        let nearer = if self.setup.w_buffer { 3 } else { 6 };
        self.call(F::DepthFunction, &[if on { nearer } else { 7 }]);
        self.call(F::DepthMask, &[on as u32]);
    }
    fn blend(&mut self, on: bool) {
        self.call(F::AlphaBlend, &if on { [1, 5, 4, 0] } else { [4, 0, 4, 0] });
        self.mixed = on;
        self.opacity();
    }
    fn hides(&mut self, on: bool) {
        self.call(F::DepthMask, &[on as u32]);
    }
    fn holes(&mut self, on: bool) {
        // Greater, or always.
        self.call(F::AlphaTest, &[if on { 4 } else { 7 }]);
    }
    fn fog(&mut self, fog: Option<([u8; 3], &[u8; 64])>) {
        if let Some((c, table)) = fog {
            self.call(F::FogColour, &[colour(c)]);
            self.call(F::FogTable, &[ptr_to_linear(table.as_ptr())]);
        }
        self.call(F::FogMode, &[if fog.is_some() { 2 } else { 0 }]);
    }
    fn fog_by_corner(&mut self, c: [u8; 3]) {
        self.call(F::FogColour, &[colour(c)]);
        self.call(F::FogMode, &[1]);
    }
    fn clear(&mut self, c: [u8; 3]) {
        // The depth is only cleared while it can be written.
        self.call(F::DepthMask, &[1]);
        self.call(F::Clear, &[colour(c), 255, if self.setup.w_buffer { 0xFFFF } else { 0 }]);
    }
    fn polygon(&mut self, corners: &[Vertex]) {
        self.call(F::Polygon, &[corners.len() as u32, ptr_to_linear(corners.as_ptr())]);
    }
    fn read(&mut self) -> Vec<u16> {
        let (w, h) = self.setup.size;
        let mut pixels = vec![0u16; (w * h) as usize];
        self.call(F::Idle, &[]);
        self.call(F::Read, &[1, 0, 0, w, h, w * 2, ptr_to_linear(pixels.as_mut_ptr())]);
        core::hint::black_box(pixels)
    }
    fn swap(&mut self, wait: bool) {
        self.call(F::Swap, &[wait as u32]);
    }
}
impl Drop for Glide {
    fn drop(&mut self) {
        close();
    }
}
