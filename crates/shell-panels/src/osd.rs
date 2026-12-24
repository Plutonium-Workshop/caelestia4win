//! Contextual OSD: vertical volume / brightness slider and notification toast.

use crate::*;

pub fn draw_osd(c: &mut Canvas, data: &AppData, ui: &UiState) {
    let skin = Skin::new(data);
    let w = c.g.width;
    let h = c.g.height;
    if w > 200.0 {
        draw_toast(c, data, ui, &skin, w, h);
        return;
    }
    // Vertical Caelestia slider card.
    c.card(&skin, Rect::new(0.0, 0.0, w, h), 42.0, skin.panel());
    let cx = w * 0.5;
    let (icon, value, min, max, sid, label, active_color) = match &ui.osd_kind {
        OsdKind::Brightness => {
            let v = data.brightness.clamp(15.0, 100.0);
            let ic = if v < 40.0 { "brightness_low" } else if v < 75.0 { "brightness_6" } else { "brightness_high" };
            (ic, v, 15.0, 100.0, SliderId::Brightness, "Brightness", skin.primary())
        }
        _ => {
            let muted = data.audio.muted;
            let v = if muted { 0.0 } else { data.audio.volume * 100.0 };
            let ic = if muted || v <= 0.5 { "volume_off" } else if v < 50.0 { "volume_down" } else { "volume_up" };
            (ic, v, 0.0, 100.0, SliderId::Volume, "Volume", if muted { skin.variant() } else { skin.primary() })
        }
    };
    c.g.fill_circle(cx, 44.0, 22.0, skin.card_highest());
    c.g.icon(icon, Rect::new(cx - 22.0, 22.0, 44.0, 44.0), 26.0, active_color);
    c.slider(&skin, "osd.slider", Rect::new(cx - 22.0, 78.0, 44.0, 118.0), sid, value, min, max, true);
    let text = match ui.osd_kind {
        OsdKind::Volume if data.audio.muted => "Muted".to_string(),
        _ => format!("{:.0}%", value),
    };
    c.g.text(&text, Rect::new(4.0, 200.0, w - 8.0, 22.0), &skin.ts(15.0, 700, skin.on()).align(HAlign::Center));
    c.g.text(label, Rect::new(4.0, 222.0, w - 8.0, 16.0), &skin.ts(10.0, 500, skin.variant()).align(HAlign::Center));
}

fn draw_toast(c: &mut Canvas, data: &AppData, ui: &UiState, skin: &Skin, w: f32, h: f32) {
    let OsdKind::Notification(n) = &ui.osd_kind else { return };
    let r = Rect::new(0.0, 0.0, w, h);
    c.card(skin, r, 24.0, skin.panel());
    let tile = Rect::new(16.0, (h - 46.0) * 0.5, 46.0, 46.0);
    let color = shell_core::models::category_color(&n.app, skin.primary());
    c.g.fill_round(tile, 14.0, color.with_alpha(0.35));
    if let Some(letter) = n.app.chars().next() {
        c.g.text(&letter.to_uppercase().to_string(), tile, &skin.ts(20.0, 700, skin.on()).align(HAlign::Center));
    }
    let x = tile.right() + 14.0;
    c.g.text(&n.app, Rect::new(x, 16.0, w - x - 16.0, 16.0), &skin.ts(10.5, 600, skin.variant()));
    c.g.text(&n.title, Rect::new(x, 32.0, w - x - 16.0, 22.0), &skin.ts(14.0, 600, skin.on()));
    let body = if n.body.is_empty() { n.app.clone() } else { n.body.clone() };
    c.g.text(&body, Rect::new(x, 54.0, w - x - 16.0, 20.0), &skin.ts(12.0, 400, skin.variant()));
    c.hit("osd.toast", r, Action::ToastOpenSidebar);
    let _ = data;
}
