//! Desktop surface: wallpaper, desktop widgets, and widget edit mode.

use crate::*;
use shell_core::config::{WidgetConfig, WidgetKind};

fn widget_note<'a>(data: &'a AppData, w: &WidgetConfig) -> Option<(String, String)> {
    match w.kind {
        WidgetKind::Note => data.config.notes.get(w.note_index).or_else(|| data.config.notes.first()).map(|n| (n.title.clone(), n.body.clone())),
        WidgetKind::PluginNote => data
            .plugin_notes
            .iter()
            .find(|p| p.plugin_id == w.plugin_id)
            .or_else(|| data.plugin_notes.first())
            .map(|p| (p.title.clone(), p.body.clone())),
        _ => None,
    }
}

pub fn draw_desktop(c: &mut Canvas, data: &AppData, ui: &UiState, monitor: &MonitorInfo) {
    let skin = Skin::new(data);
    let _ = monitor;
    let w = c.g.width;
    let h = c.g.height;
    // Wallpaper with smooth cross-fade when the image changes.
    if let Some(prev) = &data.prev_wallpaper {
        c.g.image_cover("wallpaper.prev", prev, Rect::new(0.0, 0.0, w, h), 0.0, false, 1.0);
    }
    if let Some(img) = &data.wallpaper {
        let t = ui.wallpaper_fade.value(c.now).clamp(0.0, 1.0);
        c.g.image_cover("wallpaper.cur", img, Rect::new(0.0, 0.0, w, h), 0.0, false, t);
    } else {
        c.g.gradient_round(Rect::new(0.0, 0.0, w, h), 0.0, skin.palette.surface, skin.palette.surface_container_high, true);
    }

    let edit = data.config.widgets.edit_mode;
    for (i, wc) in data.config.widgets.items.iter().enumerate() {
        let r = Rect::new(wc.x * w, wc.y * h, wc.w * w, wc.h * h);
        if r.w < 20.0 || r.h < 20.0 {
            continue;
        }
        draw_widget(c, data, ui, &skin, i, wc, r, edit);
    }

    if edit {
        draw_edit_toolbar(c, data, ui, &skin, w, h);
        if data.config.widgets.items.is_empty() {
            let card = Rect::new(w * 0.5 - 220.0, h * 0.5 - 50.0, 440.0, 100.0);
            c.card(&skin, card, 24.0, skin.panel());
            c.g.icon("widgets", Rect::new(card.x + 24.0, card.cy() - 18.0, 36.0, 36.0), 32.0, skin.primary());
            c.g.text("No widgets yet", Rect::new(card.x + 72.0, card.y + 22.0, card.w - 92.0, 26.0), &skin.ts(16.0, 600, skin.on()));
            c.g.text("Add a widget from the toolbar above.", Rect::new(card.x + 72.0, card.y + 50.0, card.w - 92.0, 22.0), &skin.ts(12.5, 400, skin.variant()));
        }
    }
}

fn draw_widget(c: &mut Canvas, data: &AppData, ui: &UiState, skin: &Skin, index: usize, wc: &WidgetConfig, r: Rect, edit: bool) {
    let fill = if wc.kind == WidgetKind::Clock {
        skin.palette.surface_container_low.with_alpha((skin.alpha() * 0.82).max(0.55))
    } else {
        skin.panel()
    };
    c.card(skin, r, skin.r(24.0), fill);
    let inner = r.inset(16.0);
    match wc.kind {
        WidgetKind::Clock => {
            let clock = &data.clock;
            let big = (r.h * 0.36).clamp(28.0, 56.0);
            let time = if data.config.appearance.show_seconds { clock.time_hms(data.config.appearance.clock_24h) } else { clock.time_hm(data.config.appearance.clock_24h) };
            c.g.text(&time, Rect::new(inner.x, inner.y + 2.0, inner.w, big * 1.15), &skin.ts(big, 600, skin.on()).align(HAlign::Center));
            c.g.text(&clock.date_long(), Rect::new(inner.x, inner.y + big * 1.15 + 2.0, inner.w, 22.0), &skin.ts(13.0, 500, skin.on()).align(HAlign::Center));
            let mut sub = clock.greeting().to_string();
            if let Some(wx) = &data.weather {
                sub = format!("{} · {} {}", sub, data.temp_short(wx.temperature_c), wx.description);
            }
            c.g.text(&sub, Rect::new(inner.x, r.bottom() - 32.0, inner.w, 18.0), &skin.ts(11.5, 400, skin.variant()).align(HAlign::Center));
        }
        WidgetKind::System => {
            c.g.text("System", Rect::new(inner.x, inner.y, inner.w, 22.0), &skin.ts(15.0, 600, skin.on()));
            let m = &data.metrics;
            let rows: Vec<(&str, String)> = vec![
                ("dns", m.hostname.clone()),
                ("person", m.username.clone()),
                ("speed", format!("CPU {:.0}% · RAM {:.0}%", m.cpu_percent, m.memory_percent())),
                ("memory", format!("{} / {}", fmt::format_bytes(m.memory_used_bytes, true), fmt::format_bytes(m.memory_total_bytes, true))),
                ("schedule", fmt::format_uptime(m.uptime_secs)),
            ];
            let row_h = ((inner.h - 28.0) / rows.len() as f32).clamp(16.0, 24.0);
            for (i, (icon, value)) in rows.iter().enumerate() {
                let y = inner.y + 28.0 + i as f32 * row_h;
                let ir = Rect::new(inner.x, y, 18.0, row_h);
                c.g.icon(icon, ir, 15.0, skin.primary());
                c.g.text(value, Rect::new(inner.x + 22.0, y, inner.w - 22.0, row_h), &skin.ts(11.5, 500, skin.variant()));
            }
        }
        WidgetKind::Note | WidgetKind::PluginNote => {
            if let Some((title, body)) = widget_note(data, wc) {
                let label = if wc.kind == WidgetKind::PluginNote { "Plugin note" } else { "Note" };
                c.g.text(label, Rect::new(inner.x, inner.y, inner.w, 16.0), &skin.ts(10.0, 600, skin.primary()));
                c.g.text(&title, Rect::new(inner.x, inner.y + 18.0, inner.w, 24.0), &skin.ts(15.0, 600, skin.on()));
                c.g.text(&body, Rect::new(inner.x, inner.y + 46.0, inner.w, inner.h - 46.0), &skin.ts(12.0, 400, skin.variant()).wrap().line_height(17.0));
            } else {
                c.g.text("Note", Rect::new(inner.x, inner.y, inner.w, 20.0), &skin.ts(13.0, 600, skin.variant()).align(HAlign::Center));
            }
        }
    }
    if edit {
        // Edit chrome: border, move handle, resize handle and delete button.
        c.hits.push(Hit { rect: r, hover: Some(format!("widget.{index}")), kind: HitKind::WidgetMove(index) });
        c.g.stroke_round(Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0), skin.r(24.0), skin.primary(), 2.0);
        // Drag indicator pill in the top-left corner.
        let handle = Rect::new(r.x + 10.0, r.y + 10.0, 30.0, 22.0);
        c.g.fill_round(handle, 11.0, skin.primary().with_alpha(0.95));
        c.g.icon("drag_indicator", handle, 18.0, skin.on_primary());
        // Delete button top-right.
        let del = Rect::new(r.right() - 34.0, r.y + 8.0, 26.0, 26.0);
        let dh = c.hover(&format!("widget.del.{index}"));
        c.g.fill_circle(del.cx(), del.cy(), 13.0, skin.palette.error_container.mix(skin.palette.error, 0.25 * dh));
        c.g.icon("close", del, 16.0, skin.palette.on_error_container);
        c.hit(&format!("widget.del.{index}"), del, Action::RemoveWidget(index));
        // Resize handle bottom-right.
        let res = Rect::new(r.right() - 32.0, r.bottom() - 32.0, 26.0, 26.0);
        c.g.fill_round(res, 9.0, skin.primary().with_alpha(0.95));
        c.g.icon("open_in_full", res, 15.0, skin.on_primary());
        c.hits.push(Hit { rect: res, hover: Some(format!("widget.resize.{index}")), kind: HitKind::WidgetResize(index) });
        let _ = ui;
    }
}

fn draw_edit_toolbar(c: &mut Canvas, data: &AppData, _ui: &UiState, skin: &Skin, w: f32, _h: f32) {
    let has_plugin_note = !data.plugin_notes.is_empty();
    let buttons: Vec<(&str, &str, Action, bool)> = {
        let mut v = vec![
            ("add", "Clock", Action::AddWidget(WidgetKind::Clock), false),
            ("add", "System", Action::AddWidget(WidgetKind::System), false),
            ("add", "Note", Action::AddWidget(WidgetKind::Note), false),
        ];
        if has_plugin_note {
            v.push(("add", "Plugin note", Action::AddWidget(WidgetKind::PluginNote), false));
        }
        v.push(("restart_alt", "Reset", Action::ResetWidgets, false));
        v.push(("check", "Done", Action::SetFlag(Flag::WidgetsEditMode, false), true));
        v
    };
    let bar_w = 148.0 + buttons.len() as f32 * 104.0;
    let bar = Rect::new((w - bar_w) * 0.5, 22.0, bar_w, 58.0);
    c.card(skin, bar, 29.0, skin.panel());
    c.g.icon("widgets", Rect::new(bar.x + 16.0, bar.cy() - 12.0, 24.0, 24.0), 22.0, skin.primary());
    c.g.text("Edit widgets", Rect::new(bar.x + 46.0, bar.y, 100.0, bar.h), &skin.ts(14.0, 600, skin.on()));
    let mut x = bar.x + 146.0;
    for (icon, label, act, primary) in buttons {
        let id = format!("widgets.tb.{label}");
        let rect = Rect::new(x, bar.y + 12.0, 98.0, 34.0);
        c.pill_button(skin, &id, rect, label, Some(icon), primary, act);
        x += 104.0;
    }
}
