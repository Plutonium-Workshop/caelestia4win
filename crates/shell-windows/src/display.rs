//! Monitor enumeration, DPI and display modes.

use crate::util::{from_wide, wide};
use shell_core::models::{DisplayOutput, MonitorInfo};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, EnumDisplaySettingsW, GetMonitorInfoW, MonitorFromPoint, DEVMODEW, DISPLAY_DEVICEW, ENUM_CURRENT_SETTINGS,
    HDC, HMONITOR, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, SetProcessDpiAwarenessContext, MDT_EFFECTIVE_DPI, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;

pub fn init_dpi_awareness() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

unsafe extern "system" fn enum_monitor(hmon: HMONITOR, _hdc: HDC, _rect: *mut RECT, lparam: LPARAM) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<HMONITOR>);
    list.push(hmon);
    BOOL(1)
}

fn refresh_rate(device: &str) -> u32 {
    let mut dm = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
    let w = wide(device);
    unsafe {
        if EnumDisplaySettingsW(PCWSTR(w.as_ptr()), ENUM_CURRENT_SETTINGS, &mut dm).as_bool() {
            return dm.dmDisplayFrequency.max(1);
        }
    }
    60
}

/// Enumerates active monitors. Primary comes first; others follow left-to-right.
pub fn monitors() -> Vec<MonitorInfo> {
    let mut handles: Vec<HMONITOR> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(enum_monitor), LPARAM(&mut handles as *mut _ as isize));
    }
    let mut out = Vec::new();
    for hmon in handles {
        unsafe {
            let mut mi = MONITORINFOEXW::default();
            mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
            if !GetMonitorInfoW(hmon, &mut mi.monitorInfo as *mut _).as_bool() {
                continue;
            }
            let mut dx = 96u32;
            let mut dy = 96u32;
            let _ = GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            let device = from_wide(&mi.szDevice);
            let id = device.trim_start_matches(r"\\.\").replace(' ', "");
            let name = id
                .strip_prefix("DISPLAY")
                .map(|n| format!("Display {n}"))
                .unwrap_or_else(|| id.clone());
            let r = mi.monitorInfo.rcMonitor;
            let w = mi.monitorInfo.rcWork;
            out.push(MonitorInfo {
                index: 0,
                id,
                name,
                x: r.left,
                y: r.top,
                width: (r.right - r.left).max(1),
                height: (r.bottom - r.top).max(1),
                work_x: w.left,
                work_y: w.top,
                work_width: (w.right - w.left).max(1),
                work_height: (w.bottom - w.top).max(1),
                scale: (dx as f32 / 96.0).max(0.5),
                primary: mi.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
                refresh_hz: refresh_rate(&device),
                hmonitor: hmon.0 as isize,
            });
        }
    }
    out.sort_by(|a, b| b.primary.cmp(&a.primary).then_with(|| a.x.cmp(&b.x)).then_with(|| a.y.cmp(&b.y)));
    for (i, m) in out.iter_mut().enumerate() {
        m.index = i;
    }
    out
}

pub fn primary_monitor() -> MonitorInfo {
    monitors().into_iter().next().unwrap_or(MonitorInfo {
        index: 0,
        id: "DISPLAY1".into(),
        name: "Display 1".into(),
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
        work_x: 0,
        work_y: 0,
        work_width: 1920,
        work_height: 1040,
        scale: 1.0,
        primary: true,
        refresh_hz: 60,
        hmonitor: 0,
    })
}

pub fn monitor_from_point(x: i32, y: i32) -> Option<MonitorInfo> {
    unsafe {
        let hmon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        monitors().into_iter().find(|m| m.hmonitor == hmon.0 as isize)
    }
}

pub fn monitor_at_cursor() -> Option<MonitorInfo> {
    unsafe {
        let mut pt = windows::Win32::Foundation::POINT::default();
        let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt);
        monitor_from_point(pt.x, pt.y)
    }
}

/// All attached display outputs (used by Nexus's Display page).
pub fn display_outputs() -> Vec<DisplayOutput> {
    let mons = monitors();
    let mut out = Vec::new();
    unsafe {
        let mut i = 0u32;
        loop {
            let mut dd = DISPLAY_DEVICEW { cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
            if windows::Win32::Graphics::Gdi::EnumDisplayDevicesW(PCWSTR::null(), i, &mut dd, 0).as_bool() == false {
                break;
            }
            let device = from_wide(&dd.DeviceName);
            if dd.StateFlags & 1 != 0 && !device.is_empty() {
                let mut dm = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
                let w = wide(&device);
                if EnumDisplaySettingsW(PCWSTR(w.as_ptr()), ENUM_CURRENT_SETTINGS, &mut dm).as_bool() {
                    let friendly = from_wide(&dd.DeviceString);
                    let mon = mons.iter().find(|m| device.ends_with(&m.id)).cloned();
                    out.push(DisplayOutput {
                        name: if friendly.is_empty() { device.clone() } else { friendly },
                        width: dm.dmPelsWidth,
                        height: dm.dmPelsHeight,
                        refresh_hz: dm.dmDisplayFrequency.max(1),
                        primary: mon.as_ref().map(|m| m.primary).unwrap_or(false),
                        x: mon.as_ref().map(|m| m.x).unwrap_or(0),
                        y: mon.as_ref().map(|m| m.y).unwrap_or(0),
                    });
                }
            }
            i += 1;
            if i > 32 {
                break;
            }
        }
    }
    out
}

pub fn set_refresh_hint(_hz: u32) {
    // Windows exposes per-monitor refresh control only through vendor APIs; the
    // actual refresh rate is reported from EnumDisplaySettingsW above.
}
