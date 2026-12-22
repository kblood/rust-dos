//! Reads a DOS overlay in the LE format ("linear executable"): puts its objects in place, corrects the addresses in them
//! and finds the exported functions by name. Only what a self-contained 32-bit library needs; anything else is an error.
//!
//! Written from the published description of the format (IBM, "OS/2 16/32-bit Object Module Format and Linear eXecutable
//! Module Format").
use std::collections::HashMap;

#[derive(Debug, PartialEq)]
pub struct Library {
    /// The memory it wants, from its lowest object to its highest, with every address in it already corrected.
    pub image: Vec<u8>,
    /// Address of each exported name.
    pub names: HashMap<String, u32>,
}

struct Object {
    size: u32,
    base: u32,
    first_page: u32,
    pages: u32,
}

fn number<const N: usize>(file: &[u8], at: usize) -> Result<[u8; N], String> {
    file.get(at..).and_then(|f| f.first_chunk()).copied().ok_or_else(|| format!("ends too early, at byte {at}"))
}
fn long(file: &[u8], at: usize) -> Result<u32, String> {
    number(file, at).map(u32::from_le_bytes)
}
fn word(file: &[u8], at: usize) -> Result<u32, String> {
    number(file, at).map(|b| u16::from_le_bytes(b) as u32)
}
fn byte(file: &[u8], at: usize) -> Result<u32, String> {
    number::<1>(file, at).map(|[b]| b as u32)
}

/// How much memory the library needs.
pub fn size(file: &[u8]) -> Result<u32, String> {
    objects(file).map(|(_, _, low, high)| high - low)
}

/// Header offset, objects, lowest and highest address.
fn objects(file: &[u8]) -> Result<(usize, Vec<Object>, u32, u32), String> {
    let le = if file.starts_with(b"MZ") { long(file, 0x3C)? as usize } else { 0 };
    if number(file, le)? != *b"LE" || word(file, le + 2)? != 0 {
        return Err("not an LE library".into());
    }
    let (table, count) = (le + long(file, le + 0x40)? as usize, long(file, le + 0x44)?);
    let objects = (0..count as usize)
        .map(|i| {
            let field = |n: usize| long(file, table + 24 * i + 4 * n);
            Ok(Object { size: field(0)?, base: field(1)?, first_page: field(3)?, pages: field(4)? })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let low = objects.iter().map(|o| o.base).min().ok_or("has no objects")?;
    let high = objects.iter().map(|o| o.base.saturating_add(o.size)).max().unwrap_or(low);
    if high - low > 16 << 20 {
        return Err("wants more than 16 MB".into());
    }
    Ok((le, objects, low, high))
}

/// `at` is the address where the image will lie.
pub fn load(file: &[u8], at: u32) -> Result<Library, String> {
    let (le, objects, low, high) = objects(file)?;
    let field = |offset: usize| long(file, le + offset);
    let section = |offset: usize| field(offset).map(|o| le + o as usize);
    let page_size = field(0x28)? as usize;
    if !page_size.is_power_of_two() || page_size > 65536 || field(0x74)? != 0 {
        return Err("needs other libraries, or has odd pages".into());
    }
    let mut image = vec![0u8; (high - low) as usize];
    let place = |object: u32, offset: u32| {
        let o = objects.get((object as usize).wrapping_sub(1)).ok_or("names an object that is not there")?;
        Ok::<u32, String>(at.wrapping_add(o.base - low).wrapping_add(offset))
    };
    let (page_map, page_table, records, data) = (section(0x48)?, section(0x68)?, section(0x6C)?, field(0x80)? as usize);
    for o in &objects {
        if o.first_page == 0 || o.pages as usize > (o.size as usize).div_ceil(page_size) || o.first_page as usize > file.len() {
            return Err("has pages outside its objects".into());
        }
        for page in 0..o.pages as usize {
            let number = o.first_page as usize - 1 + page;
            let start = (o.base - low) as usize + page * page_size;
            // A page map entry: the page's number in the file, high byte first, then its kind.
            let entry = number_of(file, page_map + 4 * number)?;
            if let Some(n) = entry {
                let from = data.saturating_add((n - 1) * page_size).min(file.len());
                let bytes = &file[from..file.len().min(from + page_size)];
                let bytes = &bytes[..bytes.len().min(image.len().saturating_sub(start))];
                image[start..][..bytes.len()].copy_from_slice(bytes);
            }
            let (mut r, end) =
                (records + long(file, page_table + 4 * number)? as usize, records + long(file, page_table + 4 * number + 4)? as usize);
            while r < end {
                let (source, target) = (byte(file, r)?, byte(file, r + 1)?);
                r += 2;
                // Only 32-bit addresses inside the library.
                if source & 15 != 7 || target & 3 != 0 {
                    return Err(format!("has a correction of kind {source:02X} {target:02X}"));
                }
                let list = source & 0x20 != 0;
                let first = if list { byte(file, r)? } else { word(file, r)? };
                r += if list { 1 } else { 2 };
                let object = if target & 0x40 != 0 { word(file, r)? } else { byte(file, r)? };
                r += if target & 0x40 != 0 { 2 } else { 1 };
                let offset = if target & 0x10 != 0 { long(file, r)? } else { word(file, r)? };
                r += if target & 0x10 != 0 { 4 } else { 2 };
                let address = place(object, offset)?.to_le_bytes();
                for i in 0..if list { first as usize } else { 1 } {
                    let source = if list { word(file, r + 2 * i)? } else { first } as u16 as i16 as isize;
                    // One that crosses a page is listed for both pages, once with a negative place.
                    for (k, b) in address.iter().enumerate() {
                        let to = start as isize + source + k as isize;
                        if let Some(to) = usize::try_from(to).ok().and_then(|to| image.get_mut(to)) {
                            *to = *b;
                        }
                    }
                }
                r += if list { 2 * first as usize } else { 0 };
            }
        }
    }
    // Entry points by number, then names for the numbers.
    let mut entries = HashMap::new();
    let (mut e, mut ordinal) = (section(0x5C)?, 1);
    loop {
        let (count, kind) = (byte(file, e)?, if byte(file, e)? == 0 { 0 } else { byte(file, e + 1)? & 0x7F });
        if count == 0 {
            break;
        }
        e += 2;
        if kind != 0 {
            let object = word(file, e)?;
            e += 2;
            for i in 0..count {
                let offset = match kind {
                    1 => word(file, e + 1)?,
                    3 => long(file, e + 1)?,
                    _ => return Err(format!("has an entry of kind {kind}")),
                };
                e += if kind == 1 { 3 } else { 5 };
                entries.insert(ordinal + i, place(object, offset)?);
            }
        }
        ordinal += count;
    }
    let mut names = HashMap::new();
    let mut n = section(0x58)?;
    while byte(file, n)? != 0 {
        let len = byte(file, n)? as usize;
        let name = file.get(n + 1..n + 1 + len).ok_or("ends in its names")?;
        if let Some(&address) = entries.get(&word(file, n + 1 + len)?) {
            names.insert(String::from_utf8_lossy(name).into_owned(), address);
        }
        n += len + 3;
    }
    Ok(Library { image, names })
}

/// The page of the file that a page map entry names, or nothing for one full of zeros.
fn number_of(file: &[u8], entry: usize) -> Result<Option<usize>, String> {
    let [a, b, c, kind] = number::<4>(file, entry)?;
    match (kind, u32::from_be_bytes([0, a, b, c])) {
        (3, _) => Ok(None),
        (0, n) if n > 0 => Ok(Some(n as usize)),
        _ => Err(format!("has a page of kind {kind}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A library of two objects: 16 bytes of code at 0x10000 that hold the address of byte 4 of the data at 0x20000.
    fn small() -> Vec<u8> {
        let mut f = vec![0u8; 0x200];
        let mut long = |at: usize, v: u32| f[at..at + 4].copy_from_slice(&v.to_le_bytes());
        long(0x28, 0x40); // page size
        for (at, v) in [(0x40, 0xB0), (0x44, 2), (0x48, 0xE0), (0x58, 0xE8), (0x5C, 0xF8), (0x68, 0x108), (0x6C, 0x114), (0x80, 0x140)] {
            long(at, v);
        }
        for (i, o) in [[16, 0x10000, 0, 1, 1, 0], [0x50, 0x20000, 0, 2, 1, 0]].into_iter().enumerate() {
            for (k, v) in o.into_iter().enumerate() {
                long(0xB0 + 24 * i + 4 * k, v);
            }
        }
        for (i, v) in [0u32, 9, 9].into_iter().enumerate() {
            long(0x108 + 4 * i, v);
        }
        f[..2].copy_from_slice(b"LE");
        f[0xE0..0xE8].copy_from_slice(&[0, 0, 1, 0, 0, 0, 2, 0]);
        f[0xE8..0xF0].copy_from_slice(&[4, b'_', b'G', b'O', b'2', 1, 0, 0]);
        f[0xF8..0x101].copy_from_slice(&[1, 3, 1, 0, 3, 8, 0, 0, 0]);
        f[0x114..0x11D].copy_from_slice(&[7, 0x10, 2, 0, 2, 4, 0, 0, 0]);
        f[0x140] = 0x90;
        f[0x180] = 0x77;
        f
    }

    #[test]
    fn puts_a_library_in_place() {
        let l = load(&small(), 0x500000).unwrap();
        assert_eq!((l.image.len(), l.image[0], l.image[0x10000]), (0x10050, 0x90, 0x77));
        assert_eq!(l.image[2..6], 0x510004u32.to_le_bytes());
        assert_eq!(l.names["_GO2"], 0x500008);
        assert_eq!(size(&small()), Ok(0x10050));
    }

    #[test]
    fn broken_files_are_refused() {
        let good = small();
        assert!(load(b"MZ", 0).is_err() && load(b"", 0).is_err() && load(&[0; 4096], 0).is_err());
        for cut in 0..good.len() {
            let _ = load(&good[..cut], 0);
        }
        for at in 0..good.len() {
            for v in [0, 1, 0x7F, 0xFF] {
                let mut bad = good.clone();
                bad[at] = v;
                let _ = load(&bad, 0);
            }
        }
    }
}
