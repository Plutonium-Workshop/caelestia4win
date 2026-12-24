//! Small Win32 helpers shared by the other modules.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use windows::core::{PCWSTR, PWSTR};

/// NUL-terminated UTF-16 for Win32 `W` APIs.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// UTF-16 without a trailing NUL (for fixed-size buffers passed with a length).
pub fn wide_raw(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// Reads a NUL-terminated slice of UTF-16 into a `String`.
pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// Reads a NUL-terminated `PWSTR` into a `String` without taking ownership.
pub unsafe fn pwstr_to_string(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *p.0.add(len) != 0 && len < 32768 {
        len += 1;
    }
    from_wide(std::slice::from_raw_parts(p.0, len))
}

pub unsafe fn pcwstr_slice(p: PCWSTR) -> &'static [u16] {
    if p.is_null() {
        return &[];
    }
    let mut len = 0usize;
    while *p.0.add(len) != 0 && len < 65536 {
        len += 1;
    }
    std::slice::from_raw_parts(p.0, len)
}

pub fn os_string_from_wide(mut buf: Vec<u16>) -> OsString {
    if let Some(pos) = buf.iter().position(|&c| c == 0) {
        buf.truncate(pos);
    }
    OsString::from_wide(&buf)
}

/// File name without extension, for display names.
pub fn file_stem(path: &str) -> String {
    std::path::Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string())
}
