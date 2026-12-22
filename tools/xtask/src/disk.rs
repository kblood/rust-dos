//! Raw disk images with FAT: written for QEMU and MiSTer's PC cores, which call them `.vhd`, and read again for the
//! results. A folder with a `KERNEL.SYS` makes an image that starts by itself.
use std::path::{Path, PathBuf};

const SECTOR: usize = 512;
/// What MiSTer and most BIOSes make of a disk image.
const HEADS: usize = 16;
const TRACK: usize = 63;
const START: usize = TRACK;
const ROOT_ENTRIES: usize = 512;
/// Room for what the programs write.
const SPARE: usize = 8 << 20;
/// 1980-01-01, the first day DOS knows.
const DATE: u16 = 0x21;
/// Loads the kernel; see `tools/boot/boot.S`, also for the two numbers at 440.
const LOADER: &[u8; 446] = include_bytes!("../../boot/boot.bin");

/// Where things are, in sectors.
struct Shape {
    total: usize,
    per_cluster: usize,
    fat: usize,
}
impl Shape {
    fn new(contents: usize) -> Shape {
        let cylinder = HEADS * TRACK * SECTOR;
        // 65 cylinders are the last whole one below 32 MB, the limit of the oldest kind of partition.
        let total = (contents + SPARE).div_ceil(cylinder).max(65) * HEADS * TRACK;
        // FAT16 has at most 65,524 clusters.
        let per_cluster = [2, 4, 8, 16, 32, 64].into_iter().find(|n| total / n < 65_000).unwrap_or(64);
        Shape { total, per_cluster, fat: ((total / per_cluster + 2) * 2).div_ceil(SECTOR) }
    }
    fn root(&self) -> usize {
        START + 1 + 2 * self.fat
    }
    fn data(&self) -> usize {
        self.root() + ROOT_ENTRIES * 32 / SECTOR
    }
    fn cluster(&self) -> usize {
        self.per_cluster * SECTOR
    }
}

struct Disk {
    bytes: Vec<u8>,
    shape: Shape,
    next: usize,
}
impl Disk {
    /// Puts the contents into free clusters, one after the other, and returns the first one; 0 if there is nothing to put.
    fn store(&mut self, contents: &[u8]) -> Result<u16, String> {
        let (first, cluster) = (self.next, self.shape.cluster());
        let at = self.shape.data() * SECTOR + (first - 2) * cluster;
        self.bytes.get_mut(at..at + contents.len()).ok_or("the files do not fit")?.copy_from_slice(contents);
        let count = contents.len().div_ceil(cluster);
        for i in 0..count {
            let value = if i + 1 == count { 0xFFFF } else { (first + i + 1) as u16 };
            for copy in 0..2 {
                let at = (START + 1 + copy * self.shape.fat) * SECTOR + (first + i) * 2;
                self.bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
            }
        }
        self.next += count;
        Ok(if count == 0 { 0 } else { first as u16 })
    }

    fn store_file(&mut self, path: &Path) -> Result<[u8; 32], String> {
        let contents = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let cluster = self.store(&contents)?;
        entry(&name(path), 0x20, cluster, contents.len())
    }
}

fn name(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().into_owned()
}
fn entry(name: &str, attributes: u8, cluster: u16, size: usize) -> Result<[u8; 32], String> {
    let (stem, extension) = name.split_once('.').unwrap_or((name, ""));
    let plain = |s: &str| s.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-~".contains(&b));
    if stem.is_empty() || stem.len() > 8 || extension.len() > 3 || !plain(stem) || !plain(extension) {
        return Err(format!("{name}: not a DOS name"));
    }
    Ok(raw_entry(format!("{stem:<8}{extension:<3}").to_ascii_uppercase().as_bytes(), attributes, cluster, size))
}
fn raw_entry(name: &[u8], attributes: u8, cluster: u16, size: usize) -> [u8; 32] {
    let mut e = [0; 32];
    e[..11].copy_from_slice(name);
    e[11] = attributes;
    e[24..26].copy_from_slice(&DATE.to_le_bytes());
    e[26..28].copy_from_slice(&cluster.to_le_bytes());
    e[28..32].copy_from_slice(&(size as u32).to_le_bytes());
    e
}

/// The contents of `folder`, with its folders one level deep, but no other disk images. Returns the size of the image.
pub fn image(folder: &Path, out: &Path) -> Result<usize, String> {
    let mut contents = 0;
    for path in listing(folder)? {
        for p in if path.is_dir() { listing(&path)? } else { vec![path] } {
            contents += std::fs::metadata(&p).map_or(0, |m| m.len() as usize).next_multiple_of(4096);
        }
    }
    let shape = Shape::new(contents);
    let (total, per_cluster, fat) = (shape.total, shape.per_cluster, shape.fat);
    if total * SECTOR > 1 << 30 {
        return Err("more than 1 GB".into());
    }
    let mut disk = Disk { bytes: vec![0; total * SECTOR], shape, next: 2 };
    let b = &mut disk.bytes;
    let chs = |sector: usize| {
        let (c, h, s) = (sector / (HEADS * TRACK), sector / TRACK % HEADS, sector % TRACK + 1);
        [h as u8, s as u8 | (c >> 8 << 6) as u8, c as u8]
    };
    let small = total - START < 65536;
    b[446] = 0x80;
    b[446 + 1..446 + 4].copy_from_slice(&chs(START));
    b[446 + 4] = if small { 0x04 } else { 0x06 }; // FAT16 below or above 32 MB
    b[446 + 5..446 + 8].copy_from_slice(&chs(total - 1));
    b[446 + 8..446 + 12].copy_from_slice(&(START as u32).to_le_bytes());
    b[446 + 12..446 + 16].copy_from_slice(&((total - START) as u32).to_le_bytes());
    b[510..512].copy_from_slice(&[0x55, 0xAA]);
    let boot = &mut b[START * SECTOR..][..SECTOR];
    boot[..11].copy_from_slice(b"\xEB\x3C\x90RUSTDOS ");
    let words = [(11, SECTOR), (14, 1), (17, ROOT_ENTRIES), (19, if small { total - START } else { 0 }), (22, fat), (24, TRACK), (26, HEADS), (28, START)];
    for (at, value) in words {
        boot[at..at + 2].copy_from_slice(&(value as u16).to_le_bytes());
    }
    boot[32..36].copy_from_slice(&if small { 0 } else { (total - START) as u32 }.to_le_bytes());
    (boot[13], boot[16], boot[21], boot[36], boot[38]) = (per_cluster as u8, 2, 0xF8, 0x80, 0x29);
    boot[39..43].copy_from_slice(b"RUST");
    boot[43..62].copy_from_slice(b"RUST DOS   FAT16   ");
    // `int 18h`: "not bootable" on every BIOS.
    boot[62..64].copy_from_slice(&[0xCD, 0x18]);
    boot[510..512].copy_from_slice(&[0x55, 0xAA]);
    b[..2].copy_from_slice(&[0xCD, 0x18]);
    for copy in 0..2 {
        b[(START + 1 + copy * fat) * SECTOR..][..4].copy_from_slice(&[0xF8, 0xFF, 0xFF, 0xFF]);
    }

    let mut root = raw_entry(b"RUST DOS   ", 0x08, 0, 0).to_vec();
    for path in listing(folder)? {
        if path.is_dir() {
            let mut entries = Vec::new();
            for file in listing(&path)?.iter().filter(|p| p.is_file()) {
                entries.extend(disk.store_file(file)?);
            }
            let own = disk.next as u16;
            let mut contents = raw_entry(b".          ", 0x10, own, 0).to_vec();
            contents.extend(raw_entry(b"..         ", 0x10, 0, 0));
            contents.extend(entries);
            // Whole clusters, so that no old bytes look like files.
            contents.resize(contents.len().next_multiple_of(disk.shape.cluster()), 0);
            let cluster = disk.store(&contents)?;
            root.extend(entry(&name(&path), 0x10, cluster, 0)?);
        } else {
            let first = disk.next;
            root.extend(disk.store_file(&path)?);
            if name(&path).eq_ignore_ascii_case("KERNEL.SYS") {
                let sector = disk.shape.data() + (first - 2) * per_cluster;
                let count = std::fs::metadata(&path).map_or(0, |m| m.len()).div_ceil(SECTOR as u64);
                // The same loader in both places: the first sector of the disk needs no help from the second.
                for (at, code) in [(0, 0), (START * SECTOR, 62)] {
                    let to = &mut disk.bytes[at..at + LOADER.len()];
                    to[code..].copy_from_slice(&LOADER[code..]);
                    to[440..444].copy_from_slice(&(sector as u32).to_le_bytes());
                    to[444..446].copy_from_slice(&(count as u16).to_le_bytes());
                }
            }
        }
    }
    if root.len() > ROOT_ENTRIES * 32 {
        return Err("too many files in the root".into());
    }
    let at = disk.shape.root() * SECTOR;
    disk.bytes[at..at + root.len()].copy_from_slice(&root);
    std::fs::write(out, &disk.bytes).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(disk.bytes.len())
}

fn listing(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let read = std::fs::read_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let image = |p: &PathBuf| p.extension().is_some_and(|e| e == "vhd");
    let mut paths: Vec<_> = read.filter_map(|e| Some(e.ok()?.path())).filter(|p| !image(p)).collect();
    paths.sort();
    Ok(paths)
}

/// All files of a disk image, hard disk or floppy, FAT12 or FAT16, as `FOLDER/NAME.EXT` and contents.
pub fn files(image: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let bad = || "not a FAT12 or FAT16 disk image".to_string();
    let word = |at: usize| image.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize).ok_or_else(bad);
    let long = |at: usize| Ok::<_, String>(word(at)? | word(at + 2)? << 16);
    // A floppy begins with its own boot sector, a hard disk with a table of partitions.
    let volume = |at: usize| Ok::<_, String>(word(at + 11)? == SECTOR && matches!(image[at + 16], 1 | 2) && word(at + 22)? > 0);
    let base = if volume(0)? { 0 } else { long(446 + 8)? * SECTOR };
    if !volume(base)? {
        return Err(bad());
    }
    let (cluster, fat) = (image[base + 13] as usize * SECTOR, base + word(base + 14)? * SECTOR);
    let root = fat + image[base + 16] as usize * word(base + 22)? * SECTOR;
    let data = root + word(base + 17)? * 32;
    let total = match word(base + 19)? {
        0 => long(base + 32)?,
        n => n,
    };
    let clusters = (base + total * SECTOR).saturating_sub(data) / cluster.max(SECTOR);
    let next = |c: usize| {
        if clusters >= 4085 {
            return word(fat + c * 2);
        }
        let pair = word(fat + c * 3 / 2)?;
        Ok(if c % 2 == 1 { pair >> 4 } else { pair & 0xFFF })
    };
    let read = |mut c: usize| {
        let mut out = Vec::new();
        while (2..clusters + 2).contains(&c) && out.len() < image.len() {
            let at = data + (c - 2) * cluster;
            out.extend(image.get(at..at + cluster).ok_or_else(bad)?);
            c = next(c)?;
        }
        Ok::<_, String>(out)
    };
    let mut found = Vec::new();
    let mut folders = vec![(String::new(), image.get(root..data).ok_or_else(bad)?.to_vec())];
    while let Some((prefix, entries)) = folders.pop() {
        for e in entries.as_chunks::<32>().0.iter().take_while(|e| e[0] != 0) {
            // Deleted, a volume label or a piece of a long name, or the folder itself.
            if e[0] == 0xE5 || e[11] & 8 != 0 || e[0] == b'.' {
                continue;
            }
            let part = |b: &[u8]| b.iter().map(|&b| if b.is_ascii_alphanumeric() || b"_-~$!#".contains(&b) { b as char } else { ' ' }).collect::<String>();
            let (stem, extension) = (part(&e[..8]), part(&e[8..11]));
            let mut name = format!("{prefix}{}", stem.trim().replace(' ', "_"));
            if !extension.trim().is_empty() {
                name += &format!(".{}", extension.trim());
            }
            let mut contents = read(u16::from_le_bytes([e[26], e[27]]) as usize)?;
            if e[11] & 0x10 != 0 {
                folders.push((name + "/", contents));
            } else {
                contents.truncate(u32::from_le_bytes([e[28], e[29], e[30], e[31]]) as usize);
                found.push((name, contents));
            }
        }
    }
    Ok(found)
}

/// Writes the files of an image into a folder; `only`: those whose name begins so.
pub fn extract(image: &Path, out: &Path, only: &str) -> Result<usize, String> {
    let bytes = std::fs::read(image).map_err(|e| format!("{}: {e}", image.display()))?;
    let mut n = 0;
    for (name, contents) in files(&bytes)?.into_iter().filter(|(name, _)| name.starts_with(&only.to_ascii_uppercase())) {
        let to = out.join(name);
        std::fs::create_dir_all(to.parent().unwrap()).and_then(|()| std::fs::write(&to, contents)).map_err(|e| format!("{}: {e}", to.display()))?;
        n += 1;
    }
    Ok(n)
}
