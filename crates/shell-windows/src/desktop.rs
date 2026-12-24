//! Window enumeration, activation, Virtual Desktop awareness, and DWM live
//! thumbnail registration for the overview.

use crate::util::{from_wide, wide};
use shell_core::models::{WindowInfo, WorkspaceInfo};
use windows::core::{GUID, PCWSTR, PWSTR};
use windows::Win32::Foundation::{BOOL, CloseHandle, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DwmRegisterThumbnail, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE,
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Threading::{GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL,
    VK_LEFT, VK_LWIN, VK_RIGHT,
};
use windows::Win32::UI::Shell::{IVirtualDesktopManager, VirtualDesktopManager, SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

unsafe extern "system" fn enum_window_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<HWND>);
    list.push(hwnd);
    BOOL(1)
}

fn window_text(hwnd: HWND) -> String {
    let mut buf = [0u16; 512];
    let len = unsafe { GetWindowTextW(hwnd, &mut buf) };
    if len <= 0 {
        return String::new();
    }
    from_wide(&buf[..len as usize])
}

fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) };
    if len <= 0 {
        return String::new();
    }
    from_wide(&buf[..len as usize])
}

fn process_exe(pid: u32) -> String {
    if pid == 0 {
        return String::new();
    }
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        if ok {
            from_wide(&buf[..len as usize])
        } else {
            String::new()
        }
    }
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    let r = unsafe {
        DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut core::ffi::c_void, std::mem::size_of::<u32>() as u32)
    };
    r.is_ok() && cloaked != 0
}

pub fn virtual_desktop_manager() -> Option<IVirtualDesktopManager> {
    unsafe { CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_INPROC_SERVER).ok() }
}

fn guid_hex(g: &GUID) -> String {
    format!(
        "{:08x}{:04x}{:04x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        g.data1, g.data2, g.data3, g.data4[0], g.data4[1], g.data4[2], g.data4[3], g.data4[4], g.data4[5], g.data4[6], g.data4[7]
    )
}

/// GUID bytes in registry order (Windows little-endian layout for the first 3 fields).
fn guid_from_registry_bytes(b: &[u8]) -> Option<GUID> {
    if b.len() < 16 {
        return None;
    }
    Some(GUID {
        data1: u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
        data2: u16::from_le_bytes([b[4], b[5]]),
        data3: u16::from_le_bytes([b[6], b[7]]),
        data4: [b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]],
    })
}

pub fn virtual_desktops() -> Vec<WorkspaceInfo> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let path = r"Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops";
    let mut ids: Vec<String> = Vec::new();
    if let Ok(key) = hkcu.open_subkey(path) {
        if let Ok(raw) = key.get_raw_value("VirtualDesktopIDs") {
            for chunk in raw.bytes.chunks_exact(16) {
                if let Some(g) = guid_from_registry_bytes(chunk) {
                    ids.push(guid_hex(&g));
                }
            }
        }
    }
    // Current desktop id lives under SessionInfo\<session>\VirtualDesktops.
    let mut current = String::new();
    let session = unsafe {
        let mut s = 0u32;
        let _ = windows::Win32::System::RemoteDesktop::ProcessIdToSessionId(GetCurrentProcessId(), &mut s);
        s
    };
    if session != 0 || true {
        let cur_path = format!(
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\SessionInfo\{}\VirtualDesktops",
            session
        );
        if let Ok(key) = hkcu.open_subkey(&cur_path) {
            if let Ok(raw) = key.get_raw_value("CurrentVirtualDesktop") {
                if let Some(g) = guid_from_registry_bytes(&raw.bytes) {
                    current = guid_hex(&g);
                }
            }
        }
    }
    if ids.is_empty() {
        ids.push(String::new());
    }
    let active_idx = ids.iter().position(|id| id == &current).unwrap_or(0);
    ids.iter()
        .enumerate()
        .map(|(i, id)| WorkspaceInfo { index: i, id: id.clone(), active: i == active_idx, window_count: 0 })
        .collect()
}

/// Every top-level application window (Alt-Tab class windows), sorted with
/// the foreground window first.
pub fn list_windows() -> Vec<WindowInfo> {
    let mut hwnds: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(enum_window_proc), LPARAM(&mut hwnds as *mut _ as isize));
    }
    let me = unsafe { GetCurrentProcessId() };
    let fg = unsafe { GetForegroundWindow() };
    let vdm = virtual_desktop_manager();
    let mut out = Vec::new();
    for hwnd in hwnds {
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() && false {
                continue;
            }
            let class = class_name(hwnd);
            if matches!(
                class.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow"
            ) || class.starts_with("Caelestia")
            {
                continue;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 || pid == me {
                continue;
            }
            let title = window_text(hwnd);
            if title.trim().is_empty() {
                continue;
            }
            if is_cloaked(hwnd) {
                continue;
            }
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            let app_window = ex & WS_EX_APPWINDOW.0 != 0;
            let tool = ex & WS_EX_TOOLWINDOW.0 != 0;
            let has_owner = GetWindow(hwnd, GW_OWNER).0 != 0;
            let _ = (tool, has_owner);
            let _ = app_window;
            let exe = process_exe(pid);
            // Keep real application windows; skip tool windows without a title-bar identity.
            if exe.is_empty() {
                continue;
            }
            let (workspace, ws_id) = match &vdm {
                Some(m) => match m.GetWindowDesktopId(hwnd) {
                    Ok(g) => (0usize, Some(guid_hex(&g))),
                    Err(_) => (0, None),
                },
                None => (0, None),
            };
            let _ = ws_id;
            out.push(WindowInfo {
                hwnd: hwnd.0 as isize,
                title: title.trim().to_string(),
                class_name: class,
                process_id: pid,
                exe_path: exe.clone(),
                app_id: Some(exe.to_lowercase()),
                workspace,
                minimized: IsIconic(hwnd).as_bool(),
                foreground: hwnd == fg,
            });
        }
    }
    // Assign workspace indexes from desktop GUIDs.
    let desktops = virtual_desktops();
    let mut ws_ids: Vec<String> = Vec::new();
    {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) = hkcu.open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops") {
            if let Ok(raw) = key.get_raw_value("VirtualDesktopIDs") {
                for chunk in raw.bytes.chunks_exact(16) {
                    if let Some(g) = guid_from_registry_bytes(chunk) {
                        ws_ids.push(guid_hex(&g));
                    }
                }
            }
        }
    }
    if let Some(m) = &vdm {
        for w in &mut out {
            let hwnd = HWND(w.hwnd);
            if let Ok(g) = unsafe { m.GetWindowDesktopId(hwnd) } {
                let gh = guid_hex(&g);
                if let Some(idx) = ws_ids.iter().position(|x| x == &gh) {
                    w.workspace = idx;
                }
            }
        }
    }
    let _ = desktops;
    out.sort_by(|a, b| b.foreground.cmp(&a.foreground).then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase())));
    out
}

pub fn window_rect(hwnd: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    let ok = unsafe {
        DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut RECT as *mut core::ffi::c_void, std::mem::size_of::<RECT>() as u32)
    };
    if ok.is_ok() {
        return Some(r);
    }
    unsafe { GetWindowRect(hwnd, &mut r).ok().map(|_| r) }
}

fn send_combo(keys: &[VIRTUAL_KEY]) {
    unsafe {
        let mut inputs: Vec<INPUT> = Vec::new();
        for &k in keys {
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT { wVk: k, wScan: 0, dwFlags: KEYBD_EVENT_FLAGS(0), time: 0, dwExtraInfo: 0 },
                },
            });
        }
        for &k in keys.iter().rev() {
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT { wVk: k, wScan: 0, dwFlags: KEYEVENTF_KEYUP, time: 0, dwExtraInfo: 0 },
                },
            });
        }
        let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

/// Switches to the adjacent Windows Virtual Desktop using the system's own
/// Win+Ctrl+Left/Right shortcut (the public API exposes no direct switch call).
pub fn switch_desktop_relative(delta: i32) {
    let key = if delta < 0 { VK_LEFT } else { VK_RIGHT };
    for _ in 0..delta.abs().min(8) {
        send_combo(&[VK_LWIN, VK_CONTROL, key]);
        std::thread::sleep(std::time::Duration::from_millis(180));
    }
}

pub fn switch_to_workspace(current: usize, target: usize) {
    if target == current {
        return;
    }
    switch_desktop_relative(target as i32 - current as i32);
}

/// Switches to the window's desktop if needed, restores it, and activates it.
pub fn activate_window(info: &WindowInfo, current_workspace: usize) {
    let hwnd = HWND(info.hwnd);
    if info.workspace != current_workspace {
        switch_to_workspace(current_workspace, info.workspace);
        std::thread::sleep(std::time::Duration::from_millis(280));
    }
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        let _ = SetForegroundWindow(hwnd);
        let _ = BringWindowToTop(hwnd);
        let _ = SetFocus(hwnd);
    }
}

pub fn close_window(hwnd: isize) {
    let h = HWND(hwnd);
    unsafe {
        let _ = PostMessageW(h, WM_CLOSE, None, None);
    }
}

pub fn minimize_window(hwnd: isize) {
    let h = HWND(hwnd);
    unsafe {
        let _ = ShowWindow(h, SW_MINIMIZE);
    }
}

/// Registers a DWM live thumbnail of `source` on `dest`. Destination
/// coordinates are physical pixels relative to the destination client area.
pub fn register_thumbnail(dest: HWND, source: HWND) -> Option<isize> {
    unsafe { DwmRegisterThumbnail(dest, source).ok() }
}

pub fn update_thumbnail(thumb: isize, x: i32, y: i32, w: i32, h: i32, visible: bool, opacity: u8) {
    let props = DWM_THUMBNAIL_PROPERTIES {
        dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY,
        rcDestination: RECT { left: x, top: y, right: x + w.max(1), bottom: y + h.max(1) },
        rcSource: RECT::default(),
        opacity,
        fVisible: visible.into(),
        fSourceClientAreaOnly: false.into(),
    };
    unsafe {
        let _ = DwmUpdateThumbnailProperties(thumb, &props);
    }
}

pub fn unregister_thumbnail(thumb: isize) {
    unsafe {
        let _ = DwmUnregisterThumbnail(thumb);
    }
}

/// Icons for running windows reuse the executable path icon.
pub fn exe_icon(exe: &str) -> Option<shell_core::ImageData> {
    if exe.is_empty() {
        return None;
    }
    unsafe {
        let w = wide(exe);
        let mut info = SHFILEINFOW::default();
        let r = SHGetFileInfoW(
            PCWSTR(w.as_ptr()),
            windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if r == 0 || info.hIcon.is_invalid() {
            return None;
        }
        let img = crate::apps::hicon_to_image(info.hIcon);
        let _ = DestroyIcon(info.hIcon);
        img
    }
}
