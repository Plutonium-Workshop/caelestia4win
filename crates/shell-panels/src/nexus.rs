//! Nexus settings: sidebar with search and dynamic-fit page list, plus a
//! renderer for all 22 pages of the settings catalog.

use crate::*;
use shell_core::format as f;
use shell_core::palette::ColorVariant;
use shell_settings as settings;

pub const NEXUS_DEFAULT_W: f32 = 1180.0;
pub const NEXUS_DEFAULT_H: f32 = 760.0;

// ---------------------------------------------------------------------------
// Small layout helpers
// ---------------------------------------------------------------------------

fn toggle_row(c: &mut Canvas, skin: &Skin, x: f32, w: f32, y: &mut f32, id: &str, label: &str, desc: &str, on: bool, action: Action) {
    let desc_h = if desc.is_empty() { 0.0 } else { 30.0 };
    let h = 40.0 + desc_h;
    c.g.text(label, Rect::new(x + 2.0, *y + 2.0, w - 72.0, 22.0), &skin.ts(13.5, 600, skin.on()));
    if !desc.is_empty() {
        c.g.text(desc, Rect::new(x + 2.0, *y + 24.0, w - 74.0, 30.0), &skin.ts(10.5, 400, skin.variant()).wrap().line_height(14.0));
    }
    let sw = Rect::new(x + w - 52.0, *y + (h - 28.0) * 0.5, 48.0, 28.0);
    c.switch(skin, id, sw, on, action.clone());
    c.hit_no_hover(Rect::new(x, *y, w, h), action);
    *y += h + 6.0;
    c.g.fill_rect(Rect::new(x, *y - 3.0, w, 1.0), skin.outline_c().with_alpha(0.25));
}

fn section(c: &mut Canvas, skin: &Skin, x: f32, w: f32, y: &mut f32, title: &str) {
    *y += 8.0;
    c.g.text(&title.to_uppercase(), Rect::new(x + 2.0, *y, w - 4.0, 18.0), &skin.ts(10.5, 700, skin.primary()));
    *y += 24.0;
}

fn chips(c: &mut Canvas, skin: &Skin, x: f32, w: f32, y: &mut f32, label: &str, idprefix: &str, options: &[(String, bool, Action)]) {
    if !label.is_empty() {
        c.g.text(label, Rect::new(x + 2.0, *y, w - 4.0, 20.0), &skin.ts(12.0, 600, skin.variant()));
        *y += 24.0;
    }
    let mut cx = x;
    let mut row_y = *y;
    for (i, (text, selected, action)) in options.iter().enumerate() {
        let tw = c.g.measure_text(text, 12.0, 600, FontFace::Body).0;
        let cw = (tw + 32.0).max(60.0).min(w);
        if cx + cw > x + w && cx > x {
            cx = x;
            row_y += 40.0;
        }
        let r = Rect::new(cx, row_y, cw, 32.0);
        let id = format!("{idprefix}.{i}");
        let hv = c.hover(&id);
        if *selected {
            c.g.fill_round(r, 16.0, skin.primary());
        } else {
            c.g.fill_round(r, 16.0, skin.card_high().mix(skin.palette.on_surface, 0.07 * hv));
            c.g.stroke_round(r, 16.0, skin.outline_c(), 1.0);
        }
        let fg = if *selected { skin.on_primary() } else { skin.on() };
        c.g.text(text, r, &skin.ts(12.0, 600, fg).align(HAlign::Center));
        c.hit(&id, r, action.clone());
        cx += cw + 8.0;
    }
    *y = row_y + 32.0 + 14.0;
}

fn slider_row(c: &mut Canvas, skin: &Skin, x: f32, w: f32, y: &mut f32, id: &str, label: &str, desc: &str, sid: SliderId, value: f32, min: f32, max: f32, display: &str) {
    c.g.text(label, Rect::new(x + 2.0, *y, w - 100.0, 22.0), &skin.ts(13.5, 600, skin.on()));
    c.g.text(display, Rect::new(x + w - 100.0, *y, w - 2.0, 22.0), &skin.ts(12.5, 700, skin.primary()).align(HAlign::Right));
    c.slider(skin, id, Rect::new(x, *y + 24.0, w, 30.0), sid, value, min, max, false);
    *y += 56.0;
    if !desc.is_empty() {
        c.g.text(desc, Rect::new(x + 2.0, *y, w - 4.0, 18.0), &skin.ts(10.5, 400, skin.variant()));
        *y += 18.0;
    }
    *y += 12.0;
}

fn info_card(c: &mut Canvas, skin: &Skin, x: f32, w: f32, y: &mut f32, title: &str, icon: &str, rows: &[(&str, String)]) {
    let h = 46.0 + rows.len() as f32 * 21.0 + 6.0;
    let r = Rect::new(x, *y, w, h);
    c.g.fill_round(r, skin.r(18.0), skin.card_high().with_alpha(0.55 * skin.alpha() + 0.25));
    c.g.stroke_round(r, skin.r(18.0), skin.outline_c(), 1.0);
    c.g.icon(icon, Rect::new(r.x + 14.0, r.y + 13.0, 20.0, 20.0), 18.0, skin.primary());
    c.g.text(title, Rect::new(r.x + 42.0, r.y + 10.0, r.w - 56.0, 24.0), &skin.ts(13.0, 600, skin.on()));
    for (i, (k, v)) in rows.iter().enumerate() {
        let ly = r.y + 42.0 + i as f32 * 21.0;
        c.g.text(k, Rect::new(r.x + 16.0, ly, 170.0, 18.0), &skin.ts(10.5, 500, skin.variant()));
        c.g.text(v, Rect::new(r.x + 186.0, ly, r.w - 202.0, 18.0), &skin.ts(11.0, 500, skin.on()).align(HAlign::Right));
    }
    *y += h + 12.0;
}

fn note(c: &mut Canvas, skin: &Skin, x: f32, w: f32, y: &mut f32, icon: &str, text: &str, color: Color) {
    let inner_w = (w - 36.0).max(80.0);
    let lines = ((text.chars().count() as f32 * 6.3) / inner_w).ceil().max(1.0) as f32;
    let h = lines * 15.0 + 14.0;
    let r = Rect::new(x, *y, w, h);
    c.g.fill_round(r, skin.r(14.0), color.with_alpha(0.09));
    c.g.icon(icon, Rect::new(r.x + 10.0, r.y + 9.0, 18.0, 18.0), 16.0, color);
    c.g.text(text, Rect::new(r.x + 34.0, r.y + 6.0, inner_w, h - 10.0), &skin.ts(11.0, 400, skin.variant()).wrap().line_height(15.0).valign(VAlign::Top));
    *y += h + 12.0;
}

fn accent_swatches(c: &mut Canvas, skin: &Skin, x: f32, w: f32, y: &mut f32, current: &str) {
    const SWATCHES: [(&str, &str); 8] = [
        ("#7171ac", "Caelestia"),
        ("#ebbcba", "Rosé"),
        ("#cba6f7", "Lavender"),
        ("#7aa2f7", "Sky"),
        ("#88c0d0", "Cyan"),
        ("#a7c080", "Green"),
        ("#fabd2f", "Amber"),
        ("#f38ba8", "Coral"),
    ];
    c.g.text("Accent color", Rect::new(x + 2.0, *y, w - 4.0, 20.0), &skin.ts(12.0, 600, skin.variant()));
    *y += 24.0;
    let cell = 64.0f32.min(w / 4.0);
    let cols = ((w / cell).floor() as usize).max(1);
    for (i, (hex, name)) in SWATCHES.iter().enumerate() {
        let col = i % cols;
        let row = i / cols;
        let cx = x + col as f32 * cell + cell * 0.5;
        let cy = *y + row as f32 * 68.0 + 20.0;
        let color = Color::hex(hex).unwrap_or(skin.primary());
        let id = format!("accent.{i}");
        let hv = c.hover(&id);
        let selected = current.eq_ignore_ascii_case(hex);
        if selected {
            c.g.stroke_circle(cx, cy, 20.0 + 2.0, skin.primary(), 2.0);
        }
        c.g.fill_circle(cx, cy, 17.0 + 1.5 * hv, color);
        if selected {
            c.g.icon("check", Rect::new(cx - 11.0, cy - 11.0, 22.0, 22.0), 18.0, if color.luminance() > 0.55 { Color::BLACK } else { Color::WHITE });
        }
        c.g.text(name, Rect::new(cx - cell * 0.5, cy + 22.0, cell, 14.0), &skin.ts(9.5, 500, skin.variant()).align(HAlign::Center));
        c.hit(&id, Rect::new(cx - cell * 0.5, cy - 22.0, cell, 62.0), Action::SetAccent((*hex).into()));
    }
    let rows = ((SWATCHES.len() + cols - 1) / cols) as f32;
    *y += rows * 68.0 + 6.0;
}

fn scheme_chips(c: &mut Canvas, skin: &Skin, data: &AppData, x: f32, w: f32, y: &mut f32) {
    let opts: Vec<(String, bool, Action)> = shell_core::palette::PRESETS
        .iter()
        .map(|p| (p.label.to_string(), data.config.appearance.scheme == p.id && !data.config.appearance.dynamic_colors, Action::SetScheme(p.id.to_string())))
        .collect();
    chips(c, skin, x, w, y, "Scheme preset", "scheme", &opts);
    note(
        c,
        skin,
        x,
        w,
        y,
        "info",
        "Dynamic colors generate a Material 3 palette from the current wallpaper. A preset scheme overrides it until dynamic colors are enabled again or a new wallpaper is chosen.",
        skin.primary(),
    );
}

fn variant_options(current: ColorVariant) -> Vec<(String, bool, Action)> {
    ColorVariant::ALL.iter().map(|v| (v.label().to_string(), *v == current, Action::SetChoice(Choice::ColorVariant, v.id().to_string()))).collect()
}

fn bar_position_options(cur: shell_core::config::BarPosition) -> Vec<(String, bool, Action)> {
    use shell_core::config::BarPosition;
    BarPosition::ALL.iter().map(|p| (p.label().to_string(), *p == cur, Action::SetChoice(Choice::BarPosition, p.label().to_lowercase()))).collect()
}

fn monitor_options(cur: &shell_core::config::MonitorMode) -> Vec<(String, bool, Action)> {
    use shell_core::config::MonitorMode;
    let is_all = matches!(cur, MonitorMode::All);
    vec![("Primary".into(), !is_all, Action::SetChoice(Choice::BarMonitor, "primary".into())), ("All monitors".into(), is_all, Action::SetChoice(Choice::BarMonitor, "all".into()))]
}

// ---------------------------------------------------------------------------
// Main entry
// ---------------------------------------------------------------------------

pub fn draw_nexus(c: &mut Canvas, data: &AppData, ui: &UiState) {
    let skin = Skin::new(data);
    let w = c.g.width;
    let h = c.g.height;

    // Left sidebar.
    let side_w = 244.0f32.min(w * 0.32);
    let side = Rect::new(12.0, 12.0, side_w, h - 24.0);
    c.g.fill_round(side, 26.0, skin.panel());
    c.g.stroke_round(side, 26.0, skin.outline_c(), 1.0);
    let logo = Rect::new(side.x + 16.0, side.y + 16.0, 38.0, 38.0);
    c.g.gradient_round(logo, 13.0, skin.palette.primary, skin.palette.tertiary, true);
    c.g.icon("nights_stay", logo, 23.0, skin.on_primary());
    c.g.text("Nexus", Rect::new(logo.right() + 10.0, side.y + 14.0, side.w - 70.0, 24.0), &skin.ts(19.0, 600, skin.on()));
    c.g.text("Caelestia4Win settings", Rect::new(logo.right() + 10.0, side.y + 36.0, side.w - 70.0, 16.0), &skin.ts(9.5, 500, skin.variant()));

    let search = Rect::new(side.x + 12.0, side.y + 66.0, side.w - 24.0, 40.0);
    let search_focus = ui.focus == Some(TextField::NexusSearch);
    c.text_field(&skin, "nexus.search", search, &ui.nexus_search, "Search settings…", search_focus, TextField::NexusSearch, Some("search"), None);

    let list = Rect::new(side.x + 8.0, search.bottom() + 10.0, side.w - 16.0, side.bottom() - search.bottom() - 40.0);
    c.g.push_clip(list);
    let filtered = settings::search(&ui.nexus_search);
    let active_id = if settings::page(&ui.nexus_page).is_some() { ui.nexus_page.clone() } else { "wallpaper".into() };
    if filtered.is_empty() {
        c.g.icon("search_off", Rect::new(list.cx() - 20.0, list.y + 34.0, 40.0, 40.0), 34.0, skin.variant().with_alpha(0.5));
        c.g.text("No settings match", Rect::new(list.x, list.y + 84.0, list.w, 20.0), &skin.ts(12.0, 500, skin.variant()).align(HAlign::Center));
    } else {
        let mut y = list.y + 2.0;
        let mut last_group = "";
        let mut overflow = 0usize;
        // Dynamic fit: shrink rows and group headers just enough that every
        // page of the catalog fits without scrolling when the list is unfiltered.
        let groups = filtered.iter().filter(|p| {
            let first = filtered.iter().position(|q| q.group == p.group).unwrap_or(0);
            std::ptr::eq(&filtered[first], *p)
        }).count();
        let units = filtered.len() as f32 + groups as f32 * 0.72;
        let row_h = ((list.h - 6.0) / units.max(1.0)).clamp(21.0, 34.0);
        let group_h_fit = row_h * 0.72;
        let mut visible_ids: Vec<String> = Vec::new();
        for p in &filtered {
            let group_h = if p.group != last_group { group_h_fit } else { 0.0 };
            if y + group_h + row_h > list.bottom() - 2.0 {
                overflow += 1;
                continue;
            }
            if p.group != last_group {
                last_group = p.group;
                c.g.text(&p.group.to_uppercase(), Rect::new(list.x + 8.0, y, list.w - 16.0, group_h_fit), &skin.ts(9.0, 700, skin.variant()));
                y += group_h;
            }
            let r = Rect::new(list.x, y, list.w, row_h - 2.0);
            let id = format!("nexus.page.{}", p.id);
            let hv = c.hover(&id);
            let active = p.id == active_id;
            if active {
                c.g.fill_round(r, 16.0, skin.primary());
            } else if hv > 0.01 {
                c.g.fill_round(r, 16.0, skin.palette.on_surface.with_alpha(0.09 * hv));
            }
            let fg = if active { skin.on_primary() } else { skin.on().mix(skin.primary(), 0.3 + 0.4 * hv) };
            let isz = (row_h - 6.0).clamp(14.0, 18.0);
            c.g.icon(p.icon, Rect::new(r.x + 10.0, r.cy() - isz * 0.5 - 1.0, isz + 2.0, isz + 2.0), isz, fg);
            c.g.text(p.title, Rect::new(r.x + 38.0, r.y, r.w - 46.0, r.h), &skin.ts(11.5, if active { 600 } else { 500 }, fg));
            c.hit(&id, r, Action::NexusPage(p.id.to_string()));
            visible_ids.push(p.id.to_string());
            y += row_h;
        }
        if overflow > 0 {
            c.g.text(&format!("+{overflow} more · search to narrow the list"), Rect::new(list.x, list.bottom() - 20.0, list.w, 16.0), &skin.ts(9.5, 500, skin.variant()).align(HAlign::Center));
        }
    }
    c.g.pop_clip();
    c.g.text("Ctrl+Alt+S toggles Nexus · Esc closes", Rect::new(side.x + 16.0, side.bottom() - 22.0, side.w - 32.0, 14.0), &skin.ts(9.0, 400, skin.variant().with_alpha(0.75)));

    // Content panel.
    let cx0 = side.right() + 12.0;
    let content = Rect::new(cx0, 12.0, w - cx0 - 12.0, h - 24.0);
    c.g.fill_round(content, 26.0, skin.panel());
    c.g.stroke_round(content, 26.0, skin.outline_c(), 1.0);

    let page = settings::page(&active_id).unwrap_or(settings::PAGES[0]);
    let icon_tile = Rect::new(content.x + 22.0, content.y + 18.0, 48.0, 48.0);
    c.g.fill_round(icon_tile, 15.0, skin.primary().with_alpha(0.16));
    c.g.icon(page.icon, icon_tile, 28.0, skin.primary());
    c.g.text(page.title, Rect::new(icon_tile.right() + 14.0, content.y + 16.0, content.w - 110.0, 30.0), &skin.ts(22.0, 600, skin.on()));
    c.g.text(page.description, Rect::new(icon_tile.right() + 14.0, content.y + 46.0, content.w - 110.0, 22.0), &skin.ts(11.5, 400, skin.variant()));
    // Page indicator top-right.
    let idx = settings::PAGES.iter().position(|p| p.id == page.id).unwrap_or(0);
    c.g.text(&format!("{} / {}", idx + 1, settings::PAGES.len()), Rect::new(content.right() - 80.0, content.y + 20.0, 60.0, 18.0), &skin.ts(10.5, 600, skin.variant()).align(HAlign::Right));
    let divider_y = content.y + 82.0;
    c.g.fill_rect(Rect::new(content.x + 20.0, divider_y, content.w - 40.0, 1.0), skin.outline_c().with_alpha(0.45));

    let view = Rect::new(content.x + 24.0, divider_y + 10.0, content.w - 48.0, content.bottom() - divider_y - 26.0);
    c.g.push_clip(view);
    let hit_start = c.hits.len();
    let x = view.x;
    let cw = view.w;
    let mut y = view.y - ui.nexus_scroll + 2.0;

    draw_page(c, &skin, data, ui, page.id, x, cw, &mut y);

    let y_end = y;
    // Remove hits that scrolled outside the visible viewport.
    let mut i = hit_start;
    while i < c.hits.len() {
        let r = c.hits[i].rect;
        if r.y + r.h <= view.y + 1.0 || r.y >= view.bottom() - 1.0 {
            c.hits.remove(i);
        } else {
            i += 1;
        }
    }
    c.g.pop_clip();
    c.scroll_content_h = (y_end - view.y + 24.0).max(0.0);
    c.scroll_view_h = view.h;

    // Notice toast.
    if let Some((msg, at)) = &ui.nexus_notice {
        if c.now.saturating_sub(*at) < 3600 {
            let tw = (c.g.measure_text(msg, 12.0, 600, FontFace::Body).0 + 48.0).min(content.w - 40.0);
            let r = Rect::new(content.cx() - tw * 0.5, content.bottom() - 58.0, tw, 38.0);
            c.shadow_round(&skin, r, 19.0);
            c.g.fill_round(r, 19.0, skin.palette.inverse_surface);
            c.g.icon("check_circle", Rect::new(r.x + 14.0, r.cy() - 10.0, 20.0, 20.0), 18.0, skin.palette.inverse_primary);
            c.g.text(msg, Rect::new(r.x + 40.0, r.y, r.w - 52.0, r.h), &skin.ts(12.0, 600, skin.palette.inverse_on_surface));
        }
    }
}

// ---------------------------------------------------------------------------
// Pages
// ---------------------------------------------------------------------------

fn draw_wallpaper(c: &mut Canvas, skin: &Skin, data: &AppData, _ui: &UiState, x: f32, w: f32, y: &mut f32) {
    let cfg = &data.config;
    section(c, skin, x, w, y, "Current wallpaper");
    let preview_h = (w * 0.34).clamp(160.0, 290.0);
    let pv = Rect::new(x, *y, w, preview_h);
    if let Some(img) = &data.wallpaper {
        c.g.image_cover("nexus.wp.preview", img, pv, 20.0, true, 0.85);
    } else {
        c.g.gradient_round(pv, 20.0, skin.palette.primary, skin.palette.tertiary, true);
        c.g.icon("wallpaper", Rect::new(pv.cx() - 28.0, pv.cy() - 40.0, 56.0, 56.0), 48.0, skin.on_primary().with_alpha(0.85));
    }
    c.g.stroke_round(pv, 20.0, skin.outline_c(), 1.0);
    let name = if data.current_wallpaper_name.is_empty() { "No wallpaper".to_string() } else { data.current_wallpaper_name.clone() };
    let nw = c.g.measure_text(&name, 12.5, 600, FontFace::Body).0;
    let chip = Rect::new(pv.x + 14.0, pv.bottom() - 40.0, (nw + 32.0).min(pv.w - 28.0), 28.0);
    c.g.fill_round(chip, 14.0, skin.palette.inverse_surface.with_alpha(0.82));
    c.g.icon("image", Rect::new(chip.x + 8.0, chip.cy() - 8.0, 16.0, 16.0), 14.0, skin.palette.inverse_on_surface);
    c.g.text(&name, Rect::new(chip.x + 28.0, chip.y, chip.w - 36.0, chip.h), &skin.ts(11.5, 600, skin.palette.inverse_on_surface));
    *y += preview_h + 12.0;

    let gap = 8.0;
    let bw = (w - gap * 3.0) / 4.0;
    let labels: [(&str, &str, Action); 4] = [
        ("Browse file", "file_open", Action::BrowseWallpaper),
        ("Set folder", "folder", Action::BrowseWallpaperDir),
        ("Rescan", "refresh", Action::RescanWallpapers),
        ("Open folder", "folder_open", Action::OpenWallpaperFolder),
    ];
    for (i, (label, icon, action)) in labels.iter().enumerate() {
        let r = Rect::new(x + i as f32 * (bw + gap), *y, bw, 38.0);
        c.pill_button(skin, &format!("wp.btn.{i}"), r, label, Some(icon), i == 0, action.clone());
    }
    *y += 48.0;

    info_card(c, skin, x, w, y, "Wallpaper state", "wallpaper", &[
        ("Current file", if data.current_wallpaper_path.is_empty() { "Bundled artwork".into() } else { data.current_wallpaper_path.clone() }),
        ("Folder", if data.wallpaper_dir_display.is_empty() { "Not scanned yet".into() } else { data.wallpaper_dir_display.clone() }),
        ("Images found", format!("{}", data.wallpapers.len())),
        ("Slideshow", if cfg.wallpaper.slideshow { format!("Every {} min", cfg.wallpaper.slideshow_minutes) } else { "Off".into() }),
    ]);
    note(c, skin, x, w, y, "info", "Supported formats: PNG, JPEG, WebP and BMP. The folder defaults to Pictures\\Wallpapers. Dynamic colors extract a seed from each new wallpaper and animate the palette to the new Material colors.", skin.primary());

    section(c, skin, x, w, y, "All wallpapers");
    let cols = if w < 760.0 { 3 } else { 4 };
    let g = 12.0;
    let cell = (w - g * (cols as f32 - 1.0)) / cols as f32;
    let thumb_h = (cell * 0.60).max(56.0);
    let tile_h = thumb_h + 28.0;
    if data.wallpapers.is_empty() {
        c.g.text("No images found yet. Use 'Set folder' to choose a wallpaper directory, then 'Rescan'.", Rect::new(x + 2.0, *y, w - 4.0, 34.0), &skin.ts(11.5, 500, skin.variant()).wrap());
        *y += 40.0;
    }
    for (i, wp) in data.wallpapers.iter().enumerate() {
        let r = Rect::new(x + (i % cols) as f32 * (cell + g), *y + (i / cols) as f32 * (tile_h + g), cell, tile_h);
        let id = format!("wp.tile.{i}");
        let hv = c.hover(&id);
        let tr = Rect::new(r.x, r.y, r.w, thumb_h);
        if let Some(t) = &wp.thumb {
            c.g.image_cover(&format!("nexus.wp.thumb.{i}"), t, tr, 14.0, true, 0.85);
        } else {
            c.g.fill_round(tr, 14.0, skin.card_high());
            c.g.icon("image", Rect::new(tr.cx() - 18.0, tr.cy() - 18.0, 36.0, 36.0), 30.0, skin.variant());
        }
        c.g.fill_round(tr, 14.0, skin.palette.on_surface.with_alpha(0.10 * hv));
        let selected = !data.current_wallpaper_path.is_empty() && wp.path == data.current_wallpaper_path;
        c.g.stroke_round(tr, 14.0, if selected { skin.primary() } else { skin.outline_c() }, if selected { 2.5 } else { 1.0 });
        if selected {
            c.g.fill_circle(tr.right() - 16.0, tr.y + 16.0, 10.0, skin.primary());
            c.g.icon("check", Rect::new(tr.right() - 24.0, tr.y + 8.0, 16.0, 16.0), 13.0, skin.on_primary());
        }
        c.g.text(&wp.name, Rect::new(r.x + 2.0, tr.bottom() + 6.0, r.w - 4.0, 18.0), &skin.ts(11.0, if selected { 600 } else { 500 }, if selected { skin.primary() } else { skin.on() }));
        c.hit(&id, r, Action::SetWallpaper(wp.path.clone()));
    }
    if !data.wallpapers.is_empty() {
        let rows = (data.wallpapers.len() + cols - 1) / cols;
        *y += rows as f32 * (tile_h + g) + 4.0;
    }

    section(c, skin, x, w, y, "Slideshow");
    toggle_row(c, skin, x, w, y, "wp.slideshow", "Wallpaper slideshow", "Rotate through the wallpapers in the current folder. Each change cross-fades and updates the Material palette.", cfg.wallpaper.slideshow, Action::SetFlag(Flag::WallpaperSlideshow, !cfg.wallpaper.slideshow));
    slider_row(c, skin, x, w, y, "wp.minutes", "Interval", "Minutes between wallpaper changes.", SliderId::SlideMinutes, cfg.wallpaper.slideshow_minutes as f32, 5.0, 240.0, &format!("{} min", cfg.wallpaper.slideshow_minutes));
}

#[allow(clippy::too_many_arguments)]
fn draw_page(c: &mut Canvas, skin: &Skin, data: &AppData, ui: &UiState, page: &str, x: f32, w: f32, y: &mut f32) {
    let cfg = &data.config;
    match page {
        "wallpaper" => draw_wallpaper(c, skin, data, ui, x, w, y),
        "appearance" => {
            section(c, skin, x, w, y, "Mode");
            let mode_opts = vec![("Dark".to_string(), cfg.appearance.dark(), Action::SetChoice(Choice::AppMode, "dark".into())), ("Light".to_string(), !cfg.appearance.dark(), Action::SetChoice(Choice::AppMode, "light".into()))];
            chips(c, skin, x, w, y, "Appearance mode", "mode", &mode_opts);
            section(c, skin, x, w, y, "Dynamic colors");
            toggle_row(c, skin, x, w, y, "ap.dynamic", "Dynamic colors", "Extract a seed color from the wallpaper and generate a Material 3 palette.", cfg.appearance.dynamic_colors, Action::SetFlag(Flag::DynamicColors, !cfg.appearance.dynamic_colors));
            toggle_row(c, skin, x, w, y, "ap.accent_wall", "Accent from wallpaper", "Use the extracted wallpaper seed as the accent color. Turn off to keep your chosen accent.", cfg.appearance.accent_from_wallpaper, Action::SetFlag(Flag::AccentFromWallpaper, !cfg.appearance.accent_from_wallpaper));
            accent_swatches(c, skin, x, w, y, &cfg.appearance.accent);
            scheme_chips(c, skin, data, x, w, y);
            section(c, skin, x, w, y, "Shape & density");
            slider_row(c, skin, x, w, y, "ap.round", "Rounding scale", "Scales the corner radius of every panel, card and button.", SliderId::RoundingScale, cfg.appearance.rounding_scale, 0.5, 1.6, &format!("{:.2}×", cfg.appearance.rounding_scale));
            slider_row(c, skin, x, w, y, "ap.spacing", "Spacing scale", "Scales padding and gaps inside the shell panels.", SliderId::SpacingScale, cfg.appearance.spacing_scale, 0.75, 1.4, &format!("{:.2}×", cfg.appearance.spacing_scale));
            section(c, skin, x, w, y, "Palette preview");
            let swatches = [("Primary", data.palette.primary), ("Secondary", data.palette.secondary), ("Tertiary", data.palette.tertiary), ("Surface", data.palette.surface_container), ("Error", data.palette.error), ("Success", data.palette.success)];
            let cell = (w - 10.0 * 2.0) / 3.0;
            for (i, (name, col)) in swatches.iter().enumerate() {
                let r = Rect::new(x + (i % 3) as f32 * (cell + 10.0), *y + (i / 3) as f32 * 74.0, cell, 66.0);
                c.g.fill_round(r, 16.0, *col);
                c.g.stroke_round(r, 16.0, skin.outline_c(), 1.0);
                let fg = if col.luminance() > 0.55 { Color::BLACK } else { Color::WHITE };
                c.g.text(name, Rect::new(r.x + 10.0, r.y + 8.0, r.w - 20.0, 18.0), &skin.ts(11.0, 600, fg));
                c.g.text(&col.to_hex(), Rect::new(r.x + 10.0, r.y + 28.0, r.w - 20.0, 18.0), &skin.ts(10.0, 500, fg.with_alpha(0.8)).font(FontFace::Mono));
            }
            *y += 74.0 * 2.0 + 8.0;
        }
        "colors" => {
            section(c, skin, x, w, y, "Material palette");
            note(c, skin, x, w, y, "palette", "These are the live Material 3 color roles. Dynamic colors derive them from the wallpaper; the scheme preset and accent change the seed.", skin.primary());
            let roles: Vec<(&str, Color)> = vec![
                ("primary", data.palette.primary),
                ("on_primary", data.palette.on_primary),
                ("primary_container", data.palette.primary_container),
                ("on_primary_container", data.palette.on_primary_container),
                ("secondary", data.palette.secondary),
                ("secondary_container", data.palette.secondary_container),
                ("tertiary", data.palette.tertiary),
                ("tertiary_container", data.palette.tertiary_container),
                ("error", data.palette.error),
                ("success", data.palette.success),
                ("surface_container", data.palette.surface_container),
                ("surface_container_high", data.palette.surface_container_high),
                ("surface_container_highest", data.palette.surface_container_highest),
                ("on_surface", data.palette.on_surface),
                ("outline", data.palette.outline),
                ("outline_variant", data.palette.outline_variant),
            ];
            let cols = 2usize;
            let cell = (w - 12.0) / cols as f32;
            for (i, (name, col)) in roles.iter().enumerate() {
                let r = Rect::new(x + (i % cols) as f32 * (cell + 12.0), *y + (i / cols) as f32 * 62.0, cell, 54.0);
                c.g.fill_round(r, 14.0, skin.card_high().with_alpha(0.5));
                c.g.fill_round(Rect::new(r.x + 8.0, r.y + 8.0, 38.0, 38.0), 11.0, *col);
                c.g.stroke_round(Rect::new(r.x + 8.0, r.y + 8.0, 38.0, 38.0), 11.0, skin.outline_c(), 1.0);
                c.g.text(name, Rect::new(r.x + 56.0, r.y + 8.0, r.w - 64.0, 18.0), &skin.ts(11.0, 600, skin.on()));
                c.g.text(&col.to_hex(), Rect::new(r.x + 56.0, r.y + 27.0, r.w - 64.0, 16.0), &skin.ts(10.0, 500, skin.variant()).font(FontFace::Mono));
            }
            *y += ((roles.len() + cols - 1) / cols) as f32 * 62.0 + 12.0;
            section(c, skin, x, w, y, "Color variant");
            chips(c, skin, x, w, y, "", "variant", &variant_options(cfg.appearance.variant));
            section(c, skin, x, w, y, "Seed");
            accent_swatches(c, skin, x, w, y, &cfg.appearance.accent);
            scheme_chips(c, skin, data, x, w, y);
            toggle_row(c, skin, x, w, y, "colors.dynamic", "Dynamic colors", "Generate the palette from the current wallpaper.", cfg.appearance.dynamic_colors, Action::SetFlag(Flag::DynamicColors, !cfg.appearance.dynamic_colors));
            toggle_row(c, skin, x, w, y, "colors.accent_wall", "Accent from wallpaper", "Extract the accent from the wallpaper seed.", cfg.appearance.accent_from_wallpaper, Action::SetFlag(Flag::AccentFromWallpaper, !cfg.appearance.accent_from_wallpaper));
        }
        "typography" => {
            section(c, skin, x, w, y, "Font");
            let families = ["Google Sans Flex", "Segoe UI", "Bahnschrift", "Consolas"];
            let opts: Vec<(String, bool, Action)> = families.iter().map(|n| (n.to_string(), cfg.appearance.font_family.eq_ignore_ascii_case(n), Action::SetChoice(Choice::FontFamily, n.to_string()))).collect();
            chips(c, skin, x, w, y, "Font family", "font", &opts);
            note(c, skin, x, w, y, "info", "Google Sans Flex is bundled with the shell for Latin text. Symbols use Material Symbols Rounded; other scripts fall back to Segoe UI. Consolas renders body text in a monospace face.", skin.primary());
            slider_row(c, skin, x, w, y, "ty.scale", "Font scale", "Scales all text in panels, cards and widgets.", SliderId::FontScale, cfg.appearance.font_scale, 0.8, 1.4, &format!("{:.2}×", cfg.appearance.font_scale));
            section(c, skin, x, w, y, "Clock");
            toggle_row(c, skin, x, w, y, "ty.24h", "24-hour clock", "Show the clock in 24-hour format instead of AM/PM.", cfg.appearance.clock_24h, Action::SetFlag(Flag::Clock24h, !cfg.appearance.clock_24h));
            toggle_row(c, skin, x, w, y, "ty.sec", "Show seconds", "Display seconds in the bar and dashboard clock.", cfg.appearance.show_seconds, Action::SetFlag(Flag::ShowSeconds, !cfg.appearance.show_seconds));
            section(c, skin, x, w, y, "Preview");
            let card = Rect::new(x, *y, w, 122.0);
            c.g.fill_round(card, 18.0, skin.card_high().with_alpha(0.55));
            c.g.stroke_round(card, 18.0, skin.outline_c(), 1.0);
            let scale = cfg.appearance.font_scale;
            c.g.icon("text_fields", Rect::new(card.x + 16.0, card.y + 16.0, 30.0, 30.0), 26.0, skin.primary());
            c.g.text("Caelestia for Windows", Rect::new(card.x + 58.0, card.y + 12.0, card.w - 74.0, 34.0), &skin.ts(22.0 * scale, 600, skin.on()));
            c.g.text("The quick brown fox jumps over the lazy dog. 0123456789", Rect::new(card.x + 16.0, card.y + 54.0, card.w - 32.0, 24.0), &skin.ts(13.0 * scale, 400, skin.on()));
            c.g.text("Secondary text and captions use the on-surface-variant role.", Rect::new(card.x + 16.0, card.y + 82.0, card.w - 32.0, 22.0), &skin.ts(11.0 * scale, 400, skin.variant()));
            *y += 134.0;
        }
        "animations" => {
            section(c, skin, x, w, y, "Motion");
            toggle_row(c, skin, x, w, y, "an.enabled", "Animations", "Animate panels, hovers, the dock magnification and workspace switches with Caelestia easing curves.", cfg.appearance.animations, Action::SetFlag(Flag::Animations, !cfg.appearance.animations));
            toggle_row(c, skin, x, w, y, "an.reduced", "Reduced motion", "Shorten or disable motion for accessibility. Overrides the animation speed while active.", cfg.appearance.reduced_motion, Action::SetFlag(Flag::ReducedMotion, !cfg.appearance.reduced_motion));
            slider_row(c, skin, x, w, y, "an.scale", "Animation speed", "Scales all animation durations. Smaller values are faster.", SliderId::AnimationScale, cfg.appearance.animation_scale, 0.25, 2.0, &format!("{:.2}×", cfg.appearance.animation_scale));
            note(c, skin, x, w, y, "info", "Caelestia uses Material 3 emphasized deceleration (200 ms for hovers, 400 ms for panels, 600–1000 ms for large transitions).", skin.primary());
            let demo = Rect::new(x, *y, w, 86.0);
            c.g.fill_round(demo, 18.0, skin.card_high().with_alpha(0.55));
            c.g.text("Easing preview", Rect::new(demo.x + 16.0, demo.y + 10.0, 200.0, 18.0), &skin.ts(11.0, 600, skin.variant()));
            for (i, (name, ease_fn)) in [("Standard", Easing::Standard), ("Emphasized decel", Easing::EmphasizedDecel), ("Emphasized accel", Easing::EmphasizedAccel)].iter().enumerate() {
                let phase = ((c.now as f32 / (1400.0 * cfg.appearance.animation_scale.max(0.25))) + i as f32 * 0.3) % 1.0;
                let t = ease_fn.sample(phase);
                let tx = demo.x + 20.0 + t * (demo.w - 80.0);
                let tr = Rect::new(tx, demo.y + 34.0 + i as f32 * 15.0 - 5.0, 36.0, 10.0);
                let _ = name;
                c.g.fill_round(tr, 5.0, [skin.palette.primary, skin.palette.secondary, skin.palette.tertiary][i]);
            }
            *y += 98.0;
        }
        "transparency" => {
            section(c, skin, x, w, y, "Surface opacity");
            slider_row(c, skin, x, w, y, "tr.alpha", "Transparency", "Controls how strongly panel surfaces blend with the wallpaper behind them. 92% matches Caelestia's default glass look.", SliderId::Transparency, cfg.appearance.transparency, 0.4, 1.0, &format!("{:.0}%", cfg.appearance.transparency * 100.0));
            note(c, skin, x, w, y, "info", "Panels use per-pixel alpha on DirectComposition swap chains, so the desktop shows through the rounded card shapes. The overview uses a blurred desktop capture instead.", skin.primary());
            let preview = Rect::new(x, *y, w, 170.0);
            if let Some(wp) = &data.wallpaper {
                c.g.image_cover("nexus.transparency.wp", wp, preview, 20.0, true, 0.9);
            } else {
                c.g.gradient_round(preview, 20.0, skin.palette.primary, skin.palette.tertiary, true);
            }
            let inner = preview.inset(28.0);
            c.g.fill_round(inner, 18.0, skin.palette.surface_container_low.with_alpha(cfg.appearance.transparency));
            c.g.stroke_round(inner, 18.0, skin.outline_c(), 1.0);
            c.g.text("Panel preview", Rect::new(inner.x + 18.0, inner.y + 14.0, inner.w - 36.0, 26.0), &skin.ts(16.0, 600, skin.on()));
            c.g.text(&format!("surface_container_low @ {:.0}% alpha", cfg.appearance.transparency * 100.0), Rect::new(inner.x + 18.0, inner.y + 42.0, inner.w - 36.0, 20.0), &skin.ts(11.0, 400, skin.variant()));
            *y += 182.0;
        }
        "panels" => {
            section(c, skin, x, w, y, "Panels");
            toggle_row(c, skin, x, w, y, "pn.dash", "Dashboard", "Top-center tabbed dashboard with Dashboard, Media, Performance, Calendar and Notes tabs.", cfg.dashboard.enabled, Action::SetFlag(Flag::DashboardEnabled, !cfg.dashboard.enabled));
            toggle_row(c, skin, x, w, y, "pn.side", "Sidebar", "Right-side sidebar with Notifications, Clipboard and quick Controls.", cfg.sidebar.enabled, Action::SetFlag(Flag::SidebarEnabled, !cfg.sidebar.enabled));
            toggle_row(c, skin, x, w, y, "pn.osd", "On-screen display", "Volume, brightness and notification toast popups.", cfg.osd.enabled, Action::SetFlag(Flag::OsdEnabled, !cfg.osd.enabled));
            toggle_row(c, skin, x, w, y, "pn.osd_vol", "OSD for volume", "Show the volume card when the output volume changes.", cfg.osd.show_volume, Action::SetFlag(Flag::OsdShowVolume, !cfg.osd.show_volume));
            toggle_row(c, skin, x, w, y, "pn.osd_bri", "OSD for brightness", "Show the brightness card when the brightness changes.", cfg.osd.show_brightness, Action::SetFlag(Flag::OsdShowBrightness, !cfg.osd.show_brightness));
            section(c, skin, x, w, y, "Open panels");
            let half = (w - 10.0) / 2.0;
            let b1 = Rect::new(x, *y, half, 38.0);
            let b2 = Rect::new(x + half + 10.0, *y, half, 38.0);
            c.pill_button(skin, "pn.open_launcher", b1, "Launcher", Some("search"), false, Action::OpenPanel(Panel::Launcher));
            c.pill_button(skin, "pn.open_dash", b2, "Dashboard", Some("space_dashboard"), false, Action::OpenPanel(Panel::Dashboard));
            *y += 48.0;
            let b3 = Rect::new(x, *y, half, 38.0);
            let b4 = Rect::new(x + half + 10.0, *y, half, 38.0);
            c.pill_button(skin, "pn.open_sidebar", b3, "Sidebar", Some("view_sidebar"), false, Action::OpenPanel(Panel::Sidebar));
            c.pill_button(skin, "pn.open_overview", b4, "Overview", Some("grid_view"), false, Action::OpenPanel(Panel::Overview));
            *y += 48.0;
            let b5 = Rect::new(x, *y, half, 38.0);
            let b6 = Rect::new(x + half + 10.0, *y, half, 38.0);
            c.pill_button(skin, "pn.open_session", b5, "Session menu", Some("power_settings_new"), false, Action::OpenPanel(Panel::Session));
            c.pill_button(skin, "pn.open_emoji", b6, "Emoji picker", Some("mood"), false, Action::OpenPanel(Panel::Emoji));
            *y += 48.0;
            let b7 = Rect::new(x, *y, half, 38.0);
            let b8 = Rect::new(x + half + 10.0, *y, half, 38.0);
            c.pill_button(skin, "pn.open_lock", b7, "Lock dashboard", Some("lock"), false, Action::OpenPanel(Panel::Lock));
            c.pill_button(skin, "pn.edit_widgets", b8, "Widget edit mode", Some("edit"), cfg.widgets.edit_mode, Action::SetFlag(Flag::WidgetsEditMode, !cfg.widgets.edit_mode));
            *y += 48.0;
        }
        "bar" => {
            section(c, skin, x, w, y, "Position & monitor");
            chips(c, skin, x, w, y, "Bar edge", "bar_pos", &bar_position_options(cfg.bar.position));
            chips(c, skin, x, w, y, "Monitors", "bar_mon", &monitor_options(&cfg.bar.monitor_mode));
            slider_row(c, skin, x, w, y, "bar.margin", "Margin", "Distance in logical pixels between the bar and the screen edge.", SliderId::BarMargin, cfg.bar.margin, 0.0, 40.0, &format!("{:.0} px", cfg.bar.margin));
            section(c, skin, x, w, y, "Visibility & components");
            toggle_row(c, skin, x, w, y, "bar.enabled", "Enable bar", "Show the Caelestia bar on the selected monitor(s).", cfg.bar.enabled, Action::SetFlag(Flag::BarEnabled, !cfg.bar.enabled));
            toggle_row(c, skin, x, w, y, "bar.autohide", "Auto-hide", "Hide the bar until the pointer touches its screen edge.", cfg.bar.auto_hide, Action::SetFlag(Flag::BarAutoHide, !cfg.bar.auto_hide));
            toggle_row(c, skin, x, w, y, "bar.logo", "Logo", "Show the Caelestia logo at the start of the bar.", cfg.bar.show_logo, Action::SetFlag(Flag::BarShowLogo, !cfg.bar.show_logo));
            toggle_row(c, skin, x, w, y, "bar.ws", "Workspaces", "Show virtual desktop pills.", cfg.bar.show_workspaces, Action::SetFlag(Flag::BarShowWorkspaces, !cfg.bar.show_workspaces));
            toggle_row(c, skin, x, w, y, "bar.active", "Active window title", "Show the title and icon of the focused window.", cfg.bar.show_active_window, Action::SetFlag(Flag::BarShowActiveWindow, !cfg.bar.show_active_window));
            toggle_row(c, skin, x, w, y, "bar.clock", "Clock", "Show the clock in the bar.", cfg.bar.show_clock, Action::SetFlag(Flag::BarShowClock, !cfg.bar.show_clock));
            toggle_row(c, skin, x, w, y, "bar.status", "Status icons", "Show Wi-Fi, audio and battery icons.", cfg.bar.show_status_icons, Action::SetFlag(Flag::BarShowStatusIcons, !cfg.bar.show_status_icons));
            toggle_row(c, skin, x, w, y, "bar.tools", "Tool buttons", "Show launcher, dashboard and power buttons.", cfg.bar.show_tools, Action::SetFlag(Flag::BarShowTools, !cfg.bar.show_tools));
            toggle_row(c, skin, x, w, y, "bar.power", "Power button", "Show the session/power button.", cfg.bar.show_power, Action::SetFlag(Flag::BarShowPower, !cfg.bar.show_power));
            toggle_row(c, skin, x, w, y, "bar.battery", "Battery indicator", "Show the battery percentage when a battery is present.", cfg.bar.show_battery, Action::SetFlag(Flag::BarShowBattery, !cfg.bar.show_battery));
            toggle_row(c, skin, x, w, y, "bar.media", "Media button", "Show a now-playing button that opens the dashboard media tab.", cfg.bar.show_media_button, Action::SetFlag(Flag::BarShowMedia, !cfg.bar.show_media_button));
        }
        "dock" => {
            section(c, skin, x, w, y, "Dock");
            toggle_row(c, skin, x, w, y, "dk.enabled", "Enable dock", "Floating bottom dock with pinned, favorite and recent apps plus running windows.", cfg.dock.enabled, Action::SetFlag(Flag::DockEnabled, !cfg.dock.enabled));
            toggle_row(c, skin, x, w, y, "dk.mag", "Magnification", "Enlarge icons near the pointer with a smooth Caelestia-style magnify curve.", cfg.dock.magnify, Action::SetFlag(Flag::DockMagnify, !cfg.dock.magnify));
            toggle_row(c, skin, x, w, y, "dk.hide", "Auto-hide", "Show the dock only when the pointer approaches the bottom edge.", cfg.dock.auto_hide, Action::SetFlag(Flag::DockAutoHide, !cfg.dock.auto_hide));
            slider_row(c, skin, x, w, y, "dk.size", "Icon size", "Base icon size in logical pixels before magnification.", SliderId::DockIconSize, cfg.dock.icon_size, 32.0, 64.0, &format!("{:.0} px", cfg.dock.icon_size));
            let dock_all = matches!(cfg.dock.monitor_mode, shell_core::config::MonitorMode::All);
            let mon_opts: Vec<(String, bool, Action)> = vec![
                ("Primary".to_string(), !dock_all, Action::SetChoice(Choice::DockMonitor, "primary".into())),
                ("All monitors".to_string(), dock_all, Action::SetChoice(Choice::DockMonitor, "all".into())),
            ];
            chips(c, skin, x, w, y, "Monitors", "dock_mon", &mon_opts);
            section(c, skin, x, w, y, "Pinned apps");
            note(c, skin, x, w, y, "info", "Pinned apps always appear in the dock. Favorites and recently used apps fill the remaining slots, and running windows are appended automatically.", skin.primary());
            let mut count = 0;
            for app in data.apps.iter().take(18) {
                let pinned = cfg.dock.pinned.contains(&app.id);
                let r = Rect::new(x, *y, w, 44.0);
                c.g.fill_round(r, 14.0, skin.card_high().with_alpha(0.45));
                let icon = Rect::new(r.x + 8.0, r.y + 7.0, 30.0, 30.0);
                let key = format!("nexus.dock.icon.{}", app.id);
                c.app_tile(skin, icon, &app.name, app.icon.as_ref(), &key, 9.0);
                c.g.text(&app.name, Rect::new(icon.right() + 10.0, r.y, r.w - 190.0, r.h), &skin.ts(12.5, 500, skin.on()));
                let b = Rect::new(r.right() - 96.0, r.y + 7.0, 88.0, 30.0);
                let id = format!("dock.pin.{}", app.id);
                c.pill_button(skin, &id, b, if pinned { "Unpin" } else { "Pin" }, Some(if pinned { "push_pin" } else { "add" }), pinned, Action::DockTogglePin(app.id.clone()));
                *y += 50.0;
                count += 1;
            }
            if count == 0 {
                c.g.text("No applications found in the Start Menu.", Rect::new(x + 2.0, *y, w - 4.0, 20.0), &skin.ts(11.5, 500, skin.variant()));
                *y += 26.0;
            }
        }
        "launcher" => {
            section(c, skin, x, w, y, "Search & actions");
            slider_row(c, skin, x, w, y, "lc.max", "Maximum results", "Maximum number of launcher results shown at once.", SliderId::LauncherMaxShown, cfg.launcher.max_shown as f32, 3.0, 12.0, &format!("{} results", cfg.launcher.max_shown));
            toggle_row(c, skin, x, w, y, "lc.fuzzy", "Fuzzy search", "Match results even when letters are skipped, and rank by relevance.", cfg.launcher.fuzzy, Action::SetFlag(Flag::LauncherFuzzy, !cfg.launcher.fuzzy));
            toggle_row(c, skin, x, w, y, "lc.cat", "Show categories", "Show the app category next to each result.", cfg.launcher.show_categories, Action::SetFlag(Flag::LauncherShowCategories, !cfg.launcher.show_categories));
            toggle_row(c, skin, x, w, y, "lc.danger", "Dangerous actions", "Include sleep, restart, shutdown and log out in the launcher action list after typing the action prefix.", cfg.launcher.enable_dangerous_actions, Action::SetFlag(Flag::LauncherDangerous, !cfg.launcher.enable_dangerous_actions));
            note(c, skin, x, w, y, "info", &format!("Type '{}' for actions, '@' for wallpapers, '#' for color schemes, '=' for calculator. Math expressions like 2+2 are detected automatically.", cfg.launcher.action_prefix), skin.primary());
            section(c, skin, x, w, y, "Favorites & hidden apps");
            let mut any = false;
            for app in &data.apps {
                let fav = cfg.launcher.favorites.contains(&app.id);
                let hidden = cfg.launcher.hidden_apps.contains(&app.id);
                if !fav && !hidden {
                    continue;
                }
                any = true;
                let r = Rect::new(x, *y, w, 44.0);
                c.g.fill_round(r, 14.0, skin.card_high().with_alpha(0.45));
                let icon = Rect::new(r.x + 8.0, r.y + 7.0, 30.0, 30.0);
                let key = format!("nexus.launcher.icon.{}", app.id);
                c.app_tile(skin, icon, &app.name, app.icon.as_ref(), &key, 9.0);
                c.g.text(&app.name, Rect::new(icon.right() + 10.0, r.y + 12.0, r.w - 190.0, 20.0), &skin.ts(12.5, 500, skin.on()));
                let mut label = String::new();
                if fav {
                    label.push_str("Favorite");
                }
                if hidden {
                    if !label.is_empty() {
                        label.push_str(" · ");
                    }
                    label.push_str("Hidden");
                }
                c.g.text(&label, Rect::new(icon.right() + 10.0, r.y + 28.0, r.w - 190.0, 14.0), &skin.ts(9.5, 600, if hidden { skin.palette.error } else { skin.primary() }));
                let b1 = Rect::new(r.right() - 132.0, r.y + 7.0, 62.0, 30.0);
                let b2 = Rect::new(r.right() - 66.0, r.y + 7.0, 62.0, 30.0);
                c.pill_button(skin, &format!("lc.fav.{}", app.id), b1, if fav { "Unstar" } else { "Star" }, Some("star"), fav, Action::ToggleFavorite(app.id.clone()));
                c.pill_button(skin, &format!("lc.hide.{}", app.id), b2, if hidden { "Show" } else { "Hide" }, Some(if hidden { "visibility" } else { "visibility_off" }), false, Action::HideApp(app.id.clone()));
                *y += 50.0;
            }
            if !any {
                c.g.text("No favorites or hidden apps yet. Use the star and visibility buttons below.", Rect::new(x + 2.0, *y, w - 4.0, 20.0), &skin.ts(11.5, 500, skin.variant()));
                *y += 28.0;
            }
            section(c, skin, x, w, y, "All applications");
            for app in data.apps.iter().take(40) {
                let fav = cfg.launcher.favorites.contains(&app.id);
                let hidden = cfg.launcher.hidden_apps.contains(&app.id);
                let r = Rect::new(x, *y, w, 40.0);
                let icon = Rect::new(r.x + 6.0, r.y + 5.0, 30.0, 30.0);
                let key = format!("nexus.apps.icon.{}", app.id);
                c.app_tile(skin, icon, &app.name, app.icon.as_ref(), &key, 9.0);
                c.g.text(&app.name, Rect::new(icon.right() + 10.0, r.y, r.w - 160.0, r.h), &skin.ts(12.0, 500, skin.on()));
                c.g.text(&app.category, Rect::new(r.right() - 250.0, r.y, 90.0, r.h), &skin.ts(9.5, 500, skin.variant()).align(HAlign::Right));
                let b1 = Rect::new(r.right() - 152.0, r.y + 5.0, 68.0, 30.0);
                let b2 = Rect::new(r.right() - 78.0, r.y + 5.0, 68.0, 30.0);
                c.icon_button(skin, &format!("apps.star.{}", app.id), b1, if fav { "star" } else { "star_border" }, 18.0, fav, Action::ToggleFavorite(app.id.clone()));
                c.icon_button(skin, &format!("apps.hide.{}", app.id), b2, if hidden { "visibility_off" } else { "visibility" }, 18.0, hidden, Action::HideApp(app.id.clone()));
                *y += 42.0;
            }
        }
        "dashboard" => {
            section(c, skin, x, w, y, "Dashboard");
            toggle_row(c, skin, x, w, y, "db.enabled", "Enable dashboard", "Show the tabbed dashboard at the top center of the primary monitor.", cfg.dashboard.enabled, Action::SetFlag(Flag::DashboardEnabled, !cfg.dashboard.enabled));
            toggle_row(c, skin, x, w, y, "db.weather", "Weather card", "Show weather in the dashboard overview.", cfg.dashboard.show_weather, Action::SetFlag(Flag::DashboardShowWeather, !cfg.dashboard.show_weather));
            toggle_row(c, skin, x, w, y, "db.res", "Resource rings", "Show CPU, memory, GPU and storage rings and the fetch card.", cfg.dashboard.show_resources, Action::SetFlag(Flag::DashboardShowResources, !cfg.dashboard.show_resources));
            toggle_row(c, skin, x, w, y, "db.notif", "Notifications card", "Show recent notifications on the dashboard overview.", cfg.dashboard.show_notifications, Action::SetFlag(Flag::DashboardShowNotifications, !cfg.dashboard.show_notifications));
            section(c, skin, x, w, y, "Tabs");
            let all_tabs = [("dashboard", "Dashboard", "space_dashboard"), ("media", "Media", "play_circle"), ("performance", "Performance", "monitor_heart"), ("calendar", "Calendar", "calendar_month"), ("notes", "Notes", "edit_note")];
            for (id, label, icon) in all_tabs {
                let shown = cfg.dashboard.tabs.iter().any(|t| t == id);
                let _ = icon;
                toggle_row(c, skin, x, w, y, &format!("db.tab.{id}"), label, "", shown, Action::ToggleDashboardTab(id.to_string()));
            }
            section(c, skin, x, w, y, "Default tab");
            let opts: Vec<(String, bool, Action)> = cfg.dashboard.tabs.iter().enumerate().map(|(i, id)| {
                let label = all_tabs.iter().find(|t| t.0 == id).map(|t| t.1).unwrap_or("Tab").to_string();
                (label, cfg.dashboard.default_tab == i, Action::SetDashboardDefault(i))
            }).collect();
            chips(c, skin, x, w, y, "Tab shown when the dashboard opens", "db.default", &opts);
            let b = Rect::new(x, *y, 180.0, 38.0);
            c.pill_button(skin, "db.open", b, "Open dashboard", Some("space_dashboard"), true, Action::OpenPanel(Panel::Dashboard));
            *y += 48.0;
        }
        "tiling" => {
            section(c, skin, x, w, y, "Hyprland-style window manager");
            toggle_row(c, skin, x, w, y, "wm.enabled", "Tile app windows", "Lay out normal app windows in the free work area, like Hyprland. Maximized, minimized, topmost, elevated and borderless fullscreen windows are left alone.", cfg.tiling.enabled, Action::SetFlag(Flag::TilingEnabled, !cfg.tiling.enabled));
            let layouts: Vec<(String, bool, Action)> = shell_core::config::TilingLayout::ALL
                .iter()
                .map(|l| (l.label().to_string(), cfg.tiling.layout == *l, Action::SetChoice(Choice::TilingLayout, l.id().into())))
                .collect();
            chips(c, skin, x, w, y, "Layout", "wm.layout", &layouts);
            slider_row(c, skin, x, w, y, "wm.gap_in", "Inner gap", "Space between tiled windows.", SliderId::TilingGapsIn, cfg.tiling.gaps_in, 0.0, 24.0, &format!("{:.0} px", cfg.tiling.gaps_in));
            slider_row(c, skin, x, w, y, "wm.gap_out", "Outer gap", "Space between the work area and the screen edges or reserved strips.", SliderId::TilingGapsOut, cfg.tiling.gaps_out, 0.0, 40.0, &format!("{:.0} px", cfg.tiling.gaps_out));
            slider_row(c, skin, x, w, y, "wm.mfact", "Master size", "Share of the work area used by the master column in the Master layout.", SliderId::TilingMfact, cfg.tiling.mfact, 0.25, 0.8, &format!("{:.2}", cfg.tiling.mfact));
            section(c, skin, x, w, y, "Reserved space");
            toggle_row(c, skin, x, w, y, "wm.res.side", "Reserve space for the sidebar", "While the sidebar is open, the work area shrinks and tiled and maximized windows move beside it instead of sitting under it.", cfg.tiling.reserve_sidebar, Action::SetFlag(Flag::TilingReserveSidebar, !cfg.tiling.reserve_sidebar));
            toggle_row(c, skin, x, w, y, "wm.res.bar", "Reserve space for the bar", "Keep the work area clear of the bar. Not used while the bar auto-hides.", cfg.tiling.reserve_bar, Action::SetFlag(Flag::TilingReserveBar, !cfg.tiling.reserve_bar));
            toggle_row(c, skin, x, w, y, "wm.res.dock", "Reserve space for the dock", "Keep the work area clear of the dock. Not used while the dock auto-hides.", cfg.tiling.reserve_dock, Action::SetFlag(Flag::TilingReserveDock, !cfg.tiling.reserve_dock));
            section(c, skin, x, w, y, "Hotkeys & rules");
            toggle_row(c, skin, x, w, y, "wm.hotkeys", "Window manager hotkeys", "Register the tiling hotkeys while tiling is on and hotkeys are enabled.", cfg.tiling.hotkeys, Action::SetFlag(Flag::TilingHotkeys, !cfg.tiling.hotkeys));
            info_card(c, skin, x, w, y, "Window manager hotkeys", "keyboard", &[
                ("Ctrl+Alt+Shift+Arrows", "Focus window in direction".into()),
                ("Ctrl+Alt+Shift+H/J/K/L", "Swap window left / down / up / right".into()),
                ("Ctrl+Alt+Shift+V", "Toggle floating".into()),
                ("Ctrl+Alt+Shift+F", "Maximize / restore".into()),
                ("Ctrl+Alt+Shift+Q", "Close focused window".into()),
                ("Ctrl+Alt+Shift+C", "Cycle layout".into()),
            ]);
            note(c, skin, x, w, y, "info", "Rules live in config.json under tiling.float_rules and tiling.ignore_rules. A rule is a text that appears in the app file name, window class or window title. Windows run as administrator cannot be moved by a normal process, so they stay floating. Drag a tiled window with the mouse to make it float.", skin.primary());
            section(c, skin, x, w, y, "Current state");
            info_card(c, skin, x, w, y, "Tiler status", "grid_view", &[
                ("Tiling", if cfg.tiling.enabled { "On".into() } else { "Off".into() }),
                ("Layout", cfg.tiling.layout.label().into()),
                ("Reserved strips", format!("{} active", data.wm_reserved)),
                ("Tiled windows", format!("{}", data.wm_tiled)),
                ("Floating", format!("{}", data.wm_floating)),
            ]);
        }
        "notifications" => {
            section(c, skin, x, w, y, "Notifications");
            toggle_row(c, skin, x, w, y, "nt.dnd", "Do Not Disturb", "Silence toast popups. Notifications are still recorded in the sidebar.", cfg.notifications.dnd, Action::SetFlag(Flag::NotificationsDnd, !cfg.notifications.dnd));
            toggle_row(c, skin, x, w, y, "nt.group", "Grouping", "Collapse repeated notifications from the same app into one entry.", cfg.notifications.grouping, Action::SetFlag(Flag::NotificationsGrouping, !cfg.notifications.grouping));
            toggle_row(c, skin, x, w, y, "nt.toasts", "Toast popups", "Show Caelestia toast cards in the top-right corner for new notifications.", cfg.notifications.show_toasts, Action::SetFlag(Flag::NotificationsShowToasts, !cfg.notifications.show_toasts));
            slider_row(c, skin, x, w, y, "nt.expire", "Toast duration", "How long a toast stays on screen.", SliderId::NotifyExpireMs, cfg.notifications.expire_ms as f32, 1500.0, 15000.0, &format!("{:.1} s", cfg.notifications.expire_ms as f32 / 1000.0));
            slider_row(c, skin, x, w, y, "nt.history", "History limit", "Maximum notifications kept in the sidebar history.", SliderId::NotifyMaxHistory, cfg.notifications.max_history as f32, 10.0, 500.0, &format!("{}", cfg.notifications.max_history));
            info_card(c, skin, x, w, y, "Windows notification access", "verified_user", &[
                ("Listener status", data.notif_system_status.clone()),
                ("Stored notifications", format!("{} in history", data.notifications.len())),
            ]);
            note(c, skin, x, w, y, "info", "Windows requires explicit user consent before an app can read notifications. Caelestia4Win uses the official Windows notification listener API when available, and also records its own shell events (battery, screenshots, recovery). It never fakes notifications when access is denied.", skin.primary());
            let b = Rect::new(x, *y, 200.0, 38.0);
            c.pill_button(skin, "nt.open_sidebar", b, "Open notifications", Some("notifications"), false, Action::OpenPanel(Panel::Sidebar));
            *y += 48.0;
        }
        "widgets" => {
            section(c, skin, x, w, y, "Desktop widgets");
            toggle_row(c, skin, x, w, y, "wg.edit", "Edit mode", "Show widget borders, drag handles, resize handles, a delete button and the add-widget toolbar on the desktop.", cfg.widgets.edit_mode, Action::SetFlag(Flag::WidgetsEditMode, !cfg.widgets.edit_mode));
            note(c, skin, x, w, y, "info", "Drag a widget body to move it and its bottom-right corner to resize. Positions are stored as fractions of the monitor work area, so they survive resolution changes.", skin.primary());
            section(c, skin, x, w, y, "Add widget");
            let half = (w - 10.0) / 2.0;
            let kinds = [(WidgetKind::Clock, "Clock", "schedule"), (WidgetKind::System, "System monitor", "monitor_heart"), (WidgetKind::Note, "Note", "sticky_note_2"), (WidgetKind::PluginNote, "Plugin note", "extension")];
            for (i, (kind, label, icon)) in kinds.iter().enumerate() {
                let r = Rect::new(x + (i % 2) as f32 * (half + 10.0), *y + (i / 2) as f32 * 46.0, half, 38.0);
                c.pill_button(skin, &format!("wg.add.{i}"), r, label, Some(icon), false, Action::AddWidget(*kind));
            }
            *y += 98.0;
            section(c, skin, x, w, y, "Current widgets");
            for (i, wd) in cfg.widgets.items.iter().enumerate() {
                let r = Rect::new(x, *y, w, 46.0);
                c.g.fill_round(r, 14.0, skin.card_high().with_alpha(0.45));
                c.g.icon(match wd.kind { WidgetKind::Clock => "schedule", WidgetKind::System => "monitor_heart", WidgetKind::Note => "sticky_note_2", WidgetKind::PluginNote => "extension" }, Rect::new(r.x + 10.0, r.y + 12.0, 22.0, 22.0), 19.0, skin.primary());
                c.g.text(wd.kind.label(), Rect::new(r.x + 42.0, r.y + 5.0, r.w - 190.0, 20.0), &skin.ts(12.5, 600, skin.on()));
                c.g.text(&format!("x {:.0}% · y {:.0}% · {:.0}×{:.0}%", wd.x * 100.0, wd.y * 100.0, wd.w * 100.0, wd.h * 100.0), Rect::new(r.x + 42.0, r.y + 23.0, r.w - 190.0, 16.0), &skin.ts(10.0, 500, skin.variant()));
                let b = Rect::new(r.right() - 82.0, r.y + 8.0, 72.0, 30.0);
                c.pill_button(skin, &format!("wg.rm.{i}"), b, "Remove", None, false, Action::RemoveWidget(i));
                *y += 52.0;
            }
            let b = Rect::new(x, *y + 4.0, 180.0, 36.0);
            c.pill_button(skin, "wg.reset", b, "Reset layout", Some("restart_alt"), false, Action::ResetWidgets);
            *y += 50.0;
        }
        "display" => {
            section(c, skin, x, w, y, "Connected displays");
            for m in &data.monitors {
                let r = Rect::new(x, *y, w, 72.0);
                c.g.fill_round(r, 16.0, skin.card_high().with_alpha(0.5));
                c.g.icon("monitor", Rect::new(r.x + 14.0, r.y + 20.0, 30.0, 30.0), 26.0, skin.primary());
                c.g.text(&format!("{} · {}", m.name, m.id), Rect::new(r.x + 54.0, r.y + 12.0, r.w - 180.0, 22.0), &skin.ts(13.5, 600, skin.on()));
                c.g.text(&format!("{} × {} · {} Hz · {:.0}% scale · origin ({}, {})", m.width, m.height, m.refresh_hz, m.scale * 100.0, m.x, m.y), Rect::new(r.x + 54.0, r.y + 36.0, r.w - 180.0, 20.0), &skin.ts(11.0, 400, skin.variant()));
                if m.primary {
                    c.chip(skin, Rect::new(r.right() - 84.0, r.y + 25.0, 68.0, 22.0), "Primary", skin.primary());
                }
                *y += 80.0;
            }
            if data.display_outputs.len() > 1 || data.monitors.len() > 1 {
                section(c, skin, x, w, y, "All display outputs");
                for o in &data.display_outputs {
                    let r = Rect::new(x, *y, w, 34.0);
                    c.g.text(&o.name, Rect::new(r.x + 4.0, r.y, r.w - 240.0, r.h), &skin.ts(11.5, 500, skin.on()));
                    c.g.text(&format!("{}×{} @ {} Hz{}", o.width, o.height, o.refresh_hz, if o.primary { " · primary" } else { "" }), Rect::new(r.x + 200.0, r.y, r.w - 204.0, r.h), &skin.ts(11.0, 500, skin.variant()).align(HAlign::Right));
                    *y += 36.0;
                }
                *y += 8.0;
            }
            note(c, skin, x, w, y, "info", "The bar places itself on the primary monitor or on every monitor according to its own monitor setting. Windows owns resolution, HDR and DPI changes.", skin.primary());
            let b = Rect::new(x, *y, 220.0, 38.0);
            c.pill_button(skin, "display.settings", b, "Windows display settings", Some("open_in_new"), false, Action::OpenUrl("ms-settings:display".into()));
            *y += 48.0;
        }
        "network" => {
            section(c, skin, x, w, y, "Radios");
            let n = &data.network;
            if n.wifi_known {
                toggle_row(c, skin, x, w, y, "net.wifi", "Wi-Fi", &format!("Current state: {}{}", if n.wifi_enabled { "on" } else { "off" }, if n.wifi_ssid.is_empty() { String::new() } else { format!(" · {}", n.wifi_ssid) }), n.wifi_enabled, Action::ToggleWifi(!n.wifi_enabled));
            } else {
                note(c, skin, x, w, y, "wifi_off", "No Wi-Fi radio was detected on this PC. Wi-Fi toggle is unavailable.", skin.variant());
            }
            if n.bluetooth_known {
                toggle_row(c, skin, x, w, y, "net.bt", "Bluetooth", &format!("Current state: {}", if n.bluetooth_enabled { "on" } else { "off" }), n.bluetooth_enabled, Action::ToggleBluetooth(!n.bluetooth_enabled));
            } else {
                note(c, skin, x, w, y, "bluetooth_disabled", "No Bluetooth radio was detected on this PC. Bluetooth toggle is unavailable.", skin.variant());
            }
            section(c, skin, x, w, y, "Adapters");
            if n.adapters.is_empty() {
                c.g.text("No network adapters reported by Windows.", Rect::new(x + 2.0, *y, w - 4.0, 20.0), &skin.ts(11.5, 500, skin.variant()));
                *y += 26.0;
            }
            for a in &n.adapters {
                let r = Rect::new(x, *y, w, 68.0);
                c.g.fill_round(r, 16.0, skin.card_high().with_alpha(0.5));
                c.g.icon(match a.kind.as_str() { "Wi-Fi" | "Wireless" => "wifi", "Bluetooth" => "bluetooth", _ => "lan" }, Rect::new(r.x + 14.0, r.y + 18.0, 28.0, 28.0), 24.0, if a.connected { skin.primary() } else { skin.variant() });
                c.g.text(&a.name, Rect::new(r.x + 52.0, r.y + 10.0, r.w - 180.0, 20.0), &skin.ts(12.5, 600, skin.on()));
                c.g.text(&format!("{} · {}", if a.kind.is_empty() { "Adapter" } else { &a.kind }, if a.description.is_empty() { a.address.as_str() } else { a.description.as_str() }), Rect::new(r.x + 52.0, r.y + 32.0, r.w - 180.0, 18.0), &skin.ts(10.5, 400, skin.variant()));
                let chip_label = if a.connected { "Connected" } else { "Disconnected" };
                c.chip(skin, Rect::new(r.right() - 112.0, r.y + 22.0, 98.0, 22.0), chip_label, if a.connected { skin.palette.success } else { skin.variant() });
                *y += 76.0;
            }
            info_card(c, skin, x, w, y, "Network state", "public", &[
                ("Internet", if n.online { "Online".into() } else { "Offline".into() }),
                ("Wi-Fi status", if n.wifi_status.is_empty() { "Not available".into() } else { n.wifi_status.clone() }),
                ("IP address", if data.metrics.ip_address.is_empty() { "—".into() } else { data.metrics.ip_address.clone() }),
            ]);
            let b = Rect::new(x, *y, 220.0, 38.0);
            c.pill_button(skin, "net.settings", b, "Windows network settings", Some("open_in_new"), false, Action::OpenUrl("ms-settings:network".into()));
            *y += 48.0;
        }
        "audio" => {
            section(c, skin, x, w, y, "Output");
            let a = &data.audio;
            info_card(c, skin, x, w, y, "Default output device", "speaker", &[("Device", a.device_name.clone()), ("Muted", if a.muted { "Yes".into() } else { "No".into() })]);
            slider_row(c, skin, x, w, y, "au.vol", "Master volume", "Changes the volume of the default Windows output device through the Core Audio endpoint API.", SliderId::Volume, a.volume, 0.0, 1.0, &format!("{:.0}%", a.volume * 100.0));
            toggle_row(c, skin, x, w, y, "au.mute", "Mute", "Mute or unmute the default output device.", a.muted, Action::ToggleMute);
            note(c, skin, x, w, y, "info", "Per-application volumes, spatial audio and output switching are managed by Windows. Use the button below to open the Windows sound settings.", skin.primary());
            let b = Rect::new(x, *y, 200.0, 38.0);
            c.pill_button(skin, "au.settings", b, "Windows sound settings", Some("open_in_new"), false, Action::OpenUrl("ms-settings:sound".into()));
            *y += 48.0;
        }
        "power" => {
            section(c, skin, x, w, y, "Modes");
            toggle_row(c, skin, x, w, y, "pw.keep", "Keep awake", "Prevent the display and system from sleeping while the shell runs. Uses SetThreadExecutionState.", cfg.power.keep_awake, Action::SetFlag(Flag::KeepAwake, !cfg.power.keep_awake));
            toggle_row(c, skin, x, w, y, "pw.game", "Game mode", "Hide the bar, dock, desktop widgets and OSD, and close open panels. Hotkeys still work, so you can open Nexus to turn game mode off.", cfg.power.game_mode, Action::SetFlag(Flag::GameMode, !cfg.power.game_mode));
            section(c, skin, x, w, y, "Battery & thermal");
            let m = &data.metrics;
            let bat = &m.battery;
            let mut rows = vec![("Battery", if bat.present { format!("{}% · {}", bat.percent, if bat.charging { "charging" } else if bat.ac_online { "plugged in" } else { "on battery" }) } else { "No battery (AC power)".into() })];
            if let Some(secs) = bat.seconds_remaining {
                if bat.present {
                    rows.push(("Remaining", f::format_duration(secs as u64)));
                }
            }
            rows.push(("Temperature", match m.temperature_c { Some(t) => format!("{t:.0} °C"), None => "No sensor exposed".into() }));
            info_card(c, skin, x, w, y, "Live power state", "battery_charging_full", &rows);
            section(c, skin, x, w, y, "Power plans");
            if data.power.plans.is_empty() {
                c.g.text("Windows did not report any power plans.", Rect::new(x + 2.0, *y, w - 4.0, 20.0), &skin.ts(11.5, 500, skin.variant()));
                *y += 26.0;
            }
            for p in &data.power.plans {
                let r = Rect::new(x, *y, w, 48.0);
                c.g.fill_round(r, 14.0, if p.active { skin.palette.primary_container.mix(skin.primary(), 0.15) } else { skin.card_high().with_alpha(0.45) });
                c.g.icon("bolt", Rect::new(r.x + 12.0, r.y + 14.0, 20.0, 20.0), 18.0, if p.active { skin.palette.on_primary_container } else { skin.primary() });
                c.g.text(&p.name, Rect::new(r.x + 42.0, r.y, r.w - 180.0, r.h), &skin.ts(12.5, 600, if p.active { skin.palette.on_primary_container } else { skin.on() }));
                if p.active {
                    c.chip(skin, Rect::new(r.right() - 84.0, r.y + 13.0, 68.0, 22.0), "Active", skin.primary());
                } else {
                    let b = Rect::new(r.right() - 96.0, r.y + 8.0, 86.0, 32.0);
                    c.pill_button(skin, &format!("pw.plan.{}", p.guid), b, "Activate", None, false, Action::SetPowerPlan(p.guid.clone()));
                }
                *y += 54.0;
            }
        }
        "system" => {
            section(c, skin, x, w, y, "Weather");
            toggle_row(c, skin, x, w, y, "sys.weather", "Weather", "Fetch current conditions and today's high/low from Open-Meteo.", cfg.weather.enabled, Action::SetFlag(Flag::WeatherEnabled, !cfg.weather.enabled));
            let loc_row = Rect::new(x, *y, w, 46.0);
            let field_w = w - 132.0;
            let field = Rect::new(loc_row.x, loc_row.y, field_w, 42.0);
            let focus = ui.focus == Some(TextField::WeatherLocation);
            c.text_field(skin, "sys.weather.loc", field, &ui.weather_buf, "Location (empty = auto-detect via wttr.in)", focus, TextField::WeatherLocation, Some("location_on"), None);
            let apply = Rect::new(field.right() + 10.0, loc_row.y + 2.0, 112.0, 38.0);
            c.pill_button(skin, "sys.weather.apply", apply, "Apply", Some("check"), true, Action::ApplyWeather);
            *y += 52.0;
            let unit_opts = vec![("Celsius".to_string(), cfg.weather.units != "fahrenheit", Action::SetChoice(Choice::WeatherUnits, "celsius".into())), ("Fahrenheit".to_string(), cfg.weather.units == "fahrenheit", Action::SetChoice(Choice::WeatherUnits, "fahrenheit".into()))];
            chips(c, skin, x, w, y, "Units", "weather_units", &unit_opts);
            slider_row(c, skin, x, w, y, "sys.weather.int", "Refresh interval", "How often weather is refreshed while online.", SliderId::WeatherInterval, cfg.weather.interval_minutes as f32, 5.0, 240.0, &format!("{} min", cfg.weather.interval_minutes));
            let mut wrows = vec![("Status", if data.weather.is_some() { "Loaded".to_string() } else { data.weather_error.clone().unwrap_or_else(|| "Not loaded yet".into()) })];
            if let Some(wx) = &data.weather {
                wrows.push(("Location", wx.location.clone()));
                wrows.push(("Now", format!("{} · {}", data.temp(wx.temperature_c), wx.description)));
                wrows.push(("Updated", f::format_time_ago(wx.updated_ms, c.now)));
            }
            info_card(c, skin, x, w, y, "Weather status", "cloud", &wrows);

            section(c, skin, x, w, y, "Clipboard");
            toggle_row(c, skin, x, w, y, "sys.clip", "Clipboard history", "Record copied text and images in the sidebar clipboard tab.", cfg.clipboard.enabled, Action::SetFlag(Flag::ClipboardEnabled, !cfg.clipboard.enabled));
            toggle_row(c, skin, x, w, y, "sys.clip_img", "Store images", "Save copied images as PNG files in the shell data folder.", cfg.clipboard.persist_images, Action::SetFlag(Flag::ClipboardPersistImages, !cfg.clipboard.persist_images));
            slider_row(c, skin, x, w, y, "sys.clip.max", "History limit", "Maximum number of clipboard entries kept.", SliderId::ClipboardMax, cfg.clipboard.max_entries as f32, 5.0, 500.0, &format!("{}", cfg.clipboard.max_entries));
            c.g.text("Excluded apps", Rect::new(x + 2.0, *y, w - 4.0, 22.0), &skin.ts(13.5, 600, skin.on()));
            *y += 26.0;
            let mut ex_x = x;
            let ex_row_y = *y;
            let mut ex_rows = 1.0;
            for name in &cfg.clipboard.exclusions {
                let cw = (c.g.measure_text(name, 11.0, 500, FontFace::Body).0 + 48.0).max(80.0);
                if ex_x + cw > x + w && ex_x > x {
                    ex_x = x;
                    ex_rows += 1.0;
                }
                let rr = Rect::new(ex_x, ex_row_y + (ex_rows - 1.0) * 38.0, cw, 32.0);
                c.g.fill_round(rr, 16.0, skin.card_high().with_alpha(0.65));
                c.g.text(name, Rect::new(rr.x + 12.0, rr.y, cw - 42.0, rr.h), &skin.ts(11.0, 500, skin.on()));
                let xr = Rect::new(rr.right() - 30.0, rr.cy() - 10.0, 20.0, 20.0);
                let id = format!("clip.ex.{name}");
                let hv = c.hover(&id);
                c.g.fill_circle(xr.cx(), xr.cy(), 9.0, skin.palette.error.with_alpha(0.14 + 0.2 * hv));
                c.g.icon("close", xr, 13.0, skin.palette.error);
                c.hit(&id, xr, Action::RemoveExclusion(name.clone()));
                ex_x += cw + 8.0;
            }
            *y = ex_row_y + ex_rows * 38.0 + 6.0;
            note(c, skin, x, w, y, "shield", "The clipboard watcher skips entries copied while an excluded app is in the foreground. Excluded apps can be removed above; edit config.json to add more.", skin.primary());

            section(c, skin, x, w, y, "Calendar");
            let mut crows = vec![("Events file", if data.events_file_display.is_empty() { "Default documents path".into() } else { data.events_file_display.clone() }), ("Events loaded", format!("{}", data.events.len()))];
            if let Some(err) = &data.events_error {
                crows.push(("Error", err.clone()));
            }
            info_card(c, skin, x, w, y, "ICS calendar", "calendar_month", &crows);
            let bh = (w - 10.0) / 2.0;
            let b1 = Rect::new(x, *y, bh, 38.0);
            let b2 = Rect::new(x + bh + 10.0, *y, bh, 38.0);
            c.pill_button(skin, "sys.cal.reload", b1, "Reload events", Some("refresh"), false, Action::ReloadCalendar);
            c.pill_button(skin, "sys.cal.choose", b2, "Choose ICS file", Some("folder_open"), false, Action::BrowseIcs);
            *y += 48.0;

            section(c, skin, x, w, y, "Windows taskbar replacement");
            toggle_row(c, skin, x, w, y, "sys.taskbar", "Replace Windows taskbar", "Hide the Windows taskbar while Caelestia4Win runs. Explorer keeps running. The taskbar is restored on exit and by the watchdog if the shell crashes.", cfg.integrations.replace_taskbar, Action::SetFlag(Flag::ReplaceTaskbar, !cfg.integrations.replace_taskbar));
            toggle_row(c, skin, x, w, y, "sys.recovery", "Recovery hotkey", "Register the emergency hotkey to restore the Windows taskbar and exit the shell.", cfg.integrations.recovery_hotkey, Action::SetFlag(Flag::RecoveryHotkey, !cfg.integrations.recovery_hotkey));
            note(c, skin, x, w, y, "warning", "This is a shell replacement you can reverse at any time: turn the switch off, use Restore now, press the recovery hotkey, or run 'caelestia4win.exe --restore'. Explorer and your files are never removed.", skin.palette.tertiary);
            let b = Rect::new(x, *y, 250.0, 38.0);
            c.pill_button(skin, "sys.restore", b, "Restore Windows taskbar now", Some("restore"), false, Action::RestoreExplorer);
            *y += 48.0;
        }
        "shortcuts" => {
            section(c, skin, x, w, y, "Global hotkeys");
            toggle_row(c, skin, x, w, y, "sk.enabled", "Enable hotkeys", "Register the shell hotkeys and custom shortcuts with Windows.", cfg.shortcuts.enabled, Action::SetFlag(Flag::ShortcutsEnabled, !cfg.shortcuts.enabled));
            info_card(c, skin, x, w, y, "Registration status", "keyboard", &[("Hotkeys registered", format!("{}", data.hotkeys_active)), ("Conflicts", if data.hotkeys_active == 0 && cfg.shortcuts.enabled { "Another app may own these keys".into() } else { "None reported".into() })]);
            let rows: Vec<(&str, String)> = data.shortcut_rows.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
            info_card(c, skin, x, w, y, "Caelestia4Win shortcuts", "info", &rows);
            section(c, skin, x, w, y, "Custom shortcuts (Ctrl+Alt+0…9)");
            if cfg.shortcuts.custom.is_empty() {
                c.g.text("No custom shortcuts. Add one to launch a file, folder or URL with Ctrl+Alt+0.", Rect::new(x + 2.0, *y, w - 4.0, 34.0), &skin.ts(11.5, 500, skin.variant()).wrap());
                *y += 40.0;
            }
            for (i, sc) in cfg.shortcuts.custom.iter().enumerate() {
                let r = Rect::new(x, *y, w, 52.0);
                c.g.fill_round(r, 14.0, skin.card_high().with_alpha(0.45));
                c.g.text(&format!("Ctrl+Alt+{i}"), Rect::new(r.x + 12.0, r.y + 14.0, 78.0, 22.0), &skin.ts(11.5, 700, skin.primary()).font(FontFace::Mono));
                c.g.text(&sc.label, Rect::new(r.x + 96.0, r.y + 6.0, r.w - 160.0, 20.0), &skin.ts(12.5, 600, skin.on()));
                c.g.text(&sc.path, Rect::new(r.x + 96.0, r.y + 26.0, r.w - 160.0, 18.0), &skin.ts(10.0, 400, skin.variant()));
                let b = Rect::new(r.right() - 50.0, r.y + 11.0, 34.0, 34.0);
                c.icon_button(skin, &format!("sk.rm.{i}"), b, "delete", 18.0, false, Action::RemoveCustomShortcut(i));
                *y += 58.0;
            }
            let b = Rect::new(x, *y, 220.0, 38.0);
            c.pill_button(skin, "sk.add", b, "Add custom shortcut", Some("add"), true, Action::AddCustomShortcut);
            *y += 48.0;
        }
        "plugins" => {
            section(c, skin, x, w, y, "Plugins");
            toggle_row(c, skin, x, w, y, "pl.enabled", "Enable plugins", "Load declarative JSON manifests from the plugins data folder. Plugins cannot run code.", cfg.plugins.enabled, Action::SetFlag(Flag::PluginsEnabled, !cfg.plugins.enabled));
            note(c, skin, x, w, y, "info", "Plugins are sandboxed declarative manifests. They can add launcher commands, quick links and note widgets. Links are restricted to https, http, mailto and ms-settings. Executable code is never loaded.", skin.primary());
            let half = (w - 10.0) / 2.0;
            let b1 = Rect::new(x, *y, half, 38.0);
            let b2 = Rect::new(x + half + 10.0, *y, half, 38.0);
            c.pill_button(skin, "pl.import", b1, "Import plugin manifest…", Some("file_open"), true, Action::PluginImport);
            c.pill_button(skin, "pl.folder", b2, "Open plugins folder", Some("folder_open"), false, Action::PluginOpenFolder);
            *y += 48.0;
            if data.plugins.is_empty() {
                c.g.text("No plugins installed. Import a JSON manifest to add commands, links or notes.", Rect::new(x + 2.0, *y, w - 4.0, 22.0), &skin.ts(11.5, 500, skin.variant()));
                *y += 28.0;
            }
            for p in &data.plugins {
                let r = Rect::new(x, *y, w, 96.0);
                c.g.fill_round(r, 16.0, skin.card_high().with_alpha(0.5));
                c.g.stroke_round(r, 16.0, if p.valid { skin.outline_c() } else { skin.palette.error.with_alpha(0.6) }, 1.0);
                c.g.icon("extension", Rect::new(r.x + 14.0, r.y + 14.0, 24.0, 24.0), 21.0, if p.valid { skin.primary() } else { skin.palette.error });
                c.g.text(&format!("{}  v{}", p.name, p.version), Rect::new(r.x + 46.0, r.y + 10.0, r.w - 190.0, 22.0), &skin.ts(13.0, 600, skin.on()));
                c.g.text(&format!("by {} · {} contribution(s)", if p.author.is_empty() { "unknown" } else { &p.author }, p.contributions), Rect::new(r.x + 46.0, r.y + 32.0, r.w - 190.0, 16.0), &skin.ts(10.0, 500, skin.variant()));
                let desc = if p.valid { p.description.clone() } else { format!("Invalid manifest: {}", p.error) };
                c.g.text(&desc, Rect::new(r.x + 14.0, r.y + 54.0, r.w - 190.0, 32.0), &skin.ts(10.5, 400, if p.valid { skin.variant() } else { skin.palette.error }).wrap().line_height(14.0));
                let sw = Rect::new(r.right() - 100.0, r.y + 18.0, 48.0, 28.0);
                c.switch(skin, &format!("pl.toggle.{}", p.id), sw, p.enabled && p.valid, Action::PluginToggle(p.id.clone(), !p.enabled));
                let rm = Rect::new(r.right() - 44.0, r.y + 58.0, 32.0, 32.0);
                c.icon_button(skin, &format!("pl.rm.{}", p.id), rm, "delete", 17.0, false, Action::PluginRemove(p.id.clone()));
                *y += 104.0;
            }
            for err in &data.plugin_errors {
                note(c, skin, x, w, y, "error", err, skin.palette.error);
            }
            let cmds: Vec<(&str, String)> = data.plugin_commands.iter().take(6).map(|cmd| ("Command", format!("{} — {}", cmd.name, cmd.description))).collect();
            if !cmds.is_empty() {
                info_card(c, skin, x, w, y, "Launcher commands from plugins", "terminal", &cmds);
            }
        }
        "startup" => {
            section(c, skin, x, w, y, "Installation");
            let st = &data.install;
            info_card(c, skin, x, w, y, "Install status", "rocket_launch", &[
                ("Installed", if st.installed { "Yes".into() } else { "No".into() }),
                ("Running from install folder", if st.running_from_install { "Yes".into() } else { "No — running a local build".into() }),
                ("Start Menu shortcut", if st.shortcut_exists { "Present".into() } else { "Missing".into() }),
                ("Watchdog", if st.watchdog_installed { "Present".into() } else { "Missing".into() }),
                ("Bundled assets", if st.assets_installed { "Present".into() } else { "Missing".into() }),
                ("Install folder", st.install_dir.clone()),
            ]);
            section(c, skin, x, w, y, "Start at sign-in");
            toggle_row(c, skin, x, w, y, "st.autostart", "Start with Windows", "Create a per-user HKCU Run entry so the shell starts at sign-in. No administrator rights or scheduled tasks are used.", cfg.integrations.autostart != st.autostart || st.autostart, Action::SetFlag(Flag::Autostart, !st.autostart));
            note(c, skin, x, w, y, "info", "Install copies the executables and assets into %LOCALAPPDATA%\\Caelestia4Win, creates a Start Menu shortcut and enables the HKCU Run entry. Uninstall removes the shortcut, autostart entry and install folder, and restores the Windows taskbar. Your configuration in %APPDATA%\\caelestia4win is kept.", skin.primary());
            let half = (w - 10.0) / 2.0;
            let b1 = Rect::new(x, *y, half, 42.0);
            let b2 = Rect::new(x + half + 10.0, *y, half, 42.0);
            c.pill_button(skin, "st.install", b1, if st.installed { "Reinstall / update" } else { "Install for this user" }, Some("download"), true, Action::InstallApp);
            c.pill_button(skin, "st.uninstall", b2, "Uninstall", Some("delete_forever"), false, Action::UninstallApp);
            *y += 52.0;
            note(c, skin, x, w, y, "warning", "Uninstall restores the Windows taskbar immediately. If the shell runs from the install folder, Windows deletes that folder after the process exits. Configuration lives in %APPDATA%\\caelestia4win and is kept; delete that folder yourself for a clean reset.", skin.palette.tertiary);
        }
        "updates" => {
            section(c, skin, x, w, y, "About");
            let i = info_card(c, skin, x, w, y, "Caelestia4Win", "nights_stay", &[
                ("Version", env!("CARGO_PKG_VERSION").to_string()),
                ("Shell", "Native Rust · Win32".into()),
                ("Rendering", "Direct3D 11 · Direct2D · DirectComposition".into()),
                ("Reference", "Caelestia Shell (caelestia-dots/shell)".into()),
                ("Applications indexed", format!("{}", data.apps.len())),
                ("Wallpapers found", format!("{}", data.wallpapers.len())),
                ("Plugins loaded", format!("{}", data.plugins.iter().filter(|p| p.valid).count())),
                ("Monitors", format!("{}", data.monitors.len())),
            ]);
            let _ = i;
            note(c, skin, x, w, y, "info", "This build has no online update checker and sends no telemetry. To update, build a newer version from source or reinstall it over this copy; configuration is kept.", skin.primary());
            section(c, skin, x, w, y, "Folders & shortcuts");
            let half = (w - 10.0) / 2.0;
            let b1 = Rect::new(x, *y, half, 38.0);
            let b2 = Rect::new(x + half + 10.0, *y, half, 38.0);
            c.pill_button(skin, "up.config", b1, "Open config folder", Some("folder_open"), false, Action::OpenConfigFolder);
            c.pill_button(skin, "up.data", b2, "Open data folder", Some("folder_open"), false, Action::OpenDataFolder);
            *y += 48.0;
            info_card(c, skin, x, w, y, "Paths", "folder", &[
                ("Config file", data.config_path_display.clone()),
                ("Wallpaper folder", data.wallpaper_dir_display.clone()),
                ("Plugins", shell_core::paths::data_dir().join("plugins").to_string_lossy().to_string()),
            ]);
            section(c, skin, x, w, y, "Bundled assets & licenses");
            let rows: Vec<(&str, String)> = vec![
                ("Google Sans Flex", "SIL Open Font License 1.1".into()),
                ("Material Symbols Rounded", "Apache License 2.0".into()),
                ("Wallpaper + dinosaur art", "Bundled project assets in assets/".into()),
                ("Caelestia design", "Recreation of caelestia-dots/shell for Windows".into()),
            ];
            info_card(c, skin, x, w, y, "Credits", "description", &rows);
            note(c, skin, x, w, y, "verified_user", "Caelestia4Win never imitates the Windows lock screen or asks for your password. The Lock Windows button calls the real Windows lock, and sign-in stays with Windows Hello, PIN or password.", skin.palette.success);
        }
        other => {
            c.g.text(&format!("Unknown page: {other}"), Rect::new(x, *y, w, 24.0), &skin.ts(14.0, 500, skin.variant()));
            *y += 32.0;
        }
    }
}
