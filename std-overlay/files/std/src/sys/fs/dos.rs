//! Files on FAT drives: names of 8.3 characters, sizes up to 4 GB, one time stamp.
use crate::ffi::{OsStr, OsString};
use crate::fmt;
use crate::fs::TryLockError;
use crate::io::{self, BorrowedCursor, IoSlice, IoSliceMut, SeekFrom};
use crate::path::{Path, PathBuf};
pub use crate::sys::fs::common::{Dir, copy, exists, remove_dir_all};
use crate::sys::pal::{abi, cvt};
use crate::sys::time::SystemTime;
use crate::sys::unsupported;

const READ_ONLY: u8 = 0x01;
const DIRECTORY: u8 = 0x10;

fn bytes(path: &Path) -> (*const u8, usize) {
    let b = path.as_os_str().as_encoded_bytes();
    (b.as_ptr(), b.len())
}

/// An open file; dropping it closes the handle.
pub struct File {
    handle: u16,
    append: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct FileAttr {
    size: u32,
    date: u16,
    time: u16,
    attributes: u8,
}

pub struct ReadDir {
    dir: PathBuf,
    search: [u8; 43],
    next: Option<abi::Entry>,
}

pub struct DirEntry {
    dir: PathBuf,
    entry: abi::Entry,
}

#[derive(Clone, Debug, Default)]
pub struct OpenOptions {
    read: bool,
    write: bool,
    append: bool,
    truncate: bool,
    create: bool,
    create_new: bool,
}

#[derive(Copy, Clone, Debug, Default)]
pub struct FileTimes {}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FilePermissions {
    readonly: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct FileType {
    dir: bool,
}

#[derive(Debug)]
pub struct DirBuilder {}

impl FileAttr {
    fn from_entry(e: &abi::Entry) -> FileAttr {
        FileAttr { size: e.size, date: e.date, time: e.time, attributes: e.attributes }
    }
    pub fn size(&self) -> u64 {
        self.size as u64
    }
    pub fn perm(&self) -> FilePermissions {
        FilePermissions { readonly: self.attributes & READ_ONLY != 0 }
    }
    pub fn file_type(&self) -> FileType {
        FileType { dir: self.attributes & DIRECTORY != 0 }
    }
    pub fn modified(&self) -> io::Result<SystemTime> {
        if self.date == 0 { unsupported() } else { Ok(SystemTime::from_dos(self.date, self.time)) }
    }
    pub fn accessed(&self) -> io::Result<SystemTime> {
        unsupported()
    }
    pub fn created(&self) -> io::Result<SystemTime> {
        unsupported()
    }
}

impl FilePermissions {
    pub fn readonly(&self) -> bool {
        self.readonly
    }
    pub fn set_readonly(&mut self, readonly: bool) {
        self.readonly = readonly;
    }
}

impl FileTimes {
    pub fn set_accessed(&mut self, _t: SystemTime) {}
    pub fn set_modified(&mut self, _t: SystemTime) {}
}

impl FileType {
    pub fn is_dir(&self) -> bool {
        self.dir
    }
    pub fn is_file(&self) -> bool {
        !self.dir
    }
    pub fn is_symlink(&self) -> bool {
        false
    }
}

impl fmt::Debug for ReadDir {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.dir.fmt(f)
    }
}

impl Iterator for ReadDir {
    type Item = io::Result<DirEntry>;

    fn next(&mut self) -> Option<io::Result<DirEntry>> {
        loop {
            let entry = self.next.take()?;
            let mut following = abi::Entry::default();
            // An empty pattern continues the search.
            if unsafe { abi::dosrt_find(crate::ptr::null(), 0, &mut self.search, &mut following) } == 0 {
                self.next = Some(following);
            }
            let entry = DirEntry { dir: self.dir.clone(), entry };
            if !matches!(entry.name(), b"." | b"..") {
                return Some(Ok(entry));
            }
        }
    }
}

impl DirEntry {
    fn name(&self) -> &[u8] {
        &self.entry.name[..self.entry.name_len as usize]
    }
    pub fn path(&self) -> PathBuf {
        self.dir.join(self.file_name())
    }
    pub fn file_name(&self) -> OsString {
        // SAFETY: any bytes are valid in the byte-based OsStr of this platform.
        unsafe { OsStr::from_encoded_bytes_unchecked(self.name()) }.to_os_string()
    }
    pub fn metadata(&self) -> io::Result<FileAttr> {
        Ok(FileAttr::from_entry(&self.entry))
    }
    pub fn file_type(&self) -> io::Result<FileType> {
        Ok(FileAttr::from_entry(&self.entry).file_type())
    }
}

impl OpenOptions {
    pub fn new() -> OpenOptions {
        OpenOptions::default()
    }
    pub fn read(&mut self, read: bool) {
        self.read = read;
    }
    pub fn write(&mut self, write: bool) {
        self.write = write;
    }
    pub fn append(&mut self, append: bool) {
        self.append = append;
    }
    pub fn truncate(&mut self, truncate: bool) {
        self.truncate = truncate;
    }
    pub fn create(&mut self, create: bool) {
        self.create = create;
    }
    pub fn create_new(&mut self, create_new: bool) {
        self.create_new = create_new;
    }
}

impl File {
    pub fn open(path: &Path, opts: &OpenOptions) -> io::Result<File> {
        let write = opts.write || opts.append;
        if !(opts.read || write) || (!write && (opts.create || opts.create_new || opts.truncate)) {
            return Err(io::const_error!(io::ErrorKind::InvalidInput, "invalid combination of open options"));
        }
        let mode = match (opts.read, write) {
            (true, false) => 0,
            (false, _) => 1,
            (true, true) => 2,
        };
        let (ptr, len) = bytes(path);
        let call = |how| cvt(unsafe { abi::dosrt_open(ptr, len, how, mode) });
        let handle = if opts.create_new {
            call(2)?
        } else if opts.create && opts.truncate {
            call(1)?
        } else {
            match call(0) {
                Err(e) if opts.create && e.raw_os_error() == Some(2) => call(2)?,
                other => other?,
            }
        };
        let file = File { handle: handle as u16, append: opts.append };
        if opts.truncate && !opts.create {
            file.truncate(0)?;
        }
        Ok(file)
    }

    pub fn file_attr(&self) -> io::Result<FileAttr> {
        let here = self.tell()?;
        let size = self.seek(SeekFrom::End(0))? as u32;
        self.seek(SeekFrom::Start(here))?;
        let (mut date, mut time) = (0, 0);
        cvt(unsafe { abi::dosrt_file_time(self.handle, &mut date, &mut time) })?;
        Ok(FileAttr { size, date, time, attributes: 0 })
    }

    pub fn fsync(&self) -> io::Result<()> {
        cvt(unsafe { abi::dosrt_commit(self.handle) }).map(drop)
    }
    pub fn datasync(&self) -> io::Result<()> {
        self.fsync()
    }

    // One program runs at a time, so nobody else can hold a lock.
    pub fn lock(&self) -> io::Result<()> {
        Ok(())
    }
    pub fn lock_shared(&self) -> io::Result<()> {
        Ok(())
    }
    pub fn try_lock(&self) -> Result<(), TryLockError> {
        Ok(())
    }
    pub fn try_lock_shared(&self) -> Result<(), TryLockError> {
        Ok(())
    }
    pub fn unlock(&self) -> io::Result<()> {
        Ok(())
    }

    pub fn truncate(&self, size: u64) -> io::Result<()> {
        let here = self.tell()?;
        self.seek(SeekFrom::Start(size))?;
        cvt(unsafe { abi::dosrt_truncate_here(self.handle) })?;
        self.seek(SeekFrom::Start(here)).map(drop)
    }

    pub fn read(&self, buf: &mut [u8]) -> io::Result<usize> {
        cvt(unsafe { abi::dosrt_read(self.handle, buf.as_mut_ptr(), buf.len()) }).map(|n| n as usize)
    }
    pub fn read_vectored(&self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
        io::default_read_vectored(|b| self.read(b), bufs)
    }
    pub fn is_read_vectored(&self) -> bool {
        false
    }
    pub fn read_buf(&self, cursor: BorrowedCursor<'_, u8>) -> io::Result<()> {
        io::default_read_buf(|b| self.read(b), cursor)
    }

    pub fn write(&self, buf: &[u8]) -> io::Result<usize> {
        // Writing no bytes would cut the file off in DOS.
        if buf.is_empty() {
            return Ok(0);
        }
        if self.append {
            self.seek(SeekFrom::End(0))?;
        }
        cvt(unsafe { abi::dosrt_write(self.handle, buf.as_ptr(), buf.len()) }).map(|n| n as usize)
    }
    pub fn write_vectored(&self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        io::default_write_vectored(|b| self.write(b), bufs)
    }
    pub fn is_write_vectored(&self) -> bool {
        false
    }
    pub fn flush(&self) -> io::Result<()> {
        Ok(())
    }

    pub fn seek(&self, pos: SeekFrom) -> io::Result<u64> {
        let (offset, whence) = match pos {
            SeekFrom::Start(n) => (n as i64, 0),
            SeekFrom::Current(n) => (n, 1),
            SeekFrom::End(n) => (n, 2),
        };
        // Offsets from the start are unsigned in DOS, the others signed.
        let fits = if whence == 0 { u32::try_from(offset).is_ok() } else { i32::try_from(offset).is_ok() };
        if !fits {
            return Err(io::const_error!(io::ErrorKind::InvalidInput, "DOS files end at 4 GB"));
        }
        let mut position = 0;
        cvt(unsafe { abi::dosrt_seek(self.handle, offset as i32, whence, &mut position) })?;
        Ok(position as u64)
    }
    pub fn size(&self) -> Option<io::Result<u64>> {
        None
    }
    pub fn tell(&self) -> io::Result<u64> {
        self.seek(SeekFrom::Current(0))
    }

    pub fn duplicate(&self) -> io::Result<File> {
        let handle = cvt(unsafe { abi::dosrt_duplicate(self.handle) })? as u16;
        Ok(File { handle, append: self.append })
    }
    /// DOS keeps attributes with the name, not with an open file.
    pub fn set_permissions(&self, _perm: FilePermissions) -> io::Result<()> {
        Ok(())
    }
    pub fn set_times(&self, _times: FileTimes) -> io::Result<()> {
        unsupported()
    }
}

impl Drop for File {
    fn drop(&mut self) {
        unsafe { abi::dosrt_close(self.handle) };
    }
}

impl fmt::Debug for File {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("File").field("handle", &self.handle).finish()
    }
}

impl DirBuilder {
    pub fn new() -> DirBuilder {
        DirBuilder {}
    }
    pub fn mkdir(&self, p: &Path) -> io::Result<()> {
        let (ptr, len) = bytes(p);
        match cvt(unsafe { abi::dosrt_mkdir(ptr, len) }) {
            // DOS says "access denied" for a directory that is already there.
            Err(e) if e.raw_os_error() == Some(5) && stat(p).is_ok() => Err(io::Error::from_raw_os_error(80)),
            other => other.map(drop),
        }
    }
}

fn find(pattern: &Path, search: &mut [u8; 43]) -> io::Result<abi::Entry> {
    let (ptr, len) = bytes(pattern);
    let mut entry = abi::Entry::default();
    cvt(unsafe { abi::dosrt_find(ptr, len, search, &mut entry) })?;
    Ok(entry)
}

pub fn readdir(p: &Path) -> io::Result<ReadDir> {
    let mut search = [0; 43];
    let next = match find(&p.join("*.*"), &mut search) {
        Ok(entry) => Some(entry),
        // 18, "no more files": an empty root directory.
        Err(e) if e.raw_os_error() == Some(18) => None,
        Err(e) => return Err(e),
    };
    Ok(ReadDir { dir: p.to_path_buf(), search, next })
}

pub fn unlink(p: &Path) -> io::Result<()> {
    let (ptr, len) = bytes(p);
    cvt(unsafe { abi::dosrt_unlink(ptr, len) }).map(drop)
}

/// Replaces the target, as on other systems. DOS itself refuses, so the old file goes first.
pub fn rename(old: &Path, new: &Path) -> io::Result<()> {
    let ((a, a_len), (b, b_len)) = (bytes(old), bytes(new));
    let call = || cvt(unsafe { abi::dosrt_rename(a, a_len, b, b_len) }).map(drop);
    match call() {
        Err(e)
            if matches!(e.raw_os_error(), Some(5 | 80))
                && stat(old).is_ok()
                && stat(new).is_ok_and(|n| !n.file_type().is_dir()) =>
        {
            unlink(new)?;
            call()
        }
        other => other,
    }
}

pub fn set_perm(p: &Path, perm: FilePermissions) -> io::Result<()> {
    let (ptr, len) = bytes(p);
    cvt(unsafe { abi::dosrt_set_attributes(ptr, len, if perm.readonly { READ_ONLY } else { 0 }) }).map(drop)
}
pub fn set_perm_nofollow(p: &Path, perm: FilePermissions) -> io::Result<()> {
    set_perm(p, perm)
}
pub fn set_times(_p: &Path, _times: FileTimes) -> io::Result<()> {
    unsupported()
}
pub fn set_times_nofollow(_p: &Path, _times: FileTimes) -> io::Result<()> {
    unsupported()
}

pub fn rmdir(p: &Path) -> io::Result<()> {
    let (ptr, len) = bytes(p);
    cvt(unsafe { abi::dosrt_rmdir(ptr, len) }).map(drop)
}

// FAT has no links.
pub fn readlink(_p: &Path) -> io::Result<PathBuf> {
    unsupported()
}
pub fn symlink(_original: &Path, _link: &Path) -> io::Result<()> {
    unsupported()
}
pub fn link(_src: &Path, _dst: &Path) -> io::Result<()> {
    unsupported()
}

pub fn stat(p: &Path) -> io::Result<FileAttr> {
    let mut search = [0; 43];
    let Some(name) = p.file_name() else {
        // A root, `.` or `..`: there is no entry to look at, so see whether it can be listed.
        readdir(p)?;
        return Ok(FileAttr { size: 0, date: 0, time: 0, attributes: DIRECTORY });
    };
    if name.as_encoded_bytes().iter().any(|b| matches!(b, b'*' | b'?')) {
        return Err(io::Error::from_raw_os_error(2));
    }
    // Rebuilding the path drops a separator at the end, which DOS would not accept.
    match find(&p.with_file_name(name), &mut search) {
        Ok(entry) => Ok(FileAttr::from_entry(&entry)),
        Err(e) if e.raw_os_error() == Some(18) => Err(io::Error::from_raw_os_error(2)),
        Err(e) => Err(e),
    }
}
pub fn lstat(p: &Path) -> io::Result<FileAttr> {
    stat(p)
}

pub fn canonicalize(p: &Path) -> io::Result<PathBuf> {
    stat(p)?;
    crate::path::absolute(p)
}
