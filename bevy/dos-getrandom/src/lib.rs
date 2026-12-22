//! Random numbers for `getrandom` from std's hash keys, which come from the clock on DOS. Fine for identifiers such as
//! asset ids. **Never for keys or passwords:** DOS has no source of real randomness.
use std::hash::{BuildHasher, RandomState};

#[unsafe(no_mangle)]
unsafe extern "Rust" fn __getrandom_v03_custom(dest: *mut u8, len: usize) -> Result<(), getrandom::Error> {
    let dest = unsafe {
        // The buffer may be uninitialised, so it is written before a slice is made of it.
        dest.write_bytes(0, len);
        core::slice::from_raw_parts_mut(dest, len)
    };
    for (i, chunk) in dest.chunks_mut(8).enumerate() {
        chunk.copy_from_slice(&RandomState::new().hash_one(i).to_ne_bytes()[..chunk.len()]);
    }
    Ok(())
}
