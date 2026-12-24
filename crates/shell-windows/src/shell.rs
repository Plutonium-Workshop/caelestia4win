//! Explorer coexistence: taskbar visibility, desktop icons, tray notification
//! icon bridge, restarting Explorer if it was closed, and the single-instance
//! lock. Nothing here edits Explorer's binaries or registry shell settings.

use crate::util::wide;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::*;

fn find_class(name: &str) -> HWND {
    unsafe {
        let w = wide(name);
        FindWindowW(PCWSTR(w.as_ptr()), PCWSTR::null())
    }
}

unsafe extern "system" fn enum_taskbars_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<HWND>);
    list.push(hwnd);
    BOOL(1)
}

fn taskbar_windows() -> Vec<HWND> {
    let mut out = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(enum_taskbars_proc), LPARAM(&mut out as *mut _ as isize));
    }
    out.into_iter()
        .filter(|h| {
            let cls = crate::util::from_wide(&{
                let mut buf = [0u16; 128];
                let n = unsafe { GetClassNameW(*h, &mut buf) };
                buf[..n.max(0) as usize].to_vec()
            });
            cls == "Shell_TrayWnd" || cls == "Shell_SecondaryTrayWnd"
        })
        .collect()
}

/// Shows or hides the Windows taskbars. Hiding uses `ShowWindow(SW_HIDE)` on
/// Explorer's own taskbar windows; Explorer itself keeps running, and the
/// watchdog or `restore_explorer_ui` shows them again on exit or crash.
pub fn set_taskbar_visible(visible: bool) -> usize {
    let bars = taskbar_windows();
    unsafe {
        for h in &bars {
            let _ = ShowWindow(*h, if visible { SW_SHOW } else { SW_HIDE });
        }
    }
    bars.len()
}

pub fn taskbar_visible() -> bool {
    taskbar_windows().into_iter().any(|h| unsafe { IsWindowVisible(h).as_bool() })
}

/// Hides or restores the desktop icon list while keeping wallpaper/Explorer alive.
pub fn set_desktop_icons_visible(visible: bool) -> bool {
    unsafe {
        // Icons live under SHELLDLL_DefView -> SysListView32 inside Progman or a WorkerW.
        let progman = find_class("Progman");
        if progman.0 != 0 {
            let defview = FindWindowExW(progman, None, PCWSTR(wide("SHELLDLL_DefView").as_ptr()), PCWSTR::null());
            if defview.0 != 0 {
                let list = FindWindowExW(defview, None, PCWSTR(wide("SysListView32").as_ptr()), PCWSTR::null());
                if list.0 != 0 {
                    let _ = ShowWindow(list, if visible { SW_SHOW } else { SW_HIDE });
                    return true;
                }
                let _ = ShowWindow(defview, if visible { SW_SHOW } else { SW_HIDE });
                return true;
            }
        }
        false
    }
}

/// Starts explorer.exe again if the user or a crash closed it. Only used when
/// the shell itself is running so the taskbar can be restored safely.
pub fn ensure_explorer_running() -> bool {
    if find_class("Shell_TrayWnd").0 != 0 {
        return false;
    }
    let _ = crate::apps::shell_execute("explorer.exe", "");
    true
}

/// Own tray icon (shown only when the Windows taskbar is visible). Clicking it
/// activates the shell (NIN_SELECT / WM_LBUTTONUP), double click opens Nexus.
pub struct TrayIcon {
    hwnd: HWND,
    added: bool,
}

pub const WM_TRAYICON: u32 = WM_APP + 42;

impl TrayIcon {
    pub fn new(hwnd: HWND) -> Self {
        Self { hwnd, added: false }
    }

    pub fn add(&mut self, tooltip: &str, icon: HICON) {
        if self.added {
            return;
        }
        unsafe {
            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: 1,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                uCallbackMessage: WM_TRAYICON,
                hIcon: if icon.is_invalid() { LoadIconW(None, IDI_APPLICATION).unwrap_or_default() } else { icon },
                ..Default::default()
            };
            let tip: Vec<u16> = tooltip.encode_utf16().take(127).collect();
            nid.szTip[..tip.len()].copy_from_slice(&tip);
            if Shell_NotifyIconW(NIM_ADD, &nid).as_bool() {
                self.added = true;
            }
        }
    }

    pub fn remove(&mut self) {
        if !self.added {
            return;
        }
        unsafe {
            let nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: 1,
                ..Default::default()
            };
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        }
        self.added = false;
    }

    pub fn set_tooltip(&mut self, tooltip: &str) {
        if !self.added {
            return;
        }
        unsafe {
            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: 1,
                uFlags: NIF_TIP,
                ..Default::default()
            };
            let tip: Vec<u16> = tooltip.encode_utf16().take(127).collect();
            nid.szTip[..tip.len()].copy_from_slice(&tip);
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }
}

/// Named mutex used to keep one shell instance. Returns (handle, already_running).
pub fn single_instance_mutex(name: &str) -> (isize, bool) {
    use windows::Win32::Foundation::GetLastError;
    use windows::Win32::System::Threading::CreateMutexW;
    unsafe {
        let w = wide(name);
        match CreateMutexW(None, false, PCWSTR(w.as_ptr())) {
            Ok(h) => {
                let already = GetLastError()
                    .err()
                    .map(|e| (e.code().0 & 0xFFFF) as u32 == 183)
                    .unwrap_or(false); // ERROR_ALREADY_EXISTS
                (h.0 as isize, already)
            }
            Err(_) => (0, false),
        }
    }
}
