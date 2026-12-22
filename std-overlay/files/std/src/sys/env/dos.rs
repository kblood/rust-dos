use crate::collections::BTreeMap;
use crate::ffi::{OsStr, OsString};
use crate::io;
use crate::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use crate::sys::pal::abi;

pub use super::common::Env;

/// A copy: changes stay inside the program. Names are upper case, as DOS keeps them.
static ENV: OnceLock<Mutex<BTreeMap<OsString, OsString>>> = OnceLock::new();

fn text(bytes: &[u8]) -> OsString {
    // SAFETY: any bytes are valid in the byte-based OsStr of this platform.
    unsafe { OsStr::from_encoded_bytes_unchecked(bytes) }.to_os_string()
}

fn map() -> MutexGuard<'static, BTreeMap<OsString, OsString>> {
    ENV.get_or_init(|| {
        let mut len = 0;
        // SAFETY: the environment block lives until exit.
        let block = unsafe {
            let ptr = abi::dosrt_env_block(&mut len);
            crate::slice::from_raw_parts(ptr, len)
        };
        let entries = block.split(|b| *b == 0).filter_map(|e| {
            let eq = e.iter().position(|b| *b == b'=')?;
            (eq > 0).then(|| (text(&e[..eq].to_ascii_uppercase()), text(&e[eq + 1..])))
        });
        Mutex::new(entries.collect())
    })
    .lock()
    .unwrap_or_else(PoisonError::into_inner)
}

pub fn env() -> Env {
    Env::new(map().iter().map(|(k, v)| (k.clone(), v.clone())).collect())
}

pub fn getenv(name: &OsStr) -> Option<OsString> {
    map().get(&name.to_ascii_uppercase()).cloned()
}

pub unsafe fn setenv(name: &OsStr, value: &OsStr) -> io::Result<()> {
    map().insert(name.to_ascii_uppercase(), value.to_os_string());
    Ok(())
}

pub unsafe fn unsetenv(name: &OsStr) -> io::Result<()> {
    map().remove(&name.to_ascii_uppercase());
    Ok(())
}
