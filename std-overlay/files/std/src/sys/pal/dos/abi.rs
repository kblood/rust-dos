//! What the `dos-rt` crate exports for us. Results below zero are DOS error codes, negated.

/// Layout of `dos_rt::dos::Entry`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub size: u32,
    pub date: u16,
    pub time: u16,
    pub attributes: u8,
    pub name_len: u8,
    pub name: [u8; 100],
}

impl Default for Entry {
    fn default() -> Self {
        Entry { size: 0, date: 0, time: 0, attributes: 0, name_len: 0, name: [0; 100] }
    }
}

unsafe extern "C" {
    pub fn dosrt_alloc(size: usize, align: usize) -> *mut u8;
    pub fn dosrt_dealloc(ptr: *mut u8, size: usize, align: usize);
    pub fn dosrt_realloc(ptr: *mut u8, old: usize, align: usize, new: usize) -> *mut u8;
    pub fn dosrt_write_text(handle: u16, ptr: *const u8, len: usize) -> i32;
    pub fn dosrt_write(handle: u16, ptr: *const u8, len: usize) -> i32;
    pub fn dosrt_read(handle: u16, ptr: *mut u8, len: usize) -> i32;
    pub fn dosrt_open(path: *const u8, len: usize, how: u8, mode: u8) -> i32;
    pub fn dosrt_close(handle: u16) -> i32;
    pub fn dosrt_commit(handle: u16) -> i32;
    pub fn dosrt_duplicate(handle: u16) -> i32;
    pub fn dosrt_truncate_here(handle: u16) -> i32;
    pub fn dosrt_seek(handle: u16, offset: i32, whence: u8, position: *mut u32) -> i32;
    pub fn dosrt_file_time(handle: u16, date: *mut u16, time: *mut u16) -> i32;
    pub fn dosrt_unlink(path: *const u8, len: usize) -> i32;
    pub fn dosrt_mkdir(path: *const u8, len: usize) -> i32;
    pub fn dosrt_rmdir(path: *const u8, len: usize) -> i32;
    pub fn dosrt_chdir(path: *const u8, len: usize) -> i32;
    pub fn dosrt_rename(from: *const u8, from_len: usize, to: *const u8, to_len: usize) -> i32;
    pub fn dosrt_set_attributes(path: *const u8, len: usize, attributes: u8) -> i32;
    pub fn dosrt_find(pattern: *const u8, len: usize, search: *mut [u8; 43], entry: *mut Entry) -> i32;
    pub fn dosrt_current_dir(out: *mut [u8; 80]) -> i32;
    pub fn dosrt_env_block(len: *mut usize) -> *const u8;
    pub fn dosrt_now_nanos() -> u64;
    pub fn dosrt_sleep_nanos(nanos: u64);
    pub fn dosrt_unix_time(nanos: *mut u32) -> u64;
    pub fn dosrt_is_device(handle: u16) -> bool;
    pub fn dosrt_threads_in_turn() -> bool;
    pub fn dosrt_exit(code: i32) -> !;
    pub fn dosrt_cleanup();
}
