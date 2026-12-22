//! I/O ports.
/// # Safety
/// Reading some ports changes the state of a device.
#[inline]
pub unsafe fn inb(port: u16) -> u8 {
    let v: u8;
    unsafe { core::arch::asm!("in al, dx", in("dx") port, out("al") v, options(nostack, preserves_flags)) };
    v
}
/// # Safety
/// The device behind the port must expect the write.
#[inline]
pub unsafe fn outb(port: u16, v: u8) {
    unsafe { core::arch::asm!("out dx, al", in("dx") port, in("al") v, options(nostack, preserves_flags)) };
}
