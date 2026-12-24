//! Clipboard history support through the Win32 clipboard API: sequence-number
//! change detection, text and DIB image reading/writing.

use crate::util::from_wide;
use shell_core::ImageData;
use windows::Win32::Foundation::{CloseHandle, GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
use windows::core::PWSTR;

pub const CF_UNICODETEXT: u32 = 13;
pub const CF_DIB: u32 = 8;

pub fn sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

/// Opens the clipboard with a few retries; other apps can hold it briefly.
fn open() -> bool {
    for _ in 0..6 {
        unsafe {
            if OpenClipboard(HWND::default()).is_ok() {
                return true;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    false
}

pub fn read_text() -> Option<String> {
    if !open() {
        return None;
    }
    let result = unsafe {
        let h = GetClipboardData(CF_UNICODETEXT).ok()?;
        let handle = HGLOBAL(h.0 as *mut core::ffi::c_void);
        let ptr = GlobalLock(handle) as *const u16;
        if ptr.is_null() {
            return None;
        }
        let mut len = 0usize;
        while *ptr.add(len) != 0 && len < 2_000_000 {
            len += 1;
        }
        let text = if len == 0 { String::new() } else { from_wide(std::slice::from_raw_parts(ptr, len)) };
        let _ = GlobalUnlock(handle);
        Some(text)
    };
    unsafe {
        let _ = CloseClipboard();
    }
    result
}

pub fn write_text(text: &str) -> bool {
    if !open() {
        return false;
    }
    let ok = unsafe {
        let _ = EmptyClipboard();
        let mut data: Vec<u16> = text.encode_utf16().collect();
        data.push(0);
        let bytes = data.len() * 2;
        let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, bytes) else {
            let _ = CloseClipboard();
            return false;
        };
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            let _ = GlobalFree(hmem);
            let _ = CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len());
        let _ = GlobalUnlock(hmem);
        if SetClipboardData(CF_UNICODETEXT, HANDLE(hmem.0 as isize)).is_err() {
            let _ = GlobalFree(hmem);
            let _ = CloseClipboard();
            return false;
        }
        true
    };
    unsafe {
        let _ = CloseClipboard();
    }
    ok
}

/// Reads a CF_DIB bitmap from the clipboard into RGBA.
pub fn read_dib() -> Option<ImageData> {
    if !open() {
        return None;
    }
    let result = unsafe {
        let h = GetClipboardData(CF_DIB).ok()?;
        let handle = HGLOBAL(h.0 as *mut core::ffi::c_void);
        let size = GlobalSize(handle);
        if size < 40 {
            return None;
        }
        let ptr = GlobalLock(handle) as *const u8;
        if ptr.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(ptr, size);
        let img = parse_dib(bytes);
        let _ = GlobalUnlock(handle);
        img
    };
    unsafe {
        let _ = CloseClipboard();
    }
    result
}

fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}
fn i32_at(b: &[u8], o: usize) -> i32 {
    i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}
fn u16_at(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}

fn parse_dib(b: &[u8]) -> Option<ImageData> {
    let header_size = u32_at(b, 0) as usize;
    if header_size < 40 || header_size > b.len() {
        return None;
    }
    let width = i32_at(b, 4);
    let height_raw = i32_at(b, 8);
    let top_down = height_raw < 0;
    let height = height_raw.unsigned_abs();
    let bpp = u16_at(b, 14);
    let compression = u32_at(b, 16);
    let clr_used = u32_at(b, 32) as usize;
    if width <= 0 || height == 0 || width > 8192 || height > 8192 {
        return None;
    }
    if !(bpp == 24 || bpp == 32) || !(compression == 0 || compression == 3) {
        return None;
    }
    let palette = if bpp <= 8 { clr_used.max(1) * 4 } else { 0 };
    let masks = if compression == 3 && header_size == 40 { 12 } else { 0 };
    let offset = header_size + masks + palette;
    let stride = ((width as usize * bpp as usize + 31) / 32) * 4;
    if offset + stride * height as usize > b.len() {
        return None;
    }
    let (w, h) = (width as u32, height);
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    for y in 0..height {
        let src_row = if top_down { y } else { height - 1 - y };
        let row = &b[offset + src_row as usize * stride..];
        let dst_row = (y * w * 4) as usize;
        for x in 0..w as usize {
            let (b_, g_, r_, a_) = if bpp == 32 {
                (row[x * 4], row[x * 4 + 1], row[x * 4 + 2], row[x * 4 + 3])
            } else {
                (row[x * 3], row[x * 3 + 1], row[x * 3 + 2], 255)
            };
            let o = dst_row + x * 4;
            pixels[o] = r_;
            pixels[o + 1] = g_;
            pixels[o + 2] = b_;
            pixels[o + 3] = if bpp == 32 && a_ != 0 { a_ } else if bpp == 32 { 255 } else { 255 };
        }
    }
    Some(ImageData::new(w, h, pixels))
}

/// Writes an RGBA image to the clipboard as a 32-bit CF_DIB (bottom-up).
pub fn write_image(img: &ImageData) -> bool {
    if img.width == 0 || img.height == 0 || img.width > 8192 || img.height > 8192 {
        return false;
    }
    let (w, h) = (img.width as usize, img.height as usize);
    let stride = w * 4;
    let total = 40 + stride * h;
    if !open() {
        return false;
    }
    let ok = unsafe {
        let _ = EmptyClipboard();
        let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, total) else {
            let _ = CloseClipboard();
            return false;
        };
        let base = GlobalLock(hmem) as *mut u8;
        if base.is_null() {
            let _ = GlobalFree(hmem);
            let _ = CloseClipboard();
            return false;
        }
        let buf = std::slice::from_raw_parts_mut(base, total);
        buf[..40].fill(0);
        buf[0..4].copy_from_slice(&40u32.to_le_bytes());
        buf[4..8].copy_from_slice(&(w as i32).to_le_bytes());
        buf[8..12].copy_from_slice(&(h as i32).to_le_bytes());
        buf[12..14].copy_from_slice(&1u16.to_le_bytes());
        buf[14..16].copy_from_slice(&32u16.to_le_bytes());
        buf[20..24].copy_from_slice(&((stride * h) as u32).to_le_bytes());
        for y in 0..h {
            let src_y = h - 1 - y;
            let src = &img.pixels[src_y * w * 4..(src_y + 1) * w * 4];
            let dst_off = 40 + y * stride;
            for x in 0..w {
                let s = x * 4;
                let d = dst_off + x * 4;
                buf[d] = src[s + 2];
                buf[d + 1] = src[s + 1];
                buf[d + 2] = src[s];
                buf[d + 3] = src[s + 3];
            }
        }
        let _ = GlobalUnlock(hmem);
        if SetClipboardData(CF_DIB, HANDLE(hmem.0 as isize)).is_err() {
            let _ = GlobalFree(hmem);
            let _ = CloseClipboard();
            return false;
        }
        true
    };
    unsafe {
        let _ = CloseClipboard();
    }
    ok
}

/// Executable base name of the foreground process, used for privacy exclusions.
pub fn foreground_app_name() -> String {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0 == 0 {
            return String::new();
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid == 0 {
            return String::new();
        }
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        if !ok {
            return String::new();
        }
        let path = from_wide(&buf[..len as usize]);
        std::path::Path::new(&path)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default()
    }
}
