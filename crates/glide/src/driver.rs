//! The driver in memory, and how to call it.
//!
//! Glide drivers for DOS were made for extenders (DOS/4GW and its like) whose segments begin at address 0, so that a
//! pointer is also a linear address; ours begin where the DPMI host put the program. The driver therefore gets two flat
//! segments of its own, and every call changes to them and back, with the stack staying where it is. Its functions take
//! their arguments from the stack and remove them (`stdcall`).
use crate::le;
use core::arch::global_asm;
use dos_rt::{Global, dpmi, start::stub_info};

/// Far pointers as `jmp far` reads them: offset, then selector.
type Far = [u32; 2];
#[unsafe(no_mangle)]
static __glide_enter: Global<Far> = Global::new([0; 2]);
#[unsafe(no_mangle)]
static __glide_leave: Global<Far> = Global::new([0; 2]);
#[unsafe(no_mangle)]
static __glide_old21: Global<Far> = Global::new([0; 2]);
/// Our base, the driver's data segment, the selector of the program's PSP.
#[unsafe(no_mangle)]
static __glide_segments: Global<[u32; 3]> = Global::new([0; 3]);

unsafe extern "C" {
    fn __glide_call(function: u32, arguments: *const u32, count: u32) -> u32;
    static __glide_inside: u8;
    static __glide_outside: u8;
    static __glide_int21: u8;
}
global_asm!(
    ".globl __glide_call",
    "__glide_call:",
    "push ebp",
    "push ebx",
    "push esi",
    "push edi",
    "mov eax, [esp + 20]",
    "mov esi, [esp + 24]",
    "mov ecx, [esp + 28]",
    "mov ebp, esp",
    "2:",
    "test ecx, ecx",
    "jz 3f",
    "dec ecx",
    "push dword ptr [esi + ecx * 4]",
    "jmp 2b",
    "3:",
    "mov ebx, dword ptr [__glide_segments]",
    "mov edx, dword ptr [__glide_segments + 4]",
    "lea edi, [esp + ebx]",
    "mov ds, dx",
    "mov es, dx",
    // No interrupt comes between a load of SS and the next instruction.
    "mov ss, dx",
    "mov esp, edi",
    "jmp fword ptr cs:[__glide_enter]",
    ".globl __glide_inside",
    "__glide_inside:",
    "cld",
    "call eax",
    "cld",
    // The driver keeps EBX and EBP: our base, and our stack as it was.
    "mov edx, dword ptr cs:[ebx + __dosrt_ds]",
    "mov ds, dx",
    "mov es, dx",
    "mov ss, dx",
    "mov esp, ebp",
    "jmp fword ptr cs:[ebx + __glide_leave]",
    ".globl __glide_outside",
    "__glide_outside:",
    "pop edi",
    "pop esi",
    "pop ebx",
    "pop ebp",
    "ret",
    // While the driver starts, it asks DOS for the PSP and for a settings file. The host would hand both to real mode
    // with pointers that mean nothing there. So: there is no such file, and the PSP is the one the program got.
    ".globl __glide_int21",
    "__glide_int21:",
    "cmp ah, 0x3D",
    "je 4f",
    "cmp ah, 0x62",
    "je 5f",
    "jmp fword ptr cs:[__glide_old21]",
    "4:",
    "mov eax, 2",
    "or byte ptr [esp + 8], 1",
    "iretd",
    "5:",
    "mov ebx, dword ptr cs:[__glide_segments + 8]",
    "iretd",
);

macro_rules! functions {
    ($($name:ident = $export:literal,)*) => {
        #[allow(clippy::upper_case_acronyms)]
        #[derive(Clone, Copy)]
        pub enum F { $($name),* }
        const EXPORTS: &[&str] = &[$($export),*];
    };
}
functions! {
    Start = "__DLLSTART_",
    Init = "_GRGLIDEINIT@0",
    Shutdown = "_GRGLIDESHUTDOWN@0",
    Query = "_GRSSTQUERYHARDWARE@4",
    Select = "_GRSSTSELECT@4",
    Open = "_GRSSTWINOPEN@28",
    Close = "_GRSSTWINCLOSE@0",
    Idle = "_GRSSTIDLE@0",
    Clear = "_GRBUFFERCLEAR@12",
    Swap = "_GRBUFFERSWAP@4",
    RenderBuffer = "_GRRENDERBUFFER@4",
    Polygon = "_GRDRAWPOLYGONVERTEXLIST@8",
    ColourCombine = "_GRCOLORCOMBINE@20",
    AlphaCombine = "_GRALPHACOMBINE@20",
    AlphaBlend = "_GRALPHABLENDFUNCTION@16",
    AlphaTest = "_GRALPHATESTFUNCTION@4",
    AlphaTestValue = "_GRALPHATESTREFERENCEVALUE@4",
    TexCombine = "_GRTEXCOMBINE@28",
    TexFilter = "_GRTEXFILTERMODE@12",
    TexClamp = "_GRTEXCLAMPMODE@12",
    TexMipMap = "_GRTEXMIPMAPMODE@12",
    TexMin = "_GRTEXMINADDRESS@4",
    TexMax = "_GRTEXMAXADDRESS@4",
    TexNeeds = "_GRTEXCALCMEMREQUIRED@16",
    TexDownload = "_GRTEXDOWNLOADMIPMAPLEVEL@32",
    TexSource = "_GRTEXSOURCE@16",
    DepthMode = "_GRDEPTHBUFFERMODE@4",
    DepthFunction = "_GRDEPTHBUFFERFUNCTION@4",
    DepthMask = "_GRDEPTHMASK@4",
    ColourMask = "_GRCOLORMASK@8",
    Cull = "_GRCULLMODE@4",
    Dither = "_GRDITHERMODE@4",
    FogMode = "_GRFOGMODE@4",
    FogTable = "_GRFOGTABLE@4",
    FogColour = "_GRFOGCOLORVALUE@4",
    Read = "_GRLFBREADREGION@28",
}

/// The driver, loaded and corrected but not yet asked for anything.
pub struct Driver {
    addresses: [u32; EXPORTS.len()],
}

fn host<T>(what: &str, r: Result<T, u16>) -> Result<T, String> {
    r.map_err(|e| format!("the DPMI host refused {what} ({e:04X})"))
}

/// A segment from address 0 to 4 GB, for code or data.
fn flat(code: bool) -> Result<u32, String> {
    // SAFETY: these calls make and shape one new descriptor.
    unsafe {
        let mut r = dpmi::Regs { ecx: 1, ..Default::default() };
        host("a segment", dpmi::int31(&mut r))?;
        let selector = r.eax & 0xFFFF;
        // With the privilege the program itself runs at.
        let level = (dpmi::code_selector() as u32 & 3) << 5;
        let rights = if code { 0xC09A } else { 0xC092 } | level;
        for (eax, ecx, edx) in [(0x0007, 0, 0), (0x0009, rights, 0), (0x0008, 0xFFFF, 0xFFFF)] {
            host("a flat segment", dpmi::int31(&mut dpmi::Regs { eax, ebx: selector, ecx, edx, ..Default::default() }))?;
        }
        Ok(selector | dpmi::code_selector() as u32 & 3)
    }
}

impl Driver {
    pub fn load(file: &[u8]) -> Result<Driver, String> {
        let size = le::size(file)?;
        let (linear, _) = dpmi::alloc_linear(size + 4096).ok_or("no memory for the driver")?;
        let linear = (linear + 4095) & !4095;
        let library = le::load(file, linear)?;
        let mut addresses = [0; EXPORTS.len()];
        for (address, name) in addresses.iter_mut().zip(EXPORTS) {
            *address = *library.names.get(*name).ok_or_else(|| format!("has no function {name}"))?;
        }
        // SAFETY: the block just allocated is this large.
        unsafe { core::ptr::copy_nonoverlapping(library.image.as_ptr(), dpmi::linear_to_ptr(linear), library.image.len()) };
        let base = dpmi::ptr_to_linear(core::ptr::null::<u8>());
        let (code, data) = (flat(true)?, flat(false)?);
        __glide_segments.write([base, data, stub_info().psp_selector as u32]);
        __glide_enter.write([dpmi::ptr_to_linear(&raw const __glide_inside), code]);
        __glide_leave.write([(&raw const __glide_outside).expose_provenance() as u32, dpmi::code_selector() as u32]);
        Ok(Driver { addresses })
    }

    /// Calls a function. Pointers among the arguments must be linear addresses: `dpmi::ptr_to_linear`.
    ///
    /// # Safety
    /// The arguments must be what the function expects, in number too.
    #[inline]
    pub unsafe fn call(&self, function: F, arguments: &[u32]) -> u32 {
        unsafe { __glide_call(self.addresses[function as usize], arguments.as_ptr(), arguments.len() as u32) }
    }

    /// The same while DOS answers as the driver needs it. For the functions that start and stop it.
    ///
    /// # Safety
    /// As for `call`.
    pub unsafe fn call_with_dos(&self, function: F, arguments: &[u32]) -> Result<u32, String> {
        let (selector, offset) = host("a look at INT 21h", dpmi::interrupt_vector(0x21))?;
        __glide_old21.write([offset, selector as u32]);
        let ours = (dpmi::code_selector(), (&raw const __glide_int21).expose_provenance() as u32);
        // SAFETY: the handler leaves everything but two questions to the old one, and is gone again after the call.
        unsafe {
            host("INT 21h", dpmi::set_interrupt_vector(0x21, ours))?;
            let result = self.call(function, arguments);
            host("INT 21h back", dpmi::set_interrupt_vector(0x21, (selector, offset)))?;
            Ok(result)
        }
    }
}
