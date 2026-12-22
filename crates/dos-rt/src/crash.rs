//! CPU faults: print what happened, put the machine back in order, exit with status 134.
use crate::{dos, dpmi, exit};
use core::arch::global_asm;
use core::fmt::Write;

const VECTORS: [(u8, &str); 9] = [
    (0x00, "division by zero"),
    (0x05, "bound check"),
    (0x06, "invalid instruction"),
    (0x07, "no FPU: this build needs one"),
    (0x0A, "invalid task state"),
    (0x0B, "segment not present"),
    (0x0C, "stack fault"),
    (0x0D, "general protection fault"),
    (0x0E, "page fault"),
];

// The host calls the handler on its own locked stack with DS unknown. It saves the frame, points the frame at
// `__dosrt_crashed` on a spare stack and returns, so the report is written from ordinary program context.
// Stack in the common part: EBX EAX DS vector | return EIP CS | error EIP CS EFLAGS ESP SS.
global_asm!(
    // LLVM may use BSWAP even for a 386, which does not have it: do its work here and go on behind it.
    // Stack: 8 registers | DS | return EIP CS | error EIP ... `.byte` because `push ds` would push only 16 bits.
    ".globl __dosrt_fault_0x06",
    "__dosrt_fault_0x06:",
    ".byte 0x1E",
    "pushad",
    "mov ds, word ptr cs:[__dosrt_ds]",
    "mov ebx, [esp + 48]",
    "mov eax, [ebx]",
    "mov ecx, eax",
    "and ecx, 0xF8FF",
    "cmp ecx, 0xC80F",
    "jne 8f",
    "movzx eax, ah",
    "and eax, 7",
    "neg eax",
    "mov edx, [esp + eax * 4 + 28]",
    "xchg dl, dh",
    "rol edx, 16",
    "xchg dl, dh",
    "mov [esp + eax * 4 + 28], edx",
    "add dword ptr [esp + 48], 2",
    "popad",
    ".byte 0x1F",
    "retf",
    "8:",
    "popad",
    ".byte 0x1F",
    "push 6",
    "jmp 9f",
    ".irp n, 0x00,0x05,0x07,0x0A,0x0B,0x0C,0x0D,0x0E",
    ".globl __dosrt_fault_\\n",
    "__dosrt_fault_\\n:",
    "push \\n",
    "jmp 9f",
    ".endr",
    "9:",
    ".byte 0x1E",
    "push eax",
    "push ebx",
    "mov ds, word ptr cs:[__dosrt_ds]",
    "mov ebx, offset __dosrt_fault",
    "mov eax, [esp + 12]",
    "mov [ebx], eax",
    "mov eax, [esp + 24]",
    "mov [ebx + 4], eax",
    "mov eax, [esp + 28]",
    "mov [ebx + 8], eax",
    "mov eax, [esp + 32]",
    "mov [ebx + 12], eax",
    "mov eax, [esp + 40]",
    "mov [ebx + 16], eax",
    "mov dword ptr [esp + 28], offset __dosrt_crashed",
    "mov eax, cs",
    "mov [esp + 32], eax",
    "mov dword ptr [esp + 40], offset __dosrt_crash_stack + 16384",
    "mov eax, dword ptr [__dosrt_ds]",
    "mov [esp + 44], eax",
    "pop ebx",
    "pop eax",
    ".byte 0x1F",
    "add esp, 4",
    "retf",
    "__dosrt_crashed:",
    "mov ds, word ptr cs:[__dosrt_ds]",
    "mov es, word ptr cs:[__dosrt_ds]",
    "cld",
    "pushad",
    "push esp",
    "call {report}",
    "ud2",
    report = sym report,
);

macro_rules! fault_handlers {
    ($($name:ident),*) => {
        unsafe extern "C" { $(fn $name();)* }
        static HANDLERS: [unsafe extern "C" fn(); 9] = [$($name),*];
    };
}
fault_handlers!(
    __dosrt_fault_0x00, __dosrt_fault_0x05, __dosrt_fault_0x06, __dosrt_fault_0x07, __dosrt_fault_0x0A,
    __dosrt_fault_0x0B, __dosrt_fault_0x0C, __dosrt_fault_0x0D, __dosrt_fault_0x0E
);

#[unsafe(no_mangle)]
static mut __dosrt_fault: [u32; 5] = [0; 5];
#[unsafe(no_mangle)]
static mut __dosrt_crash_stack: [u32; 4096] = [0; 4096];

pub(crate) fn init() {
    for ((number, _), handler) in VECTORS.iter().zip(HANDLERS) {
        // SAFETY: the handlers above follow the DPMI rules. A host that refuses just keeps its own report.
        let _ = unsafe { dpmi::set_exception_handler(*number, handler as usize as u32) };
    }
}

extern "C" fn report(regs: &[u32; 8]) -> ! {
    // SAFETY: written by the handler, read once.
    let [vector, error, eip, cs, esp] = unsafe { (&raw const __dosrt_fault).read_volatile() };
    exit::run_cleanups();
    let name = VECTORS.iter().find(|v| v.0 as u32 == vector).map_or("?", |v| v.1);
    let mut out = crate::io::Out(2);
    let _ = writeln!(out, "\nCPU fault {vector:02X}: {name}, error {error:X} at {:04X}:{eip:08X} ESP {esp:08X}", cs & 0xFFFF);
    let [edi, esi, ebp, _, ebx, edx, ecx, eax] = *regs;
    let _ = writeln!(out, "EAX {eax:08X} EBX {ebx:08X} ECX {ecx:08X} EDX {edx:08X}");
    let _ = writeln!(out, "ESI {esi:08X} EDI {edi:08X} EBP {ebp:08X}");
    // Return addresses still on the stack, to look up with `cargo xtask where`.
    let _ = write!(out, "code addresses on the stack:");
    unsafe extern "C" {
        static __image_start: u8;
        static __stack_bottom: u8;
        static __stack_top: u8;
    }
    let (start, bottom, top) =
        (&raw const __image_start as u32, &raw const __stack_bottom as u32, &raw const __stack_top as u32);
    let mut at = esp & !3;
    let mut shown = 0;
    while at >= bottom && at < top && shown < 16 {
        // SAFETY: inside our stack.
        let word = unsafe { (at as *const u32).read_volatile() };
        if word > start && is_code(word) {
            let _ = write!(out, " {word:X}");
            shown += 1;
        }
        at += 4;
    }
    let _ = writeln!(out);
    let _ = dos::commit(1);
    exit::exit(134)
}

/// Whether the bytes before the address look like a call.
fn is_code(address: u32) -> bool {
    unsafe extern "C" {
        static __text_end: u8;
    }
    if address >= &raw const __text_end as u32 {
        return false;
    }
    // SAFETY: inside the image.
    let b = |back: u32| unsafe { ((address - back) as *const u8).read() };
    b(5) == 0xE8 || (b(2) == 0xFF && b(1) & 0x38 == 0x10) || (b(3) == 0xFF && b(2) & 0x38 == 0x10)
}
