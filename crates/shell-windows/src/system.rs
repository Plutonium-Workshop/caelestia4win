//! Session actions, screen capture, software brightness (gamma ramp), file
//! dialogs and keep-awake. All actions call documented Windows APIs.

use crate::util::wide;
use shell_core::ImageData;
use std::sync::{Mutex, OnceLock};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LUID, RECT};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT, DIB_RGB_COLORS, HGDIOBJ, SRCCOPY,
};
use windows::Win32::System::Power::{SetSuspendState, SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED};
use windows::Win32::System::Shutdown::{
    ExitWindowsEx, LockWorkStation, EWX_FORCEIFHUNG, EWX_LOGOFF, EWX_POWEROFF, EWX_REBOOT, EXIT_WINDOWS_FLAGS, SHUTDOWN_REASON,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::ColorSystem::{GetDeviceGammaRamp, SetDeviceGammaRamp};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

pub fn lock_workstation() -> Result<(), String> {
    unsafe { LockWorkStation().map_err(|e| format!("LockWorkStation: {e}")) }
}

fn enable_shutdown_privilege() {
    use windows::Win32::Security::{AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY};
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token).is_err() {
            return;
        }
        let mut luid = LUID::default();
        let name = wide("SeShutdownPrivilege");
        if LookupPrivilegeValueW(PCWSTR::null(), PCWSTR(name.as_ptr()), &mut luid).is_ok() {
            let tp = TOKEN_PRIVILEGES {
                PrivilegeCount: 1,
                Privileges: [LUID_AND_ATTRIBUTES { Luid: luid, Attributes: SE_PRIVILEGE_ENABLED }],
            };
            let _ = AdjustTokenPrivileges(token, false, Some(&tp), 0, None, None);
        }
        let _ = CloseHandle(token);
    }
}

fn exit_windows(flags: EXIT_WINDOWS_FLAGS) -> Result<(), String> {
    enable_shutdown_privilege();
    unsafe { ExitWindowsEx(flags | EWX_FORCEIFHUNG, SHUTDOWN_REASON(0)).map_err(|e| format!("ExitWindowsEx: {e}")) }
}

pub fn shutdown() -> Result<(), String> {
    exit_windows(EWX_POWEROFF)
}

pub fn restart() -> Result<(), String> {
    exit_windows(EWX_REBOOT)
}

pub fn sign_out() -> Result<(), String> {
    exit_windows(EWX_LOGOFF)
}

pub fn sleep() -> Result<(), String> {
    unsafe {
        if SetSuspendState(false, false, false).as_bool() {
            Ok(())
        } else {
            Err("SetSuspendState failed".into())
        }
    }
}

pub fn set_keep_awake(on: bool) {
    unsafe {
        let flags = if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS };
        let _ = SetThreadExecutionState(flags);
    }
}

// -- software brightness ------------------------------------------------------

static GAMMA_BASE: OnceLock<Mutex<Option<[u16; 768]>>> = OnceLock::new();

fn gamma_store() -> &'static Mutex<Option<[u16; 768]>> {
    GAMMA_BASE.get_or_init(|| Mutex::new(None))
}

/// Software brightness uses the display gamma ramp (100% = untouched ramp).
/// It works on every monitor and does not need vendor WMI interfaces.
pub fn set_brightness(percent: f32) -> bool {
    let pct = percent.clamp(15.0, 100.0);
    unsafe {
        let hdc = GetDC(HWND::default());
        if hdc.is_invalid() {
            return false;
        }
        let mut store = gamma_store().lock().unwrap();
        if store.is_none() {
            let mut ramp = [0u16; 768];
            if GetDeviceGammaRamp(hdc, &mut ramp as *mut _ as *mut core::ffi::c_void).as_bool() {
                *store = Some(ramp);
            } else {
                let mut linear = [0u16; 768];
                for c in 0..3 {
                    for i in 0..256 {
                        linear[c * 256 + i] = (i as u32 * 257) as u16;
                    }
                }
                *store = Some(linear);
            }
        }
        let mut ramp = store.unwrap();
        let factor = pct / 100.0;
        for v in ramp.iter_mut() {
            *v = ((*v as f32) * factor).clamp(0.0, 65535.0) as u16;
        }
        let ok = SetDeviceGammaRamp(hdc, &ramp as *const _ as *const core::ffi::c_void).as_bool();
        ReleaseDC(HWND::default(), hdc);
        ok
    }
}

// -- screen capture -----------------------------------------------------------

/// Captures a rectangle of the primary screen (physical pixels) via GDI
/// `BitBlt` with `CAPTUREBLT`. Used for the overview backdrop and screenshots.
pub fn capture_screen(x: i32, y: i32, w: i32, h: i32) -> Result<ImageData, String> {
    let w = w.clamp(1, 16384);
    let h = h.clamp(1, 16384);
    unsafe {
        let screen_dc = GetDC(HWND::default());
        if screen_dc.is_invalid() {
            return Err("GetDC failed".into());
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.is_invalid() {
            ReleaseDC(HWND::default(), screen_dc);
            return Err("CreateCompatibleDC failed".into());
        }
        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let hbmp = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, HANDLE::default(), 0)
            .map_err(|e| format!("CreateDIBSection: {e}"))?;
        if bits.is_null() {
            let _ = DeleteObject(HGDIOBJ(hbmp.0));
            let _ = DeleteDC(mem_dc);
            ReleaseDC(HWND::default(), screen_dc);
            return Err("CreateDIBSection returned no bits".into());
        }
        let old = SelectObject(mem_dc, HGDIOBJ(hbmp.0));
        let blt = BitBlt(mem_dc, 0, 0, w, h, screen_dc, x, y, SRCCOPY | CAPTUREBLT);
        let _ = SelectObject(mem_dc, old);
        if blt.is_err() {
            let _ = DeleteObject(HGDIOBJ(hbmp.0));
            let _ = DeleteDC(mem_dc);
            ReleaseDC(HWND::default(), screen_dc);
            return Err("BitBlt failed".into());
        }
        let src = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        for (s, d) in src.chunks_exact(4).zip(pixels.chunks_exact_mut(4)) {
            d[0] = s[2];
            d[1] = s[1];
            d[2] = s[0];
            d[3] = 255;
        }
        let _ = DeleteObject(HGDIOBJ(hbmp.0));
        let _ = DeleteDC(mem_dc);
        ReleaseDC(HWND::default(), screen_dc);
        Ok(ImageData::new(w as u32, h as u32, pixels))
    }
}

/// Full virtual-screen bounds in physical pixels (all monitors).
pub fn virtual_screen_rect() -> RECT {
    unsafe {
        RECT {
            left: GetSystemMetrics(SM_XVIRTUALSCREEN),
            top: GetSystemMetrics(SM_YVIRTUALSCREEN),
            right: GetSystemMetrics(SM_XVIRTUALSCREEN) + GetSystemMetrics(SM_CXVIRTUALSCREEN),
            bottom: GetSystemMetrics(SM_YVIRTUALSCREEN) + GetSystemMetrics(SM_CYVIRTUALSCREEN),
        }
    }
}

pub fn primary_screen_size() -> (i32, i32) {
    unsafe { (GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_CXSCREEN), GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_CYSCREEN)) }
}

/// Produces a blurred, darkened backdrop from a screenshot by downsampling
/// with box averaging and bilinearly upsampling again (fast, no GPU needed).
pub fn blurred_backdrop(src: &ImageData, w: u32, h: u32) -> ImageData {
    let sw = src.width.max(1);
    let sh = src.height.max(1);
    let small_w = (sw / 24).max(8);
    let small_h = (sh / 24).max(8);
    let mut small = vec![0u8; (small_w * small_h * 4) as usize];
    for sy in 0..small_h {
        for sx in 0..small_w {
            let x0 = (sx * sw / small_w) as usize;
            let x1 = ((((sx + 1) * sw / small_w) as usize).max(x0 + 1)).min(sw as usize);
            let y0 = (sy * sh / small_h) as usize;
            let y1 = ((((sy + 1) * sh / small_h) as usize).max(y0 + 1)).min(sh as usize);
            let mut acc = [0u32; 4];
            let mut n = 0u32;
            for y in y0..y1 {
                for x in x0..x1 {
                    let o = (y * sw as usize + x) * 4;
                    for c in 0..4 {
                        acc[c] += src.pixels[o + c] as u32;
                    }
                    n += 1;
                }
            }
            let o = ((sy * small_w + sx) * 4) as usize;
            for c in 0..4 {
                small[o + c] = (acc[c] / n.max(1)) as u8;
            }
        }
    }
    // Bilinear upscale to requested size.
    let mut out = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let fy = (y as f32 + 0.5) * small_h as f32 / h as f32 - 0.5;
        let y0 = fy.floor().max(0.0) as usize;
        let y1 = (y0 + 1).min(small_h as usize - 1);
        let ty = (fy - y0 as f32).clamp(0.0, 1.0);
        for x in 0..w {
            let fx = (x as f32 + 0.5) * small_w as f32 / w as f32 - 0.5;
            let x0 = fx.floor().max(0.0) as usize;
            let x1 = (x0 + 1).min(small_w as usize - 1);
            let tx = (fx - x0 as f32).clamp(0.0, 1.0);
            for c in 0..3 {
                let p00 = small[(y0 * small_w as usize + x0) * 4 + c] as f32;
                let p10 = small[(y0 * small_w as usize + x1) * 4 + c] as f32;
                let p01 = small[(y1 * small_w as usize + x0) * 4 + c] as f32;
                let p11 = small[(y1 * small_w as usize + x1) * 4 + c] as f32;
                let top = p00 + (p10 - p00) * tx;
                let bot = p01 + (p11 - p01) * tx;
                let v = top + (bot - top) * ty;
                out[((y * w + x) * 4) as usize + c] = v.clamp(0.0, 255.0) as u8;
            }
            out[((y * w + x) * 4 + 3) as usize] = 255;
        }
    }
    ImageData::new(w, h, out)
}

// -- native file dialog -------------------------------------------------------

/// Opens the Windows file picker (or folder picker). Returns an absolute path.
pub fn pick_path(title: &str, folder: bool, filter_name: &str, filter_spec: &str) -> Option<String> {
    use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, IShellItem, FILEOPENDIALOGOPTIONS, FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, SIGDN_FILESYSPATH};
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let mut opts: FILEOPENDIALOGOPTIONS = dialog.GetOptions().ok()?;
        opts |= FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST;
        if folder {
            opts |= FOS_PICKFOLDERS;
        }
        let _ = dialog.SetOptions(opts);
        let tw = wide(title);
        let _ = dialog.SetTitle(PCWSTR(tw.as_ptr()));
        if !folder && !filter_spec.is_empty() {
            let n = wide(filter_name);
            let s = wide(filter_spec);
            let spec = [COMDLG_FILTERSPEC { pszName: PCWSTR(n.as_ptr()), pszSpec: PCWSTR(s.as_ptr()) }];
            let _ = dialog.SetFileTypes(&spec);
        }
        if dialog.Show(HWND::default()).is_err() {
            return None;
        }
        let item: IShellItem = dialog.GetResult().ok()?;
        let name = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = name.to_string().ok();
        CoTaskMemFree(Some(name.0 as *const core::ffi::c_void));
        s
    }
}
