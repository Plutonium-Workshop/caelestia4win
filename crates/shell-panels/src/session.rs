//! Power / session menu.

use crate::*;

pub fn draw_session(c: &mut Canvas, data: &AppData, ui: &UiState) {
    let skin = Skin::new(data);
    let w = c.g.width;
    let h = c.g.height;
    c.card(&skin, Rect::new(0.0, 0.0, w, h), skin.r(28.0), skin.panel());

    // Profile header.
    let user = if data.metrics.username.is_empty() { "User".to_string() } else { data.metrics.username.clone() };
    let initial = user.chars().next().unwrap_or('U').to_uppercase().to_string();
    let avatar = Rect::new(22.0, 22.0, 48.0, 48.0);
    c.g.fill_circle(avatar.cx(), avatar.cy(), 24.0, skin.primary_container());
    c.g.text(&initial, avatar, &skin.ts(20.0, 700, skin.on_primary_container()).align(HAlign::Center));
    c.g.text(&user, Rect::new(82.0, 22.0, w - 150.0, 24.0), &skin.ts(16.0, 600, skin.on()));
    c.g.text(&data.metrics.hostname, Rect::new(82.0, 46.0, w - 150.0, 20.0), &skin.ts(12.0, 400, skin.variant()));
    let close = Rect::new(w - 52.0, 26.0, 32.0, 32.0);
    c.icon_button(&skin, "session.close", close, "close", 18.0, false, Action::ClosePanel);

    c.g.text("Session", Rect::new(24.0, 86.0, w - 48.0, 18.0), &skin.ts(11.0, 600, skin.variant()));
    let actions = [SessionAction::Lock, SessionAction::Sleep, SessionAction::LogOut, SessionAction::Restart, SessionAction::Shutdown];
    let gap = 12.0;
    let cell_w = (w - 48.0 - gap * 2.0) / 3.0;
    let cell_h = 96.0;
    let start_y = 108.0;
    for (i, act) in actions.iter().enumerate() {
        let col = i % 3;
        let row = i / 3;
        let cell = Rect::new(24.0 + col as f32 * (cell_w + gap), start_y + row as f32 * (cell_h + gap), cell_w, cell_h);
        let id = format!("session.{}", act.label());
        let hv = c.hover(&id);
        let confirming = ui.session_confirm == Some(*act);
        c.g.fill_round(cell, skin.r(20.0), if confirming { skin.palette.error_container.with_alpha(0.9) } else { skin.card().mix(skin.palette.on_surface, 0.06 * hv) });
        if confirming {
            c.g.stroke_round(cell, skin.r(20.0), skin.palette.error, 2.0);
        }
        let circle = Rect::new(cell.cx() - 25.0, cell.y + 14.0, 50.0, 50.0);
        let base = if confirming {
            skin.palette.error
        } else if act.is_dangerous() && matches!(act, SessionAction::Shutdown | SessionAction::Restart | SessionAction::LogOut) {
            skin.palette.error_container.mix(skin.palette.error, 0.25 + 0.35 * hv)
        } else {
            skin.palette.primary_container.mix(skin.primary(), 0.3 * hv)
        };
        c.g.fill_circle(circle.cx(), circle.cy(), 25.0, base);
        let fg = if confirming { skin.palette.on_error } else if act.is_dangerous() && matches!(act, SessionAction::Shutdown | SessionAction::Restart | SessionAction::LogOut) { skin.palette.on_error_container } else { skin.palette.on_primary_container };
        c.g.icon(act.icon(), circle, 26.0, fg);
        c.g.text(if confirming { "Confirm" } else { act.label() }, Rect::new(cell.x, cell.bottom() - 26.0, cell.w, 18.0), &skin.ts(11.5, 600, skin.on()).align(HAlign::Center));
        c.hit(&id, cell, Action::SessionAction(*act));
    }
    // Footer: confirm hint or cancel.
    let footer = Rect::new(24.0, h - 54.0, w - 48.0, 36.0);
    if let Some(cfm) = ui.session_confirm {
        c.g.text(&format!("Click {} again to confirm", cfm.label()), Rect::new(footer.x, footer.y, footer.w - 110.0, footer.h), &skin.ts(11.5, 600, skin.palette.error));
        let cancel = Rect::new(footer.right() - 100.0, footer.y, 100.0, footer.h);
        c.pill_button(&skin, "session.cancel_confirm", cancel, "Cancel", Some("close"), false, Action::ClosePanel);
    } else {
        c.pill_button(&skin, "session.cancel", footer, "Cancel", Some("close"), false, Action::ClosePanel);
    }
}
