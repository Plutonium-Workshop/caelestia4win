//! Overview: blurred backdrop, workspace pills and a grid of live DWM
//! window thumbnails. The app registers the real thumbnails into the
//! `ThumbSlot`s recorded here.

use crate::*;
use shell_core::format as f;

pub fn draw_overview(c: &mut Canvas, data: &AppData, ui: &UiState) {
    let skin = Skin::new(data);
    let w = c.g.width;
    let h = c.g.height;
    let open = ui.open_value(Panel::Overview, c.now);
    let t = Easing::EmphasizedDecel.sample(open.clamp(0.0, 1.0));
    let s = 0.985 + 0.015 * t;

    // Backdrop: blurred capture of the desktop, or a palette gradient if the
    // capture is not available yet.
    if let Some(bg) = &data.overview_backdrop {
        c.g.image_cover(&data.overview_backdrop_key, bg, Rect::new(0.0, 0.0, w, h), 0.0, false, 1.0);
        c.g.fill_rect(Rect::new(0.0, 0.0, w, h), if data.dark() { Color::BLACK.with_alpha(0.42) } else { skin.palette.background.with_alpha(0.28) });
    } else {
        c.g.gradient_round(Rect::new(0.0, 0.0, w, h), 0.0, skin.palette.background, skin.palette.surface_container_lowest, true);
        c.g.fill_circle(w * 0.18, h * 0.16, h * 0.42, skin.palette.primary.with_alpha(0.10));
        c.g.fill_circle(w * 0.86, h * 0.84, h * 0.48, skin.palette.tertiary.with_alpha(0.09));
    }

    c.g.set_view(s, w * 0.5 * (1.0 - s), h * 0.5 * (1.0 - s) + (1.0 - t) * 18.0);

    // Header row.
    let head_y = 26.0;
    c.g.text("Overview", Rect::new(48.0, head_y, 220.0, 38.0), &skin.ts(26.0, 600, skin.on()));
    let count_chip = Rect::new(48.0 + 150.0, head_y + 8.0, 92.0, 24.0);
    c.chip(&skin, count_chip, &format!("{} windows", data.windows.len()), skin.on());
    let ws_label = data.workspaces.iter().find(|w| w.active).map(|w| format!("Workspace {}", w.index + 1)).unwrap_or_else(|| "Workspaces".into());
    let ws_chip = Rect::new(count_chip.right() + 10.0, head_y + 8.0, 124.0, 24.0);
    c.chip(&skin, ws_chip, &ws_label, skin.primary());

    // Top-right close hint.
    let hint = Rect::new(w - 260.0, head_y + 6.0, 212.0, 28.0);
    let ws_n = data.workspaces.len().max(1);
    c.g.text(
        &format!("{} apps indexed · {} workspace{}", data.apps.len(), ws_n, if ws_n == 1 { "" } else { "s" }),
        Rect::new(hint.x, hint.y, hint.w, hint.h),
        &skin.ts(11.5, 500, skin.variant()).align(HAlign::Right),
    );

    // Workspace pills.
    let n_ws = data.workspaces.len();
    if n_ws > 0 {
        let pill_w = 58.0;
        let gap = 10.0;
        let total = n_ws as f32 * pill_w + (n_ws as f32 - 1.0) * gap;
        let x0 = (w - total) * 0.5;
        let py = head_y + 2.0;
        c.g.fill_round(Rect::new(x0 - 8.0, py - 4.0, total + 16.0, 46.0), 23.0, skin.panel().with_alpha(0.72 * skin.alpha().max(0.6)));
        for (i, ws) in data.workspaces.iter().enumerate() {
            let r = Rect::new(x0 + i as f32 * (pill_w + gap), py, pill_w, 38.0);
            let id = format!("overview.ws.{i}");
            let hv = c.hover(&id);
            let active = ws.active || ws.index == data.active_workspace;
            let fill = if active { skin.primary() } else { skin.palette.on_surface.with_alpha(0.10 + 0.10 * hv) };
            c.g.fill_round(r, 19.0, fill);
            let fg = if active { skin.on_primary() } else { skin.on() };
            c.g.text(&(ws.index + 1).to_string(), Rect::new(r.x, r.y, r.w, r.h), &skin.ts(13.5, 700, fg).align(HAlign::Center));
            if ws.window_count > 0 {
                let dot = Rect::new(r.right() - 15.0, r.y + 7.0, 13.0, 13.0);
                c.g.fill_circle(dot.cx(), dot.cy(), 5.0, if active { skin.on_primary().with_alpha(0.22) } else { skin.primary().with_alpha(0.28) });
                c.g.text(&ws.window_count.min(9).to_string(), dot, &skin.ts(7.5, 700, if active { skin.on_primary() } else { skin.primary() }).align(HAlign::Center));
            }
            c.hit(&id, r, Action::WorkspaceSwitch(ws.index));
        }
    }

    // Window grid.
    let area = Rect::new(48.0, 104.0, w - 96.0, h - 104.0 - 40.0);
    if data.windows.is_empty() {
        let cy = area.y + area.h * 0.40;
        let ic = Rect::new(area.cx() - 44.0, cy - 74.0, 88.0, 88.0);
        c.g.fill_round(ic, 28.0, skin.primary().with_alpha(0.16));
        c.g.icon("grid_view", ic, 48.0, skin.primary());
        c.g.text("No open windows", Rect::new(area.x, cy + 28.0, area.w, 34.0), &skin.ts(24.0, 600, skin.on()).align(HAlign::Center));
        c.g.text("Open any app and it appears here as a live Windows thumbnail you can focus or close.", Rect::new(area.x + area.w * 0.2, cy + 68.0, area.w * 0.6, 48.0), &skin.ts(13.0, 400, skin.variant()).align(HAlign::Center).wrap());
        let b = Rect::new(area.cx() - 86.0, cy + 130.0, 172.0, 42.0);
        c.pill_button(&skin, "overview.open_launcher", b, "Open launcher", Some("search"), true, Action::OpenPanel(Panel::Launcher));
    } else {
        let n = data.windows.len();
        let cols = if area.w >= 1450.0 && n > 2 { 3 } else if n > 1 { 2 } else { 1 };
        let max_rows = (area.h / 300.0).floor().max(1.0) as usize;
        let cap = cols * max_rows;
        let shown = n.min(cap);
        let rows = (shown + cols - 1) / cols;
        let gap = 22.0;
        let card_w = ((area.w - gap * (cols as f32 - 1.0)) / cols as f32).min(620.0);
        let total_w = card_w * cols as f32 + gap * (cols as f32 - 1.0);
        let x0 = area.x + (area.w - total_w) * 0.5;
        let footer_h = 48.0;
        let thumb_h_max = (area.h - gap * (rows as f32 - 1.0)) / rows as f32 - footer_h;
        let thumb_h = (card_w * 0.5625).min(thumb_h_max).max(120.0);
        let card_h = thumb_h + footer_h;
        let total_h = card_h * rows as f32 + gap * (rows as f32 - 1.0);
        let y0 = area.y + ((area.h - total_h) * 0.42).max(0.0);
        for (i, win) in data.windows.iter().take(shown).enumerate() {
            let col = i % cols;
            let row = i / cols;
            let r = Rect::new(x0 + col as f32 * (card_w + gap), y0 + row as f32 * (card_h + gap), card_w, card_h);
            let id = format!("overview.win.{i}");
            let hv = c.hover(&id);
            let lift = -3.0 * hv;
            let r = Rect::new(r.x, r.y + lift, r.w, r.h);
            let fill = skin.panel().mix(skin.palette.on_surface, 0.07 * hv);
            c.card(&skin, r, skin.r(26.0), fill);
            let thumb = Rect::new(r.x + 8.0, r.y + 8.0, r.w - 16.0, thumb_h - 8.0);
            let bg = skin.palette.surface_container_lowest;
            c.g.fill_round(thumb, skin.r(19.0), bg);
            if win.minimized {
                c.g.icon("minimize", Rect::new(thumb.cx() - 26.0, thumb.cy() - 26.0, 52.0, 52.0), 42.0, skin.variant().with_alpha(0.45));
                c.g.text("Minimized", Rect::new(thumb.x, thumb.cy() + 32.0, thumb.w, 22.0), &skin.ts(13.0, 500, skin.variant()).align(HAlign::Center));
            } else {
                c.thumb_slots.push(ThumbSlot { hwnd: win.hwnd, rect: thumb });
            }
            // Footer strip.
            let fy = r.bottom() - footer_h;
            let icon = Rect::new(r.x + 16.0, fy + 10.0, 28.0, 28.0);
            let key = format!("overview.icon.{}", win.hwnd);
            let img = data.window_icons.get(&win.exe_path);
            c.app_tile(&skin, icon, &win.title, img, &key, 8.0);
            let title_x = icon.right() + 10.0;
            let close = Rect::new(r.right() - 42.0, fy + 8.0, 32.0, 32.0);
            let ws_chip = Rect::new(close.x - 60.0, fy + 13.0, 50.0, 22.0);
            c.chip(&skin, ws_chip, &format!("{}", win.workspace + 1), skin.primary());
            c.g.text(&win.title, Rect::new(title_x, fy + 4.0, (ws_chip.x - title_x - 8.0).max(10.0), 20.0), &skin.ts(13.0, 600, skin.on()));
            let sub = if win.foreground { "Active window".to_string() } else if win.minimized { "Minimized".into() } else { "Click to focus".to_string() };
            c.g.text(&sub, Rect::new(title_x, fy + 22.0, (ws_chip.x - title_x - 8.0).max(10.0), 16.0), &skin.ts(10.0, 500, if win.foreground { skin.primary() } else { skin.variant() }));
            let cid = format!("overview.win.close.{i}");
            let chv = c.hover(&cid);
            c.g.fill_circle(close.cx(), close.cy(), 16.0, skin.palette.error.with_alpha(0.12 + 0.24 * chv));
            c.g.icon("close", Rect::new(close.cx() - 10.0, close.cy() - 10.0, 20.0, 20.0), 18.0, skin.palette.error);
            c.hit(&cid, close, Action::WindowClose(win.hwnd));
            c.hit(&id, r, Action::WindowActivate(win.hwnd));
            if win.foreground {
                c.g.stroke_round(Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0), skin.r(26.0) - 1.0, skin.primary().with_alpha(0.65), 1.5);
            }
        }
        if n > shown {
            c.g.text(&format!("Showing {} of {} windows in this workspace", shown, n), Rect::new(area.x, h - 66.0, area.w, 20.0), &skin.ts(11.0, 500, skin.variant()).align(HAlign::Center));
        }
    }

    // Bottom hint.
    c.g.text("Click a window to focus it  ·  × closes the window  ·  click a workspace pill to switch  ·  Esc or click the backdrop to close", Rect::new(40.0, h - 40.0, w - 80.0, 22.0), &skin.ts(11.0, 500, skin.variant()).align(HAlign::Center));
    let _ = f::format_bytes;
    c.g.set_view(1.0, 0.0, 0.0);
}
