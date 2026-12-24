//! Caelestia-style lock dashboard layout. This overlay never asks for or
//! imitates a password: the "Lock Windows" button calls the native Windows
//! lock, where Windows handles PIN, password and Windows Hello itself.

use crate::dashboard::draw_ring;
use crate::*;
use shell_core::format as f;

pub fn draw_lock(c: &mut Canvas, data: &AppData, ui: &UiState) {
    let skin = Skin::new(data);
    let w = c.g.width;
    let h = c.g.height;
    let open = ui.open_value(Panel::Lock, c.now);
    let t = Easing::EmphasizedDecel.sample(open.clamp(0.0, 1.0));
    let s = 0.97 + 0.03 * t;

    // Background: current wallpaper with a soft dark scrim so the cards read
    // like the Caelestia lock dashboard.
    if let Some(bg) = &data.wallpaper {
        c.g.image_cover("lock.wallpaper", bg, Rect::new(0.0, 0.0, w, h), 0.0, false, 1.0);
        c.g.fill_rect(Rect::new(0.0, 0.0, w, h), Color::BLACK.with_alpha(if data.dark() { 0.40 } else { 0.24 }));
    } else {
        c.g.gradient_round(Rect::new(0.0, 0.0, w, h), 0.0, skin.palette.background, skin.palette.surface_container_lowest, true);
        c.g.fill_circle(w * 0.2, h * 0.2, h * 0.5, skin.palette.primary.with_alpha(0.10));
        c.g.fill_circle(w * 0.82, h * 0.85, h * 0.5, skin.palette.tertiary.with_alpha(0.10));
    }
    c.g.set_view(s, w * 0.5 * (1.0 - s), h * 0.5 * (1.0 - s));

    let m = &data.metrics;
    let margin = 48.0;
    let left_w = 360.0f32.min(w * 0.24);
    let right_w = 400.0f32.min(w * 0.26);
    let left = Rect::new(margin, margin, left_w, h - margin * 2.0);
    let right = Rect::new(w - margin - right_w, margin, right_w, h - margin * 2.0);
    let center = Rect::new(left.right() + 28.0, margin, (right.x - left.right() - 56.0).max(200.0), h - margin * 2.0);

    // ------------------------------------------------------------------ Left
    let (wy, wh) = (left.y, 124.0);
    let wr = Rect::new(left.x, wy, left.w, wh);
    c.card(&skin, wr, skin.r(26.0), skin.panel());
    if let Some(wx) = &data.weather {
        let ic = Rect::new(wr.x + 16.0, wr.y + 20.0, 62.0, 62.0);
        c.g.fill_round(ic, 19.0, skin.primary().with_alpha(0.16));
        c.g.icon(f::weather_icon(wx.code), ic, 38.0, skin.primary());
        c.g.text(&data.temp(wx.temperature_c), Rect::new(ic.right() + 14.0, wr.y + 14.0, 170.0, 42.0), &skin.ts(32.0, 600, skin.on()));
        c.g.text(&wx.description, Rect::new(ic.right() + 14.0, wr.y + 56.0, 200.0, 22.0), &skin.ts(14.0, 500, skin.on()));
        c.g.text(&wx.location, Rect::new(wr.x + 18.0, wr.bottom() - 32.0, wr.w - 36.0, 18.0), &skin.ts(11.0, 500, skin.variant()));
        c.g.text(&format!("H {:.0}°  L {:.0}°  ·  {}%", wx.high_c, wx.low_c, wx.humidity), Rect::new(wr.x + 18.0, wr.bottom() - 32.0, wr.w - 36.0, 18.0), &skin.ts(11.0, 500, skin.variant()).align(HAlign::Right));
    } else {
        c.g.icon("cloud", Rect::new(wr.x + 18.0, wr.y + 20.0, 42.0, 42.0), 36.0, skin.primary());
        c.g.text("Weather", Rect::new(wr.x + 72.0, wr.y + 22.0, wr.w - 90.0, 26.0), &skin.ts(18.0, 600, skin.on()));
        let msg = data.weather_error.clone().unwrap_or_else(|| "Set a location in Nexus → System or leave it on auto.".into());
        c.g.text(&msg, Rect::new(wr.x + 72.0, wr.y + 50.0, wr.w - 90.0, 46.0), &skin.ts(11.0, 400, skin.variant()).wrap());
    }

    let fr = Rect::new(left.x, wr.bottom() + 16.0, left.w, (left.bottom() - wr.bottom() - 16.0).min(430.0));
    c.card(&skin, fr, skin.r(26.0), skin.panel());
    c.g.icon("terminal", Rect::new(fr.x + 18.0, fr.y + 18.0, 22.0, 22.0), 20.0, skin.primary());
    c.g.text("caelestiafetch.sh", Rect::new(fr.x + 48.0, fr.y + 15.0, fr.w - 66.0, 26.0), &skin.ts(14.0, 600, skin.on()).font(FontFace::Mono));
    let logo = Rect::new(fr.x + 22.0, fr.y + 62.0, 68.0, 68.0);
    c.g.gradient_round(logo, 22.0, skin.primary(), skin.palette.tertiary, true);
    c.g.icon("nights_stay", logo, 40.0, skin.on_primary());
    c.g.text(&m.username, Rect::new(logo.right() + 14.0, fr.y + 72.0, fr.right() - logo.right() - 28.0, 24.0), &skin.ts(16.0, 600, skin.on()));
    c.g.text(&format!("{}@{}", m.username.to_lowercase(), m.hostname.to_lowercase()), Rect::new(logo.right() + 14.0, fr.y + 98.0, fr.right() - logo.right() - 28.0, 20.0), &skin.ts(11.0, 500, skin.variant()).font(FontFace::Mono));
    let rows: Vec<(&str, String)> = vec![
        ("WM", "Caelestia4Win".into()),
        ("OS", m.os_name.clone()),
        ("KERNEL", m.os_version.clone()),
        ("SHELL", "Rust · Direct2D".into()),
        ("CPU", format!("{} ({} cores)", m.cpu_name, m.logical_cores)),
        ("GPU", if m.gpu_name.is_empty() { "Unavailable".into() } else { m.gpu_name.clone() }),
        ("MEMORY", format!("{:.1} GiB / {:.1} GiB", m.memory_used_bytes as f32 / 1073741824.0, m.memory_total_bytes as f32 / 1073741824.0)),
        ("UPTIME", f::format_uptime(m.uptime_secs)),
    ];
    for (i, (k, v)) in rows.iter().enumerate() {
        let y = fr.y + 150.0 + i as f32 * 25.0;
        if y + 20.0 > fr.bottom() - 10.0 {
            break;
        }
        c.g.text(k, Rect::new(fr.x + 20.0, y, 68.0, 22.0), &skin.ts(10.5, 700, skin.primary()).font(FontFace::Mono));
        c.g.text(v, Rect::new(fr.x + 92.0, y, fr.w - 108.0, 22.0), &skin.ts(11.0, 400, skin.on()).font(FontFace::Mono));
    }

    // ---------------------------------------------------------------- Center
    let clock = &data.clock;
    let cy0 = center.y + center.h * 0.12;
    let time_str = clock.time_hm(true);
    let (hour, minute) = time_str.split_once(':').unwrap_or((&time_str, "00"));
    c.g.text(clock.greeting(), Rect::new(center.x, cy0, center.w, 26.0), &skin.ts(17.0, 500, skin.on().with_alpha(0.85)).align(HAlign::Center));
    // Big clock with a lighter minute pair, like the Caelestia lock screen.
    let hw = c.g.measure_text(hour, 104.0, 700, FontFace::Body).0;
    let cw = c.g.measure_text(&format!(":{minute}"), 104.0, 300, FontFace::Body).0;
    let total = hw + cw;
    let tx = center.cx() - total * 0.5;
    c.g.text(hour, Rect::new(tx, cy0 + 26.0, hw + 8.0, 120.0), &skin.ts(104.0, 700, skin.on()));
    c.g.text(&format!(":{minute}"), Rect::new(tx + hw, cy0 + 26.0, cw + 8.0, 120.0), &skin.ts(104.0, 300, skin.on().with_alpha(0.62)));
    c.g.text(&clock.date_long(), Rect::new(center.x, cy0 + 148.0, center.w, 34.0), &skin.ts(23.0, 500, skin.on()).align(HAlign::Center));

    let av_size = 128.0f32.min(center.h * 0.18);
    let av = Rect::new(center.cx() - av_size * 0.5, cy0 + 208.0, av_size, av_size);
    c.g.fill_circle(av.cx(), av.cy(), av_size * 0.5 + 8.0, skin.panel().with_alpha(0.75));
    c.g.fill_circle(av.cx(), av.cy(), av_size * 0.5 + 1.0, skin.primary().with_alpha(0.22));
    if let Some(dino) = &data.dino {
        c.g.image_fit("lock.dino", dino, av.inset(av_size * 0.15), 1.0);
    } else {
        c.g.fill_circle(av.cx(), av.cy(), av_size * 0.45, skin.palette.primary_container);
        c.g.text("person", av, &skin.ts(av_size * 0.42, 400, skin.palette.on_primary_container).align(HAlign::Center));
    }
    c.g.text(&m.username, Rect::new(center.x, av.bottom() + 16.0, center.w, 28.0), &skin.ts(19.0, 600, skin.on()).align(HAlign::Center));
    c.g.text(&format!("Signed in on {} · Session is protected by Windows", m.hostname), Rect::new(center.x, av.bottom() + 44.0, center.w, 20.0), &skin.ts(11.5, 400, skin.variant()).align(HAlign::Center));

    let btn = Rect::new(center.cx() - 150.0, av.bottom() + 80.0, 300.0, 52.0);
    c.pill_button(&skin, "lock.lock_windows", btn, "Lock Windows", Some("lock"), true, Action::LockWindows);
    let note = Rect::new(center.cx() - 300.0, btn.bottom() + 16.0, 600.0, 44.0);
    c.g.text("Windows asks for your PIN, password or Windows Hello on its own secure sign-in screen. Caelestia4Win never asks for or stores your password.", note, &skin.ts(11.0, 400, skin.variant()).align(HAlign::Center).wrap().line_height(15.0));

    // ----------------------------------------------------------------- Right
    let nr = Rect::new(right.x, right.y, right.w, 112.0);
    c.card(&skin, nr, skin.r(26.0), skin.panel());
    c.g.text("Now playing", Rect::new(nr.x + 18.0, nr.y + 12.0, nr.w - 36.0, 18.0), &skin.ts(11.0, 600, skin.variant()));
    if data.media.available() {
        let art = Rect::new(nr.x + 16.0, nr.y + 36.0, 62.0, 62.0);
        if let Some(img) = &data.media.art {
            c.g.image_cover("lock.art", img, art, 14.0, false, 1.0);
        } else {
            c.g.gradient_round(art, 14.0, skin.palette.primary_container, skin.palette.tertiary_container, true);
            c.g.icon("music_note", art, 28.0, skin.on_primary());
        }
        let tx = art.right() + 12.0;
        c.g.text(&data.media.title, Rect::new(tx, nr.y + 34.0, nr.right() - tx - 12.0, 22.0), &skin.ts(14.0, 600, skin.on()));
        c.g.text(&data.media.artist, Rect::new(tx, nr.y + 56.0, nr.right() - tx - 12.0, 18.0), &skin.ts(11.5, 400, skin.variant()));
        let bar = Rect::new(tx, nr.bottom() - 25.0, nr.right() - tx - 16.0, 4.0);
        c.g.fill_round(bar, 2.0, skin.palette.surface_container_highest);
        c.g.fill_round(Rect::new(bar.x, bar.y, bar.w * data.media.progress(), bar.h), 2.0, skin.primary());
    } else {
        c.g.icon("music_off", Rect::new(nr.x + 18.0, nr.y + 44.0, 34.0, 34.0), 28.0, skin.variant().with_alpha(0.55));
        c.g.text("Nothing playing", Rect::new(nr.x + 62.0, nr.y + 48.0, nr.w - 80.0, 24.0), &skin.ts(14.0, 500, skin.variant()));
    }

    let rings_y = nr.bottom() + 14.0;
    let ring_w = (right.w - 12.0) * 0.5;
    let ring_h = ((right.bottom() - rings_y - 14.0 - 240.0).min(300.0) - 12.0) * 0.5;
    let ring_h = ring_h.clamp(96.0, 140.0);
    let gpu_frac = m.gpu_percent.unwrap_or(0.0) / 100.0;
    let rings: [(&str, String, f32, &str, Color); 4] = [
        ("CPU", format!("{:.0}%", m.cpu_percent), m.cpu_percent / 100.0, "memory", skin.palette.primary),
        ("Memory", format!("{:.0}%", m.memory_percent()), m.memory_percent() / 100.0, "developer_board", skin.palette.secondary),
        ("GPU", m.gpu_percent.map(|g| format!("{g:.0}%")).unwrap_or_else(|| "n/a".into()), gpu_frac, "videocam", skin.palette.tertiary),
        ("Storage", format!("{:.0}%", m.storage_percent()), m.storage_percent() / 100.0, "hard_drive", skin.palette.primary.mix(skin.palette.tertiary, 0.5)),
    ];
    for (i, (title, val, frac, icon, col)) in rings.into_iter().enumerate() {
        let r = Rect::new(right.x + (i % 2) as f32 * (ring_w + 12.0), rings_y + (i / 2) as f32 * (ring_h + 12.0), ring_w, ring_h);
        draw_ring(c, &skin, r, title, &val, frac, icon, col);
    }

    let notif_y = rings_y + ring_h * 2.0 + 24.0;
    let notif = Rect::new(right.x, notif_y, right.w, (right.bottom() - notif_y).max(120.0));
    c.card(&skin, notif, skin.r(26.0), skin.panel());
    c.g.text("Notifications", Rect::new(notif.x + 18.0, notif.y + 14.0, notif.w - 80.0, 22.0), &skin.ts(14.0, 600, skin.on()));
    if !data.notifications.is_empty() {
        let chip = Rect::new(notif.right() - 58.0, notif.y + 14.0, 40.0, 22.0);
        c.chip(&skin, chip, &format!("{}", data.notifications.len()), skin.primary());
        for (i, n) in data.notifications.iter().take(3).enumerate() {
            let r = Rect::new(notif.x + 12.0, notif.y + 46.0 + i as f32 * 64.0, notif.w - 24.0, 56.0);
            if r.bottom() > notif.bottom() - 8.0 {
                break;
            }
            let hv = c.hover(&format!("lock.notif.{i}"));
            c.g.fill_round(r, 16.0, skin.card_high().mix(skin.palette.on_surface, 0.05 * hv));
            let tile = Rect::new(r.x + 8.0, r.y + 10.0, 34.0, 34.0);
            let color = shell_core::models::category_color(&n.app, skin.primary());
            c.g.fill_round(tile, 10.0, color.with_alpha(0.36));
            c.g.text(&n.app.chars().next().unwrap_or('N').to_uppercase().to_string(), tile, &skin.ts(14.0, 700, skin.on()).align(HAlign::Center));
            c.g.text(&n.title, Rect::new(tile.right() + 10.0, r.y + 9.0, r.w - 64.0, 20.0), &skin.ts(12.5, 600, skin.on()));
            c.g.text(&n.body, Rect::new(tile.right() + 10.0, r.y + 28.0, r.w - 64.0, 18.0), &skin.ts(10.5, 400, skin.variant()));
            c.hit(&format!("lock.notif.{i}"), r, Action::SetSidebarTab(SidebarTab::Notifications));
        }
    } else {
        let dino_size = (notif.h * 0.34).clamp(70.0, 130.0);
        if let Some(dino) = &data.dino {
            let ir = Rect::new(notif.cx() - dino_size * 0.72, notif.y + notif.h * 0.36 - dino_size * 0.5, dino_size * 1.44, dino_size);
            c.g.image_fit("lock.notif.dino", dino, ir, 0.92);
        } else {
            c.g.icon("notifications_none", Rect::new(notif.cx() - 24.0, notif.y + notif.h * 0.36 - 28.0, 48.0, 48.0), 42.0, skin.variant().with_alpha(0.45));
        }
        c.g.text("No Notifications", Rect::new(notif.x, notif.y + notif.h * 0.36 + dino_size * 0.55 + 4.0, notif.w, 24.0), &skin.ts(13.0, 600, skin.variant()).font(FontFace::Mono).align(HAlign::Center));
    }
    c.g.set_view(1.0, 0.0, 0.0);
}
