use crate::color::Color;
use crate::image::ImageData;
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Applications and windows
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    /// Executable, shortcut path, or empty for UWP apps.
    pub target: String,
    pub arguments: String,
    /// Application user model id for packaged / Store apps.
    pub aumid: Option<String>,
    pub icon: Option<ImageData>,
}

impl AppEntry {
    pub fn search_text(&self) -> String {
        format!(
            "{} {} {}",
            self.name,
            self.description,
            self.category
        )
        .to_lowercase()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowInfo {
    pub hwnd: isize,
    pub title: String,
    pub class_name: String,
    pub process_id: u32,
    pub exe_path: String,
    pub app_id: Option<String>,
    pub workspace: usize,
    pub minimized: bool,
    pub foreground: bool,
}

#[derive(Clone, Debug, Default)]
pub struct WorkspaceInfo {
    pub index: usize,
    pub id: String,
    pub active: bool,
    pub window_count: usize,
}

#[derive(Clone, Debug, Default)]
pub struct MonitorInfo {
    pub index: usize,
    pub id: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    /// Work area excludes the Windows taskbar.
    pub work_x: i32,
    pub work_y: i32,
    pub work_width: i32,
    pub work_height: i32,
    /// Device DPI / 96.0.
    pub scale: f32,
    pub primary: bool,
    pub refresh_hz: u32,
    pub hmonitor: isize,
}

// ---------------------------------------------------------------------------
// Notifications and clipboard
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Urgency {
    Low,
    Normal,
    Critical,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NotificationItem {
    pub id: u64,
    pub app: String,
    pub app_icon: String,
    pub title: String,
    pub body: String,
    pub timestamp_ms: u64,
    pub urgency: Urgency,
    pub read: bool,
    /// Optional progress 0..=100 (used for battery and similar).
    pub progress: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClipKind {
    Text,
    Image,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClipboardEntry {
    pub id: u64,
    pub kind: ClipKind,
    pub text: Option<String>,
    /// Absolute path to a PNG in the shell data directory.
    pub image_path: Option<String>,
    pub width: u32,
    pub height: u32,
    pub timestamp_ms: u64,
    pub source: String,
    #[serde(skip)]
    pub thumb: Option<ImageData>,
}

// ---------------------------------------------------------------------------
// Media, weather and system telemetry
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct MediaInfo {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub can_play: bool,
    pub can_next: bool,
    pub can_prev: bool,
    pub source_app: String,
    pub art: Option<ImageData>,
    pub art_key: String,
}

impl MediaInfo {
    pub fn progress(&self) -> f32 {
        if self.duration_ms == 0 {
            0.0
        } else {
            (self.position_ms as f32 / self.duration_ms as f32).clamp(0.0, 1.0)
        }
    }
    pub fn available(&self) -> bool {
        !self.title.is_empty()
    }
}

#[derive(Clone, Debug, Default)]
pub struct WeatherInfo {
    pub location: String,
    pub temperature_c: f32,
    pub feels_like_c: f32,
    pub humidity: u8,
    pub description: String,
    pub code: u32,
    pub high_c: f32,
    pub low_c: f32,
    pub updated_ms: u64,
}

#[derive(Clone, Debug, Default)]
pub struct DiskInfo {
    pub mount: String,
    pub label: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

#[derive(Clone, Debug, Default)]
pub struct BatteryInfo {
    pub present: bool,
    pub percent: u8,
    pub charging: bool,
    pub ac_online: bool,
    pub seconds_remaining: Option<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct SystemMetrics {
    pub cpu_percent: f32,
    pub gpu_percent: Option<f32>,
    pub gpu_name: String,
    pub gpu_memory_bytes: u64,
    pub memory_used_bytes: u64,
    pub memory_total_bytes: u64,
    pub disks: Vec<DiskInfo>,
    pub network_down_bps: f64,
    pub network_up_bps: f64,
    pub network_name: String,
    pub network_online: bool,
    pub ip_address: String,
    pub temperature_c: Option<f32>,
    pub battery: BatteryInfo,
    pub uptime_secs: u64,
    pub hostname: String,
    pub username: String,
    pub os_name: String,
    pub os_version: String,
    pub cpu_name: String,
    pub logical_cores: u32,
    pub physical_memory_total_gb: f32,
    pub page_file_used_bytes: u64,
}

impl SystemMetrics {
    pub fn memory_percent(&self) -> f32 {
        if self.memory_total_bytes == 0 {
            0.0
        } else {
            (self.memory_used_bytes as f32 / self.memory_total_bytes as f32 * 100.0).clamp(0.0, 100.0)
        }
    }
    pub fn storage_percent(&self) -> f32 {
        let total: u64 = self.disks.iter().map(|d| d.total_bytes).sum();
        let free: u64 = self.disks.iter().map(|d| d.free_bytes).sum();
        if total == 0 {
            0.0
        } else {
            ((total - free) as f32 / total as f32 * 100.0).clamp(0.0, 100.0)
        }
    }
    pub fn storage_used_bytes(&self) -> u64 {
        let total: u64 = self.disks.iter().map(|d| d.total_bytes).sum();
        let free: u64 = self.disks.iter().map(|d| d.free_bytes).sum();
        total.saturating_sub(free)
    }
    pub fn storage_total_bytes(&self) -> u64 {
        self.disks.iter().map(|d| d.total_bytes).sum()
    }
}

// ---------------------------------------------------------------------------
// Audio, network, power, calendar and wallpapers
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct AudioInfo {
    pub volume: f32,
    pub muted: bool,
    pub device_name: String,
}

impl Default for AudioInfo {
    fn default() -> Self {
        Self { volume: 0.0, muted: false, device_name: "No output device".into() }
    }
}

#[derive(Clone, Debug, Default)]
pub struct NetworkAdapter {
    pub name: String,
    pub description: String,
    pub connected: bool,
    pub kind: String,
    pub link_speed_bps: u64,
    pub address: String,
}

#[derive(Clone, Debug, Default)]
pub struct NetworkState {
    pub online: bool,
    pub wifi_enabled: bool,
    pub wifi_known: bool,
    pub wifi_ssid: String,
    pub wifi_status: String,
    pub bluetooth_enabled: bool,
    pub bluetooth_known: bool,
    pub adapters: Vec<NetworkAdapter>,
}

#[derive(Clone, Debug, Default)]
pub struct PowerPlan {
    pub guid: String,
    pub name: String,
    pub active: bool,
}

#[derive(Clone, Debug, Default)]
pub struct PowerState {
    pub plans: Vec<PowerPlan>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CalendarEvent {
    pub date: String,
    /// Optional `HH:MM` local time.
    pub time: String,
    pub summary: String,
    pub location: String,
}

#[derive(Clone, Debug)]
pub struct WallpaperEntry {
    pub path: String,
    pub name: String,
    pub builtin: bool,
    pub thumb: Option<ImageData>,
}

#[derive(Clone, Debug, Default)]
pub struct DisplayOutput {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub refresh_hz: u32,
    pub primary: bool,
    pub x: i32,
    pub y: i32,
}

pub fn category_color(name: &str, palette_primary: Color) -> Color {
    let hash = name.bytes().fold(0u32, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u32));
    let hue = (hash % 360) as f32;
    let c = Color::from_hsl(hue, 0.36, 0.46);
    c.mix(palette_primary, 0.15)
}
