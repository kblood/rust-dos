//! INT 21h. DOS runs in real mode and sees only the first megabyte, so every pointer goes through the stub's
//! transfer buffer.
use crate::Global;
use crate::dpmi::{RealRegs, real_int, transfer_buffer};

/// A DOS error code (2 = file not found, 5 = access denied, ...).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DosError(pub u16);
pub type Result<T> = core::result::Result<T, DosError>;

fn int21(regs: &mut RealRegs) -> Result<u32> {
    // SAFETY: every caller passes only the transfer buffer as a pointer.
    unsafe { real_int(0x21, regs) }.map_err(|_| DosError(1))?;
    if regs.carry() { Err(DosError(regs.eax as u16)) } else { Ok(regs.eax & 0xFFFF) }
}

/// Puts zero-terminated paths into the buffer and returns their offsets.
fn put_paths<const N: usize>(paths: [&[u8]; N]) -> Result<(u16, [u16; N])> {
    let (segment, buffer, _) = transfer_buffer();
    let mut at = 0;
    let mut offsets = [0; N];
    for (path, offset) in paths.iter().zip(&mut offsets) {
        if path.len() > 259 || path.contains(&0) {
            return Err(DosError(3));
        }
        *offset = at as u16;
        for b in *path {
            // SAFETY: at most N * 260 bytes of a buffer of at least 8 KB.
            unsafe { buffer.add(at).write(if *b == b'/' { b'\\' } else { *b }) };
            at += 1;
        }
        unsafe { buffer.add(at).write(0) };
        at += 1;
    }
    Ok((segment, offsets))
}

fn path_call(ax: u32, path: &[u8], cx: u32) -> Result<u32> {
    let (ds, [dx]) = put_paths([path])?;
    int21(&mut RealRegs { eax: ax, ecx: cx, edx: dx as u32, ds, ..Default::default() })
}
fn handle_call(ax: u32, handle: u16) -> Result<u32> {
    int21(&mut RealRegs { eax: ax, ebx: handle as u32, ..Default::default() })
}

/// `mode`: 0 read, 1 write, 2 both.
pub fn open(path: &[u8], mode: u8) -> Result<u16> {
    path_call(0x3D00 | mode as u32, path, 0).map(|h| h as u16)
}
/// Creates or empties a file.
pub fn create(path: &[u8]) -> Result<u16> {
    path_call(0x3C00, path, 0).map(|h| h as u16)
}
/// Creates a file and fails with error 80 if it exists.
pub fn create_new(path: &[u8]) -> Result<u16> {
    path_call(0x5B00, path, 0).map(|h| h as u16)
}
pub fn close(handle: u16) -> Result<()> {
    handle_call(0x3E00, handle).map(drop)
}
pub fn commit(handle: u16) -> Result<()> {
    handle_call(0x6800, handle).map(drop)
}
pub fn duplicate(handle: u16) -> Result<u16> {
    handle_call(0x4500, handle).map(|h| h as u16)
}
pub fn unlink(path: &[u8]) -> Result<()> {
    path_call(0x4100, path, 0).map(drop)
}
pub fn mkdir(path: &[u8]) -> Result<()> {
    path_call(0x3900, path, 0).map(drop)
}
pub fn rmdir(path: &[u8]) -> Result<()> {
    path_call(0x3A00, path, 0).map(drop)
}
pub fn chdir(path: &[u8]) -> Result<()> {
    if let [drive, b':', rest @ ..] = path {
        let dl = (drive.to_ascii_uppercase().wrapping_sub(b'A')) as u32;
        int21(&mut RealRegs { eax: 0x0E00, edx: dl, ..Default::default() })?;
        if rest.is_empty() {
            return Ok(());
        }
    }
    path_call(0x3B00, path, 0).map(drop)
}
pub fn rename(from: &[u8], to: &[u8]) -> Result<()> {
    let (seg, [a, b]) = put_paths([from, to])?;
    int21(&mut RealRegs { eax: 0x5600, edx: a as u32, edi: b as u32, ds: seg, es: seg, ..Default::default() })
        .map(drop)
}
pub fn set_attributes(path: &[u8], attributes: u8) -> Result<()> {
    path_call(0x4301, path, attributes as u32).map(drop)
}

/// Reads until the slice is full or the file ends.
pub fn read(handle: u16, out: &mut [u8]) -> Result<usize> {
    let (ds, buffer, size) = transfer_buffer();
    let mut done = 0;
    while done < out.len() {
        let want = (out.len() - done).min(size);
        let got = int21(&mut RealRegs {
            eax: 0x3F00,
            ebx: handle as u32,
            ecx: want as u32,
            ds,
            ..Default::default()
        })? as usize;
        // SAFETY: DOS wrote `got <= want` bytes to the buffer.
        unsafe { core::ptr::copy_nonoverlapping(buffer, out.as_mut_ptr().add(done), got) };
        done += got;
        // Fewer bytes: end of file, or one line from the keyboard.
        if got < want {
            break;
        }
    }
    Ok(done)
}

/// Writes everything, or fails with error 39 (disk full).
pub fn write(handle: u16, data: &[u8]) -> Result<usize> {
    let (ds, buffer, size) = transfer_buffer();
    for chunk in data.chunks(size) {
        // SAFETY: a chunk fits the buffer.
        unsafe { core::ptr::copy_nonoverlapping(chunk.as_ptr(), buffer, chunk.len()) };
        let put = int21(&mut RealRegs {
            eax: 0x4000,
            ebx: handle as u32,
            ecx: chunk.len() as u32,
            ds,
            ..Default::default()
        })? as usize;
        if put < chunk.len() {
            return Err(DosError(39));
        }
    }
    Ok(data.len())
}

/// Cuts (or extends) the file at the current position.
pub fn truncate_here(handle: u16) -> Result<()> {
    int21(&mut RealRegs { eax: 0x4000, ebx: handle as u32, ..Default::default() }).map(drop)
}

/// `whence`: 0 start, 1 here, 2 end. Files are at most 2 GB (4 GB on FAT32).
pub fn seek(handle: u16, offset: i32, whence: u8) -> Result<u32> {
    let mut r = RealRegs {
        eax: 0x4200 | whence as u32,
        ebx: handle as u32,
        ecx: offset as u32 >> 16,
        edx: offset as u32 & 0xFFFF,
        ..Default::default()
    };
    int21(&mut r)?;
    Ok((r.edx & 0xFFFF) << 16 | (r.eax & 0xFFFF))
}

/// True for the console and other character devices.
pub fn is_device(handle: u16) -> bool {
    let mut r = RealRegs { eax: 0x4400, ebx: handle as u32, ..Default::default() };
    int21(&mut r).is_ok() && r.edx & 0x80 != 0
}

/// Packed DOS (date, time) of an open file.
pub fn file_time(handle: u16) -> Result<(u16, u16)> {
    let mut r = RealRegs { eax: 0x5700, ebx: handle as u32, ..Default::default() };
    int21(&mut r)?;
    Ok((r.edx as u16, r.ecx as u16))
}

/// What a directory holds about a file. The layout is part of the ABI with std.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub size: u32,
    pub date: u16,
    pub time: u16,
    /// 0x01 read-only, 0x02 hidden, 0x04 system, 0x08 label, 0x10 directory, 0x20 archive.
    pub attributes: u8,
    pub name_len: u8,
    pub name: [u8; NAME],
}
/// Longest name of one file. DOS needs 12; names in an [archive](crate::archive) may be longer.
pub const NAME: usize = 100;

impl Default for Entry {
    fn default() -> Self {
        Entry { size: 0, date: 0, time: 0, attributes: 0, name_len: 0, name: [0; NAME] }
    }
}

/// A search in progress: DOS's 43-byte record, which has to be put back before "find next".
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Search(pub [u8; 43]);

fn find(ax: u32, search: &mut Search, pattern: Option<&[u8]>) -> Result<Entry> {
    const PATTERN: usize = 64;
    let (ds, buffer, _) = transfer_buffer();
    // SAFETY: the record is at the start of the buffer, the pattern after it.
    unsafe {
        core::ptr::copy_nonoverlapping(search.0.as_ptr(), buffer, 43);
        if let Some(p) = pattern {
            if p.len() > 259 {
                return Err(DosError(3));
            }
            for (i, b) in p.iter().enumerate() {
                buffer.add(PATTERN + i).write(if *b == b'/' { b'\\' } else { *b });
            }
            buffer.add(PATTERN + p.len()).write(0);
        }
        int21(&mut RealRegs { eax: 0x1A00, edx: 0, ds, ..Default::default() })?;
        int21(&mut RealRegs { eax: ax, ecx: 0x16, edx: PATTERN as u32, ds, ..Default::default() })?;
        core::ptr::copy_nonoverlapping(buffer, search.0.as_mut_ptr(), 43);
    }
    let r = &search.0;
    let word = |i: usize| u16::from_le_bytes([r[i], r[i + 1]]);
    let mut e = Entry {
        attributes: r[0x15],
        time: word(0x16),
        date: word(0x18),
        size: word(0x1A) as u32 | (word(0x1C) as u32) << 16,
        ..Default::default()
    };
    for b in r[0x1E..43].iter().take_while(|b| **b != 0) {
        e.name[e.name_len as usize] = *b;
        e.name_len += 1;
    }
    Ok(e)
}
pub fn find_first(pattern: &[u8], search: &mut Search) -> Result<Entry> {
    find(0x4E00, search, Some(pattern))
}
pub fn find_next(search: &mut Search) -> Result<Entry> {
    find(0x4F00, search, None)
}

/// Current directory with drive, for example `C:\GAME`. Returns the length.
pub fn current_dir(out: &mut [u8; 80]) -> Result<usize> {
    let drive = int21(&mut RealRegs { eax: 0x1900, ..Default::default() })? as u8;
    let (ds, buffer, _) = transfer_buffer();
    int21(&mut RealRegs { eax: 0x4700, edx: 0, esi: 0, ds, ..Default::default() })?;
    out[..3].copy_from_slice(&[b'A' + drive, b':', b'\\']);
    let mut n = 3;
    // SAFETY: DOS wrote at most 64 bytes with a closing zero.
    unsafe {
        while n < 70 && *buffer.add(n - 3) != 0 {
            out[n] = *buffer.add(n - 3);
            n += 1;
        }
    }
    Ok(n)
}

/// Year, month, day.
pub fn date() -> (u32, u32, u32) {
    let mut r = RealRegs { eax: 0x2A00, ..Default::default() };
    let _ = int21(&mut r);
    (r.ecx & 0xFFFF, r.edx >> 8 & 0xFF, r.edx & 0xFF)
}
/// Hour, minute, second, hundredths.
pub fn time() -> (u8, u8, u8, u8) {
    let mut r = RealRegs { eax: 0x2C00, ..Default::default() };
    let _ = int21(&mut r);
    ((r.ecx >> 8) as u8, r.ecx as u8, (r.edx >> 8) as u8, r.edx as u8)
}
/// DOS version, for example (7, 10).
pub fn version() -> (u8, u8) {
    let mut r = RealRegs { eax: 0x3000, ..Default::default() };
    let _ = int21(&mut r);
    (r.eax as u8, (r.eax >> 8) as u8)
}

static MERGE: Global<Option<bool>> = Global::new(None);
/// COMMAND.COM cannot redirect standard error. With `STDERR=OUT` in the environment it goes to standard output.
pub fn output_handle(handle: u16) -> u16 {
    if handle != 2 {
        return handle;
    }
    let merge = MERGE.read().unwrap_or_else(|| {
        let m = crate::env::var(b"STDERR").is_some_and(|v| v.eq_ignore_ascii_case(b"OUT"));
        MERGE.write(Some(m));
        m
    });
    if merge { 1 } else { 2 }
}
/// Text for a console or a file: a line ends with CR LF.
pub fn write_text(handle: u16, text: &[u8]) -> Result<usize> {
    let handle = output_handle(handle);
    let mut first = true;
    for line in text.split(|b| *b == b'\n') {
        if !first {
            write(handle, b"\r\n")?;
        }
        first = false;
        if !line.is_empty() {
            write(handle, line)?;
        }
    }
    Ok(text.len())
}
