//! Caelestia launcher: fuzzy application search, `>` action mode, calculator,
//! wallpaper (`@`) and colour-scheme (`#`) modes, favorites and recents.

use crate::*;
use shell_core::palette::PRESETS;

/// Panel width: a 600 px item list plus Caelestia's 16 px padding on each side.
pub const LAUNCHER_W: f32 = 632.0;
/// Gap between the bottom of the launcher sheet and the bottom of the screen.
pub const LAUNCHER_BOTTOM_GAP: f32 = 96.0;
const ITEM_H: f32 = 57.0;
const ITEM_GAP: f32 = 8.0;
const EDGE: f32 = 16.0;
const SEARCH_H: f32 = 48.0;
const HINT_H: f32 = 22.0;
const EMPTY_H: f32 = 84.0;

/// Height of the launcher sheet for the current query and result count.
/// The sheet is bottom-anchored, so it grows upward as results appear.
pub fn launcher_height(data: &AppData, ui: &UiState) -> f32 {
    let max = data.config.launcher.max_shown.clamp(3, 12);
    let shown = results(data, ui).len().min(max);
    let list_h = if shown == 0 { EMPTY_H } else { shown as f32 * ITEM_H + (shown.saturating_sub(1)) as f32 * ITEM_GAP };
    EDGE + list_h + 8.0 + HINT_H + 8.0 + SEARCH_H + EDGE
}

#[derive(Clone, Copy, Debug)]
pub struct ActionDef {
    pub id: &'static str,
    pub label: &'static str,
    pub desc: &'static str,
    pub icon: &'static str,
    pub dangerous: bool,
}

pub const LAUNCH_ACTIONS: &[ActionDef] = &[
    ActionDef { id: "nexus", label: "Open Nexus settings", desc: "Appearance, panels, system integration", icon: "settings", dangerous: false },
    ActionDef { id: "dashboard", label: "Open dashboard", desc: "Overview, media, performance, calendar, notes", icon: "space_dashboard", dangerous: false },
    ActionDef { id: "overview", label: "Open overview", desc: "Window switcher and workspaces", icon: "window", dangerous: false },
    ActionDef { id: "sidebar", label: "Open notifications", desc: "Notification center", icon: "notifications", dangerous: false },
    ActionDef { id: "clipboard", label: "Open clipboard history", desc: "Copy a previous text or image", icon: "content_paste", dangerous: false },
    ActionDef { id: "emoji", label: "Emoji picker", desc: "Search and copy an emoji", icon: "mood", dangerous: false },
    ActionDef { id: "screenshot", label: "Take a screenshot", desc: "Save the primary display to Pictures\\Caelestia Screenshots", icon: "photo_camera", dangerous: false },
    ActionDef { id: "wallpaper", label: "Wallpaper settings", desc: "Browse wallpapers and slideshow", icon: "wallpaper", dangerous: false },
    ActionDef { id: "widgets", label: "Edit desktop widgets", desc: "Move, resize, add or remove widgets", icon: "widgets", dangerous: false },
    ActionDef { id: "keepawake", label: "Toggle keep awake", desc: "Keep the PC awake until turned off", icon: "coffee", dangerous: false },
    ActionDef { id: "gamemode", label: "Toggle game mode", desc: "Hide the bar and dock, pause popups", icon: "sports_esports", dangerous: false },
    ActionDef { id: "powerplan", label: "Cycle power plan", desc: "Switch to the next Windows power plan", icon: "bolt", dangerous: false },
    ActionDef { id: "wifi", label: "Toggle Wi-Fi", desc: "Turn the Wi-Fi radio on or off", icon: "wifi", dangerous: false },
    ActionDef { id: "lock", label: "Lock screen", desc: "Show the Caelestia lock overlay", icon: "lock", dangerous: false },
    ActionDef { id: "sleep", label: "Sleep", desc: "Put the PC to sleep", icon: "bedtime", dangerous: true },
    ActionDef { id: "logout", label: "Log out", desc: "Sign out of Windows", icon: "logout", dangerous: true },
    ActionDef { id: "restart", label: "Restart", desc: "Restart the PC", icon: "restart_alt", dangerous: true },
    ActionDef { id: "shutdown", label: "Shut down", desc: "Turn off the PC", icon: "power_settings_new", dangerous: true },
];

/// Launcher actions that flip a setting are resolved against the current state,
/// so "Toggle ..." entries really turn the feature on or off.
pub fn action_for_id(id: &str, data: &AppData) -> Action {
    let cfg = &data.config;
    match id {
        "nexus" => Action::OpenPanel(Panel::Nexus),
        "dashboard" => Action::OpenPanel(Panel::Dashboard),
        "overview" => Action::OpenPanel(Panel::Overview),
        "sidebar" => Action::SetSidebarTab(SidebarTab::Notifications),
        "clipboard" => Action::SetSidebarTab(SidebarTab::Clipboard),
        "emoji" => Action::OpenPanel(Panel::Emoji),
        "screenshot" => Action::Screenshot,
        "wallpaper" => Action::NexusPage("wallpaper".into()),
        "widgets" => Action::SetFlag(Flag::WidgetsEditMode, !cfg.widgets.edit_mode),
        "keepawake" => Action::SetFlag(Flag::KeepAwake, !cfg.power.keep_awake),
        "gamemode" => Action::SetFlag(Flag::GameMode, !cfg.power.game_mode),
        "powerplan" => Action::CyclePowerPlan,
        "wifi" => Action::ToggleWifi(!data.network.wifi_enabled),
        "lock" => Action::SessionAction(SessionAction::Lock),
        "sleep" => Action::SessionAction(SessionAction::Sleep),
        "logout" => Action::SessionAction(SessionAction::LogOut),
        "restart" => Action::SessionAction(SessionAction::Restart),
        "shutdown" => Action::SessionAction(SessionAction::Shutdown),
        _ => Action::None,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum LauncherResult {
    App { app_idx: usize },
    Plugin { idx: usize },
    Action { idx: usize },
    Calc { expr: String, value: String },
    Scheme { id: String, label: String },
    Wallpaper { idx: usize },
}

impl LauncherResult {
    pub fn title(&self, data: &AppData) -> String {
        match self {
            LauncherResult::App { app_idx } => data.apps.get(*app_idx).map(|a| a.name.clone()).unwrap_or_default(),
            LauncherResult::Plugin { idx } => data.plugin_commands.get(*idx).map(|p| p.name.clone()).unwrap_or_default(),
            LauncherResult::Action { idx } => LAUNCH_ACTIONS.get(*idx).map(|a| a.label.to_string()).unwrap_or_default(),
            LauncherResult::Calc { value, .. } => value.clone(),
            LauncherResult::Scheme { label, .. } => label.clone(),
            LauncherResult::Wallpaper { idx } => data.wallpapers.get(*idx).map(|w| w.name.clone()).unwrap_or_default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Apps,
    Actions,
    Calc,
    Wallpapers,
    Schemes,
}

pub fn detect_mode<'a>(query: &'a str, prefix: &str) -> (Mode, &'a str) {
    let q = query.trim_start();
    let p = if prefix.is_empty() { ">" } else { prefix };
    if let Some(rest) = q.strip_prefix(p) {
        return (Mode::Actions, rest.trim_start());
    }
    if let Some(rest) = q.strip_prefix('@') {
        return (Mode::Wallpapers, rest.trim_start());
    }
    if let Some(rest) = q.strip_prefix('#') {
        return (Mode::Schemes, rest.trim_start());
    }
    if let Some(rest) = q.strip_prefix('=') {
        return (Mode::Calc, rest.trim_start());
    }
    let low = q.to_lowercase();
    if let Some(rest) = low.strip_prefix("wallpaper ") {
        let n = rest.len();
        return (Mode::Wallpapers, q[q.len() - n..].trim_start());
    }
    if let Some(rest) = low.strip_prefix("scheme ") {
        let n = rest.len();
        return (Mode::Schemes, q[q.len() - n..].trim_start());
    }
    if looks_like_math(q) {
        return (Mode::Calc, q);
    }
    (Mode::Apps, q)
}

fn looks_like_math(q: &str) -> bool {
    if q.len() < 3 {
        return false;
    }
    let has_digit = q.chars().any(|c| c.is_ascii_digit());
    let has_op = q.chars().any(|c| matches!(c, '+' | '-' | '*' | '/' | '%' | '^'));
    let valid = q.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '*' | '/' | '%' | '^' | '(' | ')' | '.' | ',' | ' '));
    has_digit && has_op && valid
}

/// Computes the current result list. Used both for drawing and for Enter.
pub fn results(data: &AppData, ui: &UiState) -> Vec<LauncherResult> {
    let cfg = &data.config;
    let max = cfg.launcher.max_shown.clamp(3, 12);
    let (mode, rest) = detect_mode(&ui.launcher_query, &cfg.launcher.action_prefix);
    let q_low = rest.to_lowercase();
    match mode {
        Mode::Actions => {
            let mut out = Vec::new();
            for (i, a) in LAUNCH_ACTIONS.iter().enumerate() {
                if a.dangerous && !cfg.launcher.enable_dangerous_actions {
                    continue;
                }
                if a.id == "wifi" && !data.network.wifi_known {
                    continue;
                }
                let hay = format!("{} {}", a.label, a.desc).to_lowercase();
                if q_low.is_empty() || hay.contains(&q_low) || shell_core::fuzzy::score(&q_low, &hay).is_some() {
                    out.push((if hay.starts_with(&q_low) { 0 } else { 1 }, i, LauncherResult::Action { idx: i }));
                }
            }
            out.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
            out.into_iter().take(max).map(|(_, _, r)| r).collect()
        }
        Mode::Calc => {
            if rest.trim().is_empty() {
                return Vec::new();
            }
            match shell_core::calc::eval(rest) {
                Ok(v) => vec![LauncherResult::Calc { expr: rest.to_string(), value: shell_core::calc::format_result(v) }],
                Err(_) => Vec::new(),
            }
        }
        Mode::Wallpapers => {
            let mut out: Vec<(i32, usize)> = Vec::new();
            for (i, w) in data.wallpapers.iter().enumerate() {
                if q_low.is_empty() {
                    out.push((0, i));
                } else if let Some(s) = shell_core::fuzzy::score(&q_low, &w.name.to_lowercase()) {
                    out.push((s, i));
                }
            }
            out.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
            out.into_iter().take(max).map(|(_, idx)| LauncherResult::Wallpaper { idx }).collect()
        }
        Mode::Schemes => {
            let mut out: Vec<(i32, usize)> = Vec::new();
            for (i, p) in PRESETS.iter().enumerate() {
                let hay = format!("{} {}", p.label, p.id).to_lowercase();
                if q_low.is_empty() {
                    out.push((0, i));
                } else if let Some(s) = shell_core::fuzzy::score(&q_low, &hay) {
                    out.push((s, i));
                }
            }
            out.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
            out.into_iter().take(max).map(|(_, i)| LauncherResult::Scheme { id: PRESETS[i].id.to_string(), label: PRESETS[i].label.to_string() }).collect()
        }
        Mode::Apps => {
            if q_low.is_empty() {
                // Favorites, then recent, then the rest of the installed apps.
                let mut ordered: Vec<usize> = Vec::new();
                let push = |idx: usize, ordered: &mut Vec<usize>| {
                    if !ordered.contains(&idx) {
                        ordered.push(idx);
                    }
                };
                for id in &cfg.launcher.favorites {
                    if let Some(i) = data.apps.iter().position(|a| &a.id == id) {
                        push(i, &mut ordered);
                    }
                }
                for id in &cfg.launcher.recent {
                    if let Some(i) = data.apps.iter().position(|a| &a.id == id) {
                        push(i, &mut ordered);
                    }
                }
                for (i, _) in data.apps.iter().enumerate() {
                    push(i, &mut ordered);
                }
                let mut out: Vec<LauncherResult> = ordered.into_iter().take(max).map(|app_idx| LauncherResult::App { app_idx }).collect();
                // Append plugin commands if there is room.
                for idx in 0..data.plugin_commands.len() {
                    if out.len() >= max {
                        break;
                    }
                    out.push(LauncherResult::Plugin { idx });
                }
                return out;
            }
            let mut scored: Vec<(i32, usize)> = Vec::new();
            for (i, app) in data.apps.iter().enumerate() {
                if cfg.launcher.hidden_apps.iter().any(|h| h == &app.id) {
                    continue;
                }
                let text = format!("{} {} {}", app.name, app.description, app.category);
                let base = if cfg.launcher.fuzzy { shell_core::fuzzy::score(&q_low, &text.to_lowercase()) } else if app.name.to_lowercase().contains(&q_low) { Some(50) } else { None };
                if let Some(s) = base {
                    let mut bonus = 0;
                    if app.name.to_lowercase().starts_with(&q_low) {
                        bonus += 40;
                    }
                    if cfg.launcher.favorites.iter().any(|f| f == &app.id) {
                        bonus += 25;
                    }
                    if cfg.launcher.recent.iter().any(|f| f == &app.id) {
                        bonus += 8;
                    }
                    scored.push((s + bonus, i));
                }
            }
            scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| data.apps[a.1].name.to_lowercase().cmp(&data.apps[b.1].name.to_lowercase())));
            let mut out: Vec<LauncherResult> = scored.into_iter().take(max).map(|(_, app_idx)| LauncherResult::App { app_idx }).collect();
            for (idx, cmd) in data.plugin_commands.iter().enumerate() {
                if out.len() >= max {
                    break;
                }
                let hay = format!("{} {} {}", cmd.name, cmd.description, cmd.plugin).to_lowercase();
                if shell_core::fuzzy::score(&q_low, &hay).is_some() {
                    out.push(LauncherResult::Plugin { idx });
                }
            }
            out
        }
    }
}

fn mode_label(mode: Mode) -> &'static str {
    match mode {
        Mode::Apps => "APPS",
        Mode::Actions => "ACTIONS",
        Mode::Calc => "CALCULATOR",
        Mode::Wallpapers => "WALLPAPERS",
        Mode::Schemes => "SCHEMES",
    }
}

pub fn draw_launcher(c: &mut Canvas, data: &AppData, ui: &UiState) {
    let skin = Skin::new(data);
    let w = c.g.width;
    let h = c.g.height;
    let open = ui.open_value(Panel::Launcher, c.now);
    let t = Easing::EmphasizedDecel.sample(open.clamp(0.0, 1.0));
    // Grow up from the bottom edge, like Caelestia's launcher sheet.
    let s = 0.97 + 0.03 * t;
    c.g.set_view(s, w * 0.5 * (1.0 - s), h * (1.0 - s) + (1.0 - t) * 18.0);

    let results = results(data, ui);
    let (mode, _) = detect_mode(&ui.launcher_query, &data.config.launcher.action_prefix);
    let max = data.config.launcher.max_shown.clamp(3, 12);
    let sel = if results.is_empty() { 0 } else { ui.launcher_sel.min(results.len() - 1) };

    // One translucent sheet behind list, hints and search (radius 28 = extraLarge).
    c.card(&skin, Rect::new(0.0, 0.0, w, h), skin.r(28.0), skin.panel());

    let search = Rect::new(EDGE, h - EDGE - SEARCH_H, w - EDGE * 2.0, SEARCH_H);
    let hint_y = search.y - 8.0 - HINT_H;
    let list_bottom = hint_y - 8.0;
    let list_w = w - EDGE * 2.0;

    // Mode chip + key hints.
    if mode != Mode::Apps {
        let label = mode_label(mode);
        let chip_w = (26.0 + label.len() as f32 * 7.8).max(64.0);
        c.chip(&skin, Rect::new(EDGE + 2.0, hint_y, chip_w, HINT_H), label, skin.primary());
    }
    let prefix = if data.config.launcher.action_prefix.is_empty() { ">" } else { data.config.launcher.action_prefix.as_str() };
    let hint = match mode {
        Mode::Apps => format!("{prefix} actions   = calc   @ wallpapers   # schemes"),
        Mode::Actions => "Enter runs the action".to_string(),
        Mode::Calc => "Enter copies the result".to_string(),
        Mode::Wallpapers => "Enter applies the wallpaper".to_string(),
        Mode::Schemes => "Enter applies the colour scheme".to_string(),
    };
    c.g.text(&hint, Rect::new(EDGE + list_w - 360.0, hint_y, 360.0, HINT_H), &skin.ts(10.5, 500, skin.variant().with_alpha(0.8)).align(HAlign::Right));

    // Result rows.
    let shown = results.len().min(max);
    let list_h = if shown == 0 { EMPTY_H } else { shown as f32 * ITEM_H + (shown.saturating_sub(1)) as f32 * ITEM_GAP };
    let list_top = list_bottom - list_h;
    if results.is_empty() {
        let card = Rect::new(EDGE, list_top, list_w, EMPTY_H);
        let ir = Rect::new(card.x + 14.0, card.y + 24.0, 36.0, 36.0);
        c.g.icon("search_off", ir, 28.0, skin.variant());
        c.g.text("No results", Rect::new(card.x + 64.0, card.y + 16.0, card.w - 80.0, 24.0), &skin.ts(15.0, 600, skin.on()));
        let sub = match mode {
            Mode::Actions => "Type an action name, for example \"sound\".",
            Mode::Calc => "Type a valid expression, for example =sqrt(2)*3.",
            Mode::Wallpapers => "Add images to your wallpaper folder or choose one in Nexus.",
            Mode::Schemes => "Type a preset name such as caelestia or nord.",
            Mode::Apps => "No application matches this search.",
        };
        c.g.text(sub, Rect::new(card.x + 64.0, card.y + 42.0, card.w - 80.0, 22.0), &skin.ts(12.0, 400, skin.variant()));
    }
    for i in 0..shown {
        let r = Rect::new(EDGE, list_top + i as f32 * (ITEM_H + ITEM_GAP), list_w, ITEM_H);
        draw_item(c, data, &skin, i, &results[i], r, i == sel);
    }

    // Search bar anchored at the bottom.
    let focused = ui.focus == Some(TextField::Launcher);
    let trailing = if ui.launcher_query.is_empty() { None } else { Some(("close", Action::LauncherClear)) };
    let placeholder = match mode {
        Mode::Actions => "Search actions…".to_string(),
        Mode::Calc => "Type an expression…".to_string(),
        Mode::Wallpapers => "Search wallpapers…".to_string(),
        Mode::Schemes => "Search colour schemes…".to_string(),
        Mode::Apps => format!("Type \"{prefix}\" for commands"),
    };
    c.text_field(&skin, "launcher.search", search, &ui.launcher_query, &placeholder, focused, TextField::Launcher, Some("search"), trailing);
    c.g.set_view(1.0, 0.0, 0.0);
}

/// App icon: the real icon when present, otherwise a tinted initial tile.
fn app_icon(c: &mut Canvas, skin: &Skin, r: Rect, name: &str, icon: Option<&ImageData>, key: &str) {
    if let Some(img) = icon {
        c.g.image_cover(key, img, r, 8.0, false, 1.0);
    } else {
        let base = shell_core::models::category_color(name, skin.primary());
        c.g.fill_round(r, 10.0, base.with_alpha(if skin.config.appearance.dark() { 0.30 } else { 0.24 }));
        let ch = name.chars().next().unwrap_or('?').to_uppercase().to_string();
        c.g.text(&ch, r, &skin.ts(17.0, 700, skin.on()).align(HAlign::Center));
    }
}

fn draw_item(c: &mut Canvas, data: &AppData, skin: &Skin, i: usize, res: &LauncherResult, r: Rect, selected: bool) {
    let id = format!("launcher.item.{i}");
    let hv = c.hover(&id);
    // Caelestia StateLayer: an 8% `onSurface` overlay with a 16 px radius.
    let layer = if selected { 0.08 + 0.04 * hv } else { 0.08 * hv };
    if layer > 0.005 {
        c.g.fill_round(r, skin.r(16.0), skin.palette.on_surface.with_alpha(layer));
    }
    c.hit(&id, r, Action::LauncherRun(res.clone()));
    let icon_r = Rect::new(r.x + 12.0, r.cy() - 18.0, 36.0, 36.0);
    let tx = icon_r.right() + 12.0;
    let text_w = r.right() - 24.0 - tx;
    let name_rect = Rect::new(tx, r.y + 9.0, text_w, 21.0);
    let sub_rect = Rect::new(tx, r.y + 29.0, text_w, 17.0);
    let sub_col = skin.palette.outline;
    match res {
        LauncherResult::App { app_idx } => {
            let Some(app) = data.apps.get(*app_idx) else { return };
            app_icon(c, skin, icon_r, &app.name, app.icon.as_ref(), &format!("launcher.icon.{app_idx}"));
            let reserve = 68.0;
            c.g.text(&app.name, Rect::new(tx, name_rect.y, (text_w - reserve).max(40.0), name_rect.h), &skin.ts(14.5, 600, skin.on()));
            let sub = if app.description.is_empty() { app.category.clone() } else { format!("{} · {}", app.category, app.description) };
            c.g.text(&sub, Rect::new(tx, sub_rect.y, (text_w - reserve).max(40.0), sub_rect.h), &skin.ts(11.5, 400, sub_col));
            // Favorite (also pins to the dock) and hide buttons show on hover or selection.
            let show = if selected { 1.0 } else { hv.clamp(0.0, 1.0) };
            if show > 0.02 {
                let fav = data.config.launcher.favorites.iter().any(|f| f == &app.id);
                let b1 = Rect::new(r.right() - 12.0 - 60.0, r.cy() - 14.0, 28.0, 28.0);
                let b1id = format!("launcher.fav.{i}");
                let h1 = c.hover(&b1id);
                c.g.fill_circle(b1.cx(), b1.cy(), 14.0, skin.palette.on_surface.with_alpha((0.06 + 0.10 * h1) * show));
                let fav_col = if fav { skin.primary() } else { skin.variant() };
                c.g.icon(if fav { "star" } else { "star_border" }, b1, 18.0, fav_col.with_alpha(show));
                c.hit(&b1id, b1, Action::ToggleFavorite(app.id.clone()));
                let b2 = Rect::new(r.right() - 12.0 - 28.0, r.cy() - 14.0, 28.0, 28.0);
                let b2id = format!("launcher.hide.{i}");
                let h2 = c.hover(&b2id);
                c.g.fill_circle(b2.cx(), b2.cy(), 14.0, skin.palette.on_surface.with_alpha((0.06 + 0.10 * h2) * show));
                c.g.icon("visibility_off", b2, 18.0, skin.variant().with_alpha(show));
                c.hit(&b2id, b2, Action::HideApp(app.id.clone()));
            }
        }
        LauncherResult::Plugin { idx } => {
            let Some(cmd) = data.plugin_commands.get(*idx) else { return };
            let icon = if cmd.icon.is_empty() { "extension" } else { cmd.icon.as_str() };
            c.g.icon(icon, icon_r, 28.0, skin.variant());
            c.g.text(&cmd.name, name_rect, &skin.ts(14.5, 600, skin.on()));
            c.g.text(&format!("Plugin · {} · {}", cmd.plugin, cmd.description), sub_rect, &skin.ts(11.5, 400, sub_col));
        }
        LauncherResult::Action { idx } => {
            let Some(a) = LAUNCH_ACTIONS.get(*idx) else { return };
            c.g.icon(a.icon, icon_r, 28.0, if a.dangerous { skin.palette.error } else { skin.variant() });
            let reserve = if a.dangerous { 72.0 } else { 0.0 };
            c.g.text(a.label, Rect::new(tx, name_rect.y, (text_w - reserve).max(60.0), name_rect.h), &skin.ts(14.5, 600, skin.on()));
            c.g.text(a.desc, Rect::new(tx, sub_rect.y, (text_w - reserve).max(60.0), sub_rect.h), &skin.ts(11.5, 400, sub_col));
            if a.dangerous {
                c.chip(skin, Rect::new(r.right() - 12.0 - 64.0, r.cy() - 10.0, 64.0, 20.0), "CAREFUL", skin.palette.error);
            }
        }
        LauncherResult::Calc { expr, value } => {
            c.g.icon("calculate", icon_r, 28.0, skin.primary());
            c.g.text(value, Rect::new(tx, r.y + 7.0, text_w, 25.0), &skin.ts(17.0, 700, skin.on()));
            c.g.text(&format!("{expr}   ·   Enter copies the result"), Rect::new(tx, r.y + 32.0, text_w, 17.0), &skin.ts(11.5, 400, sub_col));
        }
        LauncherResult::Scheme { id: sid, label } => {
            let preset = PRESETS.iter().find(|p| p.id == sid.as_str());
            let seed = preset.and_then(|p| Color::hex(p.seed)).unwrap_or(skin.primary());
            c.g.fill_circle(icon_r.x + 11.0, icon_r.cy(), 8.5, seed);
            c.g.fill_circle(icon_r.x + 25.0, icon_r.cy(), 8.5, seed.lighten(0.18).mix(skin.palette.tertiary, 0.35));
            c.g.text(label, name_rect, &skin.ts(14.5, 600, skin.on()));
            let mode_txt = if data.config.appearance.dynamic_colors { "Colour scheme · switches off dynamic colors" } else { "Colour scheme" };
            c.g.text(mode_txt, sub_rect, &skin.ts(11.5, 400, sub_col));
        }
        LauncherResult::Wallpaper { idx } => {
            let Some(wp) = data.wallpapers.get(*idx) else { return };
            let tr = Rect::new(r.x + 12.0, r.cy() - 19.0, 68.0, 38.0);
            c.g.fill_round(tr, skin.r(8.0), skin.primary().with_alpha(0.16));
            if let Some(thumb) = &wp.thumb {
                c.g.image_cover(&format!("launcher.wp.{idx}"), thumb, tr, skin.r(8.0), false, 1.0);
            } else {
                c.g.icon("wallpaper", tr, 22.0, skin.variant());
            }
            let wx = tr.right() + 12.0;
            let ww = r.right() - 24.0 - wx;
            c.g.text(&wp.name, Rect::new(wx, name_rect.y, ww, name_rect.h), &skin.ts(14.5, 600, skin.on()));
            c.g.text(&format!("Wallpaper · {}", if wp.builtin { "bundled" } else { "from your folder" }), Rect::new(wx, sub_rect.y, ww, sub_rect.h), &skin.ts(11.5, 400, sub_col));
        }
    }
}
