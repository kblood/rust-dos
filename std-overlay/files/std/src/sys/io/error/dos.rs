use crate::io::ErrorKind;

pub fn errno() -> i32 {
    0
}

pub fn is_interrupted(_code: i32) -> bool {
    false
}

/// The extended error codes of DOS.
pub fn decode_error_kind(code: i32) -> ErrorKind {
    match code {
        2 | 3 | 15 | 18 => ErrorKind::NotFound,
        5 | 32 | 33 => ErrorKind::PermissionDenied,
        1 => ErrorKind::Unsupported,
        6 | 12 | 87 => ErrorKind::InvalidInput,
        8 => ErrorKind::OutOfMemory,
        19 => ErrorKind::ReadOnlyFilesystem,
        39 | 112 => ErrorKind::StorageFull,
        80 => ErrorKind::AlreadyExists,
        _ => ErrorKind::Uncategorized,
    }
}

pub fn error_string(code: i32) -> String {
    match code {
        1 => "Invalid function",
        2 => "File not found",
        3 => "Path not found",
        4 => "Too many open files",
        5 => "Access denied",
        6 => "Invalid handle",
        8 => "Insufficient memory",
        15 => "Invalid drive",
        16 => "Attempt to remove the current directory",
        17 => "Not the same device",
        18 => "No more files",
        19 => "Disk is write-protected",
        21 => "Drive not ready",
        32 => "Sharing violation",
        33 => "Lock violation",
        39 | 112 => "Disk full",
        80 => "File exists",
        _ => return format!("DOS error {code}"),
    }
    .to_string()
}
