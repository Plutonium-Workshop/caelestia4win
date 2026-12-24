//! Background workers: metrics, network radios, power plans, media, weather,
//! notifications, wallpaper scanning/loading, app enumeration and the blurred
//! overview backdrop. Workers never touch UI objects; they send snapshots
//! through std::sync::mpsc channels polled by the UI thread.

use shell_core::models::*;
use shell_core::{Color, ImageData, Palette};
use shell_services::network;
use shell_services::power;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

// ---------------------------------------------------------------------------
// Metrics
// ---------------------------------------------------------------------------

pub fn spawn_metrics_worker() -> Receiver<SystemMetrics> {
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("caelestia-metrics".into())
        .spawn(move || {
            let mut collector = shell_services::MetricsCollector::new();
            // First sample seeds CPU/network deltas.
            let first = collector.sample();
            if tx.send(first).is_err() {
                return;
            }
            loop {
                std::thread::sleep(Duration::from_millis(1000));
                let m = collector.sample();
                if tx.send(m).is_err() {
                    break;
                }
            }
        })
        .ok();
    rx
}

// ---------------------------------------------------------------------------
// Network
// ---------------------------------------------------------------------------

pub enum NetCmd {
    #[allow(dead_code)]
    Refresh,
    Wifi(bool),
    Bluetooth(bool),
}

pub enum NetEvent {
    State(NetworkState),
    Result(String),
}

pub fn spawn_net_worker() -> (Sender<NetCmd>, Receiver<NetEvent>) {
    let (cmd_tx, cmd_rx) = channel::<NetCmd>();
    let (ev_tx, ev_rx) = channel::<NetEvent>();
    std::thread::Builder::new()
        .name("caelestia-network".into())
        .spawn(move || {
            use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
            use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let _ = RoInitialize(RO_INIT_MULTITHREADED);
            }
            let mut last = Instant::now() - Duration::from_secs(30);
            loop {
                let cmd = cmd_rx.recv_timeout(Duration::from_millis(500));
                match cmd {
                    Ok(NetCmd::Refresh) => {
                        let _ = ev_tx.send(NetEvent::State(network::query_state()));
                        last = Instant::now();
                    }
                    Ok(NetCmd::Wifi(on)) => match network::set_wifi_enabled(on) {
                        Ok(Some(_)) => {
                            let _ = ev_tx.send(NetEvent::State(network::query_state()));
                            last = Instant::now();
                        }
                        Ok(None) => {
                            let _ = ev_tx.send(NetEvent::Result("No Wi-Fi radio was detected on this PC.".into()));
                        }
                        Err(e) => {
                            let _ = ev_tx.send(NetEvent::Result(format!("Wi-Fi: {e}")));
                        }
                    },
                    Ok(NetCmd::Bluetooth(on)) => match network::set_bluetooth_enabled(on) {
                        Ok(Some(_)) => {
                            let _ = ev_tx.send(NetEvent::State(network::query_state()));
                            last = Instant::now();
                        }
                        Ok(None) => {
                            let _ = ev_tx.send(NetEvent::Result("No Bluetooth radio was detected on this PC.".into()));
                        }
                        Err(e) => {
                            let _ = ev_tx.send(NetEvent::Result(format!("Bluetooth: {e}")));
                        }
                    },
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
                if last.elapsed() >= Duration::from_millis(2500) {
                    let _ = ev_tx.send(NetEvent::State(network::query_state()));
                    last = Instant::now();
                }
            }
        })
        .ok();
    (cmd_tx, ev_rx)
}

// ---------------------------------------------------------------------------
// Power plans
// ---------------------------------------------------------------------------

pub enum PowerCmd {
    #[allow(dead_code)]
    Refresh,
    Cycle,
    Set(String),
}

pub fn spawn_power_worker() -> (Sender<PowerCmd>, Receiver<PowerState>, Receiver<String>) {
    let (cmd_tx, cmd_rx) = channel::<PowerCmd>();
    let (state_tx, state_rx) = channel::<PowerState>();
    let (msg_tx, msg_rx) = channel::<String>();
    std::thread::Builder::new()
        .name("caelestia-power".into())
        .spawn(move || {
            let mut last = Instant::now() - Duration::from_secs(30);
            loop {
                let cmd = cmd_rx.recv_timeout(Duration::from_millis(600));
                match cmd {
                    Ok(PowerCmd::Refresh) => {
                        let _ = state_tx.send(power::enumerate_plans());
                        last = Instant::now();
                    }
                    Ok(PowerCmd::Cycle) => {
                        if let Some(name) = power::cycle_plan() {
                            let _ = msg_tx.send(format!("Power plan changed to {name}"));
                        } else {
                            let _ = msg_tx.send("Could not change the power plan.".into());
                        }
                        let _ = state_tx.send(power::enumerate_plans());
                        last = Instant::now();
                    }
                    Ok(PowerCmd::Set(guid)) => {
                        if power::set_active_plan(&guid) {
                            let plans = power::enumerate_plans();
                            if let Some(p) = plans.plans.iter().find(|p| p.active) {
                                let _ = msg_tx.send(format!("Power plan changed to {}", p.name));
                            }
                            let _ = state_tx.send(plans);
                        } else {
                            let _ = msg_tx.send("Could not activate that power plan.".into());
                        }
                        last = Instant::now();
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
                if last.elapsed() >= Duration::from_millis(4000) {
                    let _ = state_tx.send(power::enumerate_plans());
                    last = Instant::now();
                }
            }
        })
        .ok();
    (cmd_tx, state_rx, msg_rx)
}

// ---------------------------------------------------------------------------
// Applications
// ---------------------------------------------------------------------------

pub fn spawn_apps_worker() -> Receiver<Vec<AppEntry>> {
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("caelestia-apps".into())
        .spawn(move || {
            let apps = shell_windows::apps::enumerate_apps();
            let _ = tx.send(apps);
        })
        .ok();
    rx
}

// ---------------------------------------------------------------------------
// Wallpapers
// ---------------------------------------------------------------------------

pub struct WallpaperScan {
    pub entries: Vec<WallpaperEntry>,
    pub dir: String,
    pub error: Option<String>,
}

pub fn spawn_wallpaper_scan(dir: PathBuf) -> Receiver<WallpaperScan> {
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("caelestia-wallscan".into())
        .spawn(move || {
            let mut entries = Vec::new();
            let bundled = shell_core::paths::asset("wallpaper.webp");
            if bundled.exists() {
                let thumb = ImageData::load(&bundled, Some(320)).ok();
                entries.push(WallpaperEntry {
                    path: bundled.to_string_lossy().to_string(),
                    name: "Caelestia".into(),
                    builtin: true,
                    thumb,
                });
            }
            let mut error = None;
            if dir.exists() {
                let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
                    .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_file() && shell_core::paths::is_image_file(p)).collect())
                    .unwrap_or_default();
                files.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
                for (i, path) in files.into_iter().enumerate() {
                    if i >= 80 {
                        break;
                    }
                    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Wallpaper".into());
                    let thumb = ImageData::load(&path, Some(320)).ok();
                    entries.push(WallpaperEntry { path: path.to_string_lossy().to_string(), name, builtin: false, thumb });
                }
            } else {
                error = Some(format!("Folder does not exist yet: {}", dir.display()));
            }
            let _ = tx.send(WallpaperScan { entries, dir: dir.to_string_lossy().to_string(), error });
        })
        .ok();
    rx
}

pub struct LoadedWallpaper {
    pub path: String,
    pub name: String,
    pub image: ImageData,
    pub seed: Option<Color>,
}

pub fn spawn_wallpaper_load(path: PathBuf, name: Option<String>) -> Receiver<Result<LoadedWallpaper, String>> {
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("caelestia-wallload".into())
        .spawn(move || {
            let res = ImageData::load(&path, Some(2560)).map(|image| {
                let seed = Palette::extract_seed(&image);
                let name = name.unwrap_or_else(|| {
                    if path == shell_core::paths::asset("wallpaper.webp") {
                        "Caelestia".into()
                    } else {
                        path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Wallpaper".into())
                    }
                });
                LoadedWallpaper { path: path.to_string_lossy().to_string(), name, image, seed }
            });
            let _ = tx.send(res);
        })
        .ok();
    rx
}

pub fn spawn_icon_load(path: String) -> Receiver<Option<(String, ImageData)>> {
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("caelestia-icon".into())
        .spawn(move || {
            let img = shell_windows::desktop::exe_icon(&path);
            let _ = tx.send(img.map(|i| (path, i)));
        })
        .ok();
    rx
}

// ---------------------------------------------------------------------------
// Overview backdrop
// ---------------------------------------------------------------------------

pub fn spawn_backdrop_worker(x: i32, y: i32, w: i32, h: i32, tw: u32, th: u32) -> Receiver<Option<ImageData>> {
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("caelestia-backdrop".into())
        .spawn(move || {
            let res = shell_windows::system::capture_screen(x, y, w, h)
                .ok()
                .map(|src| shell_windows::system::blurred_backdrop(&src, tw.max(16), th.max(16)));
            let _ = tx.send(res);
        })
        .ok();
    rx
}

/// Reads an ICS calendar file. Returns (events, error).
pub fn load_events(path: &Path) -> (Vec<CalendarEvent>, Option<String>) {
    if !path.exists() {
        return (Vec::new(), None);
    }
    match std::fs::read_to_string(path) {
        Ok(text) => (shell_core::format::parse_ics(&text), None),
        Err(e) => (Vec::new(), Some(format!("Could not read {}: {e}", path.display()))),
    }
}
