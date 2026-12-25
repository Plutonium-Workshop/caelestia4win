//! Contextual OSD: vertical volume / brightness slider and notification toast.

use crate::*;

/// Slider card width: a 30 px slider plus Caelestia's 16 px padding per side.
pub const OSD_W: f32 = 62.0;
/// Slider card height: a 150 px slider plus 16 px padding top and bottom.
pub const OSD_H: f32 = 182.0;
/// Distance between the slider card and the bottom of the screen.
pub const OSD_BOTTOM_GAP: f32 = 110.0;

pub fn draw_osd(c: &mut Canvas, data: &AppData, ui: &UiState) {
    let skin = Skin::new(data);
    let w = c.g.width;
    let h = c.g.height;
    if w > 200.0 {
        draw_toast(c, data, ui, &skin, w, h);
        return;
    }
    // Caelestia FilledSlider: thick pill track, fill in `secondary`, and a
    // circular `inverseSurface` handle that shows the value while moving.
    let (icon, value, min, max, sid, muted) = match &ui.osd_kind {
        OsdKind::Brightness => {
            let v = data.brightness.clamp(15.0, 100.0);
            let ic = if v < 40.0 { "brightness_low" } else if v < 75.0 { "brightness_6" } else { "brightness_high" };
            (ic, v, 15.0, 100.0, SliderId::Brightness, false)
        }
        _ => {
            let muted = data.audio.muted;
            let v = if muted { 0.0 } else { data.audio.volume * 100.0 };
            let ic = if muted || v <= 0.5 { "volume_off" } else if v < 50.0 { "volume_down" } else { "volume_up" };
            (ic, v, 0.0, 100.0, SliderId::Volume, muted)
        }
    };
    c.card(&skin, Rect::new(0.0, 0.0, w, h), skin.r(28.0), skin.panel());

    let tw = skin.tokens.osd_slider_width.clamp(24.0, 40.0);
    let th = skin.tokens.osd_slider_height.max(100.0);
    let track = Rect::new((w - tw) * 0.5, (h - th) * 0.5, tw, th);
    let t = ((value - min) / (max - min).max(1e-6)).clamp(0.0, 1.0);
    let r = tw * 0.5;
    let ky = track.y + (1.0 - t) * (th - tw) + r;
    c.g.fill_round(track, r, skin.palette.surface_container_high.with_alpha(0.95));
    // Fill from the handle centre down to the bottom of the track.
    let fh = (track.bottom() - ky).max(0.0);
    if fh > 0.5 {
        c.g.fill_round(Rect::new(track.x, ky, tw, fh), r, skin.palette.secondary);
    }
    c.slider_hit(track, sid, min, max, value);
    // Handle.
    c.g.fill_circle(track.cx(), ky, r, skin.palette.inverse_surface);
    if ui.osd_dragging {
        let txt = format!("{value:.0}");
        c.g.text(&txt, Rect::new(track.cx() - r, ky - 9.0, tw, 18.0), &skin.ts(11.0, 600, skin.palette.inverse_on_surface).align(HAlign::Center));
    } else {
        let s = 20.0;
        let col = if muted { skin.palette.inverse_on_surface.with_alpha(0.75) } else { skin.palette.inverse_on_surface };
        c.g.icon(icon, Rect::new(track.cx() - s * 0.5, ky - s * 0.5, s, s), s, col);
    }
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
