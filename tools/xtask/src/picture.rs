//! Turns the 256-colour .BMP files the demos write into .PNG.
use std::path::Path;

pub fn to_png(from: &Path, to: &Path) -> Result<(), String> {
    let b = std::fs::read(from).map_err(|e| format!("{}: {e}", from.display()))?;
    let word = |at: usize| b.get(at..at + 4).map(|w| u32::from_le_bytes(w.try_into().unwrap()) as usize).ok_or("too short");
    let (start, width, height) = (word(10)?, word(18)?, word(22)?);
    if b[..2] != *b"BM" || word(28)? & 0xFFFF != 8 || word(30)? != 0 {
        return Err("not an 8-bit, uncompressed BMP".into());
    }
    let palette: Vec<u8> = b[54..start].chunks_exact(4).flat_map(|c| [c[2], c[1], c[0]]).collect();
    let row = width.next_multiple_of(4);
    let body = b.get(start..start + row * height).ok_or("too short")?;
    let pixels: Vec<u8> = body.chunks_exact(row).rev().flat_map(|r| &r[..width]).copied().collect();
    let file = std::fs::File::create(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let mut png = png::Encoder::new(file, width as u32, height as u32);
    png.set_color(png::ColorType::Indexed);
    png.set_palette(palette);
    let mut png = png.write_header().map_err(|e| e.to_string())?;
    png.write_image_data(&pixels).map_err(|e| e.to_string())
}
