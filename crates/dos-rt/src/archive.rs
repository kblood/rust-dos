//! One file that looks like a folder. Names of 8.3 characters are too short for many programs' data, so
//! `cargo xtask archive` puts a folder into one file, and [`mount`] shows it at a place where std's file calls find it.
//! Read only. Names keep their case and are found in any case.
//!
//! The file: `DOSPACK1`, number of files, bytes of index; the index sorted by name in capitals, each file `offset, size,
//! length of name, name` with `\` between folders; then the data. All numbers are little-endian `u32`, the length a byte.
use crate::dos::{self, DosError, Entry, Result, Search};
use crate::{Global, env, heap};

pub const MAGIC: &[u8; 8] = b"DOSPACK1";
/// Handles from here on belong to files of the archive. DOS itself stays far below.
const FIRST: u16 = 0x4000;
const PLACES: usize = 16;
const PATH: usize = 200;

struct Archive {
    handle: u16,
    /// Where the open file stands, so that reading on needs no seek.
    at: u32,
    index: &'static [u8],
    stamp: (u16, u16),
    /// The folder it stands for, in full and in capitals: `C:\GAME\ASSETS`.
    folder: Path,
    open: [Option<Open>; PLACES],
}
#[derive(Clone, Copy)]
struct Open {
    file: File,
    at: u32,
}
#[derive(Clone, Copy)]
struct File {
    offset: u32,
    size: u32,
    name: &'static [u8],
}
static ARCHIVE: Global<Option<Archive>> = Global::new(None);

fn archive() -> Option<&'static mut Archive> {
    // SAFETY: one thread; no reference outlives the call that asked for it.
    unsafe { (*ARCHIVE.get()).as_mut() }
}

/// A path in full and in capitals, without `.` and `..`.
#[derive(Clone, Copy)]
struct Path {
    text: [u8; PATH],
    len: usize,
}
impl Path {
    fn bytes(&self) -> &[u8] {
        &self.text[..self.len]
    }
    fn push(&mut self, part: &[u8]) -> Option<()> {
        match part {
            b"" | b"." => {}
            // Never above the drive.
            b".." => self.len = self.bytes().iter().rposition(|b| *b == b'\\').unwrap_or(self.len),
            _ => {
                let end = self.len + 1 + part.len();
                let room = self.text.get_mut(self.len..end)?;
                room[0] = b'\\';
                room[1..].copy_from_slice(part);
                room.make_ascii_uppercase();
                self.len = end;
            }
        }
        Some(())
    }
    /// `start` is what a path without a drive or a leading separator counts from.
    fn new(path: &[u8], start: &[u8]) -> Option<Path> {
        let mut out = Path { text: [0; PATH], len: 0 };
        let (drive, rest) = match path {
            [d, b':', rest @ ..] => (*d, rest),
            _ => (*start.first()?, path),
        };
        out.text[..2].copy_from_slice(&[drive.to_ascii_uppercase(), b':']);
        out.len = 2;
        let separator = |b: &u8| matches!(b, b'\\' | b'/');
        if !rest.first().is_some_and(separator) && start.len() > 2 && start[0].eq_ignore_ascii_case(&drive) {
            start[2..].split(separator).try_for_each(|p| out.push(p))?;
        }
        rest.split(separator).try_for_each(|p| out.push(p))?;
        Some(out)
    }
    fn here(path: &[u8]) -> Option<Path> {
        let mut here = [0; 80];
        let n = dos::current_dir(&mut here).ok()?;
        Path::new(path, &here[..n])
    }
}

struct Files(&'static [u8]);
impl Iterator for Files {
    type Item = File;
    fn next(&mut self) -> Option<File> {
        let word = |at: usize| Some(u32::from_le_bytes(self.0.get(at..at + 4)?.try_into().ok()?));
        let (offset, size, len) = (word(0)?, word(4)?, *self.0.get(8)? as usize);
        let name = self.0.get(9..9 + len)?;
        self.0 = &self.0[9 + len..];
        Some(File { offset, size, name })
    }
}

/// What follows `folder\` in `name`. An empty folder is the archive's own.
fn below<'a>(name: &'a [u8], folder: &[u8]) -> Option<&'a [u8]> {
    if folder.is_empty() {
        return Some(name);
    }
    let (head, rest) = name.split_at_checked(folder.len())?;
    (head.eq_ignore_ascii_case(folder) && rest.first() == Some(&b'\\')).then(|| &rest[1..])
}

impl Archive {
    /// The name inside the archive, if the path leads there.
    fn inside<'a>(&self, path: &'a Path) -> Option<&'a [u8]> {
        if path.bytes() == self.folder.bytes() { Some(b"") } else { below(path.bytes(), self.folder.bytes()) }
    }
    fn file(&self, name: &[u8]) -> Option<File> {
        Files(self.index).find(|f| f.name.eq_ignore_ascii_case(name))
    }
    fn is_folder(&self, name: &[u8]) -> bool {
        Files(self.index).any(|f| below(f.name, name).is_some())
    }
    fn entry(&self, name: &[u8], size: u32, attributes: u8) -> Entry {
        let mut e = Entry { size, attributes, date: self.stamp.0, time: self.stamp.1, ..Default::default() };
        let n = name.len().min(e.name.len());
        e.name[..n].copy_from_slice(&name[..n]);
        e.name_len = n as u8;
        e
    }
    /// The `n`th thing in a folder. Files of one folder stand together, so a folder is new when the file before was not in it.
    fn nth(&self, folder: &[u8], n: u32) -> Option<Entry> {
        let mut last: &[u8] = b"";
        let mut things = Files(self.index).filter_map(|f| below(f.name, folder).map(|rest| (f, rest))).filter_map(|(f, rest)| {
            let part = rest.split(|b| *b == b'\\').next()?;
            if part.len() == rest.len() {
                return Some(self.entry(part, f.size, 1));
            }
            let new = !last.eq_ignore_ascii_case(part);
            last = part;
            new.then(|| self.entry(part, 0, 0x10))
        });
        things.nth(n as usize)
    }
}

/// Shows the archive `file` as `folder`; both count from the folder of the program. One archive at a time.
pub fn mount(file: &[u8], folder: &[u8]) -> Result<()> {
    let program = env::program_path();
    let home = &program[..program.iter().rposition(|b| *b == b'\\').unwrap_or(0)];
    let (file, folder) = (Path::new(file, home).ok_or(DosError(3))?, Path::new(folder, home).ok_or(DosError(3))?);
    if archive().is_some() {
        return Err(DosError(80));
    }
    let handle = dos::open(file.bytes(), 0)?;
    let index = read_index(handle).inspect_err(|_| {
        let _ = dos::close(handle);
    })?;
    let stamp = dos::file_time(handle).unwrap_or_default();
    // SAFETY: one thread, and nobody holds a reference.
    unsafe { *ARCHIVE.get() = Some(Archive { handle, at: u32::MAX, index, stamp, folder, open: [None; PLACES] }) };
    Ok(())
}

fn read_index(handle: u16) -> Result<&'static [u8]> {
    // 13: invalid data.
    let mut head = [0; 16];
    if dos::read(handle, &mut head)? != 16 || head[..8] != *MAGIC {
        return Err(DosError(13));
    }
    let len = u32::from_le_bytes([head[12], head[13], head[14], head[15]]) as usize;
    // SAFETY: a fresh block that is never given back.
    let index = unsafe {
        let p = heap::alloc(len.max(1), 1);
        if p.is_null() {
            return Err(DosError(8));
        }
        p.write_bytes(0, len);
        core::slice::from_raw_parts_mut(p, len)
    };
    if dos::read(handle, index)? == len { Ok(index) } else { Err(DosError(13)) }
}

// What the interface for std asks before it asks DOS. `None`: not ours.

pub(crate) fn open(path: &[u8], write: bool) -> Option<Result<u16>> {
    let a = archive()?;
    let path = Path::here(path)?;
    let file = a.file(a.inside(&path)?)?;
    Some(match a.open.iter().position(Option::is_none) {
        _ if write => Err(DosError(5)),
        None => Err(DosError(4)),
        Some(place) => {
            a.open[place] = Some(Open { file, at: 0 });
            Ok(FIRST + place as u16)
        }
    })
}
fn place(handle: u16) -> Option<Result<(&'static mut Archive, usize, Open)>> {
    let place = handle.checked_sub(FIRST)? as usize;
    let a = archive()?;
    Some(a.open.get(place).copied().flatten().map(|o| (a, place, o)).ok_or(DosError(6)))
}
pub(crate) fn close(handle: u16) -> Option<Result<()>> {
    Some(place(handle)?.map(|(a, place, _)| a.open[place] = None))
}
pub(crate) fn duplicate(handle: u16) -> Option<Result<u16>> {
    Some(place(handle)?.and_then(|(a, _, open)| {
        let free = a.open.iter().position(Option::is_none).ok_or(DosError(4))?;
        a.open[free] = Some(open);
        Ok(FIRST + free as u16)
    }))
}
pub(crate) fn file_time(handle: u16) -> Option<Result<(u16, u16)>> {
    Some(place(handle)?.map(|(a, ..)| a.stamp))
}
pub(crate) fn read(handle: u16, out: &mut [u8]) -> Option<Result<usize>> {
    Some(place(handle)?.and_then(|(a, place, open)| {
        let want = out.len().min(open.file.size.saturating_sub(open.at) as usize);
        let from = open.file.offset + open.at;
        if want == 0 {
            return Ok(0);
        }
        if a.at != from {
            a.at = u32::MAX;
            dos::seek(a.handle, from as i32, 0)?;
        }
        let got = dos::read(a.handle, &mut out[..want])?;
        a.at = from + got as u32;
        a.open[place] = Some(Open { at: open.at + got as u32, ..open });
        Ok(got)
    }))
}
pub(crate) fn seek(handle: u16, offset: i32, whence: u8) -> Option<Result<u32>> {
    Some(place(handle)?.and_then(|(a, place, open)| {
        let to = match whence {
            0 => offset as u32 as i64,
            1 => open.at as i64 + offset as i64,
            _ => open.file.size as i64 + offset as i64,
        };
        let at = u32::try_from(to).map_err(|_| DosError(25))?;
        a.open[place] = Some(Open { at, ..open });
        Ok(at)
    }))
}

const OURS: &[u8; 5] = b"\xFFpack";
/// `pattern` is a name or ends in `*.*`. The search record then holds a mark, how far it is, and the folder's first file.
pub(crate) fn find_first(pattern: &[u8], search: &mut Search) -> Option<Result<Entry>> {
    let a = archive()?;
    let path = Path::here(pattern)?;
    let name = a.inside(&path)?;
    if let Some(folder) = name.strip_suffix(b"*.*") {
        let folder = folder.strip_suffix(b"\\").unwrap_or(folder);
        let first = Files(a.index).position(|f| below(f.name, folder).is_some())?;
        let entry = a.nth(folder, 0)?;
        search.0[..5].copy_from_slice(OURS);
        search.0[5..9].copy_from_slice(&1u32.to_le_bytes());
        search.0[9..13].copy_from_slice(&(first as u32).to_le_bytes());
        search.0[13] = folder.len() as u8;
        return Some(Ok(entry));
    }
    let last = name.rsplit(|b| *b == b'\\').next()?;
    match a.file(name) {
        Some(f) => Some(Ok(a.entry(f.name.rsplit(|b| *b == b'\\').next()?, f.size, 1))),
        None => a.is_folder(name).then(|| Ok(a.entry(last, 0, 0x10))),
    }
}
pub(crate) fn find_next(search: &mut Search) -> Option<Result<Entry>> {
    search.0.starts_with(OURS).then(|| {
        let word = |at: usize| u32::from_le_bytes([search.0[at], search.0[at + 1], search.0[at + 2], search.0[at + 3]]);
        let (n, first, len) = (word(5), word(9), search.0[13] as usize);
        // 18: no more files.
        let a = archive().ok_or(DosError(18))?;
        let folder = &Files(a.index).nth(first as usize).ok_or(DosError(18))?.name[..len];
        let entry = a.nth(folder, n).ok_or(DosError(18))?;
        search.0[5..9].copy_from_slice(&(n + 1).to_le_bytes());
        Ok(entry)
    })
}
