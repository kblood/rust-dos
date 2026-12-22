//! `memcpy` and `memset` with the string instructions, which are the right choice from the 386 to the Pentium II.
//! The versions in `compiler_builtins` are weak, so these win.
use core::arch::naked_asm;
use core::ffi::c_void;

#[unsafe(no_mangle)]
#[unsafe(naked)]
unsafe extern "C" fn memcpy(to: *mut c_void, from: *const c_void, n: usize) -> *mut c_void {
    naked_asm!(
        "push esi",
        "push edi",
        "mov edi, [esp + 12]",
        "mov esi, [esp + 16]",
        "mov ecx, [esp + 20]",
        "mov eax, edi",
        "cmp ecx, 16",
        "jb 3f",
        "mov edx, ecx",
        "mov ecx, edi",
        "neg ecx",
        "and ecx, 3",
        "sub edx, ecx",
        "rep movsb",
        "mov ecx, edx",
        "shr ecx, 2",
        "rep movsd",
        "mov ecx, edx",
        "and ecx, 3",
        "3:",
        "rep movsb",
        "pop edi",
        "pop esi",
        "ret",
    )
}

#[unsafe(no_mangle)]
#[unsafe(naked)]
unsafe extern "C" fn memset(to: *mut c_void, value: i32, n: usize) -> *mut c_void {
    naked_asm!(
        "push edi",
        "mov edi, [esp + 8]",
        "movzx eax, byte ptr [esp + 12]",
        "mov ecx, [esp + 16]",
        "imul eax, eax, 0x01010101",
        "cmp ecx, 16",
        "jb 3f",
        "mov edx, ecx",
        "mov ecx, edi",
        "neg ecx",
        "and ecx, 3",
        "sub edx, ecx",
        "rep stosb",
        "mov ecx, edx",
        "shr ecx, 2",
        "rep stosd",
        "mov ecx, edx",
        "and ecx, 3",
        "3:",
        "rep stosb",
        "mov eax, [esp + 8]",
        "pop edi",
        "ret",
    )
}
