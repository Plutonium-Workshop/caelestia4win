//! Shell state, window creation and layout, background workers and service
//! helpers. The message loop, drawing, input dispatch and actions live in
//! `ui.rs`.

use crate::workers::*;
use shell_core::config::*;
use shell_core::format::LocalTime;
use shell_core::models::*;
use shell_core::{Color, Easing, ImageData, Palette, Rect, Tokens, Tween};
use shell_installer as installer;
use shell_panels::bar::dock_items;
use shell_panels::*;
use shell_renderer::{Graphics, RenderSurface};
use shell_windows::clipboard as clip;
use shell_windows::desktop;
use shell_windows::display;
use shell_windows::hotkeys::{self, *};
use shell_windows::shell as wshell;
use shell_windows::tiling::{self, MonitorArea, PhysRect, Reservations, Tiler};
use shell_windows::window as wutil;
use shell_windows::system;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFO};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Surf {
    Desktop(usize),
    Bar(usize),
    Dock(usize),
    Launcher,
    Dashboard,
    Sidebar,
    Overview,
    Session,
    Nexus,
    Emoji,
    Osd,
    Lock,
}

impl Surf {
    pub fn panel(self) -> Option<Panel> {
        match self {
            Surf::Launcher => Some(Panel::Launcher),
            Surf::Dashboard => Some(Panel::Dashboard),
            Surf::Sidebar => Some(Panel::Sidebar),
            Surf::Overview => Some(Panel::Overview),
            Surf::Session => Some(Panel::Session),
            Surf::Nexus => Some(Panel::Nexus),
            Surf::Emoji => Some(Panel::Emoji),
            Surf::Lock => Some(Panel::Lock),
            _ => None,
        }
    }
    pub fn from_panel(p: Panel) -> Surf {
        match p {
            Panel::Launcher => Surf::Launcher,
            Panel::Dashboard => Surf::Dashboard,
            Panel::Sidebar => Surf::Sidebar,
            Panel::Overview => Surf::Overview,
            Panel::Session => Surf::Session,
            Panel::Nexus => Surf::Nexus,
            Panel::Emoji => Surf::Emoji,
            Panel::Lock => Surf::Lock,
        }
    }
}

pub struct Win {
    pub surf: Surf,
    pub hwnd: HWND,
    pub gfx: RenderSurface,
    pub scale: f32,
    pub lw: f32,
    pub lh: f32,
    pub hits: Vec<Hit>,
    /// Scrollable content and viewport heights reported by the last frame
    /// (Nexus and Sidebar), used to clamp wheel scrolling.
    pub scroll_content_h: f32,
    pub scroll_view_h: f32,
}

#[derive(Clone, Debug)]
pub enum DragKind {
    Slider { sid: SliderId, min: f32, max: f32, rect: Rect },
    WidgetMove { idx: usize, start_frac: (f32, f32), start_cursor: (f32, f32) },
    WidgetResize { idx: usize, start_wh: (f32, f32), start_cursor: (f32, f32) },
}

#[derive(Clone, Debug)]
pub struct Drag {
    pub kind: DragKind,
    pub hwnd: isize,
}

pub struct Shell {
    pub graphics: Graphics,
    pub data: AppData,
    pub ui: UiState,
    pub wins: Vec<Win>,
    pub config_path: PathBuf,
    pub config_dirty_since: Option<u64>,
    pub cursor_phys: (i32, i32),
    pub drag: Option<Drag>,
    pub thumbs: HashMap<isize, isize>,
    pub overview_slots: Vec<ThumbSlot>,
    pub overview_scale: f32,
    pub nexus_scroll_content: f32,
    pub nexus_scroll_view: f32,
    pub tray: Option<wshell::TrayIcon>,
    pub tray_hwnd: Option<HWND>,
    pub audio: shell_services::AudioController,
    pub media_cmd: Sender<shell_services::MediaCommand>,
    pub weather_req: Sender<shell_services::WeatherRequest>,
    pub net_cmd: Sender<NetCmd>,
    pub power_cmd: Sender<PowerCmd>,
    pub metrics_rx: Receiver<SystemMetrics>,
    pub net_rx: Receiver<NetEvent>,
    pub power_rx: Receiver<PowerState>,
    pub power_msg_rx: Receiver<String>,
    pub media_rx: Receiver<MediaInfo>,
    pub weather_rx: Receiver<Result<WeatherInfo, String>>,
    pub notif_rx: Receiver<shell_services::NotificationEvent>,
    pub apps_rx: Option<Receiver<Vec<AppEntry>>>,
    pub wallscan_rx: Option<Receiver<WallpaperScan>>,
    pub wallload_rx: Option<Receiver<Result<LoadedWallpaper, String>>>,
    pub wallload_pending: Option<String>,
    pub backdrop_rx: Option<Receiver<Option<ImageData>>>,
    pub icon_rx: Vec<Receiver<Option<(String, ImageData)>>>,
    pub icon_pending: HashSet<String>,
    pub plugins: shell_plugins::PluginHost,
    pub seed: Color,
    pub pal_target: Palette,
    pub pal_from: Palette,
    pub pal_t0: u64,
    pub pal_dur: u64,
    pub backdrop_seq: u64,
    pub running: bool,
    pub dirty: bool,
    pub last_sec: u32,
    pub last_win_refresh: u64,
    pub last_audio_poll: u64,
    pub last_weather_fetch: u64,
    pub last_slideshow: u64,
    pub last_config_save: u64,
    pub last_clipboard_seq: u32,
    pub clipboard_loaded: Vec<ClipboardEntry>,
    pub clipboard_dirty_since: Option<u64>,
    pub seen_system_toasts: HashSet<u32>,
    pub next_notif_id: u64,
    pub notif_dirty_since: Option<u64>,
    pub modal_depth: u32,
    pub layout_dirty: bool,
    pub shown_cache: HashMap<Surf, bool>,
    pub hotkey_ids: Vec<i32>,
    pub frames: u64,
    pub draw_ms_sum: f64,
    pub after_recovery: bool,
    pub exit_requested: bool,
    pub last_sig: String,
    pub reservations: Reservations,
    pub tiler: Tiler,
    pub last_tiler_tick: u64,
}

pub fn now_ms() -> u64 {
    shell_core::now_ms()
}

pub fn anim_on(cfg: &Config) -> bool {
    cfg.appearance.animations && !cfg.appearance.reduced_motion
}

pub fn anim_dur(cfg: &Config, base: u64) -> u64 {
    if anim_on(cfg) {
        ((base as f32 * cfg.appearance.animation_scale).round() as u64).clamp(1, 4000)
    } else {
        0
    }
}

pub fn resolve_palette(cfg: &Config, seed: Color) -> Palette {
    let a = &cfg.appearance;
    let dark = a.dark();
    if a.dynamic_colors || a.accent_from_wallpaper {
        Palette::from_seed(seed, dark, a.variant)
    } else {
        Palette::resolve(&a.scheme, &a.accent, false, seed, dark, a.variant)
    }
}

pub fn read_clock() -> LocalTime {
    unsafe {
        let st = GetLocalTime();
        let weekday = if st.wDayOfWeek == 0 { 7 } else { st.wDayOfWeek as u32 };
        LocalTime {
            year: st.wYear as i32,
            month: st.wMonth as u32,
            day: st.wDay as u32,
            weekday,
            hour: st.wHour as u32,
            minute: st.wMinute as u32,
            second: st.wSecond as u32,
        }
    }
}

pub fn default_monitor() -> MonitorInfo {
    MonitorInfo {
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
    }
}

pub unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    DefWindowProcW(hwnd, msg, wp, lp)
}

impl Shell {
    pub fn new(after_recovery: bool) -> Result<Self, String> {
        let config_path = shell_core::paths::config_path();
        let cfg = Config::load(&config_path);
        let assets = shell_core::paths::assets_dir();
        let font_a = assets.join("fonts").join("GoogleSansFlex.ttf");
        let font_b = assets.join("fonts").join("MaterialSymbolsRounded.ttf");
        let graphics = Graphics::new(&[font_a.as_path(), font_b.as_path()])?;
        println!("[caelestia] assets: {}", assets.display());
        println!("[caelestia] fonts loaded: {:?} errors: {:?}", graphics.fonts_loaded, graphics.font_errors);
        if let Some(e) = &graphics.gpu_error {
            println!("[caelestia] DirectComposition unavailable, using HWND render targets: {e}");
        }

        wutil::register_class("CaelestiaSurface", wnd_proc)?;
        wutil::register_class("CaelestiaTray", wnd_proc)?;

        let mut data = AppData::new();
        data.config = cfg;
        data.config_path_display = config_path.to_string_lossy().to_string();
        data.monitors = display::monitors();
        if data.monitors.is_empty() {
            data.monitors.push(display::primary_monitor());
        }
        for (i, m) in data.monitors.iter_mut().enumerate() {
            m.index = i;
        }
        data.display_outputs = display::display_outputs();
        let clock = read_clock();
        data.clock = clock;
        data.dino = ImageData::load(&assets.join("dino.png"), Some(256)).ok();
        data.tokens = Tokens::from_config(&data.config);
        data.brightness = 100.0;
        data.shortcut_rows = hotkeys::shortcut_list().into_iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        data.wallpaper_dir_display = shell_core::paths::wallpaper_dir(&data.config.wallpaper.directory).to_string_lossy().to_string();
        let install = installer::status();
        data.install = InstallView {
            installed: install.installed,
            autostart: install.autostart,
            running_from_install: install.running_from_install,
            shortcut_exists: install.shortcut_exists,
            watchdog_installed: install.watchdog_installed,
            assets_installed: install.assets_installed,
            install_dir: install.install_dir.to_string_lossy().to_string(),
            installed_exe: install.installed_exe.to_string_lossy().to_string(),
        };
        data.config.integrations.autostart = install.autostart;

        // Calendar events.
        let events_path = events_path_for(&data.config);
        data.events_file_display = events_path.to_string_lossy().to_string();
        let (events, events_err) = load_events(&events_path);
        data.events = events;
        data.events_error = events_err;

        // Plugins.
        let plugin_dir = shell_core::paths::data_dir().join("plugins");
        let mut plugins = shell_plugins::PluginHost::new(plugin_dir);
        plugins.refresh(data.config.plugins.enabled, &data.config.plugins.disabled);

        // Clipboard history from disk.
        let clipboard_loaded = load_clipboard();

        // Notifications from disk.
        let notifs = load_notifications();
        data.notifications = notifs;
        data.notif_system_status = "Checking Windows notification access…".into();

        // Initial wallpaper (configured, or bundled).
        let bundled = assets.join("wallpaper.webp");
        let wanted = data
            .config
            .wallpaper
            .per_monitor
            .get("default")
            .map(PathBuf::from)
            .filter(|p| p.exists())
            .unwrap_or_else(|| bundled.clone());
        let mut img = ImageData::load(&wanted, Some(2560)).ok();
        let mut cur_path = wanted.to_string_lossy().to_string();
        if img.is_none() && wanted != bundled {
            img = ImageData::load(&bundled, Some(2560)).ok();
            cur_path = bundled.to_string_lossy().to_string();
        }
        let mut seed = Color::hex("#7171ac").unwrap_or(Color::WHITE);
        if let Some(i) = &img {
            if let Some(s) = Palette::extract_seed(i) {
                seed = s;
            }
        }
        data.wallpaper = img;
        data.current_wallpaper_path = if cur_path == bundled.to_string_lossy() { String::new() } else { cur_path };
        data.current_wallpaper_name = if data.current_wallpaper_path.is_empty() {
            "Caelestia".into()
        } else {
            Path::new(&data.current_wallpaper_path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Wallpaper".into())
        };

        // Audio controller and live state.
        let audio = shell_services::AudioController::new();
        data.audio = audio.info();

        // Initial palette.
        let pal_target = resolve_palette(&data.config, seed);
        data.palette = pal_target.clone();

        let mut ui = UiState::default();
        ui.cal_year = clock.year;
        ui.cal_month = clock.month;
        ui.cal_sel = (clock.year, clock.month, clock.day);
        ui.cal_init = true;
        ui.nexus_page = if shell_settings::page(&data.config.nexus.last_page).is_some() {
            data.config.nexus.last_page.clone()
        } else {
            "wallpaper".into()
        };
        let now = now_ms();
        ui.wallpaper_fade = Tween::new(1.0);
        ui.open = [Tween::new(0.0); 8];
        ui.osd_tween = Tween::new(0.0);

        // Workers.
        let (media_tx, media_rx) = std::sync::mpsc::channel::<MediaInfo>();
        let media_cmd = shell_services::spawn_media_worker(media_tx);
        let (wx_tx, weather_rx) = std::sync::mpsc::channel::<Result<WeatherInfo, String>>();
        let weather_req = shell_services::spawn_weather_worker(wx_tx);
        let (nt_tx, notif_rx) = std::sync::mpsc::channel();
        shell_services::notifications::spawn_notification_worker(nt_tx);
        let (net_cmd, net_rx) = spawn_net_worker();
        let (power_cmd, power_rx, power_msg_rx) = spawn_power_worker();
        let metrics_rx = spawn_metrics_worker();
        let apps_rx = Some(spawn_apps_worker());

        let next_notif_id = now.saturating_mul(1000);

        let mut sh = Shell {
            graphics,
            data,
            ui,
            wins: Vec::new(),
            config_path,
            config_dirty_since: None,
            cursor_phys: wutil::cursor_pos(),
            drag: None,
            thumbs: HashMap::new(),
            overview_slots: Vec::new(),
            overview_scale: 1.0,
            nexus_scroll_content: 0.0,
            nexus_scroll_view: 0.0,
            tray: None,
            tray_hwnd: None,
            audio,
            media_cmd,
            weather_req,
            net_cmd,
            power_cmd,
            metrics_rx,
            net_rx,
            power_rx,
            power_msg_rx,
            media_rx,
            weather_rx,
            notif_rx,
            apps_rx,
            wallscan_rx: None,
            wallload_rx: None,
            wallload_pending: None,
            backdrop_rx: None,
            icon_rx: Vec::new(),
            icon_pending: HashSet::new(),
            plugins,
            seed,
            pal_from: pal_target.clone(),
            pal_target,
            pal_t0: now,
            pal_dur: 0,
            backdrop_seq: 0,
            running: true,
            dirty: true,
            last_sec: u64::MAX as u32,
            last_win_refresh: 0,
            last_audio_poll: 0,
            last_weather_fetch: 0,
            last_slideshow: now,
            last_config_save: now,
            last_clipboard_seq: clip::sequence(),
            clipboard_loaded,
            clipboard_dirty_since: None,
            seen_system_toasts: HashSet::new(),
            next_notif_id,
            notif_dirty_since: None,
            modal_depth: 0,
            layout_dirty: true,
            shown_cache: HashMap::new(),
            hotkey_ids: Vec::new(),
            frames: 0,
            draw_ms_sum: 0.0,
            after_recovery,
            exit_requested: false,
            last_sig: String::new(),
            reservations: Reservations::default(),
            tiler: Tiler::new(),
            last_tiler_tick: 0,
        };
        sh.sync_plugins();
        sh.start_services();
        Ok(sh)
    }

    fn start_services(&mut self) {
        // Clipboard history.
        self.data.clipboard = self.clipboard_loaded.clone();
        // Plugin views.
        self.sync_plugins();
        // Options that depend on runtime state.
        let keep = self.data.config.power.keep_awake;
        system::set_keep_awake(keep);
        self.start_wallpaper_scan();
        if self.data.config.weather.enabled {
            self.request_weather();
        }
        // Raw weather buffer.
        self.ui.weather_buf = self.data.config.weather.location.clone();
        self.ui.weather_buf_loaded = true;
    }

    // ---------------------------------------------------------------------
    // Config + plugin helpers
    // ---------------------------------------------------------------------

    pub fn schedule_save(&mut self, now: u64) {
        if self.config_dirty_since.is_none() {
            self.config_dirty_since = Some(now);
        }
        self.last_config_save = now;
    }

    pub fn save_config_now(&mut self) {
        self.data.config.validate();
        if let Err(e) = self.data.config.save(&self.config_path) {
            eprintln!("[caelestia] config save failed: {e}");
        }
        self.data.tokens = Tokens::from_config(&self.data.config);
        self.config_dirty_since = None;
    }

    pub fn sync_plugins(&mut self) {
        let cfg = self.data.config.clone();
        self.plugins.refresh(cfg.plugins.enabled, &cfg.plugins.disabled);
        let mut views = Vec::new();
        for item in self.plugins.all() {
            match item {
                Ok(m) => views.push(PluginInfoView {
                    id: m.id.clone(),
                    name: m.name.clone(),
                    version: m.version.clone(),
                    author: m.author.clone(),
                    description: m.description.clone(),
                    valid: true,
                    error: String::new(),
                    contributions: m.contributions.len(),
                    enabled: !cfg.plugins.disabled.contains(&m.id),
                }),
                Err(e) => views.push(PluginInfoView {
                    id: "invalid".into(),
                    name: "Invalid manifest".into(),
                    version: String::new(),
                    author: String::new(),
                    description: String::new(),
                    valid: false,
                    error: e,
                    contributions: 0,
                    enabled: false,
                }),
            }
        }
        self.data.plugins = views;
        self.data.plugin_errors = self.plugins.errors.clone();
        self.data.plugin_commands = self
            .plugins
            .launcher_commands()
            .into_iter()
            .map(|(m, name, desc, icon, target)| PluginCommandView {
                name: name.to_string(),
                description: desc.to_string(),
                icon: icon.unwrap_or("link").to_string(),
                url: shell_plugins::target_url(&target).to_string(),
                plugin: m.id.clone(),
            })
            .collect();
        self.data.plugin_notes = self
            .plugins
            .note_widgets()
            .into_iter()
            .map(|(m, title, body)| PluginNoteView { title: title.to_string(), body: body.to_string(), plugin_id: m.id.clone() })
            .collect();
    }

    pub fn refresh_install_view(&mut self) {
        let install = installer::status();
        self.data.install = InstallView {
            installed: install.installed,
            autostart: install.autostart,
            running_from_install: install.running_from_install,
            shortcut_exists: install.shortcut_exists,
            watchdog_installed: install.watchdog_installed,
            assets_installed: install.assets_installed,
            install_dir: install.install_dir.to_string_lossy().to_string(),
            installed_exe: install.installed_exe.to_string_lossy().to_string(),
        };
        self.data.config.integrations.autostart = install.autostart;
    }

    pub fn reload_calendar(&mut self) {
        let path = events_path_for(&self.data.config);
        self.data.events_file_display = path.to_string_lossy().to_string();
        let (events, err) = load_events(&path);
        self.data.events = events;
        self.data.events_error = err;
        self.dirty = true;
    }

    // ---------------------------------------------------------------------
    // Weather, wallpaper, apps
    // ---------------------------------------------------------------------

    pub fn request_weather(&mut self) {
        self.last_weather_fetch = now_ms();
        let req = shell_services::WeatherRequest {
            location: self.data.config.weather.location.clone(),
            fahrenheit: self.data.config.weather.units == "fahrenheit",
        };
        let _ = self.weather_req.send(req);
    }

    pub fn start_wallpaper_scan(&mut self) {
        let dir = shell_core::paths::wallpaper_dir(&self.data.config.wallpaper.directory);
        self.data.wallpaper_dir_display = dir.to_string_lossy().to_string();
        self.wallscan_rx = Some(spawn_wallpaper_scan(dir));
    }

    pub fn request_wallpaper(&mut self, path: String) {
        if self.wallload_rx.is_some() {
            self.wallload_pending = Some(path);
            return;
        }
        self.wallload_rx = Some(spawn_wallpaper_load(PathBuf::from(path), None));
    }

    pub fn apply_loaded_wallpaper(&mut self, loaded: LoadedWallpaper, now: u64) {
        self.data.prev_wallpaper = self.data.wallpaper.take();
        self.data.wallpaper = Some(loaded.image);
        let bundled = shell_core::paths::asset("wallpaper.webp").to_string_lossy().to_string();
        self.data.current_wallpaper_path = if loaded.path == bundled { String::new() } else { loaded.path.clone() };
        self.data.current_wallpaper_name = loaded.name;
        let d = anim_dur(&self.data.config, 600);
        self.ui.wallpaper_fade.set_immediate(0.0);
        if d > 0 {
            self.ui.wallpaper_fade.set(1.0, now, d, Easing::EmphasizedDecel);
        } else {
            self.ui.wallpaper_fade.set_immediate(1.0);
        }
        if let Some(seed) = loaded.seed {
            self.seed = seed;
        }
        self.data.config.wallpaper.per_monitor.insert("default".into(), loaded.path);
        let pal = resolve_palette(&self.data.config, self.seed);
        self.retarget_palette(pal, now);
        self.schedule_save(now);
        self.dirty = true;
    }

    pub fn retarget_palette(&mut self, pal: Palette, now: u64) {
        let d = anim_dur(&self.data.config, 500);
        if d == 0 || pal == self.data.palette {
            self.data.palette = pal.clone();
            self.pal_target = pal;
            self.pal_dur = 0;
        } else {
            self.pal_from = self.data.palette.clone();
            self.pal_target = pal;
            self.pal_t0 = now;
            self.pal_dur = d;
        }
        self.dirty = true;
    }

    // ---------------------------------------------------------------------
    // Notifications
    // ---------------------------------------------------------------------

    pub fn push_notification(&mut self, app: &str, title: &str, body: &str, now: u64) {
        let item = NotificationItem {
            id: self.next_notif_id,
            app: app.to_string(),
            app_icon: String::new(),
            title: title.to_string(),
            body: body.to_string(),
            timestamp_ms: now,
            urgency: Urgency::Normal,
            read: false,
            progress: None,
        };
        self.next_notif_id = self.next_notif_id.wrapping_add(1);
        self.insert_notification(item, true, now);
    }

    pub fn insert_notification(&mut self, item: NotificationItem, allow_toast: bool, now: u64) {
        let cfg = self.data.config.notifications.clone();
        if cfg.grouping {
            if let Some(pos) = self.data.notifications.iter().position(|n| n.app == item.app && n.title == item.title) {
                let mut old = self.data.notifications.remove(pos);
                old.body = item.body.clone();
                old.timestamp_ms = item.timestamp_ms;
                old.read = false;
                self.data.notifications.insert(0, old);
            } else {
                self.data.notifications.insert(0, item.clone());
            }
        } else {
            self.data.notifications.insert(0, item.clone());
        }
        self.data.notifications.truncate(cfg.max_history.max(10));
        if self.notif_dirty_since.is_none() {
            self.notif_dirty_since = Some(now);
        }
        self.dirty = true;
        if allow_toast {
            self.show_osd_notification(item, now);
        }
    }

    pub fn save_clipboard_history(&mut self) {
        let path = shell_core::paths::data_dir().join("clipboard.json");
        if let Some(p) = path.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.data.clipboard) {
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, json).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            }
        }
        for e in &mut self.data.clipboard {
            e.thumb = None;
        }
        self.clipboard_dirty_since = None;
    }

    pub fn save_notification_history(&mut self) {
        let path = shell_core::paths::data_dir().join("notifications.json");
        if let Some(p) = path.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        if let Ok(json) = serde_json::to_string(&self.data.notifications) {
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, json).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            }
        }
        self.notif_dirty_since = None;
    }

    // ---------------------------------------------------------------------
    // Hotkeys and taskbar
    // ---------------------------------------------------------------------

    pub fn register_hotkeys(&mut self) {
        hotkeys::unregister_all();
        let cfg = self.data.config.clone();
        let mut ids: Vec<i32> = Vec::new();
        if cfg.shortcuts.enabled {
            ids = hotkeys::register_defaults();
        }
        let panic_registered = ids.contains(&HK_PANIC_RESTORE);
        if cfg.integrations.recovery_hotkey {
            if !panic_registered && hotkeys::register(HK_PANIC_RESTORE, true, true, true, false, 0x52) {
                ids.push(HK_PANIC_RESTORE);
            }
        } else if panic_registered {
            hotkeys::unregister(HK_PANIC_RESTORE);
            ids.retain(|&i| i != HK_PANIC_RESTORE);
        }
        if cfg.shortcuts.enabled {
            for i in 0..cfg.shortcuts.custom.len().min(10) {
                let vk = 0x30 + i as u32;
                if hotkeys::register(HK_CUSTOM_BASE + i as i32, true, true, false, false, vk) {
                    ids.push(HK_CUSTOM_BASE + i as i32);
                }
            }
        }
        if cfg.shortcuts.enabled && cfg.tiling.enabled && cfg.tiling.hotkeys {
            for id in hotkeys::register_tiling() {
                ids.push(id);
            }
        }
        self.data.hotkeys_active = ids.len();
        self.hotkey_ids = ids;
    }

    pub fn apply_taskbar(&mut self) {
        let replace = self.data.config.integrations.replace_taskbar;
        if replace {
            wshell::set_taskbar_visible(false);
            if let Some(t) = &mut self.tray {
                t.remove();
            }
        } else {
            installer::restore_explorer_ui();
            if let Some(t) = &mut self.tray {
                let icon = unsafe { LoadIconW(None, IDI_APPLICATION).unwrap_or_default() };
                t.add("Caelestia for Windows - click to open the launcher", icon);
            }
        }
        self.layout_dirty = true;
    }

    // ---------------------------------------------------------------------
    // Work area reservation and tiling window manager
    // ---------------------------------------------------------------------

    /// Edge strips the shell wants the system and the tiler to keep clear:
    /// the bar, the dock and the sidebar while it is open. Auto-hiding
    /// surfaces reserve nothing, and game mode clears every strip.
    pub fn reservation_wants(&self) -> Vec<tiling::Reservation> {
        let cfg = &self.data.config;
        let mut out = Vec::new();
        if cfg.power.game_mode {
            return out;
        }
        for m in &self.data.monitors {
            let s = m.scale.max(0.5);
            if cfg.bar.enabled && cfg.tiling.reserve_bar && !cfg.bar.auto_hide {
                if let Some(wi) = self.win_index(Surf::Bar(m.index)) {
                    let margin = cfg.bar.margin.clamp(0.0, 40.0);
                    let thick = ((58.0 + margin * 2.0) * s).round() as i32;
                    let (edge, rect) = match cfg.bar.position {
                        BarPosition::Left => (tiling::Edge::Left, RECT { left: m.x, top: m.y, right: m.x + thick, bottom: m.y + m.height }),
                        BarPosition::Right => (tiling::Edge::Right, RECT { left: m.x + m.width - thick, top: m.y, right: m.x + m.width, bottom: m.y + m.height }),
                        BarPosition::Top => (tiling::Edge::Top, RECT { left: m.x, top: m.y, right: m.x + m.width, bottom: m.y + thick }),
                        BarPosition::Bottom => (tiling::Edge::Bottom, RECT { left: m.x, top: m.y + m.height - thick, right: m.x + m.width, bottom: m.y + m.height }),
                    };
                    out.push(tiling::Reservation { hwnd: self.wins[wi].hwnd.0, edge, rect, monitor: m.hmonitor });
                }
            }
            if cfg.dock.enabled && cfg.tiling.reserve_dock && !cfg.dock.auto_hide {
                if let Some(wi) = self.win_index(Surf::Dock(m.index)) {
                    let thick = (92.0 * s).round() as i32;
                    let rect = RECT { left: m.x, top: m.y + m.height - thick, right: m.x + m.width, bottom: m.y + m.height };
                    out.push(tiling::Reservation { hwnd: self.wins[wi].hwnd.0, edge: tiling::Edge::Bottom, rect, monitor: m.hmonitor });
                }
            }
        }
        if cfg.sidebar.enabled && cfg.tiling.reserve_sidebar && self.panel_open(Panel::Sidebar) {
            let m = self.primary_monitor();
            if let Some(wi) = self.win_index(Surf::Sidebar) {
                let s = m.scale.max(0.5);
                let lw = cfg.sidebar.width.clamp(360.0, 560.0);
                let thick = ((lw + 20.0) * s).round() as i32;
                let rect = RECT { left: m.x + m.width - thick, top: m.y, right: m.x + m.width, bottom: m.y + m.height };
                out.push(tiling::Reservation { hwnd: self.wins[wi].hwnd.0, edge: tiling::Edge::Right, rect, monitor: m.hmonitor });
            }
        }
        out
    }

    /// Applies the current reservation wants as AppBars.
    pub fn sync_reservations(&mut self) {
        let wants = self.reservation_wants();
        self.reservations.apply(&wants);
        self.data.wm_reserved = self.reservations.active_count();
    }

    /// Per-monitor rectangles the tiler may use: the work area after the shell
    /// strips and the outer gaps are removed.
    pub fn tiling_areas(&self) -> Vec<MonitorArea> {
        let cfg = &self.data.config;
        let wants = self.reservation_wants();
        let mut out = Vec::new();
        for m in &self.data.monitors {
            let s = m.scale.max(0.5);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if !unsafe { GetMonitorInfoW(HMONITOR(m.hmonitor), &mut mi as *mut MONITORINFO) }.as_bool() {
                continue;
            }
            // With taskbar replacement the monitor rect is the base. Otherwise
            // the system work area already excludes the Windows taskbar (and
            // possibly our AppBars, which subtract_strip then leaves alone).
            let mut work = if cfg.integrations.replace_taskbar {
                PhysRect::new(m.x, m.y, m.width, m.height)
            } else {
                PhysRect::from_rect(&mi.rcWork)
            };
            for w in wants.iter().filter(|w| w.monitor == m.hmonitor) {
                tiling::subtract_strip(&mut work, w.edge, &w.rect);
            }
            let g = (cfg.tiling.gaps_out.clamp(0.0, 40.0) * s).round() as i32;
            let work = PhysRect::new(work.x + g, work.y + g, (work.w - 2 * g).max(40), (work.h - 2 * g).max(40));
            out.push(MonitorArea {
                hmon: m.hmonitor,
                rect: PhysRect::new(m.x, m.y, m.width, m.height),
                work,
                scale: s,
            });
        }
        out
    }

    /// Polling step of the tiler, called from the UI loop about every 90 ms.
    pub fn tiling_step(&mut self, now: u64) {
        if now.saturating_sub(self.last_tiler_tick) < 90 {
            return;
        }
        self.last_tiler_tick = now;
        let cfg = self.data.config.clone();
        let (tiled, floating) = if !cfg.tiling.enabled || cfg.power.game_mode {
            self.tiler.deactivate();
            (0, 0)
        } else {
            let areas = self.tiling_areas();
            let interactive = self.drag.is_some();
            self.tiler.tick(&cfg.tiling, &areas, interactive);
            (self.tiler.tiled_count(), self.tiler.floating_count())
        };
        let reserved = self.reservations.active_count();
        if (self.data.wm_tiled, self.data.wm_floating, self.data.wm_reserved) != (tiled, floating, reserved) {
            self.data.wm_tiled = tiled;
            self.data.wm_floating = floating;
            self.data.wm_reserved = reserved;
            if self.panel_open(Panel::Nexus) {
                self.dirty = true;
            }
        }
    }

    // ---------------------------------------------------------------------
    // Window creation, geometry and layout
    // ---------------------------------------------------------------------

    pub fn win_index(&self, surf: Surf) -> Option<usize> {
        self.wins.iter().position(|w| w.surf == surf)
    }

    pub fn win_index_by_hwnd(&self, hwnd: isize) -> Option<usize> {
        self.wins.iter().position(|w| w.hwnd.0 == hwnd)
    }

    pub fn primary_monitor(&self) -> MonitorInfo {
        self.data.monitors.first().cloned().unwrap_or_else(default_monitor)
    }

    pub fn monitor_by_index(&self, index: usize) -> MonitorInfo {
        self.data
            .monitors
            .iter()
            .find(|m| m.index == index)
            .cloned()
            .unwrap_or_else(|| self.primary_monitor())
    }

    fn create_win(&self, surf: Surf, x: i32, y: i32, pw: i32, ph: i32, scale: f32, focusable: bool, transparent: bool, topmost: bool) -> Result<Win, String> {
        let mut opts = wutil::PopupOptions::default();
        opts.title = format!("Caelestia {:?}", surf);
        opts.x = x;
        opts.y = y;
        opts.w = pw.max(1);
        opts.h = ph.max(1);
        opts.topmost = topmost;
        opts.focusable = focusable;
        opts.no_activate = !focusable;
        opts.transparent = transparent;
        let hwnd = wutil::create_popup("CaelestiaSurface", &opts)?;
        let gfx = if transparent {
            self.graphics.create_surface(hwnd, pw.max(1) as u32, ph.max(1) as u32, scale)?
        } else {
            self.graphics.create_hwnd_surface(hwnd, pw.max(1) as u32, ph.max(1) as u32, scale)?
        };
        Ok(Win { surf, hwnd, gfx, scale, lw: pw as f32 / scale.max(0.1), lh: ph as f32 / scale.max(0.1), hits: Vec::new(), scroll_content_h: 0.0, scroll_view_h: 0.0 })
    }

    /// Logical size and physical position of each panel on the primary monitor.
    pub fn panel_geometry(&self, surf: Surf, mon: &MonitorInfo, cfg: &Config) -> (f32, f32, i32, i32) {
        let s = mon.scale.max(0.5);
        let cx = |lw: f32| mon.x + ((mon.width as f32 - lw * s) * 0.5).round() as i32;
        let cy = |lh: f32| mon.y + ((mon.height as f32 - lh * s) * 0.5).round() as i32;
        match surf {
            Surf::Launcher => {
                // Bottom-anchored sheet above the dock; its height follows the
                // number of results, like Caelestia's launcher.
                let lw = shell_panels::launcher::LAUNCHER_W;
                let lh = shell_panels::launcher::launcher_height(&self.data, &self.ui);
                let gap = if cfg.dock.enabled && !cfg.power.game_mode {
                    shell_panels::launcher::LAUNCHER_BOTTOM_GAP
                } else {
                    24.0
                };
                (lw, lh, cx(lw), mon.y + mon.height - ((lh + gap) * s) as i32)
            }
            Surf::Dashboard => {
                let (lw, lh) = (shell_panels::dashboard::DASH_W, shell_panels::dashboard::DASH_H);
                let top_off = if cfg.bar.position == BarPosition::Top && cfg.bar.enabled && !cfg.power.game_mode {
                    58.0 + cfg.bar.margin + 10.0
                } else {
                    18.0
                };
                (lw, lh, cx(lw), mon.y + (top_off * s) as i32)
            }
            Surf::Sidebar => {
                let lw = cfg.sidebar.width.clamp(360.0, 560.0);
                let lh = (mon.height as f32 / s - 20.0).clamp(500.0, 920.0);
                (lw, lh, mon.x + mon.width - (lw * s) as i32 - (10.0 * s) as i32, cy(lh))
            }
            Surf::Overview => {
                let lw = mon.width as f32 / s;
                let lh = mon.height as f32 / s;
                (lw, lh, mon.x, mon.y)
            }
            Surf::Session => {
                // Right screen edge column, vertically centred.
                let (lw, lh) = (shell_panels::session::SESSION_W, shell_panels::session::SESSION_H);
                (lw, lh, mon.x + mon.width - ((lw + shell_panels::session::SESSION_EDGE_GAP) * s) as i32, cy(lh))
            }
            Surf::Nexus => {
                let lw = cfg.nexus.width.min(mon.width as f32 / s - 32.0).max(880.0);
                let lh = cfg.nexus.height.min(mon.height as f32 / s - 32.0).max(540.0);
                (lw, lh, cx(lw), cy(lh))
            }
            Surf::Emoji => {
                let (lw, lh) = (380.0, 440.0);
                (lw, lh, cx(lw), cy(lh) - (20.0 * s) as i32)
            }
            Surf::Osd => {
                let (lw, lh) = (shell_panels::osd::OSD_W, shell_panels::osd::OSD_H);
                (lw, lh, cx(lw), mon.y + mon.height - ((lh + shell_panels::osd::OSD_BOTTOM_GAP) * s) as i32)
            }
            Surf::Lock => (mon.width as f32 / s, mon.height as f32 / s, mon.x, mon.y),
            _ => (1.0, 1.0, mon.x, mon.y),
        }
    }

    /// Physical rectangle for bar/dock/desktop surfaces.
    pub fn chrome_geometry(&self, surf: Surf, mon: &MonitorInfo, cfg: &Config) -> (f32, f32, i32, i32) {
        let s = mon.scale.max(0.5);
        match surf {
            Surf::Desktop(_) => (mon.width as f32 / s, mon.height as f32 / s, mon.x, mon.y),
            Surf::Bar(_) => {
                let thickness = 58.0f32;
                let margin = cfg.bar.margin.clamp(0.0, 40.0);
                match cfg.bar.position {
                    BarPosition::Left => {
                        let lh = mon.height as f32 / s - margin * 2.0;
                        (thickness, lh, mon.x + (margin * s) as i32, mon.y + (margin * s) as i32)
                    }
                    BarPosition::Right => {
                        let lh = mon.height as f32 / s - margin * 2.0;
                        (thickness, lh, mon.x + mon.width - ((thickness + margin) * s) as i32, mon.y + (margin * s) as i32)
                    }
                    BarPosition::Top => {
                        let lw = mon.width as f32 / s - margin * 2.0;
                        (lw, thickness, mon.x + (margin * s) as i32, mon.y + (margin * s) as i32)
                    }
                    BarPosition::Bottom => {
                        let lw = mon.width as f32 / s - margin * 2.0;
                        (lw, thickness, mon.x + (margin * s) as i32, mon.y + mon.height - ((thickness + margin) * s) as i32)
                    }
                }
            }
            Surf::Dock(_) => {
                let n = dock_items(&self.data).len();
                let pill_w = if n == 0 { 360.0 } else { n as f32 * 58.0 + 26.0 };
                let lw = (pill_w + 8.0).max(368.0);
                let lh = 80.0f32;
                (lw, lh, mon.x + ((mon.width as f32 - lw * s) * 0.5).round() as i32, mon.y + mon.height - (lh * s) as i32 - (6.0 * s) as i32)
            }
            _ => (1.0, 1.0, mon.x, mon.y),
        }
    }

    pub fn position_win(&mut self, surf: Surf) {
        let cfg = self.data.config.clone();
        let mon = self.primary_monitor();
        let Some(wi) = self.win_index(surf) else { return };
        let (lw, lh, x, y) = match surf {
            Surf::Desktop(mi) | Surf::Bar(mi) | Surf::Dock(mi) => {
                let m = self.monitor_by_index(mi);
                self.chrome_geometry(surf, &m, &cfg)
            }
            _ => self.panel_geometry(surf, &mon, &cfg),
        };
        let scale = match surf {
            Surf::Desktop(mi) | Surf::Bar(mi) | Surf::Dock(mi) => self.monitor_by_index(mi).scale.max(0.5),
            _ => mon.scale.max(0.5),
        };
        let pw = (lw * scale).round().max(1.0) as i32;
        let ph = (lh * scale).round().max(1.0) as i32;
        let topmost = !matches!(surf, Surf::Desktop(_));
        let win = &mut self.wins[wi];
        win.scale = scale;
        win.gfx.resize(pw as u32, ph as u32, scale);
        win.lw = pw as f32 / scale;
        win.lh = ph as f32 / scale;
        unsafe {
            let _ = SetWindowPos(win.hwnd, if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST }, x, y, pw, ph, SWP_NOACTIVATE);
        }
    }

    pub fn show_noactivate(&mut self, surf: Surf) {
        if let Some(wi) = self.win_index(surf) {
            let hwnd = self.wins[wi].hwnd;
            self.shown_cache.insert(surf, true);
            unsafe {
                let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
        }
    }

    pub fn hide_win(&mut self, surf: Surf) {
        if let Some(wi) = self.win_index(surf) {
            let hwnd = self.wins[wi].hwnd;
            wutil::hide(hwnd);
            self.shown_cache.insert(surf, false);
        }
    }

    /// Creates or destroys desktop/bar/dock surfaces and repositions everything
    /// to match the current configuration and monitor layout.
    pub fn sync_layout(&mut self) {
        let cfg = self.data.config.clone();
        let monitors = self.data.monitors.clone();
        let primary = self.primary_monitor();
        let mut desired: Vec<Surf> = Vec::new();
        if cfg.integrations.replace_taskbar && !cfg.power.game_mode {
            for m in &monitors {
                desired.push(Surf::Desktop(m.index));
            }
        }
        let bar_mons: Vec<usize> = match cfg.bar.monitor_mode {
            MonitorMode::All => monitors.iter().map(|m| m.index).collect(),
            MonitorMode::Primary => vec![primary.index],
        };
        if cfg.bar.enabled && !cfg.power.game_mode {
            for mi in &bar_mons {
                desired.push(Surf::Bar(*mi));
            }
        }
        let dock_mons: Vec<usize> = match cfg.dock.monitor_mode {
            MonitorMode::All => monitors.iter().map(|m| m.index).collect(),
            MonitorMode::Primary => vec![primary.index],
        };
        if cfg.dock.enabled && !cfg.power.game_mode {
            for mi in &dock_mons {
                desired.push(Surf::Dock(*mi));
            }
        }

        // Remove stale chrome windows.
        let mut remove: Vec<usize> = Vec::new();
        for (i, w) in self.wins.iter().enumerate() {
            if matches!(w.surf, Surf::Desktop(_) | Surf::Bar(_) | Surf::Dock(_)) && !desired.contains(&w.surf) {
                remove.push(i);
            }
        }
        for i in remove.into_iter().rev() {
            let w = self.wins.remove(i);
            unsafe {
                let _ = DestroyWindow(w.hwnd);
            }
        }

        // Create missing chrome windows.
        let mut to_create: Vec<Surf> = Vec::new();
        for s in &desired {
            if self.win_index(*s).is_none() {
                to_create.push(*s);
            }
        }
        for s in to_create {
            let scale = match s {
                Surf::Desktop(mi) | Surf::Bar(mi) | Surf::Dock(mi) => self.monitor_by_index(mi).scale.max(0.5),
                _ => primary.scale.max(0.5),
            };
            let (lw, lh, x, y) = match s {
                Surf::Desktop(mi) | Surf::Bar(mi) | Surf::Dock(mi) => {
                    let m = self.monitor_by_index(mi);
                    self.chrome_geometry(s, &m, &cfg)
                }
                _ => self.panel_geometry(s, &primary, &cfg),
            };
            let pw = (lw * scale).round().max(1.0) as i32;
            let ph = (lh * scale).round().max(1.0) as i32;
            match self.create_win(s, x, y, pw, ph, scale, false, true, !matches!(s, Surf::Desktop(_))) {
                Ok(win) => {
                    let hwnd = win.hwnd;
                    self.wins.push(win);
                    self.shown_cache.insert(s, false);
                    if matches!(s, Surf::Desktop(_)) {
                        wutil::show(hwnd);
                        place_desktop_above_host(hwnd);
                        self.shown_cache.insert(s, true);
                    } else {
                        wutil::hide(hwnd);
                    }
                }
                Err(e) => eprintln!("[caelestia] could not create surface {:?}: {e}", s),
            }
        }

        // Position and size chrome + panels.
        let chrome_surfs: Vec<Surf> = self
            .wins
            .iter()
            .map(|w| w.surf)
            .filter(|s| !matches!(s, Surf::Osd))
            .collect();
        for s in chrome_surfs {
            self.position_win(s);
        }

        // Visibility of chrome.
        let surfaces: Vec<Surf> = self.wins.iter().map(|w| w.surf).collect();
        for w in surfaces {
            match w {
                Surf::Desktop(_) => {
                    if let Some(wi) = self.win_index(w) {
                        let hwnd = self.wins[wi].hwnd;
                        wutil::show(hwnd);
                        place_desktop_above_host(hwnd);
                        self.shown_cache.insert(w, true);
                    }
                }
                Surf::Bar(_) => {
                    let show = !cfg.bar.auto_hide || self.bar_proximate(w, &primary, &cfg);
                    self.set_chrome_visible(w, show);
                }
                Surf::Dock(_) => {
                    let show = !cfg.dock.auto_hide || self.dock_proximate(w, &primary, &cfg);
                    self.set_chrome_visible(w, show);
                }
                _ => {}
            }
        }
        self.sync_reservations();
        self.layout_dirty = false;
        self.dirty = true;
    }

    fn set_chrome_visible(&mut self, surf: Surf, show: bool) {
        let prev = self.shown_cache.get(&surf).copied().unwrap_or(false);
        if prev == show {
            return;
        }
        if show {
            self.show_noactivate(surf);
        } else {
            self.hide_win(surf);
        }
    }

    fn bar_proximate(&self, surf: Surf, primary: &MonitorInfo, cfg: &Config) -> bool {
        let mi = match surf {
            Surf::Bar(mi) => mi,
            _ => return false,
        };
        let m = self.monitor_by_index(mi);
        let _ = primary;
        let (cx, cy) = wutil::cursor_pos();
        if cx < m.x || cx >= m.x + m.width || cy < m.y || cy >= m.y + m.height {
            return false;
        }
        match cfg.bar.position {
            BarPosition::Left => cx <= m.x + (70.0 * m.scale) as i32,
            BarPosition::Right => cx >= m.x + m.width - (70.0 * m.scale) as i32,
            BarPosition::Top => cy <= m.y + (70.0 * m.scale) as i32,
            BarPosition::Bottom => cy >= m.y + m.height - (70.0 * m.scale) as i32,
        }
    }

    fn dock_proximate(&self, surf: Surf, primary: &MonitorInfo, cfg: &Config) -> bool {
        let mi = match surf {
            Surf::Dock(mi) => mi,
            _ => return false,
        };
        let _ = (primary, cfg);
        let m = self.monitor_by_index(mi);
        let (cx, cy) = wutil::cursor_pos();
        cx >= m.x && cx < m.x + m.width && cy >= m.y + m.height - (16.0 * m.scale) as i32
    }

    /// Creates hidden panel windows and starts tray/hotkeys/taskbar handling.
    pub fn start(&mut self, assets: &Path) {
        let _ = assets;
        // Hidden tray owner window.
        let mut opts = wutil::PopupOptions::default();
        opts.title = "Caelestia4Win Tray".into();
        opts.x = 0;
        opts.y = 0;
        opts.w = 1;
        opts.h = 1;
        opts.topmost = false;
        opts.transparent = true;
        opts.focusable = false;
        opts.no_activate = true;
        match wutil::create_popup("CaelestiaTray", &opts) {
            Ok(h) => {
                wutil::hide(h);
                self.tray_hwnd = Some(h);
                self.tray = Some(wshell::TrayIcon::new(h));
            }
            Err(e) => eprintln!("[caelestia] tray window failed: {e}"),
        }

        // Panel windows.
        let primary = self.primary_monitor();
        let cfg = self.data.config.clone();
        let panels = [Surf::Launcher, Surf::Dashboard, Surf::Sidebar, Surf::Overview, Surf::Session, Surf::Nexus, Surf::Emoji, Surf::Osd, Surf::Lock];
        for surf in panels {
            let (lw, lh, x, y) = self.panel_geometry(surf, &primary, &cfg);
            let s = primary.scale.max(0.5);
            let pw = (lw * s).round().max(1.0) as i32;
            let ph = (lh * s).round().max(1.0) as i32;
            let transparent = surf != Surf::Overview;
            let topmost = true;
            let focusable = true;
            match self.create_win(surf, x, y, pw, ph, s, focusable, transparent, topmost) {
                Ok(win) => {
                    let h = win.hwnd;
                    wutil::hide(h);
                    self.wins.push(win);
                    self.shown_cache.insert(surf, false);
                }
                Err(e) => eprintln!("[caelestia] panel {:?} failed: {e}", surf),
            }
        }

        self.register_hotkeys();
        self.apply_taskbar();
        self.sync_layout();
        self.refresh_windows(now_ms(), true);

        installer::write_clean_exit(false);
        installer::spawn_watchdog(!self.after_recovery);

        let now = now_ms();
        if self.after_recovery {
            self.push_notification(
                "Recovery",
                "Shell recovered",
                "Caelestia4Win restarted after an unexpected exit. Explorer and the Windows taskbar were restored.",
                now,
            );
        }
        if self.data.config.integrations.show_welcome_event {
            self.push_notification(
                "Caelestia4Win",
                "Welcome",
                "Ctrl+Alt+Space opens the launcher, Ctrl+Alt+S opens Nexus, Ctrl+Alt+Shift+R restores the Windows taskbar.",
                now,
            );
            self.data.config.integrations.show_welcome_event = false;
            self.schedule_save(now);
        }
    }

    pub fn refresh_windows(&mut self, now: u64, force: bool) {
        self.last_win_refresh = now;
        let windows = desktop::list_windows();
        let mut workspaces = desktop::virtual_desktops();
        for ws in &mut workspaces {
            ws.window_count = windows.iter().filter(|w| w.workspace == ws.index).count();
        }
        let active_ws = workspaces.iter().position(|w| w.active).unwrap_or(0);
        for w in &windows {
            if w.workspace == 0 && active_ws > 0 {
                // list_windows already assigns real workspace indexes when known.
            }
            let _ = w;
        }
        // Icons for new executables.
        let mut keys: Vec<String> = Vec::new();
        for w in &windows {
            let key = w.exe_path.to_lowercase();
            if !key.is_empty() && !self.data.window_icons.contains_key(&key) && !self.icon_pending.contains(&key) {
                keys.push(key);
            }
        }
        for key in &keys {
            self.icon_pending.insert(key.clone());
            if let Some(w) = windows.iter().find(|w| w.exe_path.to_lowercase() == *key) {
                self.icon_rx.push(spawn_icon_load(w.exe_path.clone()));
            }
        }
        let sig = format!(
            "{}|{}|{:?}",
            windows.iter().map(|w| format!("{}:{}:{}:{}:{}", w.hwnd, w.workspace, w.foreground as u8, w.minimized as u8, w.title)).collect::<Vec<_>>().join(","),
            windows.len(),
            workspaces.iter().map(|w| format!("{}:{}:{}", w.index, w.active as u8, w.window_count)).collect::<Vec<_>>()
        );
        let changed = force || sig != self.last_sig;
        self.last_sig = sig;
        self.data.windows = windows;
        self.data.workspaces = workspaces;
        self.data.active_workspace = active_ws;
        if changed {
            self.layout_dirty = true;
            self.dirty = true;
        }
    }

    pub fn refresh_audio(&mut self, now: u64) {
        self.last_audio_poll = now;
        let before = self.data.audio.clone();
        let info = self.audio.refresh();
        let changed = (info.volume - before.volume).abs() > 0.005 || info.muted != before.muted || info.device_name != before.device_name;
        self.data.audio = info;
        if changed {
            self.dirty = true;
        }
    }

    pub fn poll_clipboard(&mut self, now: u64) {
        let seq = clip::sequence();
        if seq == self.last_clipboard_seq {
            return;
        }
        self.last_clipboard_seq = seq;
        let cfg = self.data.config.clipboard.clone();
        if !cfg.enabled || cfg.paused {
            return;
        }
        let fg = clip::foreground_app_name();
        let low = fg.to_lowercase();
        if cfg.exclusions.iter().any(|e| !e.is_empty() && low.contains(&e.to_lowercase())) {
            return;
        }
        if let Some(text) = clip::read_text() {
            if text.trim().is_empty() {
                return;
            }
            let already_first = self.data.clipboard.first().and_then(|e| e.text.as_deref()) == Some(text.as_str());
            if already_first {
                return;
            }
            let entry = ClipboardEntry {
                id: now,
                kind: ClipKind::Text,
                text: Some(text),
                image_path: None,
                width: 0,
                height: 0,
                timestamp_ms: now,
                source: if fg.is_empty() { "Clipboard".into() } else { fg },
                thumb: None,
            };
            self.data.clipboard.insert(0, entry);
            self.trim_clipboard(cfg.max_entries);
            self.clipboard_dirty_since = Some(now);
            self.dirty = true;
            return;
        }
        if let Some(img) = clip::read_dib() {
            let id = now;
            let mut image_path = None;
            if cfg.persist_images {
                let dir = shell_core::paths::clipboard_dir();
                let _ = std::fs::create_dir_all(&dir);
                let path = dir.join(format!("clip_{id}.png"));
                if let Ok(png) = img.encode_png() {
                    if std::fs::write(&path, png).is_ok() {
                        image_path = Some(path.to_string_lossy().to_string());
                    }
                }
            }
            let tw = 240u32.min(img.width.max(1));
            let th = ((img.height as f32 * tw as f32 / img.width.max(1) as f32).round() as u32).max(1);
            let thumb = Some(img.resize(tw, th));
            let entry = ClipboardEntry {
                id,
                kind: ClipKind::Image,
                text: None,
                image_path,
                width: img.width,
                height: img.height,
                timestamp_ms: now,
                source: if fg.is_empty() { "Clipboard".into() } else { fg },
                thumb,
            };
            self.data.clipboard.insert(0, entry);
            self.trim_clipboard(cfg.max_entries);
            self.clipboard_dirty_since = Some(now);
            self.dirty = true;
        }
    }

    pub fn trim_clipboard(&mut self, max: usize) {
        let max = max.clamp(5, 500);
        while self.data.clipboard.len() > max {
            if let Some(e) = self.data.clipboard.pop() {
                if let Some(p) = e.image_path {
                    let _ = std::fs::remove_file(p);
                }
            }
        }
    }

    pub fn refresh_monitors(&mut self) {
        self.data.monitors = display::monitors();
        if self.data.monitors.is_empty() {
            self.data.monitors.push(display::primary_monitor());
        }
        for (i, m) in self.data.monitors.iter_mut().enumerate() {
            m.index = i;
        }
        self.data.display_outputs = display::display_outputs();
        self.layout_dirty = true;
        self.dirty = true;
    }
}

pub fn events_path_for(cfg: &Config) -> PathBuf {
    if cfg.calendar.events_file.trim().is_empty() {
        shell_core::paths::events_path()
    } else {
        PathBuf::from(&cfg.calendar.events_file)
    }
}

fn load_clipboard() -> Vec<ClipboardEntry> {
    let path = shell_core::paths::data_dir().join("clipboard.json");
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let mut list: Vec<ClipboardEntry> = serde_json::from_str(&text).unwrap_or_default();
    for e in &mut list {
        if e.kind == ClipKind::Image {
            if let Some(p) = &e.image_path {
                e.thumb = ImageData::load(Path::new(p), Some(320)).ok();
            }
        }
    }
    list
}

fn load_notifications() -> Vec<NotificationItem> {
    let path = shell_core::paths::data_dir().join("notifications.json");
    let text = std::fs::read_to_string(path).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or_default()
}

fn find_desktop_host() -> HWND {
    unsafe {
        let progman = FindWindowW(windows::core::PCWSTR(wide("Progman").as_ptr()), windows::core::PCWSTR::null());
        let defview = FindWindowExW(progman, None, windows::core::PCWSTR(wide("SHELLDLL_DefView").as_ptr()), windows::core::PCWSTR::null());
        if progman.0 != 0 && defview.0 != 0 {
            return progman;
        }
        // Icon host can be a WorkerW sibling.
        struct Search {
            host: HWND,
        }
        unsafe extern "system" fn enum_proc(hwnd: HWND, lp: LPARAM) -> windows::Win32::Foundation::BOOL {
            let s = &mut *(lp.0 as *mut Search);
            let defview = FindWindowExW(hwnd, None, windows::core::PCWSTR(wide("SHELLDLL_DefView").as_ptr()), windows::core::PCWSTR::null());
            if defview.0 != 0 {
                s.host = hwnd;
                return windows::Win32::Foundation::BOOL(0);
            }
            windows::Win32::Foundation::BOOL(1)
        }
        let mut search = Search { host: progman };
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut search as *mut Search as isize));
        search.host
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Places the desktop window directly above the Windows desktop icon host,
/// below all normal application windows.
fn place_desktop_above_host(desktop: HWND) {
    unsafe {
        let host = find_desktop_host();
        if host.0 == 0 {
            return;
        }
        let above = GetWindow(host, GW_HWNDPREV);
        let insert = if above.0 != 0 && above != desktop {
            above
        } else {
            HWND_TOP
        };
        let _ = SetWindowPos(desktop, insert, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}


