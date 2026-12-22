//! `f32` functions on the x87. The fallbacks in `compiler_builtins` are software and several times slower.
//! They are weak, so these win. `f64` keeps the software versions, which are exact to the last bits.
#![cfg(not(target_abi = "softfloat"))]
use core::arch::naked_asm;

unsafe extern "C" {
    safe fn exp2(x: f64) -> f64;
}
/// The software version rounds to `f32` in the middle, which LLVM leaves out on the x87: 2 % wrong for some numbers.
#[unsafe(no_mangle)]
extern "C" fn exp2f(x: f32) -> f32 {
    exp2(x as f64) as f32
}

macro_rules! x87 {
    ($($name:ident($($arg:ident: $ty:ty),*) -> $ret:ty { $($line:literal),* })*) => { $(
        #[unsafe(no_mangle)]
        #[unsafe(naked)]
        extern "C" fn $name($($arg: $ty),*) -> $ret { naked_asm!($($line),*) }
    )* };
}
x87! {
    sinf(x: f32) -> f32 { "fld dword ptr [esp + 4]", "fsin", "ret" }
    cosf(x: f32) -> f32 { "fld dword ptr [esp + 4]", "fcos", "ret" }
    tanf(x: f32) -> f32 { "fld dword ptr [esp + 4]", "fptan", "fstp st(0)", "ret" }
    atanf(x: f32) -> f32 { "fld dword ptr [esp + 4]", "fld1", "fpatan", "ret" }
    atan2f(y: f32, x: f32) -> f32 { "fld dword ptr [esp + 4]", "fld dword ptr [esp + 8]", "fpatan", "ret" }
    sqrtf(x: f32) -> f32 { "fld dword ptr [esp + 4]", "fsqrt", "ret" }
    sqrt(x: f64) -> f64 { "fld qword ptr [esp + 4]", "fsqrt", "ret" }
    // No ln, log2 or exp: MiSTer's z486 computes FYL2X and F2XM1 wrong from the fourth digit.
    // Rounding control: 04 down, 08 up, 0C towards zero, in the high byte of the control word.
    floorf(x: f32) -> f32 { "fld dword ptr [esp + 4]", "sub esp, 8", "fnstcw [esp]", "movzx eax, word ptr [esp]", "and ah, 0xF3", "or ah, 0x04", "mov [esp + 4], eax", "fldcw [esp + 4]", "frndint", "fldcw [esp]", "add esp, 8", "ret" }
    ceilf(x: f32) -> f32 { "fld dword ptr [esp + 4]", "sub esp, 8", "fnstcw [esp]", "movzx eax, word ptr [esp]", "and ah, 0xF3", "or ah, 0x08", "mov [esp + 4], eax", "fldcw [esp + 4]", "frndint", "fldcw [esp]", "add esp, 8", "ret" }
    truncf(x: f32) -> f32 { "fld dword ptr [esp + 4]", "sub esp, 8", "fnstcw [esp]", "movzx eax, word ptr [esp]", "or ah, 0x0C", "mov [esp + 4], eax", "fldcw [esp + 4]", "frndint", "fldcw [esp]", "add esp, 8", "ret" }
    floor(x: f64) -> f64 { "fld qword ptr [esp + 4]", "sub esp, 8", "fnstcw [esp]", "movzx eax, word ptr [esp]", "and ah, 0xF3", "or ah, 0x04", "mov [esp + 4], eax", "fldcw [esp + 4]", "frndint", "fldcw [esp]", "add esp, 8", "ret" }
    ceil(x: f64) -> f64 { "fld qword ptr [esp + 4]", "sub esp, 8", "fnstcw [esp]", "movzx eax, word ptr [esp]", "and ah, 0xF3", "or ah, 0x08", "mov [esp + 4], eax", "fldcw [esp + 4]", "frndint", "fldcw [esp]", "add esp, 8", "ret" }
    trunc(x: f64) -> f64 { "fld qword ptr [esp + 4]", "sub esp, 8", "fnstcw [esp]", "movzx eax, word ptr [esp]", "or ah, 0x0C", "mov [esp + 4], eax", "fldcw [esp + 4]", "frndint", "fldcw [esp]", "add esp, 8", "ret" }
}
