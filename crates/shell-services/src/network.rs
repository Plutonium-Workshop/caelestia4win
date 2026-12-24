//! Network adapter enumeration, Wi-Fi SSID lookup and radio toggles.
//! Wi-Fi / Bluetooth radios use the WinRT `Windows.Devices.Radios` API.

use shell_core::models::{NetworkAdapter, NetworkState};
use windows::Devices::Radios::{Radio, RadioKind, RadioState};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::NetworkManagement::WiFi::{
    wlan_intf_opcode_current_connection, WlanCloseHandle, WlanEnumInterfaces, WlanOpenHandle, WlanQueryInterface,
    WLAN_CONNECTION_ATTRIBUTES, WLAN_INTERFACE_INFO_LIST,
};

fn align16(buf: &[u8]) -> usize {
    // Helper for the rare case of unaligned pointer walking; kept for clarity.
    buf.as_ptr() as usize
}

/// Returns the SSID of the first interface with an active WLAN connection.
pub fn wifi_ssid() -> Option<String> {
    unsafe {
        let mut negotiated = 0u32;
        let mut handle = windows::Win32::Foundation::HANDLE::default();
        if WlanOpenHandle(2, None, &mut negotiated, &mut handle) != 0 {
            return None;
        }
        let mut list_ptr: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        let mut ssid = None;
        if WlanEnumInterfaces(handle, None, &mut list_ptr) == 0 && !list_ptr.is_null() {
            let count = (*list_ptr).dwNumberOfItems as usize;
            let base: *const windows::Win32::NetworkManagement::WiFi::WLAN_INTERFACE_INFO = (*list_ptr).InterfaceInfo.as_ptr();
            for i in 0..count {
                let info = &*base.add(i);
                if info.isState != windows::Win32::NetworkManagement::WiFi::wlan_interface_state_connected {
                    continue;
                }
                let mut data_size = 0u32;
                let mut data: *mut core::ffi::c_void = std::ptr::null_mut();
                let mut opcode_type = Default::default();
                let r = WlanQueryInterface(
                    handle,
                    &info.InterfaceGuid,
                    wlan_intf_opcode_current_connection,
                    None,
                    &mut data_size,
                    &mut data,
                    Some(&mut opcode_type),
                );
                if r == 0 && !data.is_null() {
                    let attrs = &*(data as *const WLAN_CONNECTION_ATTRIBUTES);
                    let sec = &attrs.wlanAssociationAttributes;
                    let len = (sec.dot11Ssid.uSSIDLength as usize).min(32);
                    let s = String::from_utf8_lossy(&sec.dot11Ssid.ucSSID[..len]).to_string();
                    if !s.is_empty() {
                        ssid = Some(s);
                    }
                    let _ = windows::Win32::Foundation::LocalFree(windows::Win32::Foundation::HLOCAL(data));
                    break;
                }
            }
            let _ = windows::Win32::Foundation::LocalFree(windows::Win32::Foundation::HLOCAL(list_ptr as *mut core::ffi::c_void));
        }
        let _ = WlanCloseHandle(handle, None);
        let _ = align16(&[]);
        ssid
    }
}

/// Enumerates adapters from the IP Helper table. Only rows with a real alias
/// and an operational or admin-up state are included.
pub fn adapters() -> Vec<NetworkAdapter> {
    let mut out = Vec::new();
    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut table).is_err() || table.is_null() {
            return out;
        }
        let n = (*table).NumEntries as usize;
        let rows = &(*table).Table[0] as *const MIB_IF_ROW2;
        for i in 0..n {
            let row = &*rows.add(i);
            let end = row.Alias.iter().position(|&c| c == 0).unwrap_or(row.Alias.len());
            let name = String::from_utf16_lossy(&row.Alias[..end]).to_string();
            let dend = row.Description.iter().position(|&c| c == 0).unwrap_or(row.Description.len());
            let description = String::from_utf16_lossy(&row.Description[..dend]).to_string();
            if name.is_empty() {
                continue;
            }
            if row.Type == 24 {
                continue; // loopback
            }
            let connected = row.OperStatus == IfOperStatusUp;
            let kind = match row.Type {
                6 => "Ethernet",
                71 => "Wi-Fi",
                131 => "Tunnel",
                243 | 244 => "Bluetooth",
                _ => {
                    let low = format!("{name} {description}").to_lowercase();
                    if low.contains("wi-fi") || low.contains("wlan") || low.contains("wireless") {
                        "Wi-Fi"
                    } else if low.contains("bluetooth") {
                        "Bluetooth"
                    } else if low.contains("vpn") || low.contains("tunnel") {
                        "VPN"
                    } else {
                        "Network"
                    }
                }
            };
            out.push(NetworkAdapter {
                name,
                description,
                connected,
                kind: kind.into(),
                link_speed_bps: if connected { row.ReceiveLinkSpeed } else { 0 },
                address: String::new(),
            });
        }
        let _ = FreeMibTable(table as *const core::ffi::c_void);
    }
    // Connected adapters first, then by name.
    out.sort_by(|a, b| b.connected.cmp(&a.connected).then_with(|| a.name.cmp(&b.name)));
    out
}

fn find_radio(kind: RadioKind) -> Option<Radio> {
    let radios = Radio::GetRadiosAsync().ok()?.get().ok()?;
    for r in radios {
        if let Ok(k) = r.Kind() {
            if k == kind {
                return Some(r);
            }
        }
    }
    None
}

fn radio_state(kind: RadioKind) -> (bool, Option<bool>) {
    match find_radio(kind) {
        Some(r) => {
            let enabled = r.State().map(|s| s == RadioState::On).unwrap_or(false);
            (true, Some(enabled))
        }
        None => (false, None),
    }
}

/// Toggles the Wi-Fi radio. Returns `Ok(Some(new_state))` on success,
/// `Ok(None)` when the device has no Wi-Fi radio, and `Err` on access failure.
pub fn set_wifi_enabled(on: bool) -> Result<Option<bool>, String> {
    set_radio(RadioKind::WiFi, on)
}

pub fn set_bluetooth_enabled(on: bool) -> Result<Option<bool>, String> {
    set_radio(RadioKind::Bluetooth, on)
}

fn set_radio(kind: RadioKind, on: bool) -> Result<Option<bool>, String> {
    let Some(radio) = find_radio(kind) else { return Ok(None) };
    let target = if on { RadioState::On } else { RadioState::Off };
    let result = radio.SetStateAsync(target).map_err(|e| e.to_string())?.get().map_err(|e| e.to_string())?;
    // RadioAccessStatus::Allowed == 0
    if result.0 == 0 {
        Ok(Some(on))
    } else {
        Err("Windows denied the radio change (access not allowed)".into())
    }
}

pub fn query_state() -> NetworkState {
    let ads = adapters();
    let online = ads.iter().any(|a| a.connected);
    let (wifi_known, wifi_on) = radio_state(RadioKind::WiFi);
    let (bt_known, bt_on) = radio_state(RadioKind::Bluetooth);
    let ssid = if wifi_on.unwrap_or(true) && ads.iter().any(|a| a.kind == "Wi-Fi" && a.connected) {
        wifi_ssid().unwrap_or_default()
    } else {
        String::new()
    };
    NetworkState {
        online,
        wifi_enabled: wifi_on.unwrap_or(false),
        wifi_known,
        wifi_ssid: ssid.clone(),
        wifi_status: if !wifi_known {
            "No Wi-Fi radio".into()
        } else if !wifi_on.unwrap_or(false) {
            "Wi-Fi off".into()
        } else if ssid.is_empty() {
            "Not connected".into()
        } else {
            format!("Connected to {ssid}")
        },
        bluetooth_enabled: bt_on.unwrap_or(false),
        bluetooth_known: bt_known,
        adapters: ads,
    }
}
