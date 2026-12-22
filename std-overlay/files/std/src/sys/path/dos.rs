use crate::ffi::OsStr;
use crate::path::{Component, Path, PathBuf, Prefix};
use crate::{env, io};

path_separator_bytes!(b'\\', b'/');

pub const HAS_PREFIXES: bool = true;

#[inline]
pub const fn is_verbatim_sep(b: u8) -> bool {
    b == b'\\'
}

/// Drive letters only. Network paths of a redirector are used through a drive letter in DOS.
pub fn parse_prefix(path: &OsStr) -> Option<Prefix<'_>> {
    match path.as_encoded_bytes() {
        [drive, b':', ..] if drive.is_ascii_alphabetic() => Some(Prefix::Disk(drive.to_ascii_uppercase())),
        _ => None,
    }
}

pub(crate) fn is_absolute(path: &Path) -> bool {
    path.has_root() && path.prefix().is_some()
}

/// Joins with the current directory. `D:FILE`, relative to the directory of another drive, is taken from its root.
pub(crate) fn absolute(path: &Path) -> io::Result<PathBuf> {
    if path.as_os_str().is_empty() {
        return Err(io::const_error!(io::ErrorKind::InvalidInput, "cannot make an empty path absolute"));
    }
    let mut out = env::current_dir()?;
    let here = out.prefix();
    if let Some(p @ Prefix::Disk(drive)) = path.prefix()
        && Some(p) != here
    {
        out = PathBuf::from(format!("{}:\\", drive as char));
    }
    for part in path.components() {
        match part {
            Component::Prefix(_) | Component::CurDir => {}
            Component::RootDir => while out.pop() {},
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(name) => out.push(name),
        }
    }
    Ok(out)
}
