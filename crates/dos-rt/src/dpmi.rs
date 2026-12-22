//! The DPMI host (CWSDPMI, HDPMI32, a Windows DOS box): INT 31h.
use crate::Global;
use crate::start::stub_info;
use core::arch::global_asm;

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Regs {
    pub eax: u32,
    pub ebx: u32,
    pub ecx: u32,
    pub edx: u32,
    pub esi: u32,
    pub edi: u32,
    pub flags: u32,
}

/// The register block of DPMI 0300h, for calling real-mode interrupts.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct RealRegs {
    pub edi: u32,
    pub esi: u32,
    pub ebp: u32,
    pub reserved: u32,
    pub ebx: u32,
    pub edx: u32,
    pub ecx: u32,
    pub eax: u32,
    pub flags: u16,
    pub es: u16,
    pub ds: u16,
    pub fs: u16,
    pub gs: u16,
    pub ip: u16,
    pub cs: u16,
    pub sp: u16,
    pub ss: u16,
}
impl RealRegs {
    pub fn carry(&self) -> bool {
        self.flags & 1 != 0
    }
}

unsafe extern "C" {
    fn __dosrt_int31(regs: *mut Regs);
}
global_asm!(
    ".globl __dosrt_int31",
    "__dosrt_int31:",
    "pushad",
    "mov ebp, [esp + 36]",
    "mov eax, [ebp]",
    "mov ebx, [ebp + 4]",
    "mov ecx, [ebp + 8]",
    "mov edx, [ebp + 12]",
    "mov esi, [ebp + 16]",
    "mov edi, [ebp + 20]",
    "push ebp",
    "int 0x31",
    "pop ebp",
    "mov [ebp], eax",
    "mov [ebp + 4], ebx",
    "mov [ebp + 8], ecx",
    "mov [ebp + 12], edx",
    "mov [ebp + 16], esi",
    "mov [ebp + 20], edi",
    "pushfd",
    "pop dword ptr [ebp + 24]",
    "popad",
    "ret",
);

/// One DPMI call. `Err` carries AX, the DPMI 1.0 error code (0.9 hosts leave the function number there).
///
/// # Safety
/// The function can do anything to the memory and descriptors of this program.
pub unsafe fn int31(regs: &mut Regs) -> Result<(), u16> {
    unsafe { __dosrt_int31(regs) };
    if regs.flags & 1 != 0 { Err(regs.eax as u16) } else { Ok(()) }
}

/// Linear address of offset 0 of our data segment.
static BASE: Global<u32> = Global::new(0);

pub(crate) unsafe fn init() {
    unsafe {
        let ds = crate::start::__dosrt_ds & 0xFFFF;
        BASE.write(segment_base(ds as u16).expect("DPMI 0006h"));
        // Memory from DPMI and the first megabyte lie outside our block. Raising the limit to 4 GB makes every linear
        // address reachable with an ordinary 32-bit pointer, `linear - base`, wrapping.
        let mut r = Regs { eax: 0x0008, ebx: ds, ecx: 0xFFFF, edx: 0xFFFF, ..Default::default() };
        int31(&mut r).expect("DPMI 0008h: this host does not allow near pointers");
        core::arch::asm!("mov ds, {0:x}", "mov es, {0:x}", "mov ss, {0:x}", in(reg) ds);
    }
}

/// Linear base address of a selector.
pub fn segment_base(selector: u16) -> Result<u32, u16> {
    let mut r = Regs { eax: 0x0006, ebx: selector as u32, ..Default::default() };
    // SAFETY: only reads a descriptor.
    unsafe { int31(&mut r)? };
    Ok((r.ecx & 0xFFFF) << 16 | (r.edx & 0xFFFF))
}

/// The pointer that reaches a linear address.
#[inline]
pub fn linear_to_ptr(linear: u32) -> *mut u8 {
    core::ptr::with_exposed_provenance_mut(linear.wrapping_sub(BASE.read()) as usize)
}
#[inline]
pub fn ptr_to_linear<T>(ptr: *const T) -> u32 {
    (ptr.expose_provenance() as u32).wrapping_add(BASE.read())
}
/// The pointer that reaches a real-mode address in the first megabyte.
#[inline]
pub fn real_ptr(segment: u16, offset: u16) -> *mut u8 {
    linear_to_ptr(((segment as u32) << 4) + offset as u32)
}

/// Calls a real-mode interrupt handler (BIOS, DOS, mouse driver, VESA).
///
/// # Safety
/// The real-mode code gets whatever pointers `regs` holds.
pub unsafe fn real_int(number: u8, regs: &mut RealRegs) -> Result<(), u16> {
    let mut r = Regs {
        eax: 0x0300,
        ebx: number as u32,
        edi: (regs as *mut RealRegs).expose_provenance() as u32,
        ..Default::default()
    };
    unsafe { int31(&mut r) }
}

/// A block of linear memory: (linear address, handle).
pub fn alloc_linear(size: u32) -> Option<(u32, u32)> {
    // CWSDPMI promises any amount and ends the program when the pages run out, so ask first.
    if size > free_memory() {
        return None;
    }
    let mut r = Regs { eax: 0x0501, ebx: size >> 16, ecx: size & 0xFFFF, ..Default::default() };
    // SAFETY: asks for new memory only.
    unsafe { int31(&mut r).ok()? };
    let linear = (r.ebx & 0xFFFF) << 16 | (r.ecx & 0xFFFF);
    let handle = (r.esi & 0xFFFF) << 16 | (r.edi & 0xFFFF);
    Some((linear, handle))
}

/// Maps physical memory above 1 MB (a linear frame buffer) and returns its linear address.
///
/// # Safety
/// The range must be device memory the program may use.
pub unsafe fn map_physical(address: u32, size: u32) -> Result<u32, u16> {
    let mut r = Regs {
        eax: 0x0800,
        ebx: address >> 16,
        ecx: address & 0xFFFF,
        esi: size >> 16,
        edi: size & 0xFFFF,
        ..Default::default()
    };
    unsafe { int31(&mut r)? };
    Ok((r.ebx & 0xFFFF) << 16 | (r.ecx & 0xFFFF))
}

/// Keeps memory from being paged out, which interrupt handlers need.
pub fn lock(ptr: *const u8, size: u32) -> Result<(), u16> {
    let linear = ptr_to_linear(ptr);
    let mut r = Regs {
        eax: 0x0600,
        ebx: linear >> 16,
        ecx: linear & 0xFFFF,
        esi: size >> 16,
        edi: size & 0xFFFF,
        ..Default::default()
    };
    // SAFETY: only pins pages.
    unsafe { int31(&mut r) }
}

/// Protected-mode interrupt vector as (selector, offset).
pub fn interrupt_vector(number: u8) -> Result<(u16, u32), u16> {
    let mut r = Regs { eax: 0x0204, ebx: number as u32, ..Default::default() };
    // SAFETY: only reads.
    unsafe { int31(&mut r)? };
    Ok((r.ecx as u16, r.edx))
}
/// # Safety
/// `vector` must be a handler that is locked and ends with `iretd`.
pub unsafe fn set_interrupt_vector(number: u8, vector: (u16, u32)) -> Result<(), u16> {
    let mut r =
        Regs { eax: 0x0205, ebx: number as u32, ecx: vector.0 as u32, edx: vector.1, ..Default::default() };
    unsafe { int31(&mut r) }
}
/// # Safety
/// `offset` must be a DPMI exception handler in our code segment.
pub unsafe fn set_exception_handler(number: u8, offset: u32) -> Result<(), u16> {
    let mut r =
        Regs { eax: 0x0203, ebx: number as u32, ecx: code_selector() as u32, edx: offset, ..Default::default() };
    unsafe { int31(&mut r) }
}
pub fn code_selector() -> u16 {
    let cs: u32;
    // SAFETY: reads a register.
    unsafe { core::arch::asm!("mov {0:e}, cs", out(reg) cs, options(nomem, nostack, preserves_flags)) };
    cs as u16
}

/// Largest free block in bytes, as the host reports it.
pub fn free_memory() -> u32 {
    let mut info = [0xFFFF_FFFFu32; 12];
    let mut r =
        Regs { eax: 0x0500, edi: info.as_mut_ptr().expose_provenance() as u32, ..Default::default() };
    // SAFETY: the host fills 48 bytes at ES:EDI.
    let result = unsafe { int31(&mut r) };
    if result.is_err() { 0 } else { core::hint::black_box(info)[0] }
}

/// Host version, for example (0, 90).
pub fn version() -> (u8, u8) {
    let mut r = Regs { eax: 0x0400, ..Default::default() };
    // SAFETY: only asks.
    let _ = unsafe { int31(&mut r) };
    ((r.eax >> 8) as u8, r.eax as u8)
}

/// The stub's buffer below 1 MB, which real-mode code can see: (segment, pointer, size).
pub fn transfer_buffer() -> (u16, *mut u8, usize) {
    let info = stub_info();
    (info.ds_segment, real_ptr(info.ds_segment, 0), info.transfer_size as usize)
}
