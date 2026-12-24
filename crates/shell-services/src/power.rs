//! Windows power schemes (plans) through the documented Power Management API.

use shell_core::models::{PowerPlan, PowerState};
use windows::core::GUID;
use windows::Win32::System::Power::{
    PowerEnumerate, PowerGetActiveScheme, PowerReadFriendlyName, PowerSetActiveScheme, ACCESS_SCHEME,
};

fn guid_to_string(g: GUID) -> String {
    format!(
        "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        g.data1, g.data2, g.data3, g.data4[0], g.data4[1], g.data4[2], g.data4[3], g.data4[4], g.data4[5], g.data4[6], g.data4[7]
    )
}

/// Enumerates all power schemes and marks the active one.
pub fn enumerate_plans() -> PowerState {
    let mut plans = Vec::new();
    unsafe {
        let mut active_ptr: *mut GUID = std::ptr::null_mut();
        let active_guid = if PowerGetActiveScheme(None, &mut active_ptr).is_ok() && !active_ptr.is_null() {
            let g = *active_ptr;
            let _ = windows::Win32::Foundation::LocalFree(windows::Win32::Foundation::HLOCAL(active_ptr as *mut core::ffi::c_void));
            Some(g)
        } else {
            None
        };
        let mut index = 0u32;
        loop {
            let mut buf = [0u8; std::mem::size_of::<GUID>()];
            let mut size = buf.len() as u32;
            let r = PowerEnumerate(None, None, None, ACCESS_SCHEME, index, Some(buf.as_mut_ptr()), &mut size);
            if r.is_err() || size as usize != std::mem::size_of::<GUID>() {
                break;
            }
            let guid = std::ptr::read_unaligned(buf.as_ptr() as *const GUID);
            index += 1;
            let mut name_buf = [0u8; 512];
            let mut name_size = name_buf.len() as u32;
            let name = if PowerReadFriendlyName(None, Some(&guid), None, None, Some(name_buf.as_mut_ptr()), &mut name_size).is_ok() {
                let utf16: Vec<u16> = name_buf[..(name_size as usize).min(name_buf.len())]
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .take_while(|&c| c != 0)
                    .collect();
                String::from_utf16_lossy(&utf16)
            } else {
                String::new()
            };
            let name = if name.trim().is_empty() { format!("Power plan {}", index) } else { name };
            plans.push(PowerPlan {
                guid: guid_to_string(guid),
                name,
                active: active_guid.map(|a| a == guid).unwrap_or(false),
            });
        }
    }
    PowerState { plans }
}

/// Activates a power plan by its GUID string. Returns true on success.
pub fn set_active_plan(guid_str: &str) -> bool {
    let Some(guid) = parse_guid(guid_str) else { return false };
    unsafe { PowerSetActiveScheme(None, Some(&guid)).is_ok() }
}

/// Cycles to the next power scheme and returns its display name.
pub fn cycle_plan() -> Option<String> {
    let state = enumerate_plans();
    if state.plans.is_empty() {
        return None;
    }
    let cur = state.plans.iter().position(|p| p.active).unwrap_or(0);
    let next = &state.plans[(cur + 1) % state.plans.len()];
    if set_active_plan(&next.guid) {
        Some(next.name.clone())
    } else {
        None
    }
}

pub fn parse_guid(s: &str) -> Option<GUID> {
    let parts: Vec<&str> = s.trim().split('-').collect();
    if parts.len() != 5 {
        return None;
    }
    let data1 = u32::from_str_radix(parts[0], 16).ok()?;
    let data2 = u16::from_str_radix(parts[1], 16).ok()?;
    let data3 = u16::from_str_radix(parts[2], 16).ok()?;
    let d4 = parts[3].as_bytes();
    let d5 = parts[4].as_bytes();
    if d4.len() != 4 || d5.len() != 12 {
        return None;
    }
    let hex = |b: u8| -> Option<u8> { (b as char).to_digit(16).map(|v| v as u8) };
    let byte = |a: u8, b: u8| -> Option<u8> { Some(hex(a)? * 16 + hex(b)?) };
    Some(GUID {
        data1,
        data2,
        data3,
        data4: [
            byte(d4[0], d4[1])?,
            byte(d4[2], d4[3])?,
            byte(d5[0], d5[1])?,
            byte(d5[2], d5[3])?,
            byte(d5[4], d5[5])?,
            byte(d5[6], d5[7])?,
            byte(d5[8], d5[9])?,
            byte(d5[10], d5[11])?,
        ],
    })
}
