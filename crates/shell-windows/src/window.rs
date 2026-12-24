//! Top-level window creation, class registration and positioning helpers.
//! Composited surfaces use `WS_EX_NOREDIRECTIONBITMAP` so DirectComposition can
//! present per-pixel-alpha swap chains.

use crate::util::wide;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::HBRUSH;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;

pub type WndProc = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

pub const EX_NOREDIRECTIONBITMAP: u32 = 0x0020_0000;

fn module_instance() -> HINSTANCE {
    unsafe {
        match GetModuleHandleW(PCWSTR::null()) {
            Ok(m) => HINSTANCE(m.0),
            Err(_) => HINSTANCE(0),
        }
    }
}

/// Registers a window class. Existing classes with the same name are accepted.
pub fn register_class(name: &str, proc: WndProc) -> Result<(), String> {
    unsafe {
        let hinst = module_instance();
        let class_w = wide(name);
        let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: HICON::default(),
            hCursor: cursor,
            hbrBackground: HBRUSH::default(),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: PCWSTR(class_w.as_ptr()),
            hIconSm: HICON::default(),
        };
        let atom = RegisterClassExW(&wc);
        if atom == 0 {
            // Class may already exist from a previous call in this process (1410).
            let err = windows::core::Error::from_win32();
            if (err.code().0 as u32) != 0x8007_0582 {
                eprintln!("[caelestia] RegisterClassExW({name}) failed: {err}");
            }
        }
        Ok(())
    }
}

pub struct PopupOptions {
    pub title: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub topmost: bool,
    pub no_activate: bool,
    pub transparent: bool,
    pub focusable: bool,
    pub parent: Option<HWND>,
}

impl Default for PopupOptions {
    fn default() -> Self {
        Self {
            title: "Caelestia".into(),
            x: 0,
            y: 0,
            w: 200,
            h: 100,
            topmost: false,
            no_activate: true,
            transparent: true,
            focusable: false,
            parent: None,
        }
    }
}

/// Creates a borderless popup window suitable for shell surfaces.
pub fn create_popup(class: &str, opts: &PopupOptions) -> Result<HWND, String> {
    unsafe {
        let hinst = module_instance();
        let class_w = wide(class);
        let title_w = wide(&opts.title);
        let mut ex_flags = WS_EX_TOOLWINDOW.0;
        if opts.topmost {
            ex_flags |= WS_EX_TOPMOST.0;
        }
        if opts.no_activate && !opts.focusable {
            ex_flags |= WS_EX_NOACTIVATE.0;
        }
        if opts.transparent {
            ex_flags |= EX_NOREDIRECTIONBITMAP;
        }
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(ex_flags),
            PCWSTR(class_w.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            WS_POPUP,
            opts.x,
            opts.y,
            opts.w.max(1),
            opts.h.max(1),
            opts.parent.unwrap_or_default(),
            HMENU::default(),
            hinst,
            None,
        );
        if hwnd.0 == 0 {
            return Err(format!("CreateWindowExW({class}) failed: {}", windows::core::Error::from_win32()));
        }
        Ok(hwnd)
    }
}

pub fn show(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
}

/// Shows a panel and brings it to the foreground. `SetForegroundWindow` alone
/// is refused by the Windows foreground lock when the shell was not the last
/// input owner, so the calling thread is temporarily attached to the current
/// foreground thread's input queue, which makes the switch reliable.
pub fn show_active(hwnd: HWND) {
    unsafe {
        use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
        use windows::Win32::UI::Input::KeyboardAndMouse::SetActiveWindow;
        let _ = ShowWindow(hwnd, SW_SHOW);
        let fg = GetForegroundWindow();
        let cur = GetCurrentThreadId();
        let mut fg_thread = 0u32;
        if fg.0 != 0 {
            fg_thread = GetWindowThreadProcessId(fg, None);
        }
        let attached = fg_thread != 0 && fg_thread != cur && AttachThreadInput(cur, fg_thread, true).as_bool();
        let _ = BringWindowToTop(hwnd);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetActiveWindow(hwnd);
        let _ = SetFocus(hwnd);
        if attached {
            let _ = AttachThreadInput(cur, fg_thread, false);
        }
    }
}

pub fn hide(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
}

pub fn is_visible(hwnd: HWND) -> bool {
    unsafe { IsWindowVisible(hwnd).as_bool() }
}

/// Moves and resizes a window without activating it.
pub fn set_bounds(hwnd: HWND, x: i32, y: i32, w: i32, h: i32) {
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            if IsWindowVisible(hwnd).as_bool() { HWND_TOPMOST } else { HWND_TOPMOST },
            x,
            y,
            w.max(1),
            h.max(1),
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}

pub fn set_bounds_z(hwnd: HWND, x: i32, y: i32, w: i32, h: i32, topmost: bool) {
    unsafe {
        let insert = if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST };
        let _ = SetWindowPos(hwnd, insert, x, y, w.max(1), h.max(1), SWP_NOACTIVATE);
    }
}

pub fn set_topmost(hwnd: HWND, topmost: bool) {
    unsafe {
        let insert = if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST };
        let _ = SetWindowPos(hwnd, insert, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

/// Places a window directly above another window in z-order without moving it.
pub fn place_above(hwnd: HWND, other: HWND) {
    unsafe {
        let _ = SetWindowPos(hwnd, other, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

pub fn client_size(hwnd: HWND) -> (i32, i32) {
    unsafe {
        let mut r = RECT::default();
        let _ = GetClientRect(hwnd, &mut r);
        ((r.right - r.left).max(1), (r.bottom - r.top).max(1))
    }
}

pub fn window_rect(hwnd: HWND) -> RECT {
    unsafe {
        let mut r = RECT::default();
        let _ = GetWindowRect(hwnd, &mut r);
        r
    }
}

pub fn focus(hwnd: HWND) {
    unsafe {
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(hwnd);
    }
}

pub fn cursor_pos() -> (i32, i32) {
    unsafe {
        let mut p = windows::Win32::Foundation::POINT::default();
        let _ = GetCursorPos(&mut p);
        (p.x, p.y)
    }
}

/// Enables Per-Monitor V2 scaling on a specific window if the process is not
/// yet DPI aware (kept as a no-op safety helper).
pub fn enable_rounded_corners(hwnd: HWND, pref: u32) {
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE};
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &pref as *const u32 as *const core::ffi::c_void,
            std::mem::size_of::<u32>() as u32,
        );
    }
}

/// Removes the window from the taskbar/alt-tab without changing WS_EX styles at runtime.
pub fn hide_from_capture(hwnd: HWND, hide: bool) {
    use windows::Win32::UI::WindowsAndMessaging::{SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE};
    unsafe {
        let _ = SetWindowDisplayAffinity(hwnd, if hide { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE });
    }
}
