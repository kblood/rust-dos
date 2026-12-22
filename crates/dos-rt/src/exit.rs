//! Leaving the program. Whoever hooks a vector or changes the video mode registers how to undo it.
use crate::Global;

static CLEANUPS: Global<[Option<fn()>; 16]> = Global::new([None; 16]);
static COUNT: Global<usize> = Global::new(0);

/// Runs `f` when the program ends, also after a panic or a CPU fault. Last registered runs first, and each only once.
pub fn on_exit(f: fn()) {
    let n = COUNT.read();
    // SAFETY: one thread, copied out.
    if unsafe { *CLEANUPS.get() }[..n].iter().flatten().any(|&g| core::ptr::fn_addr_eq(f, g)) {
        return;
    }
    assert!(n < 16, "too many exit handlers");
    // SAFETY: one thread, index checked.
    unsafe { (*CLEANUPS.get())[n] = Some(f) };
    COUNT.write(n + 1);
}

pub fn run_cleanups() {
    while COUNT.read() > 0 {
        let n = COUNT.read() - 1;
        COUNT.write(n);
        // SAFETY: as above.
        if let Some(f) = unsafe { (*CLEANUPS.get())[n].take() } {
            f();
        }
    }
}

pub fn exit(code: i32) -> ! {
    run_cleanups();
    // SAFETY: ends the process; the DPMI host frees memory and descriptors.
    unsafe { core::arch::asm!("int 0x21", "ud2", in("eax") 0x4C00 | (code as u32 & 0xFF), options(noreturn)) }
}
