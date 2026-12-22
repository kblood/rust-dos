//! A raw 32 MB hard disk image with one FAT16 partition: what QEMU and MiSTer's ao486 core take as a drive.
//! It holds files and one level of folders, and is not bootable.
use std::path::Path;

const SECTOR: usize = 512;
const HEADS: usize = 16;
const TRACK: usize = 63;
const CYLINDERS: usize = 65;
const START: usize = TRACK;
const TOTAL: usize = HEADS * TRACK * CYLINDERS;
const PER_CLUSTER: usize = 2;
const FAT: usize = 128;
const ROOT_ENTRIES: usize = 512;
const DATA: usize = START + 1 + 2 * FAT + ROOT_ENTRIES * 32 / SECTOR;
const CLUSTER: usize = PER_CLUSTER * SECTOR;
/// 1980-01-01, the first day DOS knows.
const DATE: u16 = 0x21;

struct Disk {
    bytes: Vec<u8>,
    next: usize,
}

impl Disk {
    /// Puts the contents into free clusters and returns the first one, 0 if there is nothing to put.
    fn store(&mut self, contents: &[u8]) -> Result<u16, String> {
        let first = self.next;
        for (i, piece) in contents.chunks(CLUSTER).enumerate() {
            let at = DATA * SECTOR + (first + i - 2) * CLUSTER;
            self.bytes.get_mut(at..at + piece.len()).ok_or("the files do not fit on 32 MB")?.copy_from_slice(piece);
        }
        let count = contents.len().div_ceil(CLUSTER);
        for i in 0..count {
            let value = if i + 1 == count { 0xFFFF } else { (first + i + 1) as u16 };
            for copy in 0..2 {
                let at = (START + 1 + copy * FAT) * SECTOR + (first + i) * 2;
                self.bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
            }
        }
        self.next += count;
        Ok(if count == 0 { 0 } else { first as u16 })
    }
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

/// The contents of `folder`, with its folders one level deep, but no other disk images.
pub fn image(folder: &Path, out: &Path) -> Result<usize, String> {
    let mut disk = Disk { bytes: vec![0; TOTAL * SECTOR], next: 2 };
    let b = &mut disk.bytes;
    let chs = |sector: usize| {
        let (c, h, s) = (sector / (HEADS * TRACK), sector / TRACK % HEADS, sector % TRACK + 1);
        [h as u8, s as u8 | (c >> 8 << 6) as u8, c as u8]
    };
    b[446 + 1..446 + 4].copy_from_slice(&chs(START));
    b[446 + 4] = 0x04; // FAT16 below 32 MB
    b[446 + 5..446 + 8].copy_from_slice(&chs(TOTAL - 1));
    b[446 + 8..446 + 12].copy_from_slice(&(START as u32).to_le_bytes());
    b[446 + 12..446 + 16].copy_from_slice(&((TOTAL - START) as u32).to_le_bytes());
    b[510..512].copy_from_slice(&[0x55, 0xAA]);
    let boot = &mut b[START * SECTOR..][..SECTOR];
    // Jumps to `int 18h`: "not bootable" on every BIOS.
    boot[..11].copy_from_slice(b"\xEB\x3C\x90RUSTDOS ");
    boot[62..64].copy_from_slice(&[0xCD, 0x18]);
    let words = [(11, SECTOR), (14, 1), (17, ROOT_ENTRIES), (19, TOTAL - START), (22, FAT), (24, TRACK), (26, HEADS), (28, START)];
    for (at, value) in words {
        boot[at..at + 2].copy_from_slice(&(value as u16).to_le_bytes());
    }
    (boot[13], boot[16], boot[21], boot[36], boot[38]) = (PER_CLUSTER as u8, 2, 0xF8, 0x80, 0x29);
    boot[39..43].copy_from_slice(b"RUST");
    boot[43..62].copy_from_slice(b"RUST DOS   FAT16   ");
    boot[510..512].copy_from_slice(&[0x55, 0xAA]);
    for copy in 0..2 {
        b[(START + 1 + copy * FAT) * SECTOR..][..4].copy_from_slice(&[0xF8, 0xFF, 0xFF, 0xFF]);
    }
    let mut root = raw_entry(b"RUST DOS   ", 0x08, 0, 0).to_vec();
    for path in listing(folder)? {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            let mut entries = Vec::new();
            for file in listing(&path)?.iter().filter(|p| p.is_file()) {
                entries.extend(store_file(&mut disk, file)?);
            }
            let own = disk.next as u16;
            let mut contents = raw_entry(b".          ", 0x10, own, 0).to_vec();
            contents.extend(raw_entry(b"..         ", 0x10, 0, 0));
            contents.extend(entries);
            // Whole clusters, so that no old bytes look like files.
            contents.resize(contents.len().next_multiple_of(CLUSTER), 0);
            let cluster = disk.store(&contents)?;
            root.extend(entry(&name, 0x10, cluster, 0)?);
        } else {
            root.extend(store_file(&mut disk, &path)?);
        }
    }
    if root.len() > ROOT_ENTRIES * 32 {
        return Err("too many files in the root".into());
    }
    let at = (START + 1 + 2 * FAT) * SECTOR;
    disk.bytes[at..at + root.len()].copy_from_slice(&root);
    std::fs::write(out, &disk.bytes).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(disk.bytes.len())
}

fn store_file(disk: &mut Disk, path: &Path) -> Result<[u8; 32], String> {
    let contents = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let cluster = disk.store(&contents)?;
    entry(&path.file_name().unwrap().to_string_lossy(), 0x20, cluster, contents.len())
}

fn listing(folder: &Path) -> Result<Vec<std::path::PathBuf>, String> {
    let read = std::fs::read_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let image = |p: &std::path::PathBuf| p.extension().is_some_and(|e| e == "vhd");
    let mut paths: Vec<_> = read.filter_map(|e| Some(e.ok()?.path())).filter(|p| !image(p)).collect();
    paths.sort();
    Ok(paths)
}
