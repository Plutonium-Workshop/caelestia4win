//! Power / session menu, styled like Caelestia's right-edge column of large
//! rounded buttons.

use crate::*;

/// Panel width: an 80 px button column plus 16 px padding on each side.
pub const SESSION_W: f32 = 112.0;
/// Panel height: five 80 px buttons, 10 px gaps and 16 px top/bottom padding.
pub const SESSION_H: f32 = 472.0;
/// Distance between the panel and the right screen edge.
pub const SESSION_EDGE_GAP: f32 = 10.0;

pub fn draw_session(c: &mut Canvas, data: &AppData, ui: &UiState) {
    let skin = Skin::new(data);
    let w = c.g.width;
    let h = c.g.height;
    let open = ui.open_value(Panel::Session, c.now);
    let t = Easing::EmphasizedDecel.sample(open.clamp(0.0, 1.0));
    // Slide in from the right edge together with the open tween.
    c.g.set_view(1.0, (1.0 - t) * 28.0, 0.0);

    c.card(&skin, Rect::new(0.0, 0.0, w, h), skin.r(28.0), skin.panel());

    let actions = [SessionAction::Lock, SessionAction::Sleep, SessionAction::LogOut, SessionAction::Restart, SessionAction::Shutdown];
    let btn = skin.tokens.session_button.max(64.0).min(w - 32.0);
    let gap = 10.0;
    let x = (w - btn) * 0.5;
    let start_y = (h - (actions.len() as f32 * btn + (actions.len() - 1) as f32 * gap)) * 0.5;
    for (i, act) in actions.iter().enumerate() {
        let cell = Rect::new(x, start_y + i as f32 * (btn + gap), btn, btn);
        let id = format!("session.{}", act.label());
        let hv = c.hover(&id);
        let confirming = ui.session_confirm == Some(*act);
        // Inactive: `surfaceContainer`; hovered: `secondaryContainer` with
        // `onSecondaryContainer` content; confirming: `errorContainer`.
        let (fill, fg) = if confirming {
            (skin.palette.error_container, skin.palette.on_error_container)
        } else if hv > 0.01 {
            (skin.card().mix(skin.palette.secondary_container, hv), skin.on().mix(skin.palette.on_secondary_container, hv))
        } else {
            (skin.card(), skin.on())
        };
        let radius = if confirming { skin.r(28.0) } else { skin.r(20.0 + 8.0 * hv) };
        c.g.fill_round(cell, radius, fill);
        if confirming {
            c.g.stroke_round(cell, radius, skin.palette.error, 2.0);
        }
        let icon = if confirming { "check" } else { act.icon() };
        let s = 30.0;
        c.g.icon(icon, Rect::new(cell.cx() - 18.0, cell.y + 10.0, 36.0, 36.0), s, fg);
        let label = if confirming { "Confirm?" } else { act.label() };
        c.g.text(label, Rect::new(cell.x, cell.y + 53.0, cell.w, 17.0), &skin.ts(10.5, 600, fg).align(HAlign::Center));
        c.hit(&id, cell, Action::SessionAction(*act));
    }
    c.g.set_view(1.0, 0.0, 0.0);
}
