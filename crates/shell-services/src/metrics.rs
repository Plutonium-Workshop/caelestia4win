//! Real Windows telemetry: CPU, memory, disks, battery, network throughput and
//! optional GPU / thermal-zone performance counters.

use shell_core::models::{BatteryInfo, DiskInfo, SystemMetrics};
use std::time::Instant;
use windows::core::PCWSTR;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_DESC1, DXGI_ADAPTER_FLAG_SOFTWARE};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDriveStringsW};

const DRIVE_FIXED: u32 = 3;
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_MORE_DATA,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{GetActiveProcessorCount, GetSystemTimes};
use winreg::enums::HKEY_LOCAL_MACHINE;
use winreg::RegKey;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn ft(v: FILETIME) -> u64 {
    ((v.dwHighDateTime as u64) << 32) | v.dwLowDateTime as u64
}

fn reg_string(path: &str, value: &str) -> String {
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(path)
        .and_then(|k| k.get_value::<String, _>(value))
        .unwrap_or_default()
}

fn reg_u32(path: &str, value: &str) -> u32 {
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(path)
        .and_then(|k| k.get_value::<u32, _>(value))
        .unwrap_or(0)
}

/// Queries the first hardware DXGI adapter.
pub fn gpu_static_info() -> (String, u64) {
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else {
            return (String::new(), 0);
        };
        let mut fallback: Option<(String, u64)> = None;
        for i in 0..8u32 {
            let Ok(adapter) = factory.EnumAdapters1(i) else { break };
            let mut desc = DXGI_ADAPTER_DESC1::default();
            if adapter.GetDesc1(&mut desc).is_err() {
                continue;
            }
            let end = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
            let name = String::from_utf16_lossy(&desc.Description[..end]).trim().to_string();
            if name.is_empty() {
                continue;
            }
            let info = (name, desc.DedicatedVideoMemory as u64);
            if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0 {
                return info;
            }
            if fallback.is_none() {
                fallback = Some(info);
            }
        }
        fallback.unwrap_or_default()
    }
}

struct PdhCounters {
    query: isize,
    gpu: Option<isize>,
    thermal: Option<isize>,
    primed: bool,
}

impl PdhCounters {
    fn new() -> Self {
        unsafe {
            let mut query: isize = 0;
            let null = [0u16; 1];
            let status = PdhOpenQueryW(PCWSTR(null.as_ptr()), 0, &mut query);
            if status != 0 {
                return Self { query: 0, gpu: None, thermal: None, primed: false };
            }
            let add = |path: &str| -> Option<isize> {
                let w = wide(path);
                let mut counter: isize = 0;
                let st = PdhAddEnglishCounterW(query, PCWSTR(w.as_ptr()), 0, &mut counter);
                if st == 0 {
                    Some(counter)
                } else {
                    None
                }
            };
            let gpu = add(r"\GPU Engine(*)\Utilization Percentage");
            let thermal = add(r"\Thermal Zone Information(*)\Temperature");
            let _ = PdhCollectQueryData(query);
            Self { query, gpu, thermal, primed: gpu.is_some() || thermal.is_some() }
        }
    }

    fn read_array(&self, counter: isize) -> Vec<f64> {
        let mut out = Vec::new();
        unsafe {
            let mut size: u32 = 0;
            let mut count: u32 = 0;
            let status = PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None);
            if status != PDH_MORE_DATA || size == 0 || count == 0 || count > 4096 {
                return out;
            }
            let mut buf: Vec<u64> = vec![0; (size as usize + 7) / 8];
            let mut size2 = size;
            let status = PdhGetFormattedCounterArrayW(
                counter,
                PDH_FMT_DOUBLE,
                &mut size2,
                &mut count,
                Some(buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W),
            );
            if status != 0 {
                return out;
            }
            let ptr = buf.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W;
            for i in 0..count as usize {
                let item = *ptr.add(i);
                if item.FmtValue.CStatus <= 1 {
                    let v = item.FmtValue.Anonymous.doubleValue;
                    if v.is_finite() {
                        out.push(v);
                    }
                }
            }
        }
        out
    }

    fn gpu_percent(&mut self) -> Option<f32> {
        if !self.primed || self.gpu.is_none() || self.query == 0 {
            return None;
        }
        unsafe {
            let _ = PdhCollectQueryData(self.query);
        }
        let values = self.read_array(self.gpu?);
        if values.is_empty() {
            return None;
        }
        let sum: f64 = values.into_iter().sum();
        Some((sum as f32).clamp(0.0, 100.0))
    }

    fn temperature(&mut self) -> Option<f32> {
        if !self.primed || self.thermal.is_none() || self.query == 0 {
            return None;
        }
        let values = self.read_array(self.thermal?);
        let mut best: Option<f32> = None;
        for v in values {
            // ACPI thermal zones report deci-Kelvin.
            let c = if v > 1000.0 { v / 10.0 - 273.15 } else { v - 273.15 };
            if c.is_finite() && (-20.0..=130.0).contains(&c) {
                best = Some(best.map_or(c as f32, |b: f32| b.max(c as f32)));
            }
        }
        best
    }
}

impl Drop for PdhCounters {
    fn drop(&mut self) {
        if self.query != 0 {
            unsafe {
                let _ = PdhCloseQuery(self.query);
            }
        }
    }
}

struct NetCounters {
    in_octets: u64,
    out_octets: u64,
    at: Instant,
}

/// Stateful sampler. It keeps the previous CPU times, network byte counters
/// and PDH query so each sample yields rates instead of totals.
pub struct MetricsCollector {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    have_cpu: bool,
    pdh: PdhCounters,
    net: Option<NetCounters>,
    static_metrics: SystemMetrics,
    gpu_known: bool,
}

impl MetricsCollector {
    pub fn new() -> Self {
        let (gpu_name, gpu_memory_bytes) = gpu_static_info();
        let nt = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        let build = reg_u32(nt, "CurrentBuildNumber");
        let ubr = reg_u32(nt, "UBR");
        let mut product = reg_string(nt, "ProductName");
        if build >= 22000 && product.contains("Windows 10") {
            product = product.replace("Windows 10", "Windows 11");
        }
        if product.is_empty() {
            product = "Windows".into();
        }
        let display = reg_string(nt, "DisplayVersion");
        let os_version = if display.is_empty() {
            format!("Build {build}.{ubr}")
        } else {
            format!("{display} (build {build}.{ubr})")
        };
        let cpu_name = reg_string(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let total_ram = {
            let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
            unsafe {
                let _ = GlobalMemoryStatusEx(&mut m);
            }
            m.ullTotalPhys
        };
        let static_metrics = SystemMetrics {
            gpu_name,
            gpu_memory_bytes,
            hostname: std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows PC".into()),
            username: std::env::var("USERNAME").unwrap_or_else(|_| "User".into()),
            os_name: product,
            os_version,
            cpu_name: if cpu_name.is_empty() { "Processor".into() } else { cpu_name },
            logical_cores: unsafe { GetActiveProcessorCount(0xFFFF) }.max(1),
            physical_memory_total_gb: total_ram as f32 / (1024.0 * 1024.0 * 1024.0),
            ..Default::default()
        };
        Self {
            prev_idle: 0,
            prev_kernel: 0,
            prev_user: 0,
            have_cpu: false,
            pdh: PdhCounters::new(),
            net: None,
            static_metrics,
            gpu_known: false,
        }
    }

    fn cpu_percent(&mut self) -> f32 {
        unsafe {
            let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
            if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_err() {
                return 0.0;
            }
            let (i, k, u) = (ft(idle), ft(kernel), ft(user));
            if !self.have_cpu {
                self.prev_idle = i;
                self.prev_kernel = k;
                self.prev_user = u;
                self.have_cpu = true;
                return 0.0;
            }
            let di = i.saturating_sub(self.prev_idle);
            let dk = k.saturating_sub(self.prev_kernel);
            let du = u.saturating_sub(self.prev_user);
            self.prev_idle = i;
            self.prev_kernel = k;
            self.prev_user = u;
            let total = dk.saturating_add(du);
            if total == 0 {
                return 0.0;
            }
            let busy = total.saturating_sub(di);
            (busy as f32 / total as f32 * 100.0).clamp(0.0, 100.0)
        }
    }

    fn network_rate(&mut self) -> (f64, f64, String, bool) {
        let mut in_total = 0u64;
        let mut out_total = 0u64;
        let mut online = false;
        let mut best_name = String::new();
        let mut best_speed = 0u64;
        unsafe {
            let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
            if GetIfTable2(&mut table).is_ok() && !table.is_null() {
                let n = (*table).NumEntries as usize;
                let rows = (&(*table).Table[0] as *const MIB_IF_ROW2).add(0);
                for i in 0..n {
                    let row = &*rows.add(i);
                    // Type 24 = software loopback; skip loopback and down adapters.
                    if row.Type == 24 || row.OperStatus != IfOperStatusUp {
                        continue;
                    }
                    let end = row.Alias.iter().position(|&c| c == 0).unwrap_or(row.Alias.len());
                    let name = String::from_utf16_lossy(&row.Alias[..end]).to_string();
                    if row.Description.iter().all(|&c| c == 0) && name.is_empty() {
                        continue;
                    }
                    in_total = in_total.saturating_add(row.InOctets);
                    out_total = out_total.saturating_add(row.OutOctets);
                    online = true;
                    let speed = row.ReceiveLinkSpeed.max(row.TransmitLinkSpeed);
                    if speed >= best_speed {
                        best_speed = speed;
                        best_name = name;
                    }
                }
                let _ = FreeMibTable(table as *const core::ffi::c_void);
            }
        }
        let now = Instant::now();
        let (down, up) = if let Some(prev) = &self.net {
            let dt = now.duration_since(prev.at).as_secs_f64().max(0.001);
            let di = in_total.saturating_sub(prev.in_octets) as f64 / dt;
            let do_ = out_total.saturating_sub(prev.out_octets) as f64 / dt;
            // Guard against counter resets / adapter changes.
            (if di >= 0.0 && di < 1e11 { di } else { 0.0 }, if do_ >= 0.0 && do_ < 1e11 { do_ } else { 0.0 })
        } else {
            (0.0, 0.0)
        };
        self.net = Some(NetCounters { in_octets: in_total, out_octets: out_total, at: now });
        (down, up, best_name, online)
    }

    fn battery() -> BatteryInfo {
        let mut s = SYSTEM_POWER_STATUS::default();
        unsafe {
            if GetSystemPowerStatus(&mut s).is_err() {
                return BatteryInfo::default();
            }
        }
        let no_battery = s.BatteryFlag & 128 != 0;
        let percent_known = s.BatteryLifePercent != 255;
        let present = !no_battery && percent_known;
        let ac_online = s.ACLineStatus == 1;
        let charging = s.BatteryFlag & 8 != 0 || (present && ac_online && s.BatteryLifePercent < 100);
        let seconds_remaining = if present && s.BatteryLifeTime != u32::MAX && !charging {
            Some(s.BatteryLifeTime)
        } else {
            None
        };
        BatteryInfo {
            present,
            percent: if percent_known { s.BatteryLifePercent } else { 0 },
            charging,
            ac_online,
            seconds_remaining,
        }
    }

    fn disks() -> Vec<DiskInfo> {
        let mut out = Vec::new();
        let mut buf = [0u16; 512];
        let len = unsafe { GetLogicalDriveStringsW(Some(&mut buf)) } as usize;
        if len == 0 {
            return out;
        }
        let mut start = 0;
        for i in 0..len {
            if buf[i] == 0 {
                if i > start {
                    let root = String::from_utf16_lossy(&buf[start..i]);
                    let w = wide(&root);
                    unsafe {
                        if GetDriveTypeW(PCWSTR(w.as_ptr())) == DRIVE_FIXED {
                            let (mut total, mut free) = (0u64, 0u64);
                            if GetDiskFreeSpaceExW(PCWSTR(w.as_ptr()), None, Some(&mut total), Some(&mut free)).is_ok()
                                && total > 0
                            {
                                out.push(DiskInfo {
                                    mount: root.trim_end_matches('\\').to_string(),
                                    label: "Local Disk".into(),
                                    total_bytes: total,
                                    free_bytes: free,
                                });
                            }
                        }
                    }
                }
                start = i + 1;
            }
        }
        out.sort_by(|a, b| a.mount.cmp(&b.mount));
        out
    }

    pub fn sample(&mut self) -> SystemMetrics {
        let cpu = self.cpu_percent();
        let gpu = self.pdh.gpu_percent();
        if gpu.is_some() {
            self.gpu_known = true;
        }
        let temp = self.pdh.temperature();
        let mem = unsafe {
            let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
            let _ = GlobalMemoryStatusEx(&mut m);
            m
        };
        let (down, up, name, online) = self.network_rate();
        let mut m = self.static_metrics.clone();
        m.cpu_percent = cpu;
        m.gpu_percent = gpu;
        m.temperature_c = temp;
        m.memory_total_bytes = mem.ullTotalPhys;
        m.memory_used_bytes = mem.ullTotalPhys.saturating_sub(mem.ullAvailPhys);
        m.page_file_used_bytes = mem.ullTotalPageFile.saturating_sub(mem.ullAvailPageFile);
        m.disks = Self::disks();
        m.network_down_bps = down;
        m.network_up_bps = up;
        m.network_name = name;
        m.network_online = online;
        m.battery = Self::battery();
        m.uptime_secs = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } / 1000;
        m
    }
}

impl Default for MetricsCollector {
    fn default() -> Self {
        Self::new()
    }
}
