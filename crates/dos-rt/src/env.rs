//! Command line and environment, both from the program segment prefix.
use crate::{Global, dpmi, start::stub_info};

const MAX_ARGS: usize = 64;
static ARGV: Global<[*const u8; MAX_ARGS + 1]> = Global::new([core::ptr::null(); MAX_ARGS + 1]);
static TEXT: Global<[u8; 512]> = Global::new([0; 512]);

fn psp() -> *mut u8 {
    dpmi::linear_to_ptr(dpmi::segment_base(stub_info().psp_selector).unwrap_or(0))
}

/// The environment block: `NAME=value` strings, each ended by a zero.
pub fn block() -> &'static [u8] {
    // SAFETY: the host replaced the segment at PSP:2Ch with a selector; the block stays valid until exit.
    unsafe {
        let selector = psp().add(0x2C).cast::<u16>().read_unaligned();
        if selector == 0 {
            return &[];
        }
        let Ok(base) = dpmi::segment_base(selector) else { return &[] };
        let start = dpmi::linear_to_ptr(base);
        let mut len = 0;
        while len < 32768 && (*start.add(len) != 0 || *start.add(len + 1) != 0) {
            len += 1;
        }
        core::slice::from_raw_parts(start, len + 1)
    }
}

/// Full path of the program, which DOS 3 and later put after the environment.
pub fn program_path() -> &'static [u8] {
    let env = block();
    if env.is_empty() {
        return b"PROGRAM.EXE";
    }
    // SAFETY: after the closing zero come a word (1) and the path.
    unsafe {
        let p = env.as_ptr().add(env.len() + 1 + 2);
        let mut len = 0;
        while len < 128 && *p.add(len) != 0 {
            len += 1;
        }
        core::slice::from_raw_parts(p, len)
    }
}

pub(crate) fn argv() -> (i32, *const *const u8) {
    // SAFETY: called once at start; the statics are ours alone.
    unsafe {
        let text = &mut *TEXT.get();
        let argv = &mut *ARGV.get();
        let mut end = 0;
        let mut argc = 0;
        let mut push = |bytes: &mut dyn Iterator<Item = u8>| {
            argv[argc] = text.as_ptr().add(end);
            for b in bytes {
                text[end] = b;
                end += 1;
            }
            end += 1;
            argc += 1;
        };
        push(&mut program_path().iter().copied());
        let len = (*psp().add(0x80) as usize).min(126);
        let tail = core::slice::from_raw_parts(psp().add(0x81), len);
        // Blanks separate, double quotes keep blanks together.
        let mut i = 0;
        while i < len {
            if tail[i] <= b' ' {
                i += 1;
                continue;
            }
            let start = i;
            let mut quoted = false;
            while i < len && (quoted || tail[i] > b' ') {
                quoted ^= tail[i] == b'"';
                i += 1;
            }
            push(&mut tail[start..i].iter().copied().filter(|b| *b != b'"'));
        }
        (argc as i32, argv.as_ptr())
    }
}

pub fn var(name: &[u8]) -> Option<&'static [u8]> {
    block().split(|b| *b == 0).find_map(|e| {
        let eq = e.iter().position(|b| *b == b'=')?;
        e[..eq].eq_ignore_ascii_case(name).then(|| &e[eq + 1..])
    })
}
