use crate::ffi::{OsStr, OsString};
use crate::path::{Path, PathBuf};
use crate::sys::pal::{abi, cvt};
use crate::{env, fmt, io};

fn from_bytes(bytes: &[u8]) -> OsString {
    // SAFETY: any bytes are valid in the byte-based OsStr of this platform.
    unsafe { OsStr::from_encoded_bytes_unchecked(bytes) }.to_os_string()
}

pub fn getcwd() -> io::Result<PathBuf> {
    let mut out = [0; 80];
    let len = cvt(unsafe { abi::dosrt_current_dir(&mut out) })?;
    Ok(from_bytes(&out[..len as usize]).into())
}

pub fn chdir(path: &Path) -> io::Result<()> {
    let p = path.as_os_str().as_encoded_bytes();
    cvt(unsafe { abi::dosrt_chdir(p.as_ptr(), p.len()) }).map(drop)
}

pub struct SplitPaths<'a>(crate::slice::Split<'a, u8, fn(&u8) -> bool>);

pub fn split_paths(unparsed: &OsStr) -> SplitPaths<'_> {
    fn is_separator(b: &u8) -> bool {
        *b == b';'
    }
    SplitPaths(unparsed.as_encoded_bytes().split(is_separator as fn(&u8) -> bool))
}

impl<'a> Iterator for SplitPaths<'a> {
    type Item = PathBuf;
    fn next(&mut self) -> Option<PathBuf> {
        self.0.next().map(|p| from_bytes(p).into())
    }
}

#[derive(Debug)]
pub struct JoinPathsError;

pub fn join_paths<I, T>(paths: I) -> Result<OsString, JoinPathsError>
where
    I: Iterator<Item = T>,
    T: AsRef<OsStr>,
{
    let mut out = OsString::new();
    for (i, path) in paths.enumerate() {
        let path = path.as_ref();
        if path.as_encoded_bytes().contains(&b';') {
            return Err(JoinPathsError);
        }
        if i > 0 {
            out.push(";");
        }
        out.push(path);
    }
    Ok(out)
}

impl fmt::Display for JoinPathsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        "path segment contains separator `;`".fmt(f)
    }
}

impl crate::error::Error for JoinPathsError {}

pub fn current_exe() -> io::Result<PathBuf> {
    env::args_os().next().map(PathBuf::from).ok_or(io::Error::UNSUPPORTED_PLATFORM)
}

pub fn temp_dir() -> PathBuf {
    env::var_os("TEMP").or_else(|| env::var_os("TMP")).map_or_else(|| PathBuf::from("."), PathBuf::from)
}

pub fn home_dir() -> Option<PathBuf> {
    env::var_os("HOME").map(PathBuf::from)
}
