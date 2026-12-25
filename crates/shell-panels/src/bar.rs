//! The Caelestia bar (any screen edge) and the magnifying application dock.

use crate::*;
use shell_core::models::{AppEntry, MonitorInfo, WindowInfo};

fn running_icon<'a>(data: &'a AppData, w: &WindowInfo) -> Option<&'a ImageData> {
    w.app_id.as_ref().and_then(|id| data.window_icons.get(id))
}

fn foreground_window(data: &AppData) -> Option<&WindowInfo> {
    data.windows.iter().find(|w| w.foreground).or_else(|| data.windows.first())
}

pub fn draw_bar(c: &mut Canvas, data: &AppData, ui: &UiState, monitor: &MonitorInfo) {
    let skin = Skin::new(data);
    let _ = monitor;
    let w = c.g.width;
    let h = c.g.height;
    c.card(&skin, Rect::new(0.0, 0.0, w, h), skin.r(29.0), skin.panel());
    let pos = data.config.bar.position;
    if matches!(pos, BarPosition::Left | BarPosition::Right) {
        draw_vertical(c, data, ui, &skin, pos);
    } else {
        draw_horizontal(c, data, ui, &skin);
    }
}

fn draw_vertical(c: &mut Canvas, data: &AppData, _ui: &UiState, skin: &Skin, _pos: BarPosition) {
    let w = c.g.width;
    let h = c.g.height;
    let cx = w * 0.5;
    // Caelestia's bar is a 58 px pill with a 40 px inner column.
    let iw = skin.tokens.bar_inner_width.clamp(32.0, 48.0);
    let bw = iw - 4.0;
    let bx = cx - bw * 0.5;
    let mut top = 10.0f32;
    let mut bottom = h - 10.0;
    // Neutral `surfaceContainer` pill rails, as used for workspaces and status icons.
    let rail_fill = skin.card();
    let rail_radius = |width: f32| skin.tokens.r_full.min(width * 0.5);

    // --- top group ---------------------------------------------------------
    if data.config.bar.show_logo {
        let r = Rect::new(bx, top, bw, 38.0);
        let id = "bar.logo";
        let hover = c.hover(id);
        // Bare logo mark in `primary`, no badge behind it.
        c.g.icon("dark_mode", Rect::new(cx - 15.0, top + 4.0, 30.0, 30.0), 26.0, skin.primary().mix(skin.on(), 0.35 * hover));
        c.hit(id, r, Action::TogglePanel(Panel::Launcher));
        top += 42.0;
    }
    if data.config.bar.show_workspaces && !data.workspaces.is_empty() {
        // Workspaces live in a pill rail: a rounded shape for the focused
        // workspace, a square for occupied ones and a small circle for empty ones.
        let cell_h = 32.0;
        let cell_gap = 4.0;
        let pad = 4.0;
        let n = data.workspaces.len();
        let rail_h = pad * 2.0 + n as f32 * cell_h + (n.saturating_sub(1)) as f32 * cell_gap;
        let rail = Rect::new(bx, top, bw, rail_h);
        c.g.fill_round(rail, rail_radius(bw), rail_fill);
        for (i, ws) in data.workspaces.iter().enumerate() {
            let cell = Rect::new(bx + 2.0, top + pad + i as f32 * (cell_h + cell_gap), bw - 4.0, cell_h);
            let id = format!("bar.ws.{}", ws.index);
            let hv = c.hover(&id);
            if ws.active {
                let sz = cell_h * 0.68 + 2.0 * hv;
                c.g.fill_round(Rect::new(cx - sz * 0.5, cell.cy() - sz * 0.5, sz, sz), sz * 0.32, skin.on());
            } else if ws.window_count > 0 {
                let sz = cell_h / 3.0 * (1.0 + 0.22 * hv);
                c.g.fill_round(Rect::new(cx - sz * 0.5, cell.cy() - sz * 0.5, sz, sz), sz * 0.22, skin.on());
            } else {
                let rad = cell_h / 8.0 * (1.0 + 0.22 * hv);
                c.g.fill_circle(cx, cell.cy(), rad, skin.palette.outline_variant.mix(skin.on(), 0.35 * hv));
            }
            c.hit(&id, cell, Action::WorkspaceSwitch(ws.index));
        }
        top += rail_h + 6.0;
    }
    if data.config.bar.show_active_window {
        if let Some(win) = foreground_window(data) {
            let r = Rect::new(bx, top, bw, 36.0);
            let id = "bar.active";
            let hv = c.hover(id);
            c.g.fill_round(r, 11.0, skin.palette.on_surface.with_alpha(0.08 * hv + 0.04));
            let icon_r = Rect::new(cx - 14.0, r.cy() - 14.0, 28.0, 28.0);
            if let Some(img) = running_icon(data, win) {
                c.g.image_cover("bar.active.icon", img, icon_r, 7.0, false, 1.0);
            } else {
                let stem = std::path::Path::new(&win.exe_path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| win.title.clone());
                c.app_tile(skin, icon_r, &stem, None, "bar.active.letter", 8.0);
            }
            c.hit(id, r, Action::OpenPanel(Panel::Overview));
            top += 38.0;
        }
    }
    if data.config.bar.show_media_button && data.media.available() {
        let r = Rect::new(bx, top, bw, 36.0);
        let id = "bar.media";
        let hv = c.hover(id);
        c.g.fill_round(r, 12.0, skin.palette.on_surface.with_alpha(0.10 * hv));
        let art = Rect::new(cx - 14.0, r.cy() - 14.0, 28.0, 28.0);
        if let Some(img) = &data.media.art {
            c.g.image_cover("bar.media.art", img, art, 8.0, false, 1.0);
        } else {
            c.g.icon("music_note", art, 20.0, skin.primary());
        }
        c.hit(id, r, Action::MediaCommand(MediaCmd::Toggle));
        top += 38.0;
    }

    // --- bottom group (placed upward) --------------------------------------
    // Order from the bottom matches Caelestia: power, status icons, clock, ….
    if data.config.bar.show_power {
        bottom -= 34.0;
        let r = Rect::new(bx, bottom, bw, 34.0);
        let id = "bar.power";
        let hv = c.hover(id);
        if hv > 0.01 {
            c.g.fill_round(r, 17.0, skin.palette.on_surface.with_alpha(0.08 * hv));
        }
        // The power glyph is always `error` coloured, as in Caelestia.
        c.g.icon("power_settings_new", Rect::new(cx - 11.0, r.cy() - 11.0, 22.0, 22.0), 20.0, skin.palette.error);
        c.hit(id, r, Action::TogglePanel(Panel::Session));
        bottom -= 6.0;
    }
    if data.config.bar.show_status_icons {
        let icon_net = if data.network.online { if data.network.wifi_ssid.is_empty() { "lan" } else { "wifi" } } else { "wifi_off" };
        let icon_vol = if data.audio.muted || data.audio.volume <= 0.001 { "volume_off" } else if data.audio.volume < 0.5 { "volume_down" } else { "volume_up" };
        let items: Vec<(&str, &str, Action)> = vec![
            (icon_net, "bar.net", Action::SetSidebarTab(SidebarTab::Controls)),
            (icon_vol, "bar.vol", Action::ToggleMute),
        ];
        let cell_h = 28.0;
        let cell_gap = 4.0;
        let pad = 8.0;
        let rail_h = pad * 2.0 + items.len() as f32 * cell_h + (items.len().saturating_sub(1)) as f32 * cell_gap;
        bottom -= rail_h;
        let rail = Rect::new(bx, bottom, bw, rail_h);
        c.g.fill_round(rail, rail_radius(bw), rail_fill);
        for (i, (icon, id, act)) in items.iter().enumerate() {
            let r = Rect::new(bx + 2.0, bottom + pad + i as f32 * (cell_h + cell_gap), bw - 4.0, cell_h);
            let hv = c.hover(id);
            if hv > 0.01 {
                c.g.fill_round(r, 12.0, skin.palette.on_surface.with_alpha(0.10 * hv));
            }
            // Status icons use `secondary`, like Caelestia's StatusIcons.
            c.g.icon(icon, Rect::new(cx - 12.0, r.cy() - 12.0, 24.0, 24.0), 20.0, skin.palette.secondary.mix(skin.on(), hv));
            c.hit(id, r, act.clone());
        }
        bottom -= 6.0;
    }
    if data.config.bar.show_clock {
        let clock = &data.clock;
        let secs = data.config.appearance.show_seconds;
        let h24 = data.config.appearance.clock_24h;
        let ch = if secs { 94.0 } else { 80.0 };
        bottom -= ch;
        let r = Rect::new(bx, bottom, bw, ch);
        let id = "bar.clock";
        let hv = c.hover(id);
        if hv > 0.01 {
            c.g.fill_round(r, 14.0, skin.palette.on_surface.with_alpha(0.08 * hv));
        }
        // Caelestia bar clock: stacked date and time in `tertiary`.
        let tc = skin.palette.tertiary;
        let mut y = bottom + 5.0;
        c.g.text(clock.weekday_short(), Rect::new(bx, y, bw, 12.0), &skin.ts(9.0, 600, tc.with_alpha(0.8)).align(HAlign::Center));
        y += 12.0;
        c.g.text(&clock.day.to_string(), Rect::new(bx, y, bw, 18.0), &skin.ts(13.5, 700, tc).align(HAlign::Center));
        y += 17.0;
        c.g.fill_rect(Rect::new(bx + 5.0, y + 3.0, bw - 10.0, 1.0), skin.palette.outline_variant);
        y += 7.0;
        let hour_txt = if h24 { clock.time_hour(true) } else { clock.time_hour(false) };
        c.g.text(&hour_txt, Rect::new(bx, y, bw, 21.0), &skin.ts(15.5, 700, tc).align(HAlign::Center));
        y += 19.0;
        c.g.text(&clock.time_minute(), Rect::new(bx, y, bw, 18.0), &skin.ts(13.0, 500, tc.with_alpha(0.85)).align(HAlign::Center));
        y += 16.0;
        if secs {
            c.g.text(&pad2(clock.second), Rect::new(bx, y, bw, 15.0), &skin.ts(10.5, 500, tc.with_alpha(0.7)).align(HAlign::Center));
        }
        c.hit(id, r, Action::OpenPanel(Panel::Dashboard));
        bottom -= 3.0;
    }
    if let Some(wx) = &data.weather {
        if data.config.weather.enabled && bottom - top > 120.0 {
            bottom -= 34.0;
            let r = Rect::new(bx, bottom, bw, 34.0);
            let id = "bar.weather";
            let hv = c.hover(id);
            if hv > 0.01 {
                c.g.fill_round(r, 11.0, skin.palette.on_surface.with_alpha(0.08 * hv));
            }
            c.g.icon(fmt::weather_icon(wx.code), Rect::new(cx - 11.0, bottom + 0.0, 22.0, 20.0), 18.0, skin.primary());
            c.g.text(&data.temp_short(wx.temperature_c), Rect::new(bx, bottom + 17.0, bw, 15.0), &skin.ts(10.5, 600, skin.variant()).align(HAlign::Center));
            c.hit(id, r, Action::OpenPanel(Panel::Dashboard));
            bottom -= 2.0;
        }
    }
    if data.config.bar.show_battery && data.metrics.battery.present && bottom - top > 60.0 {
        bottom -= 30.0;
        let bat = &data.metrics.battery;
        let id = "bar.battery";
        let r = Rect::new(bx, bottom, bw, 30.0);
        let hv = c.hover(id);
        if hv > 0.01 {
            c.g.fill_round(r, 11.0, skin.palette.on_surface.with_alpha(0.08 * hv));
        }
        let icon = if bat.charging { "battery_charging_full" } else if bat.percent > 80 { "battery_full" } else if bat.percent > 50 { "battery_5_bar" } else if bat.percent > 20 { "battery_3_bar" } else { "battery_alert" };
        let col = if bat.percent <= 20 && !bat.charging { skin.palette.error } else { skin.variant() };
        c.g.icon(icon, Rect::new(cx - 15.0, bottom + 2.0, 30.0, 20.0), 19.0, skin.palette.secondary);
        c.g.text(&format!("{}%", bat.percent), Rect::new(bx, bottom + 18.0, bw, 12.0), &skin.ts(9.0, 600, col).align(HAlign::Center));
        bottom -= 2.0;
    }
    if data.config.bar.show_tools && bottom - top > 200.0 {
        let perf_tab = data.config.dashboard.tabs.iter().position(|t| t == "performance").unwrap_or(2);
        // Resource bars are drawn as a compact tile first (lowest in the group).
        bottom -= 34.0;
        {
            let r = Rect::new(bx, bottom, bw, 34.0);
            let id = "bar.res";
            let hv = c.hover(id);
            if hv > 0.01 {
                c.g.fill_round(r, 11.0, skin.palette.on_surface.with_alpha(0.08 * hv));
            }
            let m = &data.metrics;
            let bars = [
                (m.cpu_percent / 100.0, skin.palette.primary),
                (m.memory_percent() / 100.0, skin.palette.secondary),
                (m.gpu_percent.unwrap_or(m.storage_percent()) / 100.0, skin.palette.tertiary),
            ];
            let start = cx - 9.0;
            for (i, (v, col)) in bars.iter().enumerate() {
                let bxr = Rect::new(start + i as f32 * 7.0, bottom + 11.0, 4.0, 12.0);
                c.g.fill_round(bxr, 2.0, col.with_alpha(0.22));
                let fh = (bxr.h * v.clamp(0.0, 1.0)).max(0.0);
                if fh > 0.5 {
                    c.g.fill_round(Rect::new(bxr.x, bxr.bottom() - fh, bxr.w, fh), 2.0, *col);
                }
            }
            c.hit(id, r, Action::DashboardTab(perf_tab));
            bottom -= 2.0;
        }
        let items: Vec<(&str, &str, Action)> = vec![
            ("mood", "bar.emoji", Action::OpenPanel(Panel::Emoji)),
            ("content_paste", "bar.clip", Action::SetSidebarTab(SidebarTab::Clipboard)),
            ("window", "bar.overview", Action::TogglePanel(Panel::Overview)),
            ("space_dashboard", "bar.dashboard", Action::OpenPanel(Panel::Dashboard)),
        ];
        for (icon, id, act) in items {
            if bottom - 34.0 < top + 8.0 {
                break;
            }
            bottom -= 34.0;
            let r = Rect::new(bx, bottom, bw, 34.0);
            let hv = c.hover(id);
            if hv > 0.01 {
                c.g.fill_round(r, 11.0, skin.palette.on_surface.with_alpha(0.10 * hv));
            }
            c.g.icon(icon, Rect::new(cx - 12.0, r.cy() - 12.0, 24.0, 24.0), 21.0, skin.variant().mix(skin.on(), hv));
            c.hit(id, r, act);
            bottom -= 1.0;
        }
    }
    c.dock_items_hint = (bottom - top) as usize;
}

fn draw_horizontal(c: &mut Canvas, data: &AppData, ui: &UiState, skin: &Skin) {
    let w = c.g.width;
    let h = c.g.height;
    let cy = h * 0.5;
    let mut left = 10.0f32;
    let mut right = w - 10.0;

    if data.config.bar.show_logo {
        let r = Rect::new(left, cy - 20.0, 40.0, 40.0);
        let hover = c.hover("bar.logo");
        c.g.icon("dark_mode", Rect::new(left + 6.0, cy - 15.0, 30.0, 30.0), 26.0, skin.primary().mix(skin.on(), 0.35 * hover));
        c.hit("bar.logo", r, Action::TogglePanel(Panel::Launcher));
        left += 46.0;
    }
    if data.config.bar.show_workspaces {
        for ws in &data.workspaces {
            let r = Rect::new(left, cy - 16.0, 26.0, 32.0);
            let id = format!("bar.ws.{}", ws.index);
            let hv = c.hover(&id);
            if ws.active {
                c.g.fill_round(Rect::new(r.cx() - 10.0, cy - 4.0, 20.0, 8.0), 4.0, skin.primary());
            } else {
                c.g.fill_circle(r.cx(), cy, 3.5 + hv + if ws.window_count > 0 { 0.8 } else { 0.0 }, skin.variant().with_alpha(0.55 + 0.35 * hv));
            }
            c.hit(&id, r, Action::WorkspaceSwitch(ws.index));
            left += 26.0;
        }
        left += 6.0;
    }
    if data.config.bar.show_active_window {
        if let Some(win) = foreground_window(data) {
            let r = Rect::new(left, cy - 17.0, 34.0, 34.0);
            let hv = c.hover("bar.active");
            if hv > 0.01 {
                c.g.fill_round(r, 10.0, skin.palette.on_surface.with_alpha(0.08 * hv));
            }
            let ir = Rect::new(r.x + 3.0, r.y + 3.0, 28.0, 28.0);
            if let Some(img) = running_icon(data, win) {
                c.g.image_cover("bar.active.icon", img, ir, 7.0, false, 1.0);
            } else {
                let stem = std::path::Path::new(&win.exe_path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| win.title.clone());
                c.app_tile(skin, ir, &stem, None, "bar.active.letter", 8.0);
            }
            c.hit("bar.active", r, Action::OpenPanel(Panel::Overview));
            left += 38.0;
        }
    }

    // Right group.
    let mut ritems: Vec<(&str, &str, Action)> = Vec::new();
    if data.config.bar.show_tools {
        ritems.push(("space_dashboard", "bar.dashboard", Action::OpenPanel(Panel::Dashboard)));
        ritems.push(("window", "bar.overview", Action::TogglePanel(Panel::Overview)));
        ritems.push(("content_paste", "bar.clip", Action::SetSidebarTab(SidebarTab::Clipboard)));
        ritems.push(("mood", "bar.emoji", Action::OpenPanel(Panel::Emoji)));
    }
    if data.config.bar.show_status_icons {
        let icon_net = if data.network.online { if data.network.wifi_ssid.is_empty() { "lan" } else { "wifi" } } else { "wifi_off" };
        let icon_vol = if data.audio.muted || data.audio.volume <= 0.001 { "volume_off" } else if data.audio.volume < 0.5 { "volume_down" } else { "volume_up" };
        ritems.push((icon_net, "bar.net", Action::SetSidebarTab(SidebarTab::Controls)));
        ritems.push((icon_vol, "bar.vol", Action::ToggleMute));
    }
    if data.config.bar.show_media_button && data.media.available() {
        ritems.push(("music_note", "bar.media", Action::MediaCommand(MediaCmd::Toggle)));
    }
    // Reserve power, clock, weather on the rightmost side.
    if data.config.bar.show_power {
        right -= 38.0;
        let r = Rect::new(right, cy - 18.0, 36.0, 36.0);
        let hv = c.hover("bar.power");
        if hv > 0.01 {
            c.g.fill_round(r, 18.0, skin.palette.error.with_alpha(0.16 * hv));
        }
        c.g.icon("power_settings_new", r, 22.0, skin.variant().mix(skin.palette.error, hv));
        c.hit("bar.power", r, Action::TogglePanel(Panel::Session));
    }
    if data.config.bar.show_clock {
        right -= 92.0;
        let r = Rect::new(right, cy - 20.0, 90.0, 40.0);
        let hv = c.hover("bar.clock");
        if hv > 0.01 {
            c.g.fill_round(r, 12.0, skin.palette.on_surface.with_alpha(0.08 * hv));
        }
        let clock = &data.clock;
        let t = if data.config.appearance.show_seconds { clock.time_hms(data.config.appearance.clock_24h) } else { clock.time_hm(data.config.appearance.clock_24h) };
        c.g.text(&t, Rect::new(r.x, r.y + 3.0, r.w, 22.0), &skin.ts(15.0, 700, skin.on()).align(HAlign::Right));
        c.g.text(&clock.date_short(), Rect::new(r.x, r.y + 21.0, r.w, 16.0), &skin.ts(10.5, 500, skin.variant()).align(HAlign::Right));
        c.hit("bar.clock", r, Action::OpenPanel(Panel::Dashboard));
    }
    if let Some(wx) = &data.weather {
        if data.config.weather.enabled {
            right -= 64.0;
            let r = Rect::new(right, cy - 16.0, 62.0, 32.0);
            let hv = c.hover("bar.weather");
            if hv > 0.01 {
                c.g.fill_round(r, 12.0, skin.palette.on_surface.with_alpha(0.08 * hv));
            }
            c.g.icon(fmt::weather_icon(wx.code), Rect::new(r.x + 2.0, cy - 11.0, 22.0, 22.0), 20.0, skin.primary());
            c.g.text(&data.temp_short(wx.temperature_c), Rect::new(r.x + 26.0, cy - 10.0, 36.0, 20.0), &skin.ts(12.5, 600, skin.on()).align(HAlign::Left));
            c.hit("bar.weather", r, Action::OpenPanel(Panel::Dashboard));
        }
    }
    // Draw right-side icon buttons from the right edge inward while space allows.
    for (icon, id, act) in ritems.into_iter() {
        if right - 36.0 < left + 8.0 {
            break;
        }
        right -= 36.0;
        let r = Rect::new(right, cy - 18.0, 36.0, 36.0);
        let hv = c.hover(id);
        if hv > 0.01 {
            c.g.fill_round(r, 18.0, skin.palette.on_surface.with_alpha(0.10 * hv));
        }
        if id == "bar.media" {
            let art = Rect::new(r.cx() - 14.0, r.cy() - 14.0, 28.0, 28.0);
            if let Some(img) = &data.media.art {
                c.g.image_cover("bar.media.art", img, art, 8.0, false, 1.0);
            } else {
                c.g.icon(icon, r, 21.0, skin.variant().mix(skin.on(), hv));
            }
        } else {
            c.g.icon(icon, r, 21.0, skin.variant().mix(skin.on(), hv));
        }
        c.hit(id, r, act);
    }
    // Center: small resource bars when tools are shown and there is room.
    if data.config.bar.show_tools && right - left > 140.0 {
        let m = &data.metrics;
        let bars = [
            (m.cpu_percent / 100.0, skin.palette.primary),
            (m.memory_percent() / 100.0, skin.palette.secondary),
            (m.gpu_percent.unwrap_or(m.storage_percent()) / 100.0, skin.palette.tertiary),
        ];
        let total_w = 3.0 * 8.0 + 2.0 * 10.0;
        let start = (left + right) * 0.5 - total_w * 0.5;
        let perf_tab = data.config.dashboard.tabs.iter().position(|t| t == "performance").unwrap_or(2);
        let r = Rect::new(start - 8.0, cy - 16.0, total_w + 16.0, 32.0);
        let hv = c.hover("bar.res");
        if hv > 0.01 {
            c.g.fill_round(r, 12.0, skin.palette.on_surface.with_alpha(0.08 * hv));
        }
        for (i, (v, col)) in bars.iter().enumerate() {
            let bxr = Rect::new(start + i as f32 * 16.0, cy - 9.0, 5.0, 18.0);
            c.g.fill_round(bxr, 2.5, col.with_alpha(0.22));
            let fh = (bxr.h * v.clamp(0.0, 1.0)).max(0.0);
            if fh > 0.5 {
                c.g.fill_round(Rect::new(bxr.x, bxr.bottom() - fh, bxr.w, fh), 2.5, *col);
            }
        }
        c.hit("bar.res", r, Action::DashboardTab(perf_tab));
    }
    let _ = ui;
}

// ---------------------------------------------------------------------------
// Dock
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub enum DockTarget {
    App(usize),
    Window(isize),
    Launcher,
}

#[derive(Clone)]
pub struct DockItem {
    pub name: String,
    pub target: DockTarget,
    pub icon: Option<ImageData>,
    pub running: bool,
    pub action: Action,
}

fn find_app<'a>(data: &'a AppData, id: &str) -> Option<(usize, &'a AppEntry)> {
    data.apps.iter().enumerate().find(|(_, a)| a.id == id)
}

pub fn dock_items(data: &AppData) -> Vec<DockItem> {
    let mut out: Vec<DockItem> = Vec::new();
    let mut used_apps: Vec<usize> = Vec::new();
    let mut ids: Vec<String> = data.config.dock.pinned.clone();
    if ids.is_empty() {
        for id in &data.config.launcher.favorites {
            ids.push(id.clone());
        }
        for id in &data.config.launcher.recent {
            ids.push(id.clone());
        }
    }
    for id in ids {
        if let Some((idx, app)) = find_app(data, &id) {
            if used_apps.contains(&idx) {
                continue;
            }
            used_apps.push(idx);
            out.push(DockItem {
                name: app.name.clone(),
                target: DockTarget::App(idx),
                icon: app.icon.clone(),
                running: true,
                action: Action::LaunchApp(app.id.clone()),
            });
            if out.len() >= 12 {
                break;
            }
        }
    }
    // Running windows that are not already represented by a pinned app.
    for win in &data.windows {
        if out.len() >= 12 {
            break;
        }
        let stem = std::path::Path::new(&win.exe_path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let stem_low = stem.to_lowercase();
        let already = used_apps.iter().any(|&i| {
            let a = &data.apps[i];
            a.name.to_lowercase().contains(&stem_low) || stem_low.contains(&a.name.to_lowercase())
        });
        if already {
            continue;
        }
        if out.iter().any(|d| matches!(d.target, DockTarget::Window(h) if h == win.hwnd)) {
            continue;
        }
        let icon = win.app_id.as_ref().and_then(|id| data.window_icons.get(id)).cloned();
        let name = if stem.is_empty() { win.title.clone() } else { stem };
        out.push(DockItem { name, target: DockTarget::Window(win.hwnd), icon, running: true, action: Action::WindowActivate(win.hwnd) });
    }
    // Mark pinned apps as running only if a matching window exists.
    for item in &mut out {
        if let DockTarget::App(idx) = item.target {
            let app = &data.apps[idx];
            let name_low = app.name.to_lowercase();
            item.running = data.windows.iter().any(|w| {
                let stem = std::path::Path::new(&w.exe_path).file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
                !stem.is_empty() && (name_low.contains(&stem) || stem.contains(&name_low))
            });
        }
    }
    out
}

pub fn draw_dock(c: &mut Canvas, data: &AppData, ui: &UiState) {
    let skin = Skin::new(data);
    let w = c.g.width;
    let h = c.g.height;
    let items = dock_items(data);
    let n = items.len();
    c.dock_items_hint = n;
    let slot = 58.0f32;
    let pill_w = if n == 0 { 360.0 } else { n as f32 * slot + 26.0 };
    let pill_w = pill_w.min(w - 8.0);
    let pill = Rect::new((w - pill_w) * 0.5, h - 76.0, pill_w, 68.0);
    c.card(&skin, pill, 28.0, skin.panel());
    if n == 0 {
        c.g.icon("apps", Rect::new(pill.x + 22.0, pill.cy() - 12.0, 24.0, 24.0), 22.0, skin.variant());
        c.g.text("Pin apps with the star in the launcher", Rect::new(pill.x + 52.0, pill.y, pill.w - 70.0, pill.h), &skin.ts(12.5, 500, skin.variant()));
        c.hit("dock.empty", pill, Action::TogglePanel(Panel::Launcher));
        return;
    }
    // Magnification follows the hovered dock item and a smooth global amount.
    let hovered_idx = ui.hovered.as_deref().and_then(|s| s.strip_prefix("dock.")).and_then(|s| s.parse::<usize>().ok());
    let mag = if data.config.dock.magnify { ui.dock_mag.value(c.now).clamp(0.0, 1.0) } else { 0.0 };
    let start_x = (w - n as f32 * slot) * 0.5;
    let base = data.config.dock.icon_size.clamp(32.0, 64.0);
    let base = base.min(50.0);
    for (i, item) in items.iter().enumerate() {
        let cx = start_x + i as f32 * slot + slot * 0.5;
        let mut boost = 0.0f32;
        if let Some(hi) = hovered_idx {
            let d = i as f32 - hi as f32;
            boost = (-(d * d) / 1.6).exp();
        }
        let scale = 1.0 + 0.42 * boost * mag;
        let size = base * scale;
        let cy = pill.cy() - (size - base) * 0.55;
        let id = format!("dock.{i}");
        let hv = c.hover(&id);
        let bg = Rect::new(cx - slot * 0.5 + 5.0, pill.y + 6.0, slot - 10.0, pill.h - 12.0);
        if hv > 0.01 {
            c.g.fill_round(bg, 18.0, skin.palette.on_surface.with_alpha(0.09 * hv));
        }
        let tile = Rect::new(cx - size * 0.5, cy - size * 0.5, size, size);
        let key = format!("dock.icon.{i}");
        c.app_tile(&skin, tile, &item.name, item.icon.as_ref(), &key, 14.0 * scale.min(1.25));
        if item.running {
            c.g.fill_circle(cx, pill.bottom() - 8.0, 2.2, skin.primary());
        }
        c.hit(&id, Rect::new(cx - slot * 0.5, pill.y, slot, pill.h), item.action.clone());
    }
}
