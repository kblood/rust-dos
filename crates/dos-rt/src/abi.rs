//! The C interface that std's `sys` modules for DOS call. Keep in step with `std-overlay/files/sys/pal/dos/abi.rs`.
//! Results below zero are DOS error codes, negated.
use crate::dos::{self, DosError, Entry, Search};
use crate::{clock, env, exit, heap};

fn code<T>(r: dos::Result<T>, ok: impl FnOnce(T) -> i32) -> i32 {
    match r {
        Ok(v) => ok(v),
        Err(DosError(e)) => -(e.max(1) as i32),
    }
}
unsafe fn bytes<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
    unsafe { core::slice::from_raw_parts(ptr, len) }
}

macro_rules! exports {
    ($(fn $name:ident($($arg:ident: $ty:ty),*) $(-> $ret:ty)? $body:block)*) => { $(
        /// # Safety
        /// Pointers must be valid for the given lengths.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name($($arg: $ty),*) $(-> $ret)? { #[allow(unused_unsafe)] unsafe { $body } }
    )* };
}

exports! {
    fn dosrt_alloc(size: usize, align: usize) -> *mut u8 { heap::alloc(size, align) }
    fn dosrt_dealloc(ptr: *mut u8, size: usize, align: usize) { heap::dealloc(ptr, size, align) }
    fn dosrt_realloc(ptr: *mut u8, old: usize, align: usize, new: usize) -> *mut u8 { heap::realloc(ptr, old, align, new) }

    fn dosrt_write_text(handle: u16, ptr: *const u8, len: usize) -> i32 { code(dos::write_text(handle, bytes(ptr, len)), |n| n as i32) }
    fn dosrt_write(handle: u16, ptr: *const u8, len: usize) -> i32 { code(dos::write(handle, bytes(ptr, len)), |n| n as i32) }
    fn dosrt_read(handle: u16, ptr: *mut u8, len: usize) -> i32 { code(dos::read(handle, core::slice::from_raw_parts_mut(ptr, len)), |n| n as i32) }
    fn dosrt_is_device(handle: u16) -> bool { dos::is_device(handle) }
    // how: 0 open, 1 create or empty, 2 create new
    fn dosrt_open(path: *const u8, len: usize, how: u8, mode: u8) -> i32 {
        let path = bytes(path, len);
        code(match how { 0 => dos::open(path, mode), 1 => dos::create(path), _ => dos::create_new(path) }, |h| h as i32)
    }
    fn dosrt_close(handle: u16) -> i32 { code(dos::close(handle), |_| 0) }
    fn dosrt_commit(handle: u16) -> i32 { code(dos::commit(handle), |_| 0) }
    fn dosrt_duplicate(handle: u16) -> i32 { code(dos::duplicate(handle), |h| h as i32) }
    fn dosrt_truncate_here(handle: u16) -> i32 { code(dos::truncate_here(handle), |_| 0) }
    fn dosrt_seek(handle: u16, offset: i32, whence: u8, position: *mut u32) -> i32 { code(dos::seek(handle, offset, whence), |p| { *position = p; 0 }) }
    fn dosrt_file_time(handle: u16, date: *mut u16, time: *mut u16) -> i32 { code(dos::file_time(handle), |(d, t)| { *date = d; *time = t; 0 }) }
    fn dosrt_unlink(path: *const u8, len: usize) -> i32 { code(dos::unlink(bytes(path, len)), |_| 0) }
    fn dosrt_mkdir(path: *const u8, len: usize) -> i32 { code(dos::mkdir(bytes(path, len)), |_| 0) }
    fn dosrt_rmdir(path: *const u8, len: usize) -> i32 { code(dos::rmdir(bytes(path, len)), |_| 0) }
    fn dosrt_chdir(path: *const u8, len: usize) -> i32 { code(dos::chdir(bytes(path, len)), |_| 0) }
    fn dosrt_rename(from: *const u8, from_len: usize, to: *const u8, to_len: usize) -> i32 { code(dos::rename(bytes(from, from_len), bytes(to, to_len)), |_| 0) }
    fn dosrt_set_attributes(path: *const u8, len: usize, attributes: u8) -> i32 { code(dos::set_attributes(bytes(path, len), attributes), |_| 0) }
    // An empty pattern continues the search.
    fn dosrt_find(pattern: *const u8, len: usize, search: *mut Search, entry: *mut Entry) -> i32 {
        code(if len > 0 { dos::find_first(bytes(pattern, len), &mut *search) } else { dos::find_next(&mut *search) }, |e| { *entry = e; 0 })
    }
    fn dosrt_current_dir(out: *mut [u8; 80]) -> i32 { code(dos::current_dir(&mut *out), |n| n as i32) }

    fn dosrt_env_block(len: *mut usize) -> *const u8 { let b = env::block(); *len = b.len(); b.as_ptr() }
    fn dosrt_now_nanos() -> u64 { clock::now_nanos() }
    fn dosrt_sleep_nanos(nanos: u64) { clock::sleep_nanos(nanos) }
    fn dosrt_unix_time(nanos: *mut u32) -> u64 { let (s, n) = clock::unix_time(); *nanos = n; s }
    // Ends the program after undoing hooks and video modes.
    fn dosrt_exit(code: i32) -> ! { exit::exit(code) }
    // Undoes hooks and video modes, so that a panic message lands on a text screen.
    fn dosrt_cleanup() { exit::run_cleanups() }
}
