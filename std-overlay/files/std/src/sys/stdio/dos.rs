use crate::io;
use crate::sys::pal::{abi, cvt};

pub struct Stdin;
pub struct Stdout;
pub struct Stderr;

impl Stdin {
    pub const fn new() -> Stdin {
        Stdin
    }
}
impl io::Read for Stdin {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        cvt(unsafe { abi::dosrt_read(0, buf.as_mut_ptr(), buf.len()) }).map(|n| n as usize)
    }
}

macro_rules! output {
    ($name:ident, $handle:literal) => {
        impl $name {
            pub const fn new() -> $name {
                $name
            }
        }
        impl io::Write for $name {
            /// Text: a line ends with CR LF, as DOS programs do it.
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                cvt(unsafe { abi::dosrt_write_text($handle, buf.as_ptr(), buf.len()) }).map(|n| n as usize)
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
    };
}
output!(Stdout, 1);
output!(Stderr, 2);

pub const STDIN_BUF_SIZE: usize = 512;

pub fn is_ebadf(err: &io::Error) -> bool {
    err.raw_os_error() == Some(6)
}

/// Goes back to text mode first, so that the message can be read.
pub fn panic_output() -> Option<impl io::Write> {
    unsafe { abi::dosrt_cleanup() };
    Some(Stderr::new())
}
