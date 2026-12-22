/// DOS has no source of randomness. This mixes the clock, which differs from run to run. Good enough against
/// accidental hash collisions, useless for cryptography.
pub fn fill_bytes(bytes: &mut [u8]) {
    use crate::sync::atomic::{AtomicU64, Ordering};
    use crate::sys::pal::abi;
    static STATE: AtomicU64 = AtomicU64::new(0);
    let mut nanos = 0;
    let time = unsafe { abi::dosrt_unix_time(&mut nanos) ^ (nanos as u64) << 32 ^ abi::dosrt_now_nanos() };
    let mut state = STATE.load(Ordering::Relaxed) ^ time;
    for chunk in bytes.chunks_mut(8) {
        // splitmix64
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        chunk.copy_from_slice(&(z ^ (z >> 31)).to_ne_bytes()[..chunk.len()]);
    }
    STATE.store(state, Ordering::Relaxed);
}
