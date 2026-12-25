//! Dashboard: Overview, Media, Performance, Calendar and Notes tabs.

use crate::*;
use shell_core::format::{self as f, MONTHS, WEEKDAYS_MIN};

pub const DASH_W: f32 = 920.0;
pub const DASH_H: f32 = 640.0;

const TAB_META: [(&str, &str, &str); 5] = [
    ("dashboard", "Dashboard", "space_dashboard"),
    ("media", "Media", "play_circle"),
    ("performance", "Performance", "monitor_heart"),
    ("calendar", "Calendar", "calendar_month"),
    ("notes", "Notes", "edit_note"),
];

fn tab_meta(id: &str) -> (&'static str, &'static str) {
    TAB_META.iter().find(|t| t.0 == id).map(|t| (t.1, t.2)).unwrap_or(("Dashboard", "space_dashboard"))
}

pub fn draw_dashboard(c: &mut Canvas, data: &AppData, ui: &UiState) {
    let skin = Skin::new(data);
    let w = c.g.width;
    let h = c.g.height;
    let open = ui.open_value(Panel::Dashboard, c.now);
    let t = Easing::EmphasizedDecel.sample(open.clamp(0.0, 1.0));
    let s = 0.94 + 0.06 * t;
    c.g.set_view(s, w * 0.5 * (1.0 - s), h * 0.5 * (1.0 - s) + (1.0 - t) * 16.0);

    let tabs = &data.config.dashboard.tabs;
    let active_idx = ui.dashboard_tab.min(tabs.len().saturating_sub(1));

    // One sheet behind the tabs and cards, like Caelestia's dashboard panel.
    c.card(&skin, Rect::new(0.0, 0.0, w, h), skin.r(28.0), skin.panel());

    // Transparent tab bar: icon over label, active tab in `primary`, a 3 px
    // indicator under the active tab and a 1 px separator under the whole bar.
    let bar = Rect::new(16.0, 12.0, w - 32.0, 40.0);
    let n = tabs.len().max(1);
    let tw = bar.w / n as f32;
    let mut indicator: Option<Rect> = None;
    for (i, id) in tabs.iter().enumerate() {
        let (label, icon) = tab_meta(id);
        let active = i == active_idx;
        let cell = Rect::new(bar.x + i as f32 * tw, bar.y, tw, bar.h);
        let hid = format!("dash.tab.{i}");
        let hv = c.hover(&hid);
        let fg = if active { skin.palette.primary } else { skin.variant().mix(skin.on(), 0.7 * hv) };
        let lw_label = c.g.measure_text(label, 10.5, 600, shell_renderer::FontFace::Body).0;
        // Hover state layer: 8% primary (active) or onSurface (inactive), radius 12.
        let layer_w = (lw_label + 28.0).clamp(56.0, 104.0).min(tw - 8.0);
        if hv > 0.01 {
            let col = if active { skin.palette.primary } else { skin.palette.on_surface };
            c.g.fill_round(Rect::new(cell.cx() - layer_w * 0.5, bar.cy() - 25.0, layer_w, 50.0), skin.r(12.0), col.with_alpha(0.08 * hv));
        }
        c.g.icon(icon, Rect::new(cell.cx() - 11.0, bar.y, 22.0, 22.0), 22.0, fg);
        c.g.text(label, Rect::new(cell.x, bar.y + 23.0, cell.w, 15.0), &skin.ts(10.5, 600, fg).align(HAlign::Center));
        c.hit(&hid, Rect::new(cell.x, bar.y - 5.0, cell.w, bar.h + 10.0), Action::DashboardTab(i));
        if active {
            let ind_w = (lw_label + 14.0).clamp(36.0, 72.0).min(tw - 12.0);
            indicator = Some(Rect::new(cell.cx() - ind_w * 0.5, bar.bottom() + 5.0, ind_w, 3.0));
        }
    }
    if let Some(ind) = indicator {
        c.g.fill_round(ind, 1.5, skin.palette.primary);
    }
    c.g.fill_rect(Rect::new(16.0, bar.bottom() + 8.0, w - 32.0, 1.0), skin.palette.outline_variant.with_alpha(0.6));

    let content = Rect::new(16.0, bar.bottom() + 16.0, w - 32.0, h - (bar.bottom() + 16.0) - 16.0);
    match tabs.get(active_idx).map(|s| s.as_str()).unwrap_or("dashboard") {
        "media" => draw_media(c, data, ui, &skin, content),
        "performance" => draw_performance(c, data, ui, &skin, content),
        "calendar" => draw_calendar(c, data, ui, &skin, content),
        "notes" => draw_notes(c, data, ui, &skin, content),
        _ => draw_overview(c, data, ui, &skin, content),
    }
    c.g.set_view(1.0, 0.0, 0.0);
}

/// Circular progress ring card, also used by the lock overlay.
pub(crate) fn draw_ring(c: &mut Canvas, skin: &Skin, r: Rect, title: &str, value: &str, frac: f32, icon: &str, color: Color) {
    c.card_flat(skin, r, skin.r(20.0), skin.card());
    let cx = r.cx();
    let cy = r.y + r.h * 0.40;
    let radius = (r.h * 0.27).min(30.0);
    c.g.arc(cx, cy, radius, 0.0, 360.0, skin.palette.outline_variant.with_alpha(0.55), 5.5);
    let sweep = 360.0 * frac.clamp(0.0, 1.0);
    if sweep > 0.5 {
        c.g.arc(cx, cy, radius, 0.0, sweep, color, 5.5);
    }
    c.g.icon(icon, Rect::new(cx - 14.0, cy - 14.0, 28.0, 28.0), 23.0, color);
    c.g.text(value, Rect::new(r.x, r.bottom() - 38.0, r.w, 20.0), &skin.ts(14.0, 700, skin.on()).align(HAlign::Center));
    c.g.text(title, Rect::new(r.x, r.bottom() - 20.0, r.w, 15.0), &skin.ts(10.0, 500, skin.variant()).align(HAlign::Center));
}

fn draw_spark(c: &mut Canvas, skin: &Skin, r: Rect, hist: &[f32], color: Color, scale_max: f32) {
    c.g.fill_round(r, 10.0, skin.palette.surface_container_lowest.with_alpha(0.55));
    let n = 48usize;
    let bw = r.w / n as f32;
    let len = hist.len().min(n);
    for i in 0..len {
        let v = (hist[hist.len() - len + i] / scale_max).clamp(0.0, 1.0);
        let bh = (r.h - 8.0) * v.max(0.02);
        let x = r.x + (n - len + i) as f32 * bw;
        c.g.fill_round(Rect::new(x + 1.0, r.bottom() - 4.0 - bh, (bw - 2.0).max(1.0), bh), 1.5, color.with_alpha(0.85));
    }
}

fn draw_overview(c: &mut Canvas, data: &AppData, ui: &UiState, skin: &Skin, area: Rect) {
    let _ = ui;
    // Six-column grid that mirrors Caelestia's Dash: weather and user on top,
    // a narrow date-time card and the calendar underneath, resources with
    // notifications beside them, and a tall media pill on the right edge.
    let gap = 12.0;
    let col_w = ((area.w - gap * 5.0) / 6.0).floor();
    let col = |i: usize| area.x + i as f32 * (col_w + gap);
    let span = |n: usize| col_w * n as f32 + gap * (n as f32 - 1.0);
    let top_h = 112.0;
    let low_y = area.y + top_h + gap;
    let low_h = (area.bottom() - low_y).max(160.0);
    let m = &data.metrics;

    // --- Weather card (Caelestia SmallWeather, radius 42) -------------------
    let wr = Rect::new(col(0), area.y, span(2), top_h);
    c.card(skin, wr, skin.r(42.0), skin.card());
    if let Some(wx) = &data.weather {
        let ic = Rect::new(wr.x + 20.0, wr.cy() - 28.0, 56.0, 56.0);
        c.g.icon(f::weather_icon(wx.code), ic, 46.0, skin.palette.secondary);
        let tx = ic.right() + 12.0;
        let tw = wr.right() - 14.0 - tx;
        c.g.text(&data.temp(wx.temperature_c), Rect::new(tx, wr.y + 17.0, tw, 34.0), &skin.ts(28.0, 600, skin.palette.primary));
        c.g.text(&wx.description, Rect::new(tx, wr.y + 51.0, tw, 18.0), &skin.ts(12.0, 500, skin.on()));
        let details = format!("{} · H {}  L {}", wx.location, data.temp_short(wx.high_c), data.temp_short(wx.low_c));
        c.g.text(&details, Rect::new(tx, wr.y + 73.0, tw, 16.0), &skin.ts(10.0, 400, skin.variant()));
    } else {
        c.g.text("Weather", Rect::new(wr.x + 20.0, wr.y + 18.0, 160.0, 24.0), &skin.ts(16.0, 600, skin.on()));
        let msg = data.weather_error.clone().unwrap_or_else(|| "Weather is off or loading.".into());
        c.g.text(&msg, Rect::new(wr.x + 20.0, wr.y + 46.0, wr.w - 40.0, 50.0), &skin.ts(11.0, 400, skin.variant()).wrap().line_height(15.0));
    }

    // --- User card (radius 28) ----------------------------------------------
    let ur = Rect::new(col(2), area.y, span(3), top_h);
    c.card(skin, ur, skin.r(28.0), skin.card());
    let av = Rect::new(ur.x + 22.0, ur.cy() - 30.0, 60.0, 60.0);
    c.g.fill_circle(av.cx(), av.cy(), 30.0, skin.palette.primary_container);
    let initial = m.username.chars().next().unwrap_or('U').to_uppercase().to_string();
    c.g.text(&initial, av, &skin.ts(24.0, 700, skin.palette.on_primary_container).align(HAlign::Center));
    let ux = av.right() + 16.0;
    c.g.text(&m.username, Rect::new(ux, ur.y + 28.0, ur.right() - ux - 126.0, 24.0), &skin.ts(16.5, 600, skin.on()));
    c.g.text(&format!("{} · {}", m.hostname, m.os_name), Rect::new(ux, ur.y + 54.0, ur.right() - ux - 126.0, 20.0), &skin.ts(11.0, 400, skin.variant()));
    c.g.text(&format!("Up {}", f::format_uptime(m.uptime_secs)), Rect::new(ur.right() - 118.0, ur.y + 30.0, 100.0, 18.0), &skin.ts(10.5, 600, skin.variant()).align(HAlign::Right));
    if let Some(temp) = m.temperature_c {
        c.g.text(&format!("{temp:.0}°C"), Rect::new(ur.right() - 118.0, ur.y + 52.0, 100.0, 18.0), &skin.ts(10.5, 500, skin.palette.tertiary).align(HAlign::Right));
    }

    // --- Media card (tall pill, radius 56) ----------------------------------
    let mr = Rect::new(col(5), area.y, col_w, area.h);
    c.card(skin, mr, skin.r(56.0), skin.card());
    let media = &data.media;
    if media.available() {
        let art_s = 100.0;
        let art = Rect::new(mr.cx() - art_s * 0.5, mr.y + 44.0, art_s, art_s);
        if let Some(img) = &media.art {
            c.g.image_cover("dash.media.art", img, art, 0.0, true, 1.0);
        } else {
            c.g.fill_circle(art.cx(), art.cy(), art_s * 0.5, skin.palette.primary_container);
            c.g.icon("music_note", art, 40.0, skin.palette.on_primary_container);
        }
        let tw = mr.w - 20.0;
        c.g.text(&media.title, Rect::new(mr.cx() - tw * 0.5, art.bottom() + 16.0, tw, 34.0), &skin.ts(12.5, 600, skin.on()).align(HAlign::Center).wrap().line_height(16.0));
        c.g.text(&media.artist, Rect::new(mr.cx() - tw * 0.5, art.bottom() + 52.0, tw, 16.0), &skin.ts(10.5, 400, skin.variant()).align(HAlign::Center));
        let prog = Rect::new(mr.x + 24.0, mr.bottom() - 84.0, mr.w - 48.0, 4.0);
        c.g.fill_round(prog, 2.0, skin.palette.outline_variant.with_alpha(0.5));
        let frac = media.progress().clamp(0.0, 1.0);
        if frac > 0.0 {
            c.g.fill_round(Rect::new(prog.x, prog.y, (prog.w * frac).max(4.0), prog.h), 2.0, skin.palette.primary);
        }
        let cy = mr.bottom() - 62.0;
        let prev = Rect::new(mr.cx() - 50.0, cy, 32.0, 32.0);
        let play = Rect::new(mr.cx() - 16.0, cy, 32.0, 32.0);
        let next = Rect::new(mr.cx() + 18.0, cy, 32.0, 32.0);
        c.icon_button(skin, "dash.media.prev", prev, "skip_previous", 18.0, false, Action::MediaCommand(MediaCmd::Prev));
        c.icon_button(skin, "dash.media.play", play, if media.playing { "pause" } else { "play_arrow" }, 20.0, true, Action::MediaCommand(MediaCmd::Toggle));
        c.icon_button(skin, "dash.media.next", next, "skip_next", 18.0, false, Action::MediaCommand(MediaCmd::Next));
    } else {
        c.g.icon("music_off", Rect::new(mr.cx() - 24.0, mr.cy() - 54.0, 48.0, 48.0), 40.0, skin.variant().with_alpha(0.5));
        c.g.text("Nothing playing", Rect::new(mr.x, mr.cy() - 2.0, mr.w, 20.0), &skin.ts(11.5, 500, skin.variant()).align(HAlign::Center));
    }

    // --- Date-time card (narrow, radius 16) ---------------------------------
    let dr = Rect::new(col(0), low_y, col_w, low_h);
    c.card(skin, dr, skin.r(16.0), skin.card());
    let clock = &data.clock;
    let secs = data.config.appearance.show_seconds;
    let h24 = data.config.appearance.clock_24h;
    let hour_txt = if h24 { clock.time_hour(true) } else { clock.time_hour(false) };
    let c_hr = skin.palette.secondary;
    let c_dot = skin.palette.primary;
    let mono = |size: f32, weight: u32, col: Color| skin.ts(size, weight, col).font(shell_renderer::FontFace::Mono).align(HAlign::Center);
    let block_h = 124.0 + if secs { 52.0 } else { 0.0 } + if h24 { 0.0 } else { 26.0 };
    let mut y = dr.cy() - block_h * 0.5;
    c.g.text(&hour_txt, Rect::new(dr.x, y, dr.w, 58.0), &mono(48.0, 600, c_hr));
    y += 46.0;
    c.g.text("•••", Rect::new(dr.x, y, dr.w, 20.0), &skin.ts(13.0, 700, c_dot).align(HAlign::Center));
    y += 20.0;
    c.g.text(&clock.time_minute(), Rect::new(dr.x, y, dr.w, 58.0), &mono(48.0, 600, c_hr));
    y += 46.0;
    if secs {
        c.g.text("•••", Rect::new(dr.x, y, dr.w, 20.0), &skin.ts(13.0, 700, c_dot).align(HAlign::Center));
        y += 20.0;
        c.g.text(&pad2(clock.second), Rect::new(dr.x, y, dr.w, 44.0), &mono(36.0, 600, c_hr));
        y += 32.0;
    }
    if !h24 {
        c.g.text(clock.ampm(), Rect::new(dr.x, y, dr.w, 26.0), &skin.ts(18.0, 700, c_dot).align(HAlign::Center));
    }

    // --- Calendar card (radius 28) ------------------------------------------
    let cal_r = Rect::new(col(1), low_y, span(3), low_h);
    draw_month_body(c, data, skin, cal_r, false, Some(ui));

    // --- Resources card (radius 16) -----------------------------------------
    let rr = Rect::new(col(4), low_y, col_w, 246.0);
    c.card(skin, rr, skin.r(16.0), skin.card());
    let perf_tab = data.config.dashboard.tabs.iter().position(|t| t == "performance").unwrap_or(2);
    let res: [(&str, String, f32, &str, Color); 3] = [
        ("CPU", format!("{:.0}%", m.cpu_percent), m.cpu_percent / 100.0, "speed", skin.palette.primary),
        ("Memory", format!("{:.0}%", m.memory_percent()), m.memory_percent() / 100.0, "memory", skin.palette.tertiary),
        ("Storage", format!("{:.0}%", m.storage_percent()), m.storage_percent() / 100.0, "hard_drive", skin.palette.secondary),
    ];
    for (i, (label, val, frac, icon, colr)) in res.into_iter().enumerate() {
        let row = Rect::new(rr.x + 8.0, rr.y + 12.0 + i as f32 * 76.0, rr.w - 16.0, 68.0);
        let id = format!("dash.res.{i}");
        let hv = c.hover(&id);
        if hv > 0.01 {
            c.g.fill_round(row, 12.0, skin.palette.on_surface.with_alpha(0.06 * hv));
        }
        let rcx = row.x + 32.0;
        let rcy = row.cy();
        let rad = 23.0;
        c.g.arc(rcx, rcy, rad, 0.0, 360.0, skin.palette.outline_variant.with_alpha(0.5), 5.5);
        let sweep = 360.0 * frac.clamp(0.0, 1.0);
        if sweep > 0.5 {
            c.g.arc(rcx, rcy, rad, 0.0, sweep, colr, 5.5);
        }
        c.g.icon(icon, Rect::new(rcx - 11.0, rcy - 11.0, 22.0, 22.0), 19.0, colr);
        let tx = rcx + 36.0;
        c.g.text(&val, Rect::new(tx, row.y + 15.0, row.right() - tx - 4.0, 22.0), &skin.ts(15.5, 700, skin.on()));
        c.g.text(label, Rect::new(tx, row.y + 37.0, row.right() - tx - 4.0, 16.0), &skin.ts(10.0, 400, skin.variant()));
        c.hit(&id, row, Action::DashboardTab(perf_tab));
    }

    // --- Notifications card (radius 16) -------------------------------------
    let ny = rr.bottom() + gap;
    let nr = Rect::new(col(4), ny, col_w, (area.bottom() - ny).max(60.0));
    c.card(skin, nr, skin.r(16.0), skin.card());
    c.g.text("Notifications", Rect::new(nr.x + 14.0, nr.y + 12.0, nr.w - 60.0, 18.0), &skin.ts(11.5, 600, skin.on()));
    c.hit("dash.notif.open", nr, Action::SetSidebarTab(SidebarTab::Notifications));
    if !data.notifications.is_empty() {
        let chip = Rect::new(nr.right() - 44.0, nr.y + 11.0, 30.0, 20.0);
        c.chip(skin, chip, &format!("{}", data.notifications.len()), skin.primary());
        for (i, n) in data.notifications.iter().take(2).enumerate() {
            let r = Rect::new(nr.x + 10.0, nr.y + 38.0 + i as f32 * 48.0, nr.w - 20.0, 42.0);
            if r.bottom() > nr.bottom() - 6.0 {
                break;
            }
            c.g.fill_round(r, 12.0, skin.palette.surface_container_high.with_alpha(0.85));
            c.g.text(&n.app, Rect::new(r.x + 10.0, r.y + 4.0, r.w - 20.0, 14.0), &skin.ts(9.0, 600, skin.palette.primary));
            c.g.text(&n.title, Rect::new(r.x + 10.0, r.y + 19.0, r.w - 20.0, 18.0), &skin.ts(11.0, 500, skin.on()));
        }
    } else if let Some(dino) = &data.dino {
        c.g.image_fit("dash.dino", dino, Rect::new(nr.cx() - 32.0, nr.y + 36.0, 64.0, 42.0), 0.85);
        c.g.text("All up to date!", Rect::new(nr.x, nr.y + 84.0, nr.w, 18.0), &skin.ts(11.0, 600, skin.variant()).align(HAlign::Center));
    } else {
        c.g.icon("notifications_off", Rect::new(nr.cx() - 16.0, nr.y + 40.0, 32.0, 32.0), 28.0, skin.variant().with_alpha(0.5));
        c.g.text("All up to date!", Rect::new(nr.x, nr.y + 80.0, nr.w, 18.0), &skin.ts(11.0, 600, skin.variant()).align(HAlign::Center));
    }
}

fn date_has_event(data: &AppData, y: i32, m: u32, d: u32) -> bool {
    let iso = format!("{y:04}-{m:02}-{d:02}");
    data.events.iter().any(|e| e.date == iso)
}

fn draw_month_body(c: &mut Canvas, data: &AppData, skin: &Skin, r: Rect, compact: bool, ui: Option<&UiState>) {
    let (year, month) = match ui {
        Some(u) => (u.cal_year, u.cal_month),
        None => (c.ui.cal_year, c.ui.cal_month),
    };
    let sel = c.ui.cal_sel;
    let today = (data.clock.year, data.clock.month, data.clock.day);
    let card = r;
    c.card(skin, r, skin.r(28.0), skin.card());
    let pad = 14.0;
    let head = Rect::new(card.x + pad, card.y + 12.0, card.w - pad * 2.0, 30.0);
    let prev = Rect::new(head.x, head.y, 30.0, 30.0);
    let next = Rect::new(head.right() - 30.0, head.y, 30.0, 30.0);
    c.icon_button(skin, "cal.prev", prev, "chevron_left", 20.0, false, Action::CalendarPrev);
    c.icon_button(skin, "cal.next", next, "chevron_right", 20.0, false, Action::CalendarNext);
    c.g.text(&format!("{} {}", MONTHS[(month.clamp(1, 12) - 1) as usize], year), Rect::new(head.x + 36.0, head.y, head.w - 72.0, head.h), &skin.ts(if compact { 13.5 } else { 16.0 }, 600, skin.on()).align(HAlign::Center));
    if !compact {
        let today_btn = Rect::new(head.x + 36.0, head.y + 36.0, 62.0, 24.0);
        c.pill_button(skin, "cal.today", today_btn, "Today", None, false, Action::CalendarToday);
    }
    let grid_top = card.y + if compact { 48.0 } else { 92.0 };
    let grid_bottom = card.bottom() - 12.0;
    let grid_h = (grid_bottom - grid_top).max(60.0);
    let col_w = (card.w - pad * 2.0) / 7.0;
    let row_h = (grid_h - 22.0) / 6.0;
    let wd_y = grid_top - 20.0;
    for (i, wd) in WEEKDAYS_MIN.iter().enumerate() {
        c.g.text(wd, Rect::new(card.x + pad + i as f32 * col_w, wd_y, col_w, 18.0), &skin.ts(10.0, 600, skin.variant()).align(HAlign::Center));
    }
    let grid = f::month_grid(year, month);
    let (py, pm) = f::shift_month(year, month, -1);
    let (ny, nm) = f::shift_month(year, month, 1);
    let dim = f::days_in_month(year, month) as i32;
    for (row_i, week) in grid.iter().enumerate() {
        for (col_i, &v) in week.iter().enumerate() {
            let (cy_y, cy_m, cy_d, in_month) = if v < 0 {
                (py, pm, (-v) as u32, false)
            } else if v > dim {
                (ny, nm, (v - dim) as u32, false)
            } else {
                (year, month, v as u32, true)
            };
            let cell = Rect::new(card.x + pad + col_i as f32 * col_w, grid_top + row_i as f32 * row_h, col_w, row_h);
            let rad = cell.w.min(cell.h) * 0.42;
            let is_today = (cy_y, cy_m, cy_d) == today;
            let is_sel = (cy_y, cy_m, cy_d) == sel;
            let id = format!("cal.day.{cy_y}-{cy_m}-{cy_d}");
            let hv = if compact { 0.0 } else { c.hover(&id) };
            if is_today {
                c.g.fill_circle(cell.cx(), cell.cy(), rad, skin.primary());
            } else if is_sel && in_month {
                c.g.stroke_circle(cell.cx(), cell.cy(), rad, skin.primary(), 1.8);
            } else if hv > 0.01 && in_month {
                c.g.fill_circle(cell.cx(), cell.cy(), rad, skin.palette.on_surface.with_alpha(0.10 * hv));
            }
            let fg = if is_today {
                skin.on_primary()
            } else if !in_month {
                skin.variant().with_alpha(0.38)
            } else if is_sel {
                skin.primary()
            } else {
                skin.on()
            };
            c.g.text(&cy_d.to_string(), cell, &skin.ts(if compact { 11.5 } else { 12.5 }, if is_today { 700 } else { 500 }, fg).align(HAlign::Center));
            if date_has_event(data, cy_y, cy_m, cy_d) {
                let dot_c = if is_today { skin.on_primary() } else { skin.palette.tertiary };
                c.g.fill_circle(cell.cx(), cell.bottom() - 4.5, 1.8, dot_c);
            }
            if !compact {
                c.hit(&id, cell, Action::CalendarSelect(cy_y, cy_m, cy_d));
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Media tab
// ---------------------------------------------------------------------------

fn draw_media(c: &mut Canvas, data: &AppData, ui: &UiState, skin: &Skin, area: Rect) {
    let _ = ui;
    let left = Rect::new(area.x, area.y, 420.0, area.h);
    c.card(skin, left, skin.r(24.0), skin.card());
    let media = &data.media;
    if media.available() {
        let art_size = 208.0;
        let art = Rect::new(left.cx() - art_size * 0.5, left.y + 22.0, art_size, art_size);
        if let Some(img) = &media.art {
            c.g.image_cover("media.big.art", img, art, skin.r(24.0), false, 1.0);
        } else {
            c.g.gradient_round(art, skin.r(24.0), skin.palette.primary_container, skin.palette.tertiary_container, true);
            c.g.icon("music_note", art, 72.0, skin.on_primary());
        }
        let tx = left.x + 24.0;
        let tw = left.w - 48.0;
        c.g.text(&media.title, Rect::new(tx, art.bottom() + 16.0, tw, 30.0), &skin.ts(21.0, 600, skin.on()).align(HAlign::Center));
        c.g.text(&media.artist, Rect::new(tx, art.bottom() + 48.0, tw, 22.0), &skin.ts(14.0, 400, skin.variant()).align(HAlign::Center));
        c.g.text(&media.album, Rect::new(tx, art.bottom() + 70.0, tw, 20.0), &skin.ts(12.0, 400, skin.variant().with_alpha(0.8)).align(HAlign::Center));
        let prog_y = art.bottom() + 102.0;
        let slider = Rect::new(tx, prog_y, tw, 28.0);
        c.slider(skin, "media.seek", slider, SliderId::MediaSeek, media.progress(), 0.0, 1.0, false);
        c.g.text(&f::format_ms(media.position_ms), Rect::new(tx, prog_y + 24.0, 80.0, 18.0), &skin.ts(11.0, 500, skin.variant()));
        c.g.text(&f::format_ms(media.duration_ms), Rect::new(tx + tw - 80.0, prog_y + 24.0, 80.0, 18.0), &skin.ts(11.0, 500, skin.variant()).align(HAlign::Right));
        let cy = left.bottom() - 96.0;
        let prev = Rect::new(left.cx() - 86.0, cy, 52.0, 52.0);
        let play = Rect::new(left.cx() - 26.0, cy, 52.0, 52.0);
        let next = Rect::new(left.cx() + 34.0, cy, 52.0, 52.0);
        c.icon_button(skin, "media.prev", prev, "skip_previous", 26.0, false, Action::MediaCommand(MediaCmd::Prev));
        c.icon_button(skin, "media.play", play, if media.playing { "pause" } else { "play_arrow" }, 28.0, true, Action::MediaCommand(MediaCmd::Toggle));
        c.icon_button(skin, "media.next", next, "skip_next", 26.0, false, Action::MediaCommand(MediaCmd::Next));
        let chip = Rect::new(left.cx() - 54.0, left.bottom() - 34.0, 108.0, 22.0);
        c.chip(skin, chip, &media.source_app, skin.primary());
    } else {
        let icon_r = Rect::new(left.cx() - 44.0, left.y + 120.0, 88.0, 88.0);
        c.g.fill_round(icon_r, 28.0, skin.palette.primary.with_alpha(0.12));
        c.g.icon("music_off", icon_r, 46.0, skin.primary());
        c.g.text("Nothing playing", Rect::new(left.x + 20.0, left.y + 224.0, left.w - 40.0, 30.0), &skin.ts(20.0, 600, skin.on()).align(HAlign::Center));
        c.g.text("Start music in any app that supports Windows media controls: Spotify, a browser, or Media Player.", Rect::new(left.x + 36.0, left.y + 262.0, left.w - 72.0, 70.0), &skin.ts(12.5, 400, skin.variant()).align(HAlign::Center).wrap());
    }

    // Right column.
    let rx = left.right() + 14.0;
    let rw = area.right() - rx;
    let out = Rect::new(rx, area.y, rw, 164.0);
    c.card(skin, out, skin.r(24.0), skin.card());
    c.g.text("Output", Rect::new(out.x + 20.0, out.y + 14.0, 120.0, 22.0), &skin.ts(14.0, 600, skin.on()));
    c.g.text(&data.audio.device_name, Rect::new(out.x + 20.0, out.y + 38.0, out.w - 100.0, 18.0), &skin.ts(11.0, 400, skin.variant()));
    let mute = Rect::new(out.right() - 60.0, out.y + 14.0, 40.0, 40.0);
    let vol_icon = if data.audio.muted || data.audio.volume <= 0.001 { "volume_off" } else if data.audio.volume < 0.5 { "volume_down" } else { "volume_up" };
    c.icon_button(skin, "media.mute", mute, vol_icon, 22.0, data.audio.muted, Action::ToggleMute);
    let vol_slider = Rect::new(out.x + 20.0, out.y + 70.0, out.w - 96.0, 34.0);
    c.slider(skin, "media.volume", vol_slider, SliderId::Volume, data.audio.volume, 0.0, 1.0, false);
    c.g.text(&format!("{:.0}%", data.audio.volume * 100.0), Rect::new(out.right() - 68.0, out.y + 70.0, 48.0, 34.0), &skin.ts(13.0, 600, skin.on()).align(HAlign::Right));
    c.g.text("Master volume of the default Windows output device.", Rect::new(out.x + 20.0, out.bottom() - 28.0, out.w - 40.0, 18.0), &skin.ts(10.5, 400, skin.variant()));

    let info = Rect::new(rx, out.bottom() + 14.0, rw, 176.0);
    c.card(skin, info, skin.r(24.0), skin.card());
    c.g.text("Playback", Rect::new(info.x + 20.0, info.y + 14.0, 160.0, 22.0), &skin.ts(14.0, 600, skin.on()));
    let rows: Vec<(&str, String)> = if media.available() {
        vec![
            ("play_circle", format!("State: {}", if media.playing { "Playing" } else { "Paused" })),
            ("apps", format!("Source: {}", media.source_app)),
            ("schedule", format!("Length: {}", f::format_ms(media.duration_ms))),
            ("album", if media.album.is_empty() { "Album: —".into() } else { format!("Album: {}", media.album) }),
        ]
    } else {
        vec![("play_circle", "State: Idle".into()), ("apps", "Source: —".into()), ("schedule", "Length: —".into()), ("album", "Album: —".into())]
    };
    for (i, (icon, text)) in rows.iter().enumerate() {
        let y = info.y + 48.0 + i as f32 * 28.0;
        c.g.icon(icon, Rect::new(info.x + 20.0, y, 22.0, 22.0), 18.0, skin.primary());
        c.g.text(text, Rect::new(info.x + 50.0, y, info.w - 70.0, 22.0), &skin.ts(12.0, 500, skin.variant()));
    }

    let quick = Rect::new(rx, info.bottom() + 14.0, rw, 140.0);
    c.card(skin, quick, skin.r(24.0), skin.card());
    c.g.text("Media controls", Rect::new(quick.x + 20.0, quick.y + 14.0, 200.0, 22.0), &skin.ts(14.0, 600, skin.on()));
    c.g.text("These controls use the Windows Global System Media Transport Controls session, so they work with any player that registers there.", Rect::new(quick.x + 20.0, quick.y + 42.0, quick.w - 40.0, 52.0), &skin.ts(11.5, 400, skin.variant()).wrap());
    let b_prev = Rect::new(quick.x + 20.0, quick.bottom() - 48.0, 96.0, 34.0);
    let b_play = Rect::new(quick.x + 124.0, quick.bottom() - 48.0, 110.0, 34.0);
    let b_next = Rect::new(quick.x + 242.0, quick.bottom() - 48.0, 96.0, 34.0);
    c.pill_button(skin, "media.b.prev", b_prev, "Previous", Some("skip_previous"), false, Action::MediaCommand(MediaCmd::Prev));
    c.pill_button(skin, "media.b.play", b_play, if media.playing { "Pause" } else { "Play" }, Some(if media.playing { "pause" } else { "play_arrow" }), true, Action::MediaCommand(MediaCmd::Toggle));
    c.pill_button(skin, "media.b.next", b_next, "Next", Some("skip_next"), false, Action::MediaCommand(MediaCmd::Next));
}

// ---------------------------------------------------------------------------
// Performance tab
// ---------------------------------------------------------------------------

fn perf_card(c: &mut Canvas, skin: &Skin, r: Rect, title: &str, icon: &str) {
    c.card(skin, r, skin.r(22.0), skin.card());
    c.g.icon(icon, Rect::new(r.x + 16.0, r.y + 14.0, 22.0, 22.0), 20.0, skin.primary());
    c.g.text(title, Rect::new(r.x + 44.0, r.y + 12.0, r.w - 60.0, 24.0), &skin.ts(14.0, 600, skin.on()));
}

fn draw_performance(c: &mut Canvas, data: &AppData, _ui: &UiState, skin: &Skin, area: Rect) {
    let gap = 14.0;
    let cw = (area.w - gap * 2.0) / 3.0;
    let ch = (area.h - gap) / 2.0;
    let cell = |col: usize, row: usize| Rect::new(area.x + col as f32 * (cw + gap), area.y + row as f32 * (ch + gap), cw, ch);
    let m = &data.metrics;

    // CPU
    let r = cell(0, 0);
    perf_card(c, skin, r, "Processor", "memory");
    c.g.text(&format!("{:.0}%", m.cpu_percent), Rect::new(r.x + 18.0, r.y + 46.0, 130.0, 42.0), &skin.ts(34.0, 700, skin.on()));
    c.g.text(&m.cpu_name, Rect::new(r.x + 18.0, r.y + 90.0, r.w - 36.0, 18.0), &skin.ts(10.5, 400, skin.variant()));
    draw_spark(c, skin, Rect::new(r.x + 16.0, r.y + 118.0, r.w - 32.0, r.h - 166.0), &data.cpu_history, skin.palette.primary, 100.0);
    c.g.text(&format!("{} logical cores · {} GiB RAM", m.logical_cores, m.physical_memory_total_gb), Rect::new(r.x + 18.0, r.bottom() - 32.0, r.w - 36.0, 18.0), &skin.ts(10.5, 500, skin.variant()));

    // Memory
    let r = cell(1, 0);
    perf_card(c, skin, r, "Memory", "developer_board");
    c.g.text(&format!("{:.0}%", m.memory_percent()), Rect::new(r.x + 18.0, r.y + 46.0, 130.0, 42.0), &skin.ts(34.0, 700, skin.on()));
    c.g.text(&format!("{} used of {}", f::format_bytes(m.memory_used_bytes, true), f::format_bytes(m.memory_total_bytes, true)), Rect::new(r.x + 18.0, r.y + 90.0, r.w - 36.0, 18.0), &skin.ts(10.5, 400, skin.variant()));
    let bar = Rect::new(r.x + 18.0, r.y + 130.0, r.w - 36.0, 12.0);
    c.g.fill_round(bar, 6.0, skin.palette.surface_container_highest);
    c.g.fill_round(Rect::new(bar.x, bar.y, bar.w * (m.memory_percent() / 100.0).clamp(0.0, 1.0), bar.h), 6.0, skin.palette.secondary);
    c.g.text(&format!("Page file used: {}", f::format_bytes(m.page_file_used_bytes, true)), Rect::new(r.x + 18.0, r.y + 156.0, r.w - 36.0, 18.0), &skin.ts(11.0, 500, skin.variant()));
    c.g.text("Physical memory and page file from GlobalMemoryStatusEx.", Rect::new(r.x + 18.0, r.bottom() - 44.0, r.w - 36.0, 34.0), &skin.ts(10.0, 400, skin.variant().with_alpha(0.8)).wrap());

    // GPU
    let r = cell(2, 0);
    perf_card(c, skin, r, "Graphics", "videocam");
    if let Some(g) = m.gpu_percent {
        c.g.text(&format!("{g:.0}%"), Rect::new(r.x + 18.0, r.y + 46.0, 130.0, 42.0), &skin.ts(34.0, 700, skin.on()));
        c.g.text(&m.gpu_name, Rect::new(r.x + 18.0, r.y + 90.0, r.w - 36.0, 18.0), &skin.ts(10.5, 400, skin.variant()));
        draw_spark(c, skin, Rect::new(r.x + 16.0, r.y + 118.0, r.w - 32.0, r.h - 166.0), &data.gpu_history, skin.palette.tertiary, 100.0);
    } else {
        c.g.text("n/a", Rect::new(r.x + 18.0, r.y + 46.0, 130.0, 42.0), &skin.ts(30.0, 700, skin.variant()));
        c.g.text(&m.gpu_name, Rect::new(r.x + 18.0, r.y + 90.0, r.w - 36.0, 18.0), &skin.ts(10.5, 400, skin.variant()));
        c.g.text("The Windows GPU Engine performance counter is not available on this device, so utilization cannot be measured. No estimate is shown.", Rect::new(r.x + 18.0, r.y + 118.0, r.w - 36.0, 70.0), &skin.ts(10.5, 400, skin.variant()).wrap().line_height(15.0));
    }
    let vram = if m.gpu_memory_bytes > 0 { format!("VRAM: {}", f::format_bytes(m.gpu_memory_bytes, false)) } else { "VRAM: unknown".into() };
    c.g.text(&vram, Rect::new(r.x + 18.0, r.bottom() - 32.0, r.w - 36.0, 18.0), &skin.ts(10.5, 500, skin.variant()));

    // Storage
    let r = cell(0, 1);
    perf_card(c, skin, r, "Storage", "hard_drive");
    c.g.text(&format!("{:.0}%", m.storage_percent()), Rect::new(r.x + 18.0, r.y + 46.0, 130.0, 42.0), &skin.ts(34.0, 700, skin.on()));
    c.g.text(&format!("{} used of {}", f::format_bytes(m.storage_used_bytes(), true), f::format_bytes(m.storage_total_bytes(), true)), Rect::new(r.x + 18.0, r.y + 90.0, r.w - 36.0, 18.0), &skin.ts(10.5, 400, skin.variant()));
    let mut y = r.y + 120.0;
    for d in m.disks.iter().take(3) {
        let used = d.total_bytes.saturating_sub(d.free_bytes);
        let frac = if d.total_bytes > 0 { used as f32 / d.total_bytes as f32 } else { 0.0 };
        c.g.text(&format!("{}  {} free", d.mount, f::format_bytes(d.free_bytes, true)), Rect::new(r.x + 18.0, y, r.w - 36.0, 16.0), &skin.ts(10.5, 500, skin.variant()));
        let bar = Rect::new(r.x + 18.0, y + 18.0, r.w - 36.0, 8.0);
        c.g.fill_round(bar, 4.0, skin.palette.surface_container_highest);
        c.g.fill_round(Rect::new(bar.x, bar.y, bar.w * frac.clamp(0.0, 1.0), bar.h), 4.0, if frac > 0.9 { skin.palette.error } else { skin.palette.primary });
        y += 34.0;
    }
    if m.disks.is_empty() {
        c.g.text("No fixed disks were reported.", Rect::new(r.x + 18.0, r.y + 124.0, r.w - 36.0, 20.0), &skin.ts(11.0, 400, skin.variant()));
    }

    // Network
    let r = cell(1, 1);
    perf_card(c, skin, r, "Network", "lan");
    c.g.text(&f::format_rate(m.network_down_bps), Rect::new(r.x + 18.0, r.y + 48.0, r.w - 36.0, 24.0), &skin.ts(17.0, 700, skin.palette.primary).font(shell_renderer::FontFace::Mono));
    c.g.text("download", Rect::new(r.x + 18.0, r.y + 72.0, r.w - 36.0, 15.0), &skin.ts(10.0, 400, skin.variant()));
    c.g.text(&f::format_rate(m.network_up_bps), Rect::new(r.x + 18.0, r.y + 94.0, r.w - 36.0, 24.0), &skin.ts(17.0, 700, skin.palette.secondary).font(shell_renderer::FontFace::Mono));
    c.g.text("upload", Rect::new(r.x + 18.0, r.y + 118.0, r.w - 36.0, 15.0), &skin.ts(10.0, 400, skin.variant()));
    let down_max = data.net_down_history.iter().fold(0.0f32, |a, b| a.max(*b)).max(1.0);
    draw_spark(c, skin, Rect::new(r.x + 16.0, r.y + 146.0, r.w - 32.0, r.h - 196.0), &data.net_down_history, skin.palette.primary, down_max);
    c.g.text(&if m.network_name.is_empty() { if m.network_online { "Connected".into() } else { "Offline".into() } } else { format!("{} · {}", if m.network_online { "Online" } else { "Offline" }, m.network_name) }, Rect::new(r.x + 18.0, r.bottom() - 32.0, r.w - 36.0, 18.0), &skin.ts(10.5, 500, skin.variant()));

    // Battery / thermal / power
    let r = cell(2, 1);
    perf_card(c, skin, r, "Power & thermal", "battery_charging_full");
    let bat = &m.battery;
    let mut y = r.y + 48.0;
    if bat.present {
        c.g.text(&format!("{}%", bat.percent), Rect::new(r.x + 18.0, y, 110.0, 34.0), &skin.ts(28.0, 700, skin.on()));
        let state = if bat.charging { "Charging" } else if bat.ac_online { "Plugged in" } else { "On battery" };
        c.g.text(state, Rect::new(r.x + 120.0, y + 8.0, r.w - 138.0, 20.0), &skin.ts(12.0, 600, if bat.charging { skin.palette.success } else { skin.variant() }));
        if let Some(secs) = bat.seconds_remaining {
            c.g.text(&format!("{} remaining", f::format_duration(secs as u64)), Rect::new(r.x + 18.0, y + 36.0, r.w - 36.0, 18.0), &skin.ts(10.5, 400, skin.variant()));
        }
        y += 64.0;
    } else {
        c.g.text("No battery detected", Rect::new(r.x + 18.0, y, r.w - 36.0, 24.0), &skin.ts(15.0, 600, skin.on()));
        c.g.text("This device runs on AC power.", Rect::new(r.x + 18.0, y + 26.0, r.w - 36.0, 18.0), &skin.ts(10.5, 400, skin.variant()));
        y += 58.0;
    }
    let (temp_txt, temp_sub) = match m.temperature_c {
        Some(t) => (format!("{t:.0}°C"), "ACPI thermal zone".to_string()),
        None => ("—".to_string(), "No temperature sensor exposed by Windows on this device".to_string()),
    };
    c.g.text(&temp_txt, Rect::new(r.x + 18.0, y, 90.0, 26.0), &skin.ts(19.0, 700, skin.on()));
    c.g.text("Temperature", Rect::new(r.x + 100.0, y, r.w - 118.0, 14.0), &skin.ts(10.5, 600, skin.variant()));
    c.g.text(&temp_sub, Rect::new(r.x + 100.0, y + 13.0, r.w - 118.0, 28.0), &skin.ts(9.5, 400, skin.variant().with_alpha(0.85)).wrap());
    y += 46.0;
    let plan = data.power.plans.iter().find(|p| p.active).map(|p| p.name.clone()).unwrap_or_else(|| "Unknown power plan".into());
    c.g.text("Power plan", Rect::new(r.x + 18.0, y, r.w - 36.0, 14.0), &skin.ts(10.0, 600, skin.variant()));
    c.g.text(&plan, Rect::new(r.x + 18.0, y + 15.0, r.w - 36.0, 20.0), &skin.ts(12.5, 600, skin.on()));
    let cyc = Rect::new(r.x + 18.0, r.bottom() - 46.0, 128.0, 32.0);
    c.pill_button(skin, "perf.powercycle", cyc, "Next plan", Some("bolt"), false, Action::CyclePowerPlan);
}

// ---------------------------------------------------------------------------
// Calendar tab
// ---------------------------------------------------------------------------

fn draw_calendar(c: &mut Canvas, data: &AppData, ui: &UiState, skin: &Skin, area: Rect) {
    let left = Rect::new(area.x, area.y, 486.0, area.h);
    draw_month_body(c, data, skin, left, false, Some(ui));

    let rx = left.right() + 14.0;
    let rw = area.right() - rx;
    let sel = ui.cal_sel;
    let sel_iso = format!("{:04}-{:02}-{:02}", sel.0, sel.1, sel.2);
    let day_card = Rect::new(rx, area.y, rw, 262.0);
    c.card(skin, day_card, skin.r(22.0), skin.card());
    let wd = f::weekday_iso(sel.0, sel.1, sel.2);
    let sel_long = format!("{}, {} {} {}", f::WEEKDAYS_LONG[(wd.clamp(1, 7) - 1) as usize], sel.2, MONTHS[(sel.1.clamp(1, 12) - 1) as usize], sel.0);
    c.g.text(&sel_long, Rect::new(day_card.x + 18.0, day_card.y + 14.0, day_card.w - 36.0, 26.0), &skin.ts(15.0, 600, skin.on()));
    c.g.text(&format!("Selected day · {}", if sel == (data.clock.year, data.clock.month, data.clock.day) { "Today" } else { "From calendar" }), Rect::new(day_card.x + 18.0, day_card.y + 40.0, day_card.w - 36.0, 16.0), &skin.ts(10.5, 400, skin.variant()));
    let day_events: Vec<&CalendarEvent> = data.events.iter().filter(|e| e.date == sel_iso).collect();
    if day_events.is_empty() {
        c.g.icon("event_busy", Rect::new(day_card.x + 18.0, day_card.y + 76.0, 28.0, 28.0), 24.0, skin.variant().with_alpha(0.6));
        c.g.text("No events for this day", Rect::new(day_card.x + 54.0, day_card.y + 76.0, day_card.w - 72.0, 28.0), &skin.ts(12.5, 500, skin.variant()));
        c.g.text("Events come from your ICS calendar file. Choose a file or edit the default file, then reload.", Rect::new(day_card.x + 18.0, day_card.y + 114.0, day_card.w - 36.0, 52.0), &skin.ts(11.0, 400, skin.variant().with_alpha(0.85)).wrap());
    } else {
        for (i, e) in day_events.iter().take(4).enumerate() {
            let y = day_card.y + 68.0 + i as f32 * 44.0;
            let rr = Rect::new(day_card.x + 14.0, y, day_card.w - 28.0, 38.0);
            c.g.fill_round(rr, 12.0, skin.palette.surface_container_high.with_alpha(0.85));
            c.g.fill_round(Rect::new(rr.x, rr.y + 7.0, 3.0, rr.h - 14.0), 1.5, skin.palette.tertiary);
            c.g.text(if e.time.is_empty() { "All day" } else { &e.time }, Rect::new(rr.x + 12.0, rr.y + 4.0, 64.0, 15.0), &skin.ts(10.0, 600, skin.palette.tertiary));
            c.g.text(&e.summary, Rect::new(rr.x + 12.0, rr.y + 18.0, rr.w - 24.0, 17.0), &skin.ts(12.0, 500, skin.on()));
        }
    }

    let up = Rect::new(rx, day_card.bottom() + 14.0, rw, area.bottom() - day_card.bottom() - 14.0);
    c.card(skin, up, skin.r(22.0), skin.card());
    c.g.text("Upcoming events", Rect::new(up.x + 18.0, up.y + 14.0, up.w - 36.0, 24.0), &skin.ts(14.0, 600, skin.on()));
    let today_iso = format!("{:04}-{:02}-{:02}", data.clock.year, data.clock.month, data.clock.day);
    let mut upcoming: Vec<&CalendarEvent> = data.events.iter().filter(|e| e.date.as_str() >= today_iso.as_str()).collect();
    upcoming.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.time.cmp(&b.time)));
    if upcoming.is_empty() {
        c.g.text("No upcoming events in the calendar file.", Rect::new(up.x + 18.0, up.y + 48.0, up.w - 36.0, 20.0), &skin.ts(11.5, 500, skin.variant()));
    } else {
        for (i, e) in upcoming.iter().take(6).enumerate() {
            let y = up.y + 46.0 + i as f32 * 34.0;
            c.g.icon("event", Rect::new(up.x + 18.0, y + 3.0, 20.0, 20.0), 17.0, skin.primary());
            c.g.text(&e.summary, Rect::new(up.x + 44.0, y, up.w - 150.0, 18.0), &skin.ts(11.5, 500, skin.on()));
            let when = if e.time.is_empty() { e.date.clone() } else { format!("{} {}", e.date, e.time) };
            c.g.text(&when, Rect::new(up.right() - 126.0, y, 108.0, 18.0), &skin.ts(10.0, 500, skin.variant()).align(HAlign::Right));
            if i < 5 && i + 1 < upcoming.len().min(6) {
                c.g.fill_rect(Rect::new(up.x + 18.0, y + 29.5, up.w - 36.0, 1.0), skin.outline_c().with_alpha(0.35));
            }
        }
    }
    if let Some(err) = &data.events_error {
        c.g.text(err, Rect::new(up.x + 18.0, up.bottom() - 58.0, up.w - 36.0, 30.0), &skin.ts(10.0, 500, skin.palette.error).wrap());
    }
    let reload = Rect::new(up.x + 18.0, up.bottom() - 44.0, 104.0, 30.0);
    let choose = Rect::new(up.x + 130.0, up.bottom() - 44.0, 132.0, 30.0);
    c.pill_button(skin, "cal.reload", reload, "Reload", Some("refresh"), false, Action::ReloadCalendar);
    c.pill_button(skin, "cal.ics", choose, "Choose ICS", Some("folder_open"), false, Action::BrowseIcs);
}

// ---------------------------------------------------------------------------
// Notes tab
// ---------------------------------------------------------------------------

fn draw_notes(c: &mut Canvas, data: &AppData, ui: &UiState, skin: &Skin, area: Rect) {
    let left = Rect::new(area.x, area.y, 246.0, area.h);
    c.card(skin, left, skin.r(22.0), skin.card());
    c.g.text("Notes", Rect::new(left.x + 18.0, left.y + 14.0, 120.0, 24.0), &skin.ts(15.0, 600, skin.on()));
    let add = Rect::new(left.right() - 48.0, left.y + 12.0, 32.0, 32.0);
    c.icon_button(skin, "notes.add", add, "add", 20.0, false, Action::NotesAdd);
    let notes = &data.config.notes;
    let sel = ui.note_edit_index;
    let mut y = left.y + 56.0;
    let row_h = 58.0;
    for (i, n) in notes.iter().enumerate() {
        if y + row_h > left.bottom() - 8.0 {
            break;
        }
        let r = Rect::new(left.x + 10.0, y, left.w - 20.0, row_h - 6.0);
        let id = format!("notes.row.{i}");
        let hv = c.hover(&id);
        let active = sel == Some(i);
        let fill = if active { skin.palette.primary_container.mix(skin.primary(), 0.2) } else { skin.card_high().mix(skin.palette.on_surface, 0.06 * hv) };
        c.g.fill_round(r, 14.0, fill);
        let fg = if active { skin.palette.on_primary_container } else { skin.on() };
        let title = if n.title.trim().is_empty() { "Untitled" } else { n.title.trim() };
        c.g.text(title, Rect::new(r.x + 12.0, r.y + 8.0, r.w - (if active { 42.0 } else { 24.0 }), 20.0), &skin.ts(12.5, 600, fg));
        let snippet: String = n.body.lines().next().unwrap_or("").chars().take(28).collect();
        c.g.text(if snippet.is_empty() { "Empty note" } else { &snippet }, Rect::new(r.x + 12.0, r.y + 28.0, r.w - 24.0, 16.0), &skin.ts(10.0, 400, if active { fg.with_alpha(0.75) } else { skin.variant() }));
        c.hit(&id, r, Action::NotesSelect(i));
        if active {
            let del = Rect::new(r.right() - 32.0, r.y + 8.0, 24.0, 24.0);
            let did = format!("notes.del.{i}");
            let dh = c.hover(&did);
            c.g.fill_circle(del.cx(), del.cy(), 12.0, skin.palette.error.with_alpha(0.18 + 0.22 * dh));
            c.g.icon("delete", del, 15.0, skin.palette.error);
            c.hit(&did, del, Action::NotesDelete(n.id));
        }
        y += row_h;
    }
    c.g.text(&format!("{} note(s) · saved in config.json", notes.len()), Rect::new(left.x + 16.0, left.bottom() - 26.0, left.w - 32.0, 16.0), &skin.ts(9.5, 400, skin.variant()));

    let right = Rect::new(left.right() + 14.0, area.y, area.right() - left.right() - 14.0, area.h);
    c.card(skin, right, skin.r(22.0), skin.card());
    let Some(idx) = sel.filter(|&i| i < notes.len()) else {
        c.g.icon("edit_note", Rect::new(right.cx() - 28.0, right.y + right.h * 0.36 - 28.0, 56.0, 56.0), 48.0, skin.variant().with_alpha(0.5));
        c.g.text("Select a note to view or edit it", Rect::new(right.x + 24.0, right.y + right.h * 0.36 + 34.0, right.w - 48.0, 24.0), &skin.ts(14.0, 500, skin.variant()).align(HAlign::Center));
        if notes.is_empty() {
            let b = Rect::new(right.cx() - 80.0, right.y + right.h * 0.36 + 72.0, 160.0, 38.0);
            c.pill_button(skin, "notes.create", b, "New note", Some("add"), true, Action::NotesAdd);
        }
        return;
    };
    let confirm_del = Rect::new(right.right() - 104.0, right.y + 16.0, 84.0, 30.0);
    let note_id = notes[idx].id;
    c.pill_button(skin, "notes.delete", confirm_del, "Delete", Some("delete"), false, Action::NotesDelete(note_id));
    let title_rect = Rect::new(right.x + 24.0, right.y + 62.0, right.w - 48.0, 46.0);
    let title_focus = ui.focus == Some(TextField::NoteTitle);
    c.text_field(skin, "notes.title", title_rect, &ui.note_title_buf, "Note title", title_focus, TextField::NoteTitle, None, None);
    let body_rect = Rect::new(right.x + 24.0, right.y + 122.0, right.w - 48.0, right.h - 182.0);
    let body_focus = ui.focus == Some(TextField::NoteBody);
    c.g.fill_round(body_rect, skin.r(18.0), skin.palette.surface_container_highest.with_alpha(0.65));
    c.g.stroke_round(body_rect, skin.r(18.0), if body_focus { skin.primary() } else { skin.palette.outline_variant.with_alpha(0.35) }, if body_focus { 2.0 } else { 1.0 });
    let inner = body_rect.inset(16.0);
    if ui.note_body_buf.is_empty() {
        c.g.text("Write your note here…", inner, &skin.ts(13.0, 400, skin.variant().with_alpha(0.65)));
    } else {
        let shown = if body_focus && (c.now / 550) % 2 == 0 { format!("{}|", ui.note_body_buf) } else { ui.note_body_buf.clone() };
        c.g.text(&shown, inner, &skin.ts(13.0, 400, skin.on()).wrap().line_height(20.0).valign(VAlign::Top));
    }
    c.text_hit(body_rect, TextField::NoteBody, "notes.body");
    c.g.text("Click the body to type. Changes save automatically.", Rect::new(right.x + 24.0, right.bottom() - 44.0, right.w - 48.0, 18.0), &skin.ts(10.5, 400, skin.variant()));
    let chars = ui.note_body_buf.chars().count();
    c.g.text(&format!("{} characters", chars), Rect::new(right.right() - 160.0, right.bottom() - 44.0, 136.0, 18.0), &skin.ts(10.5, 500, skin.variant()).align(HAlign::Right));
}
