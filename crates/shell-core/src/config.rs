use crate::palette::ColorVariant;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

pub const CONFIG_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BarPosition {
    Left,
    Right,
    Top,
    Bottom,
}

impl BarPosition {
    pub const ALL: [BarPosition; 4] = [BarPosition::Left, BarPosition::Right, BarPosition::Top, BarPosition::Bottom];
    pub fn label(self) -> &'static str {
        match self {
            BarPosition::Left => "Left",
            BarPosition::Right => "Right",
            BarPosition::Top => "Top",
            BarPosition::Bottom => "Bottom",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MonitorMode {
    Primary,
    All,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    pub appearance: AppearanceConfig,
    pub bar: BarConfig,
    pub dock: DockConfig,
    pub launcher: LauncherConfig,
    pub dashboard: DashboardConfig,
    pub sidebar: SidebarConfig,
    pub osd: OsdConfig,
    pub notifications: NotificationsConfig,
    pub clipboard: ClipboardConfig,
    pub weather: WeatherConfig,
    pub wallpaper: WallpaperConfig,
    pub widgets: WidgetsConfig,
    pub notes: Vec<Note>,
    pub power: PowerConfig,
    pub shortcuts: ShortcutsConfig,
    pub plugins: PluginsConfig,
    pub integrations: IntegrationsConfig,
    pub calendar: CalendarConfig,
    pub nexus: NexusConfig,
    pub tiling: TilingConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            appearance: AppearanceConfig::default(),
            bar: BarConfig::default(),
            dock: DockConfig::default(),
            launcher: LauncherConfig::default(),
            dashboard: DashboardConfig::default(),
            sidebar: SidebarConfig::default(),
            osd: OsdConfig::default(),
            notifications: NotificationsConfig::default(),
            clipboard: ClipboardConfig::default(),
            weather: WeatherConfig::default(),
            wallpaper: WallpaperConfig::default(),
            widgets: WidgetsConfig::default(),
            notes: vec![Note {
                id: 1,
                title: "Welcome".into(),
                body: "This note is stored on your PC and saved automatically.\n\nCaelestia for Windows keeps your files, apps and the Windows sign-in intact. Open Nexus with Ctrl+Alt+S to change the shell.".into(),
                updated_at: 0,
            }],
            power: PowerConfig::default(),
            shortcuts: ShortcutsConfig::default(),
            plugins: PluginsConfig::default(),
            integrations: IntegrationsConfig::default(),
            calendar: CalendarConfig::default(),
            nexus: NexusConfig::default(),
            tiling: TilingConfig::default(),
        }
    }
}

/// Layout used by the Hyprland-style tiling window manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TilingLayout {
    Dwindle,
    Master,
    Monocle,
}

impl TilingLayout {
    pub const ALL: [TilingLayout; 3] = [TilingLayout::Dwindle, TilingLayout::Master, TilingLayout::Monocle];

    pub fn id(self) -> &'static str {
        match self {
            TilingLayout::Dwindle => "dwindle",
            TilingLayout::Master => "master",
            TilingLayout::Monocle => "monocle",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TilingLayout::Dwindle => "Dwindle",
            TilingLayout::Master => "Master",
            TilingLayout::Monocle => "Monocle",
        }
    }

    pub fn from_id(id: &str) -> Self {
        match id {
            "master" => TilingLayout::Master,
            "monocle" => TilingLayout::Monocle,
            _ => TilingLayout::Dwindle,
        }
    }
}

/// Hyprland-style tiling window manager and work-area reservation.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct TilingConfig {
    /// Tile normal app windows inside the work area.
    pub enabled: bool,
    pub layout: TilingLayout,
    /// Gap between tiles, in logical pixels.
    pub gaps_in: f32,
    /// Gap between the work area and the monitor edge / reserved strips.
    pub gaps_out: f32,
    /// Share of the work area given to the master column (0.25..0.8).
    pub mfact: f32,
    pub reserve_bar: bool,
    pub reserve_dock: bool,
    /// Shrink the work area while the sidebar is open so tiled and maximized
    /// windows sit beside it instead of under it.
    pub reserve_sidebar: bool,
    /// Register the window manager hotkeys (Ctrl+Alt+Shift + ...).
    pub hotkeys: bool,
    /// Windows whose exe name, class or title contains one of these texts stay
    /// floating (not tiled).
    pub float_rules: Vec<String>,
    /// Windows matching one of these texts are never touched.
    pub ignore_rules: Vec<String>,
}

impl Default for TilingConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            layout: TilingLayout::Dwindle,
            gaps_in: 6.0,
            gaps_out: 10.0,
            mfact: 0.55,
            reserve_bar: true,
            reserve_dock: true,
            reserve_sidebar: true,
            hotkeys: true,
            float_rules: Vec::new(),
            ignore_rules: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceConfig {
    /// `dark` or `light`.
    pub mode: String,
    pub scheme: String,
    pub accent: String,
    pub dynamic_colors: bool,
    pub variant: ColorVariant,
    /// 0.4..1.0. Controls how strongly panel surfaces blend into the wallpaper.
    pub transparency: f32,
    pub rounding_scale: f32,
    pub spacing_scale: f32,
    pub font_scale: f32,
    pub animation_scale: f32,
    pub animations: bool,
    pub reduced_motion: bool,
    pub font_family: String,
    pub clock_24h: bool,
    pub show_seconds: bool,
    pub accent_from_wallpaper: bool,
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            mode: "dark".into(),
            scheme: "caelestia".into(),
            accent: "#7171ac".into(),
            dynamic_colors: true,
            variant: ColorVariant::TonalSpot,
            transparency: 0.92,
            rounding_scale: 1.0,
            spacing_scale: 1.0,
            font_scale: 1.0,
            animation_scale: 1.0,
            animations: true,
            reduced_motion: false,
            font_family: "Google Sans Flex".into(),
            clock_24h: true,
            show_seconds: false,
            accent_from_wallpaper: true,
        }
    }
}

impl AppearanceConfig {
    pub fn dark(&self) -> bool {
        self.mode != "light"
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BarConfig {
    pub enabled: bool,
    pub position: BarPosition,
    pub monitor_mode: MonitorMode,
    pub margin: f32,
    pub auto_hide: bool,
    pub show_logo: bool,
    pub show_workspaces: bool,
    pub show_active_window: bool,
    pub show_clock: bool,
    pub show_status_icons: bool,
    pub show_power: bool,
    pub show_tools: bool,
    pub show_battery: bool,
    pub show_media_button: bool,
}

impl Default for BarConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            position: BarPosition::Left,
            monitor_mode: MonitorMode::Primary,
            margin: 10.0,
            auto_hide: false,
            show_logo: true,
            show_workspaces: true,
            show_active_window: true,
            show_clock: true,
            show_status_icons: true,
            show_power: true,
            show_tools: true,
            show_battery: true,
            show_media_button: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct DockConfig {
    pub enabled: bool,
    pub magnify: bool,
    pub auto_hide: bool,
    pub icon_size: f32,
    pub monitor_mode: MonitorMode,
    pub pinned: Vec<String>,
}

impl Default for DockConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            magnify: true,
            auto_hide: false,
            icon_size: 44.0,
            monitor_mode: MonitorMode::Primary,
            pinned: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct LauncherConfig {
    pub max_shown: usize,
    pub fuzzy: bool,
    pub show_categories: bool,
    pub enable_dangerous_actions: bool,
    pub action_prefix: String,
    pub max_wallpapers: usize,
    pub favorites: Vec<String>,
    pub hidden_apps: Vec<String>,
    pub recent: Vec<String>,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            max_shown: 7,
            fuzzy: true,
            show_categories: true,
            enable_dangerous_actions: false,
            action_prefix: ">".into(),
            max_wallpapers: 9,
            favorites: Vec::new(),
            hidden_apps: Vec::new(),
            recent: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct DashboardConfig {
    pub enabled: bool,
    /// Visible tabs, in order. Known values: dashboard, media, performance, calendar, notes.
    pub tabs: Vec<String>,
    pub default_tab: usize,
    pub show_weather: bool,
    pub show_resources: bool,
    pub show_notifications: bool,
    pub show_clock_seconds: bool,
}

impl Default for DashboardConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            tabs: vec!["dashboard".into(), "media".into(), "performance".into(), "calendar".into(), "notes".into()],
            default_tab: 0,
            show_weather: true,
            show_resources: true,
            show_notifications: true,
            show_clock_seconds: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct SidebarConfig {
    pub enabled: bool,
    pub width: f32,
    pub show_quick_controls: bool,
}

impl Default for SidebarConfig {
    fn default() -> Self {
        Self { enabled: true, width: 430.0, show_quick_controls: true }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct OsdConfig {
    pub enabled: bool,
    pub hide_delay_ms: u64,
    pub show_volume: bool,
    pub show_brightness: bool,
}

impl Default for OsdConfig {
    fn default() -> Self {
        Self { enabled: true, hide_delay_ms: 2000, show_volume: true, show_brightness: true }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct NotificationsConfig {
    pub dnd: bool,
    pub grouping: bool,
    pub expire_ms: u64,
    pub max_history: usize,
    pub show_toasts: bool,
}

impl Default for NotificationsConfig {
    fn default() -> Self {
        Self { dnd: false, grouping: true, expire_ms: 5000, max_history: 100, show_toasts: true }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ClipboardConfig {
    pub enabled: bool,
    pub max_entries: usize,
    pub persist_images: bool,
    pub exclusions: Vec<String>,
    pub paused: bool,
}

impl Default for ClipboardConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_entries: 50,
            persist_images: true,
            exclusions: vec![
                "KeePass".into(),
                "1Password".into(),
                "Bitwarden".into(),
                "LastPass".into(),
                "Windows Security".into(),
            ],
            paused: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherConfig {
    pub enabled: bool,
    /// Empty selects automatic location (IP based).
    pub location: String,
    /// `celsius` or `fahrenheit`.
    pub units: String,
    pub interval_minutes: u64,
}

impl Default for WeatherConfig {
    fn default() -> Self {
        Self { enabled: true, location: String::new(), units: "celsius".into(), interval_minutes: 15 }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct WallpaperConfig {
    /// Empty uses `%USERPROFILE%\Pictures\Wallpapers`.
    pub directory: String,
    pub slideshow: bool,
    pub slideshow_minutes: u64,
    /// Monitor id -> absolute image path.
    pub per_monitor: HashMap<String, String>,
}

impl Default for WallpaperConfig {
    fn default() -> Self {
        Self { directory: String::new(), slideshow: false, slideshow_minutes: 30, per_monitor: HashMap::new() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetKind {
    Clock,
    System,
    Note,
    PluginNote,
}

impl WidgetKind {
    pub fn label(self) -> &'static str {
        match self {
            WidgetKind::Clock => "Clock",
            WidgetKind::System => "System monitor",
            WidgetKind::Note => "Note",
            WidgetKind::PluginNote => "Plugin note",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetConfig {
    pub kind: WidgetKind,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub note_index: usize,
    pub plugin_id: String,
}

impl Default for WidgetConfig {
    fn default() -> Self {
        Self { kind: WidgetKind::Clock, x: 0.1, y: 0.1, w: 0.25, h: 0.2, note_index: 0, plugin_id: String::new() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetsConfig {
    pub edit_mode: bool,
    pub items: Vec<WidgetConfig>,
}

impl Default for WidgetsConfig {
    fn default() -> Self {
        Self {
            edit_mode: false,
            items: vec![
                WidgetConfig { kind: WidgetKind::Clock, x: 0.67, y: 0.08, w: 0.27, h: 0.20, ..Default::default() },
                WidgetConfig { kind: WidgetKind::System, x: 0.73, y: 0.32, w: 0.21, h: 0.19, ..Default::default() },
                WidgetConfig { kind: WidgetKind::Note, x: 0.065, y: 0.10, w: 0.19, h: 0.24, note_index: 0, ..Default::default() },
            ],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Note {
    pub id: u64,
    pub title: String,
    pub body: String,
    pub updated_at: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PowerConfig {
    pub keep_awake: bool,
    pub game_mode: bool,
}

impl Default for PowerConfig {
    fn default() -> Self {
        Self { keep_awake: false, game_mode: false }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CustomShortcut {
    pub label: String,
    pub path: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ShortcutsConfig {
    pub enabled: bool,
    /// Up to ten shortcuts bound to Ctrl+Alt+0..9.
    pub custom: Vec<CustomShortcut>,
}

impl Default for ShortcutsConfig {
    fn default() -> Self {
        Self { enabled: true, custom: Vec::new() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PluginsConfig {
    pub enabled: bool,
    pub disabled: Vec<String>,
}

impl Default for PluginsConfig {
    fn default() -> Self {
        Self { enabled: true, disabled: Vec::new() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct IntegrationsConfig {
    /// Hide the Windows taskbar while the shell is running. Reversible and
    /// restored automatically by the watchdog if the shell crashes.
    pub replace_taskbar: bool,
    /// Mirrors the HKCU Run entry; changed through the installer helper.
    pub autostart: bool,
    pub recovery_hotkey: bool,
    pub show_welcome_event: bool,
}

impl Default for IntegrationsConfig {
    fn default() -> Self {
        Self { replace_taskbar: true, autostart: false, recovery_hotkey: true, show_welcome_event: true }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct CalendarConfig {
    /// Optional ICS file. Empty uses `%USERPROFILE%\Documents\Caelestia\events.ics`.
    pub events_file: String,
}

impl Default for CalendarConfig {
    fn default() -> Self {
        Self { events_file: String::new() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct NexusConfig {
    pub last_page: String,
    pub width: f32,
    pub height: f32,
}

impl Default for NexusConfig {
    fn default() -> Self {
        Self { last_page: "wallpaper".into(), width: 1180.0, height: 760.0 }
    }
}

impl Config {
    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => match serde_json::from_str::<Config>(&text) {
                Ok(mut cfg) => {
                    cfg.validate();
                    cfg
                }
                Err(err) => {
                    eprintln!("[caelestia] config parse error, using defaults: {err}");
                    Config::default()
                }
            },
            Err(_) => Config::default(),
        }
    }

    /// Writes atomically so a crash can never leave a half-written config.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())
    }

    pub fn validate(&mut self) {
        let a = &mut self.appearance;
        if a.mode != "light" {
            a.mode = "dark".into();
        }
        a.transparency = a.transparency.clamp(0.4, 1.0);
        a.rounding_scale = a.rounding_scale.clamp(0.5, 1.6);
        a.spacing_scale = a.spacing_scale.clamp(0.75, 1.4);
        a.font_scale = a.font_scale.clamp(0.8, 1.4);
        a.animation_scale = a.animation_scale.clamp(0.25, 2.0);
        self.bar.margin = self.bar.margin.clamp(0.0, 40.0);
        self.dock.icon_size = self.dock.icon_size.clamp(32.0, 64.0);
        self.launcher.max_shown = self.launcher.max_shown.clamp(3, 12);
        self.launcher.max_wallpapers = self.launcher.max_wallpapers.clamp(3, 15);
        if self.launcher.action_prefix.is_empty() {
            self.launcher.action_prefix = ">".into();
        }
        self.sidebar.width = self.sidebar.width.clamp(360.0, 560.0);
        self.clipboard.max_entries = self.clipboard.max_entries.clamp(5, 500);
        self.notifications.max_history = self.notifications.max_history.clamp(10, 500);
        self.wallpaper.slideshow_minutes = self.wallpaper.slideshow_minutes.clamp(1, 1440);
        self.weather.interval_minutes = self.weather.interval_minutes.clamp(5, 240);
        if self.weather.units != "fahrenheit" {
            self.weather.units = "celsius".into();
        }
        if self.dashboard.tabs.is_empty() {
            self.dashboard.tabs = DashboardConfig::default().tabs;
        }
        let valid = ["dashboard", "media", "performance", "calendar", "notes"];
        self.dashboard.tabs.retain(|t| valid.contains(&t.as_str()));
        if self.dashboard.tabs.is_empty() {
            self.dashboard.tabs = DashboardConfig::default().tabs;
        }
        if self.dashboard.default_tab >= self.dashboard.tabs.len() {
            self.dashboard.default_tab = 0;
        }
        self.nexus.width = self.nexus.width.clamp(960.0, 1600.0);
        self.nexus.height = self.nexus.height.clamp(600.0, 1000.0);
        if self.nexus.last_page.is_empty() {
            self.nexus.last_page = "wallpaper".into();
        }
        for w in &mut self.widgets.items {
            w.x = w.x.clamp(0.0, 0.95);
            w.y = w.y.clamp(0.0, 0.95);
            w.w = w.w.clamp(0.12, 0.5);
            w.h = w.h.clamp(0.10, 0.5);
            w.x = w.x.min(1.0 - w.w);
            w.y = w.y.min(1.0 - w.h);
        }
        self.shortcuts.custom.truncate(10);
        self.tiling.gaps_in = self.tiling.gaps_in.clamp(0.0, 24.0);
        self.tiling.gaps_out = self.tiling.gaps_out.clamp(0.0, 40.0);
        self.tiling.mfact = self.tiling.mfact.clamp(0.25, 0.8);
        for r in self.tiling.float_rules.iter_mut().chain(self.tiling.ignore_rules.iter_mut()) {
            *r = r.trim().to_string();
        }
        self.tiling.float_rules.retain(|r| !r.is_empty());
        self.tiling.ignore_rules.retain(|r| !r.is_empty());
        // Deduplicate lists.
        for list in [
            &mut self.launcher.favorites,
            &mut self.launcher.hidden_apps,
            &mut self.launcher.recent,
            &mut self.dock.pinned,
            &mut self.plugins.disabled,
            &mut self.clipboard.exclusions,
        ] {
            let mut seen = std::collections::HashSet::new();
            list.retain(|v| seen.insert(v.clone()));
        }
        self.launcher.recent.truncate(20);
    }
}
