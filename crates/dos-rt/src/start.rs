//! The first instructions of the program, and what the go32 stub hands over.
//!
//! The stub (DJGPP's convention, 0x54 bytes of information at `FS:0`) has switched to 32-bit protected mode, loaded
//! the sections and cleared `.bss`. `CS` and `DS` are based at the start of our memory block; `SS` is the stub's own
//! small stack, which we leave at once.
use crate::Global;
use core::arch::global_asm;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StubInfo {
    pub magic: [u8; 16],
    pub size: u32,
    pub min_stack: u32,
    pub memory_handle: u32,
    pub initial_size: u32,
    pub transfer_size: u16,
    pub ds_selector: u16,
    pub ds_segment: u16,
    pub psp_selector: u16,
    pub cs_selector: u16,
    pub env_size: u16,
    pub basename: [u8; 8],
    pub argv0: [u8; 16],
    pub dpmi_server: [u8; 16],
}
const _: () = assert!(size_of::<StubInfo>() == 0x54);

#[unsafe(no_mangle)]
static mut __dosrt_stub_info: core::mem::MaybeUninit<StubInfo> = core::mem::MaybeUninit::uninit();

/// The flat data selector, readable through `CS` from handlers that cannot trust `DS`.
#[unsafe(no_mangle)]
pub static mut __dosrt_ds: u32 = 0;

global_asm!(
    ".section .text.start,\"ax\",@progbits",
    ".globl _start",
    "_start:",
    "cld",
    "mov word ptr [__dosrt_ds], ds",
    "xor esi, esi",
    "mov edi, offset __dosrt_stub_info",
    "mov ecx, 0x54 / 4",
    "2:",
    "mov eax, dword ptr fs:[esi]",
    "mov dword ptr [edi + esi], eax",
    "add esi, 4",
    "loop 2b",
    // Interrupts stay off for the instruction after a load of SS, so ESP follows at once.
    "mov ax, ds",
    "mov es, ax",
    "mov ss, ax",
    "mov esp, offset __stack_top",
    "xor ebp, ebp",
    "call {entry}",
    "ud2",
    ".text",
    entry = sym entry,
);

unsafe extern "C" {
    fn main(argc: i32, argv: *const *const u8) -> i32;
    static __init_array_start: [extern "C" fn(); 0];
    static __init_array_end: [extern "C" fn(); 0];
}

static INFO: Global<Option<StubInfo>> = Global::new(None);

/// What the stub told us. Panics only if called before the program has started, which cannot happen.
pub fn stub_info() -> StubInfo {
    INFO.read().expect("stub info")
}

extern "C" fn entry() -> ! {
    // SAFETY: `_start` has filled the static, and this runs once.
    unsafe {
        INFO.write(Some((*(&raw const __dosrt_stub_info)).assume_init()));
        #[cfg(not(target_abi = "softfloat"))]
        {
            // 53-bit precision, all exceptions masked: `f64` results then match what Rust expects much more closely
            // than the 64-bit default of FNINIT.
            let control: u16 = 0x027F;
            core::arch::asm!("fninit", "fldcw word ptr [{0}]", in(reg) &control);
        }
        crate::dpmi::init();
        crate::crash::init();
        crate::clock::init();
        let mut init = (&raw const __init_array_start).cast::<extern "C" fn()>();
        let end = (&raw const __init_array_end).cast::<extern "C" fn()>();
        while init < end {
            (*init)();
            init = init.add(1);
        }
        let (argc, argv) = crate::env::argv();
        crate::exit::exit(main(argc, argv))
    }
}
