//! `print!` and `println!` for programs without std.
pub struct Out(pub u16);
impl core::fmt::Write for Out {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        crate::dos::write_text(self.0, s.as_bytes()).map(drop).map_err(|_| core::fmt::Error)
    }
}
#[macro_export]
macro_rules! print {
    ($($t:tt)*) => {{ let _ = core::fmt::Write::write_fmt(&mut $crate::io::Out(1), format_args!($($t)*)); }};
}
#[macro_export]
macro_rules! println {
    () => { $crate::print!("\n") };
    ($($t:tt)*) => {{ $crate::print!($($t)*); $crate::print!("\n") }};
}
