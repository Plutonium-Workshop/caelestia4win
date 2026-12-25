//! Immediate-mode Caelestia interface: every surface is drawn into a
//! GPU-backed `RenderSurface` in logical DIPs. Panels never mutate the app
//! directly: they record hit regions (clicks, sliders, text fields, widget
//! drags) that the root app dispatches after the frame.

pub mod bar;
pub mod dashboard;
pub mod desktop;
pub mod emoji;
pub mod launcher;
pub mod lock;
pub mod nexus;
pub mod osd;
pub mod overview;
pub mod sidebar;
pub mod session;

use shell_core::anim::{lerp, Easing, Tween};
use shell_core::config::*;
use shell_core::format::LocalTime;
use shell_core::models::*;
use shell_core::{Color, ImageData, Palette, Rect, Tokens};
use shell_renderer::{FontFace, HAlign, RenderSurface, TextStyle, VAlign};
use std::collections::HashMap;

// ---------------------------------------------------------------------------
// Panels and panels state
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Panel {
    Launcher = 0,
    Dashboard = 1,
    Sidebar = 2,
    Overview = 3,
    Session = 4,
    Nexus = 5,
    Emoji = 6,
    Lock = 7,
}

impl Panel {
    pub const ALL: [Panel; 8] = [
        Panel::Launcher,
        Panel::Dashboard,
        Panel::Sidebar,
        Panel::Overview,
        Panel::Session,
        Panel::Nexus,
        Panel::Emoji,
        Panel::Lock,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Panel::Launcher => "launcher",
            Panel::Dashboard => "dashboard",
            Panel::Sidebar => "sidebar",
            Panel::Overview => "overview",
            Panel::Session => "session",
            Panel::Nexus => "nexus",
            Panel::Emoji => "emoji",
            Panel::Lock => "lock",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarTab {
    Notifications,
    Clipboard,
    Controls,
}

impl SidebarTab {
    pub fn label(self) -> &'static str {
        match self {
            SidebarTab::Notifications => "Notifications",
            SidebarTab::Clipboard => "Clipboard",
            SidebarTab::Controls => "Controls",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            SidebarTab::Notifications => "notifications",
            SidebarTab::Clipboard => "content_paste",
            SidebarTab::Controls => "tune",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextField {
    Launcher,
    NexusSearch,
    ClipSearch,
    EmojiSearch,
    WeatherLocation,
    NoteTitle,
    NoteBody,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionAction {
    Lock,
    Sleep,
    LogOut,
    Restart,
    Shutdown,
}

impl SessionAction {
    pub fn label(self) -> &'static str {
        match self {
            SessionAction::Lock => "Lock",
            SessionAction::Sleep => "Sleep",
            SessionAction::LogOut => "Log out",
            SessionAction::Restart => "Restart",
            SessionAction::Shutdown => "Shut down",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            SessionAction::Lock => "lock",
            SessionAction::Sleep => "bedtime",
            SessionAction::LogOut => "logout",
            SessionAction::Restart => "restart_alt",
            SessionAction::Shutdown => "power_settings_new",
        }
    }
    pub fn is_dangerous(self) -> bool {
        matches!(self, SessionAction::LogOut | SessionAction::Restart | SessionAction::Shutdown | SessionAction::Sleep)
    }
}

#[derive(Clone, Debug)]
pub enum OsdKind {
    Volume,
    Brightness,
    Notification(NotificationItem),
}

// ---------------------------------------------------------------------------
// Actions, sliders and hits
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum MediaCmd {
    Toggle,
    Next,
    Prev,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Flag {
    Animations,
    ReducedMotion,
    DynamicColors,
    AccentFromWallpaper,
    Clock24h,
    ShowSeconds,
    BarEnabled,
    BarAutoHide,
    BarShowLogo,
    BarShowWorkspaces,
    BarShowActiveWindow,
    BarShowClock,
    BarShowStatusIcons,
    BarShowPower,
    BarShowTools,
    BarShowBattery,
    BarShowMedia,
    DockEnabled,
    DockMagnify,
    DockAutoHide,
    LauncherFuzzy,
    LauncherShowCategories,
    LauncherDangerous,
    DashboardEnabled,
    DashboardShowWeather,
    DashboardShowResources,
    DashboardShowNotifications,
    SidebarEnabled,
    SidebarQuickControls,
    OsdEnabled,
    OsdShowVolume,
    OsdShowBrightness,
    NotificationsDnd,
    NotificationsGrouping,
    NotificationsShowToasts,
    ClipboardEnabled,
    ClipboardPersistImages,
    ClipboardPaused,
    WeatherEnabled,
    WallpaperSlideshow,
    WidgetsEditMode,
    KeepAwake,
    GameMode,
    ShortcutsEnabled,
    PluginsEnabled,
    ReplaceTaskbar,
    Autostart,
    RecoveryHotkey,
    WelcomeEvent,
    TilingEnabled,
    TilingReserveSidebar,
    TilingReserveBar,
    TilingReserveDock,
    TilingHotkeys,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Choice {
    AppMode,
    ColorVariant,
    BarPosition,
    BarMonitor,
    DockMonitor,
    WeatherUnits,
    FontFamily,
    Scheme,
    Accent,
    TilingLayout,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SliderId {
    Volume,
    Brightness,
    MediaSeek,
    Transparency,
    RoundingScale,
    SpacingScale,
    FontScale,
    AnimationScale,
    BarMargin,
    DockIconSize,
    SidebarWidth,
    LauncherMaxShown,
    ClipboardMax,
    NotifyMaxHistory,
    NotifyExpireMs,
    WeatherInterval,
    SlideMinutes,
    TilingGapsIn,
    TilingGapsOut,
    TilingMfact,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    None,
    ClosePanel,
    OpenPanel(Panel),
    TogglePanel(Panel),
    LauncherRun(launcher::LauncherResult),
    LauncherClear,
    EmojiClear,
    LaunchApp(String),
    CopyText(String),
    ToggleFavorite(String),
    HideApp(String),
    NexusPage(String),
    SetFlag(Flag, bool),
    SetChoice(Choice, String),
    SetScheme(String),
    SetAccent(String),
    SetWallpaper(String),
    RescanWallpapers,
    BrowseWallpaper,
    BrowseWallpaperDir,
    OpenWallpaperFolder,
    MediaCommand(MediaCmd),
    WorkspaceSwitch(usize),
    WindowActivate(isize),
    WindowClose(isize),
    WindowMinimize(isize),
    DashboardTab(usize),
    SetSidebarTab(SidebarTab),
    CalendarPrev,
    CalendarNext,
    CalendarToday,
    CalendarSelect(i32, u32, u32),
    NotesAdd,
    NotesDelete(u64),
    NotesSelect(usize),
    NotificationDismiss(u64),
    NotificationActivate(u64),
    ClearNotifications,
    ClipboardCopy(u64),
    ClipboardDelete(u64),
    ClipboardClear,
    ToggleWifi(bool),
    ToggleBluetooth(bool),
    ToggleMute,
    CyclePowerPlan,
    SetPowerPlan(String),
    Screenshot,
    LockWindows,
    SessionAction(SessionAction),
    OpenUrl(String),
    OpenPath(String),
    OpenConfigFolder,
    OpenDataFolder,
    RestoreExplorer,
    DockTogglePin(String),
    ToggleDashboardTab(String),
    SetDashboardDefault(usize),
    AddWidget(WidgetKind),
    RemoveWidget(usize),
    ResetWidgets,
    AddCustomShortcut,
    RemoveCustomShortcut(usize),
    RemoveExclusion(String),
    ReloadCalendar,
    BrowseIcs,
    ApplyWeather,
    PluginImport,
    PluginOpenFolder,
    PluginToggle(String, bool),
    PluginRemove(String),
    InstallApp,
    UninstallApp,
    ToastOpenSidebar,
}

#[derive(Clone, Debug)]
pub enum HitKind {
    Click(Action),
    Slider { id: SliderId, min: f32, max: f32, value: f32 },
    Text(TextField),
    WidgetMove(usize),
    WidgetResize(usize),
}

#[derive(Clone, Debug)]
pub struct Hit {
    pub rect: Rect,
    pub hover: Option<String>,
    pub kind: HitKind,
}

#[derive(Clone, Debug)]
pub struct ThumbSlot {
    pub hwnd: isize,
    pub rect: Rect,
}

// ---------------------------------------------------------------------------
// Data snapshot supplied by the app
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct PluginCommandView {
    pub name: String,
    pub description: String,
    pub icon: String,
    pub url: String,
    pub plugin: String,
}

#[derive(Clone, Debug, Default)]
pub struct PluginNoteView {
    pub title: String,
    pub body: String,
    pub plugin_id: String,
}

#[derive(Clone, Debug, Default)]
pub struct PluginInfoView {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub valid: bool,
    pub error: String,
    pub contributions: usize,
    pub enabled: bool,
}

#[derive(Clone, Debug, Default)]
pub struct InstallView {
    pub installed: bool,
    pub autostart: bool,
    pub running_from_install: bool,
    pub shortcut_exists: bool,
    pub watchdog_installed: bool,
    pub assets_installed: bool,
    pub install_dir: String,
    pub installed_exe: String,
}

pub struct AppData {
    pub config: Config,
    pub palette: Palette,
    pub tokens: Tokens,
    pub monitors: Vec<MonitorInfo>,
    pub display_outputs: Vec<DisplayOutput>,
    pub apps: Vec<AppEntry>,
    pub plugin_commands: Vec<PluginCommandView>,
    pub plugin_notes: Vec<PluginNoteView>,
    pub windows: Vec<WindowInfo>,
    pub window_icons: HashMap<String, ImageData>,
    pub workspaces: Vec<WorkspaceInfo>,
    pub active_workspace: usize,
    pub media: MediaInfo,
    pub weather: Option<WeatherInfo>,
    pub weather_error: Option<String>,
    pub metrics: SystemMetrics,
    pub cpu_history: Vec<f32>,
    pub gpu_history: Vec<f32>,
    pub net_down_history: Vec<f32>,
    pub net_up_history: Vec<f32>,
    pub audio: AudioInfo,
    pub network: NetworkState,
    pub power: PowerState,
    pub notifications: Vec<NotificationItem>,
    pub notif_system_status: String,
    pub clipboard: Vec<ClipboardEntry>,
    pub wallpapers: Vec<WallpaperEntry>,
    pub wallpaper: Option<ImageData>,
    pub prev_wallpaper: Option<ImageData>,
    pub current_wallpaper_name: String,
    pub current_wallpaper_path: String,
    pub wallpaper_dir_display: String,
    pub events: Vec<CalendarEvent>,
    pub events_file_display: String,
    pub events_error: Option<String>,
    pub plugins: Vec<PluginInfoView>,
    pub plugin_errors: Vec<String>,
    pub dino: Option<ImageData>,
    pub install: InstallView,
    pub shortcut_rows: Vec<(String, String)>,
    pub hotkeys_active: usize,
    pub brightness: f32,
    pub clock: LocalTime,
    pub config_path_display: String,
    pub emulator: bool,
    pub overview_backdrop: Option<ImageData>,
    pub overview_backdrop_key: String,
    /// Window manager status shown in Nexus.
    pub wm_reserved: usize,
    pub wm_tiled: usize,
    pub wm_floating: usize,
}

impl AppData {
    pub fn new() -> Self {
        let config = Config::default();
        let palette = Palette::caelestia_dark();
        let tokens = Tokens::from_config(&config);
        Self {
            config,
            palette,
            tokens,
            monitors: Vec::new(),
            display_outputs: Vec::new(),
            apps: Vec::new(),
            plugin_commands: Vec::new(),
            plugin_notes: Vec::new(),
            windows: Vec::new(),
            window_icons: HashMap::new(),
            workspaces: Vec::new(),
            active_workspace: 0,
            media: MediaInfo::default(),
            weather: None,
            weather_error: None,
            metrics: SystemMetrics::default(),
            cpu_history: Vec::new(),
            gpu_history: Vec::new(),
            net_down_history: Vec::new(),
            net_up_history: Vec::new(),
            audio: AudioInfo::default(),
            network: NetworkState::default(),
            power: PowerState::default(),
            notifications: Vec::new(),
            notif_system_status: "Checking Windows notification access…".into(),
            clipboard: Vec::new(),
            wallpapers: Vec::new(),
            wallpaper: None,
            prev_wallpaper: None,
            current_wallpaper_name: "Caelestia".into(),
            current_wallpaper_path: String::new(),
            wallpaper_dir_display: String::new(),
            events: Vec::new(),
            events_file_display: String::new(),
            events_error: None,
            plugins: Vec::new(),
            plugin_errors: Vec::new(),
            dino: None,
            install: InstallView::default(),
            shortcut_rows: Vec::new(),
            hotkeys_active: 0,
            brightness: 100.0,
            clock: LocalTime::default(),
            config_path_display: String::new(),
            emulator: false,
            overview_backdrop: None,
            overview_backdrop_key: String::new(),
            wm_reserved: 0,
            wm_tiled: 0,
            wm_floating: 0,
        }
    }

    pub fn dark(&self) -> bool {
        self.config.appearance.dark()
    }

    /// Formats a Celsius temperature in the configured unit.
    pub fn temp(&self, celsius: f32) -> String {
        if self.config.weather.units == "fahrenheit" {
            format!("{:.0}°F", celsius * 9.0 / 5.0 + 32.0)
        } else {
            format!("{:.0}°C", celsius)
        }
    }

    pub fn temp_short(&self, celsius: f32) -> String {
        if self.config.weather.units == "fahrenheit" {
            format!("{:.0}°", celsius * 9.0 / 5.0 + 32.0)
        } else {
            format!("{:.0}°", celsius)
        }
    }

    pub fn active_monitor(&self) -> MonitorInfo {
        self.monitors.first().cloned().unwrap_or_else(|| MonitorInfo {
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
}

impl Default for AppData {
    fn default() -> Self {
        Self::new()
    }
}

pub struct UiState {
    pub open: [Tween; 8],
    pub hovered: Option<String>,
    pub hover_tweens: HashMap<String, Tween>,
    pub focus: Option<TextField>,
    pub launcher_query: String,
    pub launcher_sel: usize,
    pub nexus_search: String,
    pub nexus_page: String,
    pub nexus_scroll: f32,
    pub clip_search: String,
    pub emoji_search: String,
    pub dashboard_tab: usize,
    pub sidebar_tab: SidebarTab,
    pub cal_year: i32,
    pub cal_month: u32,
    pub cal_sel: (i32, u32, u32),
    pub cal_init: bool,
    pub notif_scroll: f32,
    pub clip_scroll: f32,
    pub note_edit_index: Option<usize>,
    pub note_title_buf: String,
    pub note_body_buf: String,
    pub weather_buf: String,
    pub weather_buf_loaded: bool,
    pub dock_mag: Tween,
    pub wallpaper_fade: Tween,
    pub osd_tween: Tween,
    /// True while the OSD slider handle is held, so the handle shows its value.
    pub osd_dragging: bool,
    pub osd_kind: OsdKind,
    pub osd_visible: bool,
    pub osd_hide_at: u64,
    pub session_confirm: Option<SessionAction>,
    pub nexus_notice: Option<(String, u64)>,
    pub emoji_picked: Option<String>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            open: [Tween::new(0.0); 8],
            hovered: None,
            hover_tweens: HashMap::new(),
            focus: None,
            launcher_query: String::new(),
            launcher_sel: 0,
            nexus_search: String::new(),
            nexus_page: "wallpaper".into(),
            nexus_scroll: 0.0,
            clip_search: String::new(),
            emoji_search: String::new(),
            dashboard_tab: 0,
            sidebar_tab: SidebarTab::Notifications,
            cal_year: 2026,
            cal_month: 1,
            cal_sel: (2026, 1, 1),
            cal_init: false,
            notif_scroll: 0.0,
            clip_scroll: 0.0,
            note_edit_index: None,
            note_title_buf: String::new(),
            note_body_buf: String::new(),
            weather_buf: String::new(),
            weather_buf_loaded: false,
            dock_mag: Tween::new(0.0),
            wallpaper_fade: Tween::new(1.0),
            osd_tween: Tween::new(0.0),
            osd_dragging: false,
            osd_kind: OsdKind::Volume,
            osd_visible: false,
            osd_hide_at: 0,
            session_confirm: None,
            nexus_notice: None,
            emoji_picked: None,
        }
    }
}

impl UiState {
    pub fn open_value(&self, p: Panel, now: u64) -> f32 {
        self.open[p as usize].value(now).clamp(0.0, 1.0)
    }
    pub fn panel_tween(&mut self, p: Panel) -> &mut Tween {
        &mut self.open[p as usize]
    }
    pub fn hover_t(&self, id: &str, now: u64) -> f32 {
        self.hover_tweens.get(id).map(|t| t.value(now)).unwrap_or(0.0).clamp(0.0, 1.0)
    }
    pub fn is_animating(&self, now: u64) -> bool {
        self.open.iter().any(|t| t.is_animating(now))
            || self.dock_mag.is_animating(now)
            || self.wallpaper_fade.is_animating(now)
            || self.osd_tween.is_animating(now)
            || self.hover_tweens.values().any(|t| t.is_animating(now))
    }
    pub fn set_hover(&mut self, hovered: Option<String>, now: u64) {
        if self.hovered == hovered {
            return;
        }
        let dur = 160;
        if let Some(prev) = self.hovered.take() {
            if let Some(t) = self.hover_tweens.get_mut(&prev) {
                t.set(0.0, now, dur, Easing::Standard);
            }
        }
        if let Some(id) = &hovered {
            let t = self.hover_tweens.entry(id.clone()).or_insert_with(|| Tween::new(0.0));
            t.set(1.0, now, dur, Easing::EmphasizedDecel);
        }
        self.hovered = hovered;
    }
    pub fn focus_nexus_page(&mut self, page: &str) {
        self.nexus_page = page.to_string();
        self.nexus_search.clear();
        self.focus = None;
    }
}

// ---------------------------------------------------------------------------
// Skin / drawing helpers
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct Skin<'a> {
    pub config: &'a Config,
    pub palette: &'a Palette,
    pub tokens: &'a Tokens,
}

impl<'a> Skin<'a> {
    pub fn new(data: &'a AppData) -> Self {
        Self { config: &data.config, palette: &data.palette, tokens: &data.tokens }
    }
    pub fn alpha(&self) -> f32 {
        self.config.appearance.transparency.clamp(0.4, 1.0)
    }
    pub fn panel(&self) -> Color {
        self.palette.surface_container_low.with_alpha(self.alpha())
    }
    pub fn card(&self) -> Color {
        self.palette.surface_container.with_alpha((self.alpha() * 0.96).clamp(0.0, 1.0))
    }
    pub fn card_high(&self) -> Color {
        self.palette.surface_container_high.with_alpha((self.alpha() * 0.97).clamp(0.0, 1.0))
    }
    pub fn card_highest(&self) -> Color {
        self.palette.surface_container_highest.with_alpha(self.alpha())
    }
    pub fn on(&self) -> Color {
        self.palette.on_surface
    }
    pub fn variant(&self) -> Color {
        self.palette.on_surface_variant
    }
    pub fn outline_c(&self) -> Color {
        self.palette.outline_variant.with_alpha(0.45)
    }
    pub fn primary(&self) -> Color {
        self.palette.primary
    }
    pub fn primary_container(&self) -> Color {
        self.palette.primary_container
    }
    pub fn on_primary_container(&self) -> Color {
        self.palette.on_primary_container
    }
    pub fn on_primary(&self) -> Color {
        self.palette.on_primary
    }
    pub fn shadow_c(&self) -> Color {
        if self.config.appearance.dark() {
            Color::rgba(0, 0, 0, 70)
        } else {
            Color::rgba(20, 20, 30, 42)
        }
    }
    pub fn ts(&self, size: f32, weight: u32, color: Color) -> TextStyle {
        TextStyle::new(size, color).weight(weight)
    }
    pub fn r(&self, base: f32) -> f32 {
        base * self.config.appearance.rounding_scale
    }
}

pub struct Canvas<'a> {
    pub g: &'a mut RenderSurface,
    pub ui: &'a UiState,
    pub now: u64,
    pub hits: Vec<Hit>,
    pub thumb_slots: Vec<ThumbSlot>,
    pub dock_items_hint: usize,
    /// Set by scrollable panels (Nexus) so the app can clamp the wheel scroll.
    pub scroll_content_h: f32,
    pub scroll_view_h: f32,
}

impl<'a> Canvas<'a> {
    pub fn new(g: &'a mut RenderSurface, ui: &'a UiState, now: u64) -> Self {
        Self { g, ui, now, hits: Vec::new(), thumb_slots: Vec::new(), dock_items_hint: 0, scroll_content_h: 0.0, scroll_view_h: 0.0 }
    }

    pub fn hit(&mut self, hover: &str, rect: Rect, action: Action) {
        self.hits.push(Hit { rect, hover: Some(hover.to_string()), kind: HitKind::Click(action) });
    }

    pub fn hit_no_hover(&mut self, rect: Rect, action: Action) {
        self.hits.push(Hit { rect, hover: None, kind: HitKind::Click(action) });
    }

    pub fn slider_hit(&mut self, rect: Rect, id: SliderId, min: f32, max: f32, value: f32) {
        self.hits.push(Hit { rect, hover: None, kind: HitKind::Slider { id, min, max, value } });
    }

    pub fn text_hit(&mut self, rect: Rect, field: TextField, id: &str) {
        self.hits.push(Hit { rect, hover: Some(id.to_string()), kind: HitKind::Text(field) });
    }

    pub fn hover(&self, id: &str) -> f32 {
        self.ui.hover_t(id, self.now)
    }

    pub fn shadow_round(&mut self, skin: &Skin, r: Rect, radius: f32) {
        let s = skin.shadow_c();
        self.g.fill_round(Rect::new(r.x - 2.0, r.y, r.w + 4.0, r.h + 6.0), radius + 2.0, s.with_alpha(0.26));
        self.g.fill_round(Rect::new(r.x - 1.0, r.y + 2.0, r.w + 2.0, r.h + 4.0), radius + 1.0, s.with_alpha(0.42));
    }

    pub fn card(&mut self, skin: &Skin, r: Rect, radius: f32, fill: Color) {
        self.shadow_round(skin, r, radius);
        self.g.fill_round(r, radius, fill);
        self.g.stroke_round(Rect::new(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0), (radius - 0.5).max(0.0), skin.outline_c(), 1.0);
    }

    pub fn card_flat(&mut self, skin: &Skin, r: Rect, radius: f32, fill: Color) {
        self.g.fill_round(r, radius, fill);
        self.g.stroke_round(Rect::new(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0), (radius - 0.5).max(0.0), skin.outline_c(), 1.0);
    }

    pub fn text(&mut self, text: &str, r: Rect, style: &TextStyle) {
        self.g.text(text, r, style);
    }

    pub fn icon(&mut self, name: &str, r: Rect, size: f32, color: Color) {
        self.g.icon(name, r, size, color);
    }

    /// Round icon button. Returns the hover value (0..1).
    pub fn icon_button(&mut self, skin: &Skin, id: &str, rect: Rect, icon: &str, icon_size: f32, active: bool, action: Action) -> f32 {
        let h = self.hover(id);
        let bg_base = if active { skin.palette.primary_container } else { skin.palette.on_surface };
        let bg = bg_base.with_alpha(if active { 0.95 } else { 0.10 * h });
        if h > 0.01 || active {
            self.g.fill_round(rect, rect.w.min(rect.h) * 0.5, bg);
        }
        let fg = if active { skin.palette.on_primary_container } else { skin.on().mix(skin.primary(), h) };
        self.g.icon(icon, rect, icon_size, fg);
        self.hit(id, rect, action);
        h
    }

    /// Material switch. `rect` is the 48x28 track area; records a hit with `action`.
    pub fn switch(&mut self, skin: &Skin, id: &str, rect: Rect, on: bool, action: Action) {
        let track = Rect::new(rect.x, rect.cy() - 14.0, 48.0, 28.0);
        let fill = if on { skin.primary() } else { skin.palette.surface_variant.with_alpha(0.9) };
        self.g.fill_round(track, 14.0, fill);
        if !on {
            self.g.stroke_round(track, 14.0, skin.palette.outline.with_alpha(0.7), 1.5);
        }
        let knob_c = if on { skin.on_primary() } else { skin.palette.outline };
        let kx = if on { track.x + 48.0 - 11.0 } else { track.x + 11.0 };
        self.g.fill_circle(kx, track.cy(), if on { 9.0 } else { 8.0 }, knob_c);
        if !on {
            self.g.fill_circle(kx, track.cy(), 5.0, skin.palette.surface_container_low);
        }
        self.hit(id, rect, action);
    }

    /// Pill button with optional icon and label.
    pub fn pill_button(&mut self, skin: &Skin, id: &str, rect: Rect, label: &str, icon: Option<&str>, primary: bool, action: Action) -> f32 {
        let h = self.hover(id);
        let base = if primary { skin.primary() } else { skin.palette.surface_container_highest };
        let fill = if primary { base.mix(Color::WHITE, 0.08 * h) } else { base.mix(skin.primary(), 0.10 * h) };
        self.g.fill_round(rect, rect.h * 0.5, fill);
        if !primary {
            self.g.stroke_round(rect, rect.h * 0.5, skin.outline_c(), 1.0);
        }
        let fg = if primary { skin.on_primary() } else { skin.on() };
        let size = skin.tokens.f_normal.clamp(12.0, 14.0);
        let mut tx = rect.x + 14.0;
        if let Some(ic) = icon {
            let ir = Rect::new(rect.x + 12.0, rect.cy() - 10.0, 20.0, 20.0);
            self.g.icon(ic, ir, 18.0, fg);
            tx += 24.0;
        }
        let label_rect = Rect::new(tx, rect.y, rect.right() - tx - 8.0, rect.h);
        self.g.text(label, label_rect, &skin.ts(size, 600, fg).align(HAlign::Center));
        self.hit(id, rect, action);
        h
    }

    /// Draws and registers a slider. `vertical = true` fills from the bottom.
    pub fn slider(&mut self, skin: &Skin, id: &str, rect: Rect, sid: SliderId, value: f32, min: f32, max: f32, vertical: bool) {
        let t = ((value - min) / (max - min).max(1e-6)).clamp(0.0, 1.0);
        self.slider_hit(rect, sid, min, max, value);
        if vertical {
            let track = Rect::new(rect.cx() - 7.0, rect.y + 8.0, 14.0, rect.h - 16.0);
            self.g.fill_round(track, 7.0, skin.palette.surface_container_highest.with_alpha(0.95));
            let fh = (track.h * t).max(0.0);
            self.g.fill_round(Rect::new(track.x, track.bottom() - fh, track.w, fh), 7.0, skin.primary());
            let cy = track.bottom() - fh;
            self.g.fill_circle(rect.cx(), cy.clamp(track.y + 8.0, track.bottom() - 8.0), 11.0, skin.on());
            self.g.stroke_circle(rect.cx(), cy.clamp(track.y + 8.0, track.bottom() - 8.0), 11.0, skin.primary(), 2.5);
        } else {
            let track = Rect::new(rect.x + 8.0, rect.cy() - 3.0, rect.w - 16.0, 6.0);
            self.g.fill_round(track, 3.0, skin.palette.surface_container_highest.with_alpha(0.95));
            let fw = (track.w * t).max(0.0);
            self.g.fill_round(Rect::new(track.x, track.y, fw, track.h), 3.0, skin.primary());
            let cx = track.x + fw;
            self.g.fill_circle(cx.clamp(track.x, track.right()), rect.cy(), 8.5, skin.primary());
            self.g.fill_circle(cx.clamp(track.x, track.right()), rect.cy(), 4.0, skin.on_primary());
        }
        let _ = id;
    }

    /// Text field. The app appends typed characters to the matching buffer.
    pub fn text_field(&mut self, skin: &Skin, id: &str, rect: Rect, text: &str, placeholder: &str, focused: bool, field: TextField, leading_icon: Option<&str>, trailing: Option<(&str, Action)>) -> bool {
        let h = self.hover(id);
        // Caelestia search field: a filled `surfaceContainer` pill with no border.
        let base = skin.palette.surface_container;
        let fill = base
            .mix(skin.palette.surface_container_high, 0.55 * h + 0.45 * if focused { 1.0 } else { 0.0 })
            .with_alpha((skin.alpha() * 0.96).clamp(0.55, 1.0));
        self.g.fill_round(rect, rect.h.min(48.0) * 0.5, fill);
        let mut text_x = rect.x + 16.0;
        if let Some(ic) = leading_icon {
            let ir = Rect::new(rect.x + 13.0, rect.cy() - 11.0, 22.0, 22.0);
            self.g.icon(ic, ir, 20.0, skin.variant().mix(skin.on(), 0.5 * h + 0.3 * if focused { 1.0 } else { 0.0 }));
            text_x += 28.0;
        }
        let right_pad = if trailing.is_some() { 44.0 } else { 12.0 };
        let tr = Rect::new(text_x, rect.y, (rect.right() - right_pad - text_x).max(0.0), rect.h);
        let size = if rect.h >= 46.0 { skin.tokens.f_larger.min(skin.tokens.f_normal + 1.0) } else { skin.tokens.f_normal };
        if text.is_empty() {
            self.g.text(placeholder, tr, &skin.ts(size, 400, skin.variant().with_alpha(0.72)));
        } else {
            self.g.text(text, tr, &skin.ts(size, 400, skin.on()));
        }
        if focused && (self.now / 550) % 2 == 0 {
            // Blinking caret at the end of the value.
            let w = self.g.measure_text(text, size, 400, FontFace::Body).0;
            let cx = (text_x + w + 2.0).min(tr.right() - 2.0);
            self.g.fill_round(Rect::new(cx, rect.cy() - size * 0.62, 2.0, size * 1.24), 1.0, skin.primary());
        }
        if let Some((icon, action)) = trailing {
            let br = Rect::new(rect.right() - 38.0, rect.cy() - 15.0, 30.0, 30.0);
            let bh = self.hover(&format!("{id}.trail"));
            if bh > 0.01 {
                self.g.fill_circle(br.cx(), br.cy(), 14.0, skin.palette.on_surface.with_alpha(0.10 * bh));
            }
            self.g.icon(icon, br, 18.0, skin.on().mix(skin.primary(), bh));
            let btn_id = format!("{id}.trail");
            self.hit(&btn_id, br, action);
        }
        self.text_hit(rect, field, id);
        focused
    }

    /// Small label chip.
    pub fn chip(&mut self, skin: &Skin, rect: Rect, text: &str, color: Color) {
        self.g.fill_round(rect, rect.h * 0.5, color.with_alpha(0.16));
        self.g.text(text, rect, &skin.ts(10.5, 600, color).align(HAlign::Center));
    }

    /// App icon tile (image if available, otherwise a coloured initial tile).
    pub fn app_tile(&mut self, skin: &Skin, r: Rect, name: &str, icon: Option<&ImageData>, key: &str, radius: f32) {
        let base = shell_core::models::category_color(name, skin.primary());
        self.g.fill_round(r, radius, base.with_alpha(if skin.config.appearance.dark() { 0.28 } else { 0.22 }));
        if let Some(img) = icon {
            self.g.image_cover(key, img, r.inset(if r.w > 30.0 { 5.0 } else { 3.0 }), radius * 0.7, false, 1.0);
        } else {
            let ch = name.chars().next().unwrap_or('?').to_uppercase().to_string();
            let style = skin.ts((r.h * 0.42).clamp(11.0, 22.0), 700, skin.on()).align(HAlign::Center);
            self.g.text(&ch, r, &style);
        }
    }
}

// ---------------------------------------------------------------------------
// Shared formatting helpers
// ---------------------------------------------------------------------------

pub fn pad2(v: u32) -> String {
    format!("{v:02}")
}

/// Smooth 2D layout helper: evenly spaced column x positions.
pub fn columns(x: f32, w: f32, gap: f32, n: usize) -> Vec<f32> {
    if n == 0 {
        return Vec::new();
    }
    let cw = (w - gap * (n as f32 - 1.0)) / n as f32;
    (0..n).map(|i| x + i as f32 * (cw + gap)).collect()
}

pub fn col_width(w: f32, gap: f32, n: usize) -> f32 {
    if n == 0 {
        0.0
    } else {
        (w - gap * (n as f32 - 1.0)) / n as f32
    }
}

pub fn ease(now: u64, start: u64, dur: u64) -> f32 {
    if dur == 0 {
        return 1.0;
    }
    Easing::EmphasizedDecel.sample(((now.saturating_sub(start)) as f32 / dur as f32).clamp(0.0, 1.0))
}

pub fn panel_open_mix(ui: &UiState, p: Panel, now: u64) -> f32 {
    ui.open_value(p, now)
}

pub fn breathe(a: f32, b: f32, t: f32) -> f32 {
    lerp(a, b, t)
}

pub use shell_core::format as fmt;
pub use shell_core::format::format_time_ago as ago;
