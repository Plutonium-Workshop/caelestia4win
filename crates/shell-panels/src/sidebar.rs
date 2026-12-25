//! Notification sidebar with three tabs: Notifications, Clipboard, Controls.

use crate::*;
use shell_core::format as f;

pub const SIDEBAR_H: f32 = 800.0;

pub fn draw_sidebar(c: &mut Canvas, data: &AppData, ui: &UiState) {
    let skin = Skin::new(data);
    let w = c.g.width;
    let h = c.g.height;
    let open = ui.open_value(Panel::Sidebar, c.now);
    let t = Easing::EmphasizedDecel.sample(open.clamp(0.0, 1.0));
    let s = 0.95 + 0.05 * t;
    c.g.set_view(s, w * 0.5 * (1.0 - s) + (1.0 - t) * 26.0, h * 0.5 * (1.0 - s));
    c.card(&skin, Rect::new(0.0, 0.0, w, h), skin.r(28.0), skin.panel());

    let tabs = [SidebarTab::Notifications, SidebarTab::Clipboard, SidebarTab::Controls];
    let seg = Rect::new(16.0, 16.0, w - 32.0, 46.0);
    c.g.fill_round(seg, 23.0, skin.palette.surface_container_highest.with_alpha(0.90));
    let tw = (seg.w - 8.0) / 3.0;
    for (i, tab) in tabs.iter().enumerate() {
        let r = Rect::new(seg.x + 4.0 + i as f32 * tw, seg.y + 4.0, tw, seg.h - 8.0);
        let id = format!("sidebar.tab.{i}");
        let hv = c.hover(&id);
        let active = ui.sidebar_tab == *tab;
        if active {
            c.g.fill_round(r, 19.0, skin.palette.primary);
        } else if hv > 0.01 {
            c.g.fill_round(r, 19.0, skin.palette.on_surface.with_alpha(0.08 * hv));
        }
        let fg = if active { skin.on_primary() } else { skin.variant().mix(skin.on(), 0.6 * hv) };
        c.g.icon(tab.icon(), Rect::new(r.x + 14.0, r.cy() - 10.0, 20.0, 20.0), 19.0, fg);
        c.g.text(tab.label(), Rect::new(r.x + 38.0, r.y, r.w - 46.0, r.h), &skin.ts(12.5, 600, fg));
        c.hit(&id, r, Action::SetSidebarTab(*tab));
    }

    let content = Rect::new(16.0, 76.0, w - 32.0, h - 90.0);
    match ui.sidebar_tab {
        SidebarTab::Notifications => draw_notifications(c, data, ui, &skin, content),
        SidebarTab::Clipboard => draw_clipboard(c, data, ui, &skin, content),
        SidebarTab::Controls => draw_controls(c, data, ui, &skin, content),
    }
    c.g.set_view(1.0, 0.0, 0.0);
}

fn draw_notifications(c: &mut Canvas, data: &AppData, ui: &UiState, skin: &Skin, area: Rect) {
    let dnd = data.config.notifications.dnd;
    let dnd_btn = Rect::new(area.x, area.y, (area.w - 10.0) * 0.62, 40.0);
    let id = "sidebar.dnd";
    let hv = c.hover(id);
    c.g.fill_round(dnd_btn, 20.0, if dnd { skin.palette.primary } else { skin.card_high().mix(skin.palette.on_surface, 0.06 * hv) });
    let fg = if dnd { skin.on_primary() } else { skin.on() };
    c.g.icon(if dnd { "do_not_disturb_on" } else { "do_not_disturb_off" }, Rect::new(dnd_btn.x + 14.0, dnd_btn.cy() - 10.0, 20.0, 20.0), 19.0, fg);
    c.g.text("Do Not Disturb", Rect::new(dnd_btn.x + 42.0, dnd_btn.y, dnd_btn.w - 52.0, dnd_btn.h), &skin.ts(12.5, 600, fg));
    c.hit(id, dnd_btn, Action::SetFlag(Flag::NotificationsDnd, !dnd));
    let clear_btn = Rect::new(dnd_btn.right() + 10.0, area.y, area.w - dnd_btn.w - 10.0, 40.0);
    c.pill_button(skin, "sidebar.clear_notifs", clear_btn, "Clear all", Some("delete_sweep"), false, Action::ClearNotifications);

    let list = Rect::new(area.x, area.y + 52.0, area.w, area.h - 52.0 - 40.0);
    c.g.push_clip(list);
    if data.notifications.is_empty() {
        if let Some(dino) = &data.dino {
            let ir = Rect::new(list.cx() - 64.0, list.y + list.h * 0.34 - 60.0, 128.0, 84.0);
            c.g.image_fit("sidebar.dino", dino, ir, 0.9);
        } else {
            c.g.icon("notifications_none", Rect::new(list.cx() - 28.0, list.y + list.h * 0.34 - 44.0, 56.0, 56.0), 48.0, skin.variant().with_alpha(0.45));
        }
        c.g.text("All up to date!", Rect::new(list.x, list.y + list.h * 0.34 + 34.0, list.w, 26.0), &skin.ts(16.0, 600, skin.on()).align(HAlign::Center));
        c.g.text("You are all caught up.", Rect::new(list.x, list.y + list.h * 0.34 + 64.0, list.w, 20.0), &skin.ts(11.5, 400, skin.variant().with_alpha(0.8)).align(HAlign::Center));
    } else {
        let card_h = 100.0;
        let total = (data.notifications.len() as f32 * (card_h + 8.0) - 8.0).max(0.0);
        // Report the real content height so wheel scrolling stops at the end.
        c.scroll_content_h = total;
        c.scroll_view_h = list.h;
        let max_scroll = (total - list.h).max(0.0);
        let offset = ui.notif_scroll.clamp(0.0, max_scroll);
        for (i, n) in data.notifications.iter().enumerate() {
            let y = list.y + i as f32 * (card_h + 8.0) - offset;
            if y + card_h < list.y - 4.0 || y > list.bottom() + 4.0 {
                continue;
            }
            let r = Rect::new(list.x, y, list.w, card_h);
            let id = format!("notif.card.{i}");
            let hv = c.hover(&id);
            c.card_flat(skin, r, skin.r(16.0), skin.card().mix(skin.palette.on_surface, 0.05 * hv));
            let color = shell_core::models::category_color(&n.app, skin.primary());
            let tile = Rect::new(r.x + 12.0, r.y + 12.0, 36.0, 36.0);
            c.g.fill_round(tile, 11.0, color.with_alpha(0.34));
            let letter = n.app.chars().next().unwrap_or('N').to_uppercase().to_string();
            c.g.text(&letter, tile, &skin.ts(15.0, 700, skin.on()).align(HAlign::Center));
            if !n.read {
                c.g.fill_circle(tile.right() - 3.0, tile.y + 3.0, 3.5, skin.primary());
            }
            let tx = tile.right() + 10.0;
            let close = Rect::new(r.right() - 36.0, r.y + 8.0, 26.0, 26.0);
            c.g.text(&format!("{} · {}", n.app, f::format_time_ago(n.timestamp_ms, c.now)), Rect::new(tx, r.y + 9.0, close.x - tx - 4.0, 16.0), &skin.ts(10.0, 600, skin.variant()));
            c.g.text(&n.title, Rect::new(tx, r.y + 25.0, close.x - tx - 4.0, 20.0), &skin.ts(13.0, 600, skin.on()));
            c.g.text(&n.body, Rect::new(tx, r.y + 45.0, r.right() - tx - 12.0, 46.0), &skin.ts(11.0, 400, skin.variant()).wrap().line_height(15.0));
            if let Some(p) = n.progress {
                let bar = Rect::new(tx, r.bottom() - 13.0, r.w - 60.0, 4.0);
                c.g.fill_round(bar, 2.0, skin.palette.surface_container_highest);
                c.g.fill_round(Rect::new(bar.x, bar.y, bar.w * (p as f32 / 100.0).clamp(0.0, 1.0), bar.h), 2.0, skin.primary());
            }
            c.hit(&id, r, Action::NotificationActivate(n.id));
            let cid = format!("notif.close.{i}");
            let chv = c.hover(&cid);
            c.g.fill_circle(close.cx(), close.cy(), 12.0, skin.palette.on_surface.with_alpha(0.10 * chv));
            c.g.icon("close", close, 16.0, skin.variant());
            c.hit(&cid, close, Action::NotificationDismiss(n.id));
        }
    }
    c.g.pop_clip();

    // Footer: honest status of Windows notification mirroring.
    let foot = Rect::new(area.x, area.bottom() - 34.0, area.w, 34.0);
    c.g.fill_round(foot, 12.0, skin.palette.surface_container_low.with_alpha(0.65));
    c.g.icon("info", Rect::new(foot.x + 8.0, foot.cy() - 10.0, 20.0, 20.0), 16.0, skin.variant());
    c.g.text(&data.notif_system_status, Rect::new(foot.x + 32.0, foot.y + 3.0, foot.w - 40.0, foot.h - 6.0), &skin.ts(9.5, 400, skin.variant()).wrap().line_height(11.5));
}

fn draw_clipboard(c: &mut Canvas, data: &AppData, ui: &UiState, skin: &Skin, area: Rect) {
    let field = Rect::new(area.x, area.y, area.w, 44.0);
    let focused = ui.focus == Some(TextField::ClipSearch);
    c.text_field(skin, "clip.search", field, &ui.clip_search, "Search clipboard history…", focused, TextField::ClipSearch, Some("search"), None);
    let row = Rect::new(area.x, area.y + 54.0, area.w, 34.0);
    let paused = data.config.clipboard.paused;
    let pause_btn = Rect::new(row.x, row.y, 136.0, row.h);
    c.pill_button(skin, "clip.pause", pause_btn, if paused { "Paused" } else { "Recording" }, Some(if paused { "play_arrow" } else { "pause" }), paused, Action::SetFlag(Flag::ClipboardPaused, !paused));
    let clear = Rect::new(row.right() - 110.0, row.y, 110.0, row.h);
    c.pill_button(skin, "clip.clear", clear, "Clear all", Some("delete_sweep"), false, Action::ClipboardClear);
    c.g.text(&format!("{} entries", data.clipboard.len()), Rect::new(pause_btn.right() + 8.0, row.y, clear.x - pause_btn.right() - 16.0, row.h), &skin.ts(10.5, 500, skin.variant()).align(HAlign::Center));

    let list = Rect::new(area.x, row.bottom() + 12.0, area.w, area.bottom() - row.bottom() - 12.0);
    let q = ui.clip_search.trim().to_lowercase();
    let filtered: Vec<(usize, &ClipboardEntry)> = data
        .clipboard
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            q.is_empty()
                || e.text.as_ref().map(|t| t.to_lowercase().contains(&q)).unwrap_or(false)
                || e.source.to_lowercase().contains(&q)
                || (e.kind == ClipKind::Image && "image picture screenshot".contains(&q))
        })
        .collect();
    c.g.push_clip(list);
    if filtered.is_empty() {
        c.g.icon("content_paste_off", Rect::new(list.cx() - 26.0, list.y + list.h * 0.3, 52.0, 52.0), 44.0, skin.variant().with_alpha(0.45));
        c.g.text(if data.clipboard.is_empty() { "Clipboard history is empty" } else { "No matching clipboard entries" }, Rect::new(list.x, list.y + list.h * 0.3 + 64.0, list.w, 24.0), &skin.ts(14.0, 600, skin.variant()).align(HAlign::Center));
        c.g.text(if data.clipboard.is_empty() { "Copy text or an image and it appears here." } else { "Try a different search." }, Rect::new(list.x, list.y + list.h * 0.3 + 90.0, list.w, 20.0), &skin.ts(11.0, 400, skin.variant().with_alpha(0.8)).align(HAlign::Center));
        c.g.pop_clip();
        return;
    }
    let total = (filtered.iter().map(|(_, e)| if e.kind == ClipKind::Image { 128.0 } else { 84.0 } + 8.0).sum::<f32>() - 8.0).max(0.0);
    // Report the real content height so wheel scrolling stops at the end.
    c.scroll_content_h = total;
    c.scroll_view_h = list.h;
    let mut y = 0.0f32;
    let offset = ui.clip_scroll.clamp(0.0, (total - list.h).max(0.0));
    for (orig_i, e) in &filtered {
        let is_img = e.kind == ClipKind::Image;
        let h = if is_img { 128.0 } else { 84.0 };
        let top = list.y + y - offset;
        if top + h < list.y - 4.0 || top > list.bottom() + 4.0 {
            y += h + 8.0;
            continue;
        }
        let r = Rect::new(list.x, top, list.w, h);
        let id = format!("clip.entry.{orig_i}");
        let hv = c.hover(&id);
        c.card_flat(skin, r, skin.r(16.0), skin.card().mix(skin.palette.on_surface, 0.05 * hv));
        let close = Rect::new(r.right() - 34.0, r.y + 8.0, 26.0, 26.0);
        if is_img {
            let thumb = Rect::new(r.x + 12.0, r.y + 12.0, 124.0, 84.0);
            c.g.fill_round(thumb, 12.0, skin.palette.surface_container_highest);
            if let Some(t) = &e.thumb {
                c.g.image_cover(&format!("clip.thumb.{orig_i}"), t, thumb, 12.0, false, 1.0);
            } else {
                c.g.icon("image", thumb, 30.0, skin.variant());
            }
            let tx = thumb.right() + 12.0;
            c.g.text("Image", Rect::new(tx, r.y + 14.0, close.x - tx - 4.0, 20.0), &skin.ts(13.0, 600, skin.on()));
            c.g.text(&format!("{} × {}", e.width, e.height), Rect::new(tx, r.y + 36.0, close.x - tx - 4.0, 18.0), &skin.ts(11.0, 500, skin.variant()));
            c.g.text(&format!("{} · {} ago", if e.source.is_empty() { "Clipboard" } else { &e.source }, f::format_time_ago(e.timestamp_ms, c.now)), Rect::new(tx, r.y + 56.0, close.x - tx - 4.0, 18.0), &skin.ts(10.0, 400, skin.variant()));
        } else {
            let text = e.text.as_deref().unwrap_or("");
            let preview: String = text.lines().take(3).collect::<Vec<_>>().join("\n");
            c.g.text(&preview, Rect::new(r.x + 14.0, r.y + 10.0, r.w - 56.0, 46.0), &skin.ts(12.0, 400, skin.on()).wrap().line_height(15.5));
            let meta_y = r.bottom() - 24.0;
            c.g.icon("content_copy", Rect::new(r.x + 14.0, meta_y, 16.0, 16.0), 13.0, skin.primary());
            c.g.text(&format!("{} · {}", f::format_time_ago(e.timestamp_ms, c.now), if e.source.is_empty() { "Clipboard" } else { &e.source }), Rect::new(r.x + 34.0, meta_y, r.w - 90.0, 16.0), &skin.ts(9.5, 500, skin.variant()));
        }
        c.hit(&id, r, Action::ClipboardCopy(e.id));
        let cid = format!("clip.close.{orig_i}");
        let chv = c.hover(&cid);
        c.g.fill_circle(close.cx(), close.cy(), 12.0, skin.palette.on_surface.with_alpha(0.10 * chv));
        c.g.icon("close", close, 16.0, skin.variant());
        c.hit(&cid, close, Action::ClipboardDelete(e.id));
        y += h + 8.0;
    }
    c.g.pop_clip();
}

fn draw_controls(c: &mut Canvas, data: &AppData, _ui: &UiState, skin: &Skin, area: Rect) {
    let gap = 10.0;
    let tile_w = (area.w - gap) * 0.5;
    let tile_h = 72.0;
    struct Tile {
        title: String,
        sub: String,
        icon: &'static str,
        on: bool,
        enabled: bool,
        action: Action,
    }
    let n = &data.network;
    let plan_name = data.power.plans.iter().find(|p| p.active).map(|p| p.name.clone()).unwrap_or_else(|| "Power plan".into());
    let tiles: Vec<Tile> = vec![
        Tile {
            title: "Wi-Fi".into(),
            sub: if !n.wifi_known { "No Wi-Fi radio".into() } else if n.wifi_enabled { n.wifi_status.clone() } else { "Off".into() },
            icon: if n.wifi_enabled { "wifi" } else { "wifi_off" },
            on: n.wifi_enabled,
            enabled: n.wifi_known,
            action: Action::ToggleWifi(!n.wifi_enabled),
        },
        Tile {
            title: "Bluetooth".into(),
            sub: if !n.bluetooth_known { "No Bluetooth radio".into() } else if n.bluetooth_enabled { "On".into() } else { "Off".into() },
            icon: if n.bluetooth_enabled { "bluetooth" } else { "bluetooth_disabled" },
            on: n.bluetooth_enabled,
            enabled: n.bluetooth_known,
            action: Action::ToggleBluetooth(!n.bluetooth_enabled),
        },
        Tile {
            title: "Do Not Disturb".into(),
            sub: if data.config.notifications.dnd { "Notifications paused".into() } else { "Notifications active".into() },
            icon: if data.config.notifications.dnd { "do_not_disturb_on" } else { "notifications" },
            on: data.config.notifications.dnd,
            enabled: true,
            action: Action::SetFlag(Flag::NotificationsDnd, !data.config.notifications.dnd),
        },
        Tile {
            title: "Keep awake".into(),
            sub: if data.config.power.keep_awake { "Display stays on".into() } else { "Normal power saving".into() },
            icon: "coffee",
            on: data.config.power.keep_awake,
            enabled: true,
            action: Action::SetFlag(Flag::KeepAwake, !data.config.power.keep_awake),
        },
        Tile {
            title: "Game mode".into(),
            sub: if data.config.power.game_mode { "Bar hidden, popups paused".into() } else { "Normal shell layout".into() },
            icon: "sports_esports",
            on: data.config.power.game_mode,
            enabled: true,
            action: Action::SetFlag(Flag::GameMode, !data.config.power.game_mode),
        },
        Tile {
            title: "Power plan".into(),
            sub: plan_name,
            icon: "bolt",
            on: false,
            enabled: !data.power.plans.is_empty(),
            action: Action::CyclePowerPlan,
        },
    ];
    for (i, t) in tiles.iter().enumerate() {
        let col = i % 2;
        let row = i / 2;
        let r = Rect::new(area.x + col as f32 * (tile_w + gap), area.y + row as f32 * (tile_h + gap), tile_w, tile_h);
        let id = format!("controls.tile.{i}");
        let hv = c.hover(&id);
        let fill = if !t.enabled {
            skin.card().with_alpha(0.55)
        } else if t.on {
            skin.palette.primary_container.mix(skin.primary(), 0.22 * hv)
        } else {
            skin.card().mix(skin.palette.on_surface, 0.06 * hv)
        };
        c.shadow_round(skin, r, skin.r(20.0));
        c.g.fill_round(r, skin.r(20.0), fill);
        c.g.stroke_round(Rect::new(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0), skin.r(20.0) - 0.5, skin.outline_c(), 1.0);
        let icon_bg = Rect::new(r.x + 12.0, r.y + 14.0, 36.0, 36.0);
        let icon_c = if !t.enabled {
            skin.variant().with_alpha(0.5)
        } else if t.on {
            skin.palette.on_primary_container
        } else {
            skin.on().mix(skin.primary(), 0.4 + 0.4 * hv)
        };
        c.g.fill_round(icon_bg, 12.0, if t.on { skin.palette.primary.with_alpha(0.92) } else { skin.palette.on_surface.with_alpha(0.08) });
        c.g.icon(t.icon, icon_bg, 21.0, if t.on { skin.on_primary() } else { icon_c });
        c.g.text(&t.title, Rect::new(r.x + 58.0, r.y + 14.0, r.w - 68.0, 20.0), &skin.ts(12.5, 600, if t.enabled { skin.on() } else { skin.variant().with_alpha(0.7) }));
        c.g.text(&t.sub, Rect::new(r.x + 58.0, r.y + 35.0, r.w - 68.0, 26.0), &skin.ts(10.0, 400, skin.variant().with_alpha(if t.enabled { 0.9 } else { 0.5 })).wrap().line_height(13.0));
        if t.enabled {
            c.hit(&id, r, t.action.clone());
        }
    }
    let mut y = area.y + 3.0 * tile_h + 2.0 * gap + 12.0;

    // Volume card.
    let vol = Rect::new(area.x, y, area.w, 100.0);
    c.card_flat(skin, vol, skin.r(20.0), skin.card());
    c.g.icon(if data.audio.muted { "volume_off" } else { "volume_up" }, Rect::new(vol.x + 14.0, vol.y + 14.0, 22.0, 22.0), 20.0, skin.primary());
    c.g.text("Volume", Rect::new(vol.x + 42.0, vol.y + 12.0, 120.0, 22.0), &skin.ts(13.0, 600, skin.on()));
    c.g.text(&data.audio.device_name, Rect::new(vol.x + 14.0, vol.y + 38.0, vol.w - 82.0, 18.0), &skin.ts(10.0, 400, skin.variant()));
    let mute = Rect::new(vol.right() - 50.0, vol.y + 10.0, 34.0, 34.0);
    c.icon_button(skin, "controls.mute", mute, if data.audio.muted { "volume_off" } else { "volume_up" }, 20.0, data.audio.muted, Action::ToggleMute);
    let slider = Rect::new(vol.x + 14.0, vol.y + 58.0, vol.w - 78.0, 32.0);
    c.slider(skin, "controls.volume", slider, SliderId::Volume, data.audio.volume, 0.0, 1.0, false);
    c.g.text(&format!("{:.0}%", data.audio.volume * 100.0), Rect::new(vol.right() - 58.0, vol.y + 58.0, 46.0, 32.0), &skin.ts(12.5, 600, skin.on()).align(HAlign::Right));
    y += 108.0 + 12.0;

    // Brightness card.
    let br = Rect::new(area.x, y, area.w, 88.0);
    c.card_flat(skin, br, skin.r(20.0), skin.card());
    c.g.icon("brightness_6", Rect::new(br.x + 14.0, br.y + 12.0, 22.0, 22.0), 20.0, skin.primary());
    c.g.text("Brightness", Rect::new(br.x + 42.0, br.y + 10.0, 160.0, 22.0), &skin.ts(13.0, 600, skin.on()));
    c.g.text("Software gamma ramp", Rect::new(br.x + 14.0, br.y + 34.0, br.w - 80.0, 16.0), &skin.ts(10.0, 400, skin.variant()));
    let bslider = Rect::new(br.x + 14.0, br.y + 50.0, br.w - 78.0, 30.0);
    c.slider(skin, "controls.brightness", bslider, SliderId::Brightness, data.brightness, 15.0, 100.0, false);
    c.g.text(&format!("{:.0}%", data.brightness), Rect::new(br.right() - 58.0, br.y + 50.0, 46.0, 30.0), &skin.ts(12.5, 600, skin.on()).align(HAlign::Right));
    y += 88.0 + 12.0;

    // Quick actions row.
    if y + 40.0 < area.bottom() {
        let bw = (area.w - 16.0) / 3.0;
        let a = Rect::new(area.x, y, bw, 36.0);
        let b = Rect::new(area.x + bw + 8.0, y, bw, 36.0);
        let d = Rect::new(area.x + (bw + 8.0) * 2.0, y, bw, 36.0);
        c.pill_button(skin, "controls.screenshot", a, "Screenshot", Some("photo_camera"), false, Action::Screenshot);
        c.pill_button(skin, "controls.nexus", b, "Nexus", Some("settings"), false, Action::OpenPanel(Panel::Nexus));
        c.pill_button(skin, "controls.lock", d, "Lock", Some("lock"), false, Action::SessionAction(SessionAction::Lock));
        y += 36.0 + 12.0;
    }
    // Network / display info fills the remaining space.
    if y + 60.0 < area.bottom() {
        let info = Rect::new(area.x, y, area.w, area.bottom() - y);
        c.card_flat(skin, info, skin.r(20.0), skin.card());
        c.g.text("System status", Rect::new(info.x + 14.0, info.y + 10.0, info.w - 28.0, 20.0), &skin.ts(12.0, 600, skin.on()));
        let mon = data.active_monitor();
        let adapters: Vec<String> = n.adapters.iter().filter(|a| a.connected).take(2).map(|a| if a.kind.is_empty() { a.name.clone() } else { format!("{} ({})", a.name, a.kind) }).collect();
        let lines = vec![
            format!("Network: {}", if adapters.is_empty() { if n.online { "Connected".into() } else { "Offline".into() } } else { adapters.join(", ") }),
            format!("Display: {}×{} @ {} Hz · {:.0}% scale", mon.width, mon.height, mon.refresh_hz, mon.scale * 100.0),
            format!("Battery: {}", if data.metrics.battery.present { format!("{}%{}", data.metrics.battery.percent, if data.metrics.battery.charging { " charging" } else { "" }) } else { "AC power".into() }),
        ];
        for (i, line) in lines.iter().enumerate() {
            let ly = info.y + 36.0 + i as f32 * 18.0;
            if ly + 16.0 < info.bottom() {
                c.g.text(line, Rect::new(info.x + 14.0, ly, info.w - 28.0, 16.0), &skin.ts(10.0, 400, skin.variant()));
            }
        }
    }
}
