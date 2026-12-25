//! Message loop, rendering, input handling and action dispatch.

use crate::shell::*;
use crate::workers::*;
use shell_core::config::*;
use shell_core::models::*;
use shell_core::palette::ColorVariant;
use shell_core::{Color, Easing, Palette, Rect};
use shell_installer as installer;
use shell_panels::launcher::{LauncherResult, LAUNCH_ACTIONS};
use shell_panels::*;
use shell_services::MediaCommand;
use shell_windows::clipboard as clip;
use shell_windows::desktop;
use shell_windows::hotkeys::{self, *};
use shell_windows::shell as wshell;
use shell_windows::tiling::Dir as TileDir;
use shell_windows::window as wutil;
use shell_windows::{apps, system};
use std::collections::HashSet;
use std::path::Path;
use std::sync::mpsc::TryRecvError;
use std::time::Duration;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::*;

enum Ev {
    MouseMove { hwnd: isize, x: i32, y: i32 },
    LDown { hwnd: isize, x: i32, y: i32 },
    LUp { hwnd: isize, x: i32, y: i32 },
    Wheel { hwnd: isize, delta: i32, x: i32, y: i32 },
    Char { ch: char },
    Key { hwnd: isize, vk: u32 },
    Activate { hwnd: isize, inactive: bool },
    Hotkey { id: i32 },
    Tray { event: u32 },
    DisplayChange,
    EndSession(bool),
}

fn parse_msg(m: &MSG) -> Option<Ev> {
    match m.message {
        WM_MOUSEMOVE => Some(Ev::MouseMove { hwnd: m.hwnd.0, x: lo_x(m.lParam.0), y: lo_y(m.lParam.0) }),
        WM_LBUTTONDOWN => Some(Ev::LDown { hwnd: m.hwnd.0, x: lo_x(m.lParam.0), y: lo_y(m.lParam.0) }),
        WM_LBUTTONUP => Some(Ev::LUp { hwnd: m.hwnd.0, x: lo_x(m.lParam.0), y: lo_y(m.lParam.0) }),
        WM_MOUSEWHEEL => {
            let delta = ((m.wParam.0 >> 16) & 0xffff) as i16 as i32;
            // `pt` holds the cursor position in screen pixels.
            Some(Ev::Wheel { hwnd: m.hwnd.0, delta, x: m.pt.x, y: m.pt.y })
        }
        WM_CHAR => {
            let c = char::from_u32(m.wParam.0 as u32)?;
            Some(Ev::Char { ch: c })
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => Some(Ev::Key { hwnd: m.hwnd.0, vk: m.wParam.0 as u32 }),
        WM_ACTIVATE => {
            let low = (m.wParam.0 & 0xffff) as u32;
            Some(Ev::Activate { hwnd: m.hwnd.0, inactive: low == 0 })
        }
        WM_HOTKEY => Some(Ev::Hotkey { id: m.wParam.0 as i32 }),
        wshell::WM_TRAYICON => Some(Ev::Tray { event: (m.lParam.0 as u32) & 0xffff }),
        WM_DISPLAYCHANGE | WM_DPICHANGED => Some(Ev::DisplayChange),
        WM_ENDSESSION => Some(Ev::EndSession(m.wParam.0 != 0)),
        _ => None,
    }
}

fn lo_x(lp: isize) -> i32 {
    (lp & 0xffff) as i16 as i32
}
fn lo_y(lp: isize) -> i32 {
    ((lp >> 16) & 0xffff) as i16 as i32
}

fn in_rect(r: &Rect, x: f32, y: f32) -> bool {
    x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h
}

fn hit_any(hits: &[Hit], x: f32, y: f32) -> Option<Hit> {
    hits.iter().rev().find(|h| in_rect(&h.rect, x, y)).cloned()
}

fn hit_hover(hits: &[Hit], x: f32, y: f32) -> Option<String> {
    hits.iter().rev().find(|h| in_rect(&h.rect, x, y)).and_then(|h| h.hover.clone())
}

impl Shell {
    // ---------------------------------------------------------------------
    // Main loop
    // ---------------------------------------------------------------------

    pub fn run(&mut self) {
        let mut msg = MSG::default();
        let mut events: Vec<Ev> = Vec::new();
        let mut last_hover_check: u64 = 0;
        while self.running {
            let now = now_ms();
            unsafe {
                while PeekMessageW(&mut msg, HWND::default(), 0, 0, PM_REMOVE).as_bool() {
                    if msg.message == WM_QUIT {
                        self.running = false;
                        break;
                    }
                    // Validate paint requests through the default window procedure.
                    // Without this, Windows keeps re-posting WM_PAINT because the
                    // window is never marked as painted.
                    if msg.message == WM_PAINT {
                        if msg.hwnd.0 != 0 {
                            DefWindowProcW(msg.hwnd, WM_PAINT, msg.wParam, msg.lParam);
                        }
                        continue;
                    }
                    if msg.message == WM_ERASEBKGND {
                        continue;
                    }
                    // Generate WM_CHAR for typed characters. DispatchMessage is not
                    // used: every message is interpreted directly by this loop.
                    if msg.message == WM_KEYDOWN || msg.message == WM_SYSKEYDOWN {
                        let _ = TranslateMessage(&msg);
                    }
                    if let Some(ev) = parse_msg(&msg) {
                        events.push(ev);
                    }
                }
            }
            if !self.running {
                break;
            }
            self.poll_workers(now);
            self.periodic(now, &mut last_hover_check);
            self.tiling_step(now);
            self.tick_palette(now);
            self.tick_clock_if_needed(now);

            // Apply layout changes (bar/dock enable and size, position, monitor
            // changes, dock width after window changes) while the loop runs.
            if self.layout_dirty {
                self.sync_layout();
            }
            // The launcher sheet changes height with its result count.
            if self.panel_open(Panel::Launcher) {
                if let Some(wi) = self.win_index(Surf::Launcher) {
                    let want = shell_panels::launcher::launcher_height(&self.data, &self.ui);
                    if (self.wins[wi].lh - want).abs() > 0.5 {
                        self.position_win(Surf::Launcher);
                    }
                }
            }

            let animating = self.ui.is_animating(now) || self.pal_dur > 0 || self.ui.wallpaper_fade.is_animating(now);
            if self.dirty || animating {
                self.dirty = false;
                self.draw_all(now);
            }
            if !events.is_empty() {
                let evs = std::mem::take(&mut events);
                self.handle_events(evs, now);
            }
            // Debounced persistence.
            if let Some(t) = self.config_dirty_since {
                if now.saturating_sub(t) >= 350 {
                    self.save_config_now();
                }
            }
            if let Some(t) = self.clipboard_dirty_since {
                if now.saturating_sub(t) >= 350 {
                    self.save_clipboard_history();
                }
            }
            if let Some(t) = self.notif_dirty_since {
                if now.saturating_sub(t) >= 350 {
                    self.save_notification_history();
                }
            }
            if self.exit_requested {
                self.running = false;
            }
            let busy = self.dirty || animating;
            std::thread::sleep(Duration::from_millis(if busy { 4 } else { 12 }));
        }
        self.cleanup();
    }

    fn tick_palette(&mut self, now: u64) {
        if self.pal_dur == 0 {
            return;
        }
        let end = self.pal_t0 + self.pal_dur;
        if now >= end {
            self.data.palette = self.pal_target.clone();
            self.pal_dur = 0;
            self.dirty = true;
        } else {
            let t = (now.saturating_sub(self.pal_t0) as f32 / self.pal_dur as f32).clamp(0.0, 1.0);
            let e = Easing::EmphasizedDecel.sample(t);
            self.data.palette = Palette::lerp(&self.pal_from, &self.pal_target, e);
        }
    }

    fn tick_clock_if_needed(&mut self, now: u64) {
        let c = read_clock();
        if c.second != self.last_sec {
            self.last_sec = c.second;
            let minute_changed = c.minute != self.data.clock.minute || c.hour != self.data.clock.hour;
            self.data.clock = c;
            if minute_changed {
                // Weather refresh interval.
                let cfg = self.data.config.clone();
                if cfg.weather.enabled && now.saturating_sub(self.last_weather_fetch) >= cfg.weather.interval_minutes.max(5) * 60_000 {
                    self.request_weather();
                }
                // Wallpaper slideshow.
                if cfg.wallpaper.slideshow
                    && now.saturating_sub(self.last_slideshow) >= cfg.wallpaper.slideshow_minutes.max(1) * 60_000
                {
                    self.last_slideshow = now;
                    let entries: Vec<String> = self.data.wallpapers.iter().map(|w| w.path.clone()).collect();
                    if entries.len() > 1 {
                        let cur = self.data.current_wallpaper_path.clone();
                        let cur_match = entries.iter().position(|p| p == &cur).or_else(|| {
                            let b = shell_core::paths::asset("wallpaper.webp").to_string_lossy().to_string();
                            entries.iter().position(|p| p == &b)
                        });
                        let next = entries[(cur_match.unwrap_or(0) + 1) % entries.len()].clone();
                        self.request_wallpaper(next);
                    }
                }
            }
            self.dirty = true;
        }
    }

    fn periodic(&mut self, now: u64, last_hover_check: &mut u64) {
        if now.saturating_sub(self.last_win_refresh) >= 1200 {
            self.refresh_windows(now, false);
        }
        if now.saturating_sub(self.last_audio_poll) >= 1200 {
            self.refresh_audio(now);
        }
        self.poll_clipboard(now);
        if self.ui.osd_visible && !self.ui.osd_dragging && now >= self.ui.osd_hide_at {
            self.ui.osd_visible = false;
            self.hide_win(Surf::Osd);
            self.dirty = true;
        }
        // Hide closing panels once their close tween completes.
        for p in Panel::ALL {
            let surf = Surf::from_panel(p);
            let t = self.ui.open[p as usize];
            let shown = self.shown_cache.get(&surf).copied().unwrap_or(false);
            if shown && t.to < 0.5 && !t.is_animating(now) {
                self.hide_win(surf);
                if p == Panel::Overview {
                    self.clear_thumbnails();
                }
            }
        }
        // Auto-hide bar and dock near screen edges.
        let cfg = self.data.config.clone();
        let mut toggles: Vec<(Surf, bool)> = Vec::new();
        for w in &self.wins {
            match w.surf {
                Surf::Bar(_) if cfg.bar.enabled && cfg.bar.auto_hide => {
                    let mi = match w.surf {
                        Surf::Bar(mi) => mi,
                        _ => 0,
                    };
                    let m = self.data.monitors.iter().find(|m| m.index == mi).cloned().unwrap_or_else(|| self.primary_monitor());
                    let (cx, cy) = wutil::cursor_pos();
                    let inside_mon = cx >= m.x && cx < m.x + m.width && cy >= m.y && cy < m.y + m.height;
                    let prox = inside_mon
                        && match cfg.bar.position {
                            BarPosition::Left => cx <= m.x + (70.0 * m.scale) as i32,
                            BarPosition::Right => cx >= m.x + m.width - (70.0 * m.scale) as i32,
                            BarPosition::Top => cy <= m.y + (70.0 * m.scale) as i32,
                            BarPosition::Bottom => cy >= m.y + m.height - (70.0 * m.scale) as i32,
                        };
                    toggles.push((w.surf, prox));
                }
                Surf::Dock(_) if cfg.dock.enabled && cfg.dock.auto_hide => {
                    let mi = match w.surf {
                        Surf::Dock(mi) => mi,
                        _ => 0,
                    };
                    let m = self.data.monitors.iter().find(|m| m.index == mi).cloned().unwrap_or_else(|| self.primary_monitor());
                    let (cx, cy) = wutil::cursor_pos();
                    let prox = cx >= m.x && cx < m.x + m.width && cy >= m.y + m.height - (16.0 * m.scale) as i32;
                    toggles.push((w.surf, prox));
                }
                _ => {}
            }
        }
        for (surf, show) in toggles {
            let prev = self.shown_cache.get(&surf).copied().unwrap_or(false);
            if prev != show {
                if show {
                    self.show_noactivate(surf);
                } else {
                    self.hide_win(surf);
                }
                self.dirty = true;
            }
        }
        // Clear hover when the pointer is not over any of our windows.
        if now.saturating_sub(*last_hover_check) >= 60 {
            *last_hover_check = now;
            let (cx, cy) = wutil::cursor_pos();
            self.cursor_phys = (cx, cy);
            let over = self.wins.iter().any(|w| {
                if !self.shown_cache.get(&w.surf).copied().unwrap_or(false) {
                    return false;
                }
                let r = wutil::window_rect(w.hwnd);
                cx >= r.left && cx < r.right && cy >= r.top && cy < r.bottom
            });
            if !over && self.ui.hovered.is_some() && self.drag.is_none() {
                self.set_hover(None, now);
            }
        }
    }

    fn set_hover(&mut self, h: Option<String>, now: u64) {
        if self.ui.hovered == h {
            return;
        }
        let old_dock = self.ui.hovered.as_deref().map(|s| s.starts_with("dock.")).unwrap_or(false);
        let new_dock = h.as_deref().map(|s| s.starts_with("dock.")).unwrap_or(false);
        self.ui.set_hover(h, now);
        self.dirty = true;
        if old_dock != new_dock {
            let target = if new_dock { 1.0 } else { 0.0 };
            let d = anim_dur(&self.data.config, 180);
            if d == 0 {
                self.ui.dock_mag.set_immediate(target);
            } else {
                self.ui.dock_mag.set(target, now, d, Easing::Standard);
            }
            self.dirty = true;
        }
    }

    fn cleanup(&mut self) {
        hotkeys::unregister_all();
        self.reservations.release_all();
        self.clear_thumbnails();
        if self.config_dirty_since.is_some() {
            self.save_config_now();
        }
        if self.clipboard_dirty_since.is_some() {
            self.save_clipboard_history();
        }
        if self.notif_dirty_since.is_some() {
            self.save_notification_history();
        }
        if let Some(t) = &mut self.tray {
            t.remove();
        }
        wshell::set_taskbar_visible(true);
        installer::restore_explorer_ui();
        installer::write_clean_exit(true);
        system::set_keep_awake(false);
        system::set_brightness(100.0);
        for w in &self.wins {
            unsafe {
                let _ = DestroyWindow(w.hwnd);
            }
        }
        self.wins.clear();
        if let Some(h) = self.tray_hwnd {
            unsafe {
                let _ = DestroyWindow(h);
            }
        }
    }

    // ---------------------------------------------------------------------
    // Worker polling
    // ---------------------------------------------------------------------

    fn poll_workers(&mut self, now: u64) {
        // Metrics.
        let mut latest: Option<SystemMetrics> = None;
        while let Ok(m) = self.metrics_rx.try_recv() {
            latest = Some(m);
        }
        if let Some(m) = latest {
            self.data.cpu_history.push(m.cpu_percent);
            if self.data.cpu_history.len() > 60 {
                self.data.cpu_history.remove(0);
            }
            if let Some(g) = m.gpu_percent {
                self.data.gpu_history.push(g);
                if self.data.gpu_history.len() > 60 {
                    self.data.gpu_history.remove(0);
                }
            }
            self.data.net_down_history.push(m.network_down_bps as f32);
            if self.data.net_down_history.len() > 60 {
                self.data.net_down_history.remove(0);
            }
            self.data.metrics = m;
            self.dirty = true;
        }
        // Network events.
        loop {
            match self.net_rx.try_recv() {
                Ok(NetEvent::State(st)) => {
                    self.data.network = st;
                    self.dirty = true;
                }
                Ok(NetEvent::Result(msg)) => {
                    self.push_notification("Network", "Radio", &msg, now);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break,
            }
        }
        // Power.
        loop {
            match self.power_rx.try_recv() {
                Ok(st) => {
                    self.data.power = st;
                    self.dirty = true;
                }
                Err(_) => break,
            }
        }
        loop {
            match self.power_msg_rx.try_recv() {
                Ok(msg) => {
                    self.push_notification("Power", "Power plan", &msg, now);
                }
                Err(_) => break,
            }
        }
        // Media.
        let mut media_latest: Option<MediaInfo> = None;
        while let Ok(m) = self.media_rx.try_recv() {
            media_latest = Some(m);
        }
        if let Some(m) = media_latest {
            let changed = m.title != self.data.media.title
                || m.artist != self.data.media.artist
                || m.playing != self.data.media.playing
                || m.source_app != self.data.media.source_app
                || m.position_ms.abs_diff(self.data.media.position_ms) > 400
                || m.art_key != self.data.media.art_key;
            if changed {
                self.data.media = m;
                self.dirty = true;
            }
        }
        // Weather.
        loop {
            match self.weather_rx.try_recv() {
                Ok(Ok(w)) => {
                    self.data.weather = Some(w);
                    self.data.weather_error = None;
                    self.dirty = true;
                }
                Ok(Err(e)) => {
                    self.data.weather_error = Some(e);
                    self.dirty = true;
                }
                Err(_) => break,
            }
        }
        // System notification listener.
        loop {
            match self.notif_rx.try_recv() {
                Ok(shell_services::NotificationEvent::Access(Ok(()))) => {
                    self.data.notif_system_status = "Mirroring Windows notifications into the sidebar.".into();
                    self.dirty = true;
                }
                Ok(shell_services::NotificationEvent::Access(Err(e))) => {
                    self.data.notif_system_status = e;
                    self.dirty = true;
                }
                Ok(shell_services::NotificationEvent::Toasts(list)) => {
                    for t in list.into_iter().rev() {
                        if t.win_id == 0 || !self.seen_system_toasts.insert(t.win_id) {
                            continue;
                        }
                        let id = 10_000_000u64 + t.win_id as u64;
                        if self.data.notifications.iter().any(|n| n.id == id) {
                            continue;
                        }
                        let item = NotificationItem {
                            id,
                            app: t.app,
                            app_icon: String::new(),
                            title: t.title,
                            body: t.body,
                            timestamp_ms: if t.created_ms == 0 { now } else { t.created_ms },
                            urgency: Urgency::Normal,
                            read: false,
                            progress: None,
                        };
                        self.insert_notification(item, true, now);
                    }
                }
                Err(_) => break,
            }
        }
        // Apps.
        let apps_res = self.apps_rx.as_ref().map(|rx| rx.try_recv());
        if let Some(res) = apps_res {
            match res {
                Ok(list) => {
                    println!("[caelestia] indexed {} applications", list.len());
                    self.data.apps = list;
                    self.apps_rx = None;
                    self.layout_dirty = true;
                    self.dirty = true;
                }
                Err(TryRecvError::Disconnected) => {
                    self.apps_rx = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        // Wallpaper scan.
        let scan_res = self.wallscan_rx.as_ref().map(|rx| rx.try_recv());
        if let Some(res) = scan_res {
            match res {
                Ok(scan) => {
                    self.data.wallpapers = scan.entries;
                    self.data.wallpaper_dir_display = scan.dir;
                    if let Some(e) = scan.error {
                        eprintln!("[caelestia] wallpaper scan: {e}");
                    }
                    self.wallscan_rx = None;
                    self.dirty = true;
                }
                Err(TryRecvError::Disconnected) => self.wallscan_rx = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        // Wallpaper load.
        let load_res = self.wallload_rx.as_ref().map(|rx| rx.try_recv());
        if let Some(res) = load_res {
            match res {
                Ok(Ok(loaded)) => {
                    self.wallload_rx = None;
                    self.apply_loaded_wallpaper(loaded, now);
                    if let Some(next) = self.wallload_pending.take() {
                        self.request_wallpaper(next);
                    }
                }
                Ok(Err(e)) => {
                    self.wallload_rx = None;
                    self.push_notification("Wallpaper", "Could not load wallpaper", &e, now);
                    if let Some(next) = self.wallload_pending.take() {
                        self.request_wallpaper(next);
                    }
                }
                Err(TryRecvError::Disconnected) => self.wallload_rx = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        // Overview backdrop.
        let back_res = self.backdrop_rx.as_ref().map(|rx| rx.try_recv());
        if let Some(res) = back_res {
            match res {
                Ok(opt) => {
                    self.backdrop_rx = None;
                    if let Some(img) = opt {
                        self.backdrop_seq += 1;
                        self.data.overview_backdrop_key = format!("overview.backdrop.{}", self.backdrop_seq);
                        self.data.overview_backdrop = Some(img);
                        self.dirty = true;
                    }
                }
                Err(TryRecvError::Disconnected) => self.backdrop_rx = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        // Window icons.
        let mut i = 0;
        while i < self.icon_rx.len() {
            match self.icon_rx[i].try_recv() {
                Ok(Some((path, img))) => {
                    let key = path.to_lowercase();
                    self.icon_pending.remove(&key);
                    self.data.window_icons.insert(key, img);
                    self.dirty = true;
                    self.icon_rx.remove(i);
                }
                Ok(None) => {
                    self.icon_rx.remove(i);
                }
                Err(TryRecvError::Empty) => i += 1,
                Err(TryRecvError::Disconnected) => {
                    self.icon_rx.remove(i);
                }
            }
        }
    }

    // ---------------------------------------------------------------------
    // Drawing
    // ---------------------------------------------------------------------

    fn draw_all(&mut self, now: u64) {
        let t0 = shell_core::now_ms();
        let mut overview_slots: Vec<ThumbSlot> = Vec::new();
        let mut overview_scale = 1.0f32;
        let mut overview_drawn = false;
        let n = self.wins.len();
        for wi in 0..n {
            let surf = self.wins[wi].surf;
            if !self.shown_cache.get(&surf).copied().unwrap_or(false) {
                continue;
            }
            let mon_idx = match surf {
                Surf::Desktop(mi) | Surf::Bar(mi) | Surf::Dock(mi) => Some(mi),
                _ => None,
            };
            let mon = mon_idx
                .map(|mi| self.data.monitors.iter().find(|m| m.index == mi).cloned().unwrap_or_else(|| self.primary_monitor()))
                .unwrap_or_else(|| self.primary_monitor());
            let scale = self.wins[wi].scale;
            let bg = if surf == Surf::Overview { Color::rgb(13, 13, 17) } else { Color::TRANSPARENT };
            let win = &mut self.wins[wi];
            win.gfx.set_font_family(&self.data.config.appearance.font_family);
            win.gfx.begin(bg);
            let (hits, thumbs, sch, svh) = {
                let mut c = Canvas::new(&mut win.gfx, &self.ui, now);
                match surf {
                    Surf::Desktop(_) => shell_panels::desktop::draw_desktop(&mut c, &self.data, &self.ui, &mon),
                    Surf::Bar(_) => shell_panels::bar::draw_bar(&mut c, &self.data, &self.ui, &mon),
                    Surf::Dock(_) => shell_panels::bar::draw_dock(&mut c, &self.data, &self.ui),
                    Surf::Launcher => shell_panels::launcher::draw_launcher(&mut c, &self.data, &self.ui),
                    Surf::Dashboard => shell_panels::dashboard::draw_dashboard(&mut c, &self.data, &self.ui),
                    Surf::Sidebar => shell_panels::sidebar::draw_sidebar(&mut c, &self.data, &self.ui),
                    Surf::Overview => shell_panels::overview::draw_overview(&mut c, &self.data, &self.ui),
                    Surf::Session => shell_panels::session::draw_session(&mut c, &self.data, &self.ui),
                    Surf::Nexus => shell_panels::nexus::draw_nexus(&mut c, &self.data, &self.ui),
                    Surf::Emoji => shell_panels::emoji::draw_emoji(&mut c, &self.data, &self.ui),
                    Surf::Osd => shell_panels::osd::draw_osd(&mut c, &self.data, &self.ui),
                    Surf::Lock => shell_panels::lock::draw_lock(&mut c, &self.data, &self.ui),
                }
                (c.hits, c.thumb_slots, c.scroll_content_h, c.scroll_view_h)
            };
            let ok = win.gfx.end();
            win.hits = hits;
            if !ok {
                let _ = win.gfx.recreate();
                self.dirty = true;
            }
            if surf == Surf::Overview {
                overview_slots = thumbs;
                overview_scale = scale;
                overview_drawn = true;
            }
            if surf == Surf::Nexus {
                self.nexus_scroll_content = sch;
                self.nexus_scroll_view = svh;
            }
            if surf == Surf::Sidebar {
                self.wins[wi].scroll_content_h = sch;
                self.wins[wi].scroll_view_h = svh;
            }
        }
        if overview_drawn {
            self.overview_slots = overview_slots;
            self.overview_scale = overview_scale;
            self.sync_thumbnails();
        }
        self.frames += 1;
        self.draw_ms_sum += (shell_core::now_ms().saturating_sub(t0)) as f64;
    }

    fn sync_thumbnails(&mut self) {
        let Some(owi) = self.win_index(Surf::Overview) else {
            return;
        };
        let dest = self.wins[owi].hwnd;
        let slots = self.overview_slots.clone();
        let scale = self.overview_scale.max(0.1);
        let active_sources: HashSet<isize> = slots.iter().map(|s| s.hwnd).collect();
        let stale: Vec<isize> = self.thumbs.keys().copied().filter(|h| !active_sources.contains(h)).collect();
        for h in stale {
            if let Some(t) = self.thumbs.remove(&h) {
                desktop::unregister_thumbnail(t);
            }
        }
        for slot in &slots {
            if slot.hwnd == dest.0 as isize {
                continue;
            }
            if !self.thumbs.contains_key(&slot.hwnd) {
                if let Some(t) = desktop::register_thumbnail(dest, HWND(slot.hwnd)) {
                    self.thumbs.insert(slot.hwnd, t);
                } else {
                    continue;
                }
            }
            if let Some(t) = self.thumbs.get(&slot.hwnd) {
                let x = (slot.rect.x * scale).round() as i32;
                let y = (slot.rect.y * scale).round() as i32;
                let w = (slot.rect.w * scale).round().max(1.0) as i32;
                let h = (slot.rect.h * scale).round().max(1.0) as i32;
                desktop::update_thumbnail(*t, x, y, w, h, true, 255);
            }
        }
    }

    fn clear_thumbnails(&mut self) {
        for (_, t) in self.thumbs.drain() {
            desktop::unregister_thumbnail(t);
        }
    }

    // ---------------------------------------------------------------------
    // Panel management
    // ---------------------------------------------------------------------

    pub fn panel_open(&self, p: Panel) -> bool {
        self.ui.open[p as usize].to > 0.5
    }

    pub fn open_panel(&mut self, p: Panel, now: u64) {
        for q in Panel::ALL {
            if q != p && self.panel_open(q) {
                self.close_panel(q, now);
            }
        }
        let surf = Surf::from_panel(p);
        self.position_win(surf);
        let d = anim_dur(&self.data.config, 400);
        if p == Panel::Overview {
            self.start_overview_backdrop();
        }
        if let Some(wi) = self.win_index(surf) {
            let hwnd = self.wins[wi].hwnd;
            self.shown_cache.insert(surf, true);
            wutil::show_active(hwnd);
            unsafe {
                let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
            }
        }
        if d == 0 {
            self.ui.open[p as usize].set_immediate(1.0);
        } else {
            self.ui.open[p as usize].set(1.0, now, d, Easing::EmphasizedDecel);
        }
        match p {
            Panel::Launcher => {
                self.ui.focus = Some(TextField::Launcher);
                self.ui.launcher_sel = 0;
            }
            Panel::Emoji => {
                self.ui.focus = Some(TextField::EmojiSearch);
                self.ui.emoji_picked = None;
            }
            Panel::Dashboard => {
                self.ui.focus = None;
                let n = self.data.config.dashboard.tabs.len();
                self.ui.dashboard_tab = self.data.config.dashboard.default_tab.min(n.saturating_sub(1));
                if self.data.config.dashboard.tabs.get(self.ui.dashboard_tab).map(|s| s == "notes").unwrap_or(false) {
                    self.ensure_note_selected();
                }
            }
            Panel::Session => {
                self.ui.focus = None;
                self.ui.session_confirm = None;
            }
            Panel::Nexus => {
                self.ui.focus = None;
                self.ui.nexus_scroll = 0.0;
            }
            Panel::Overview => {
                self.ui.focus = None;
            }
            Panel::Lock => {
                self.ui.focus = None;
            }
            _ => {
                self.ui.focus = None;
            }
        }
        // The sidebar reserves a strip of the work area while it is open.
        self.sync_reservations();
        self.dirty = true;
    }

    pub fn close_panel(&mut self, p: Panel, now: u64) {
        let surf = Surf::from_panel(p);
        match p {
            Panel::Launcher => {
                self.ui.focus = None;
                self.ui.launcher_query.clear();
                self.ui.launcher_sel = 0;
            }
            Panel::Session => {
                self.ui.session_confirm = None;
                self.ui.focus = None;
            }
            Panel::Emoji => {
                self.ui.focus = None;
                self.ui.emoji_search.clear();
                self.ui.emoji_picked = None;
            }
            Panel::Nexus => {
                self.ui.focus = None;
                self.ui.nexus_search.clear();
                self.ui.nexus_scroll = 0.0;
                self.data.config.nexus.last_page = self.ui.nexus_page.clone();
                self.schedule_save(now);
            }
            Panel::Overview => {
                self.clear_thumbnails();
                self.ui.focus = None;
            }
            _ => {
                self.ui.focus = None;
            }
        }
        let d = anim_dur(&self.data.config, if p == Panel::Overview { 300 } else { 220 });
        if d == 0 || !self.panel_open(p) {
            self.ui.open[p as usize].set_immediate(0.0);
            self.hide_win(surf);
        } else {
            self.ui.open[p as usize].set(0.0, now, d, Easing::EmphasizedAccel);
        }
        self.sync_reservations();
        self.dirty = true;
    }

    pub fn ensure_note_selected(&mut self) {
        let notes = &self.data.config.notes;
        if notes.is_empty() {
            self.ui.note_edit_index = None;
            self.ui.note_title_buf.clear();
            self.ui.note_body_buf.clear();
            return;
        }
        let idx = self.ui.note_edit_index.filter(|&i| i < notes.len()).unwrap_or(0);
        self.select_note(idx);
    }

    pub fn select_note(&mut self, idx: usize) {
        if let Some(n) = self.data.config.notes.get(idx) {
            self.ui.note_edit_index = Some(idx);
            self.ui.note_title_buf = n.title.clone();
            self.ui.note_body_buf = n.body.clone();
        }
    }

    pub fn commit_note_buffers(&mut self, now: u64) {
        let Some(idx) = self.ui.note_edit_index else { return };
        if let Some(n) = self.data.config.notes.get_mut(idx) {
            n.title = self.ui.note_title_buf.clone();
            n.body = self.ui.note_body_buf.clone();
            n.updated_at = now;
            self.schedule_save(now);
        }
    }

    fn start_overview_backdrop(&mut self) {
        let mon = self.primary_monitor();
        let tw = (mon.width / 2).max(32) as u32;
        let th = (mon.height / 2).max(32) as u32;
        self.data.overview_backdrop = None;
        self.backdrop_seq += 1;
        self.data.overview_backdrop_key = format!("overview.waiting.{}", self.backdrop_seq);
        self.backdrop_rx = Some(spawn_backdrop_worker(mon.x, mon.y, mon.width, mon.height, tw, th));
    }

    // ---------------------------------------------------------------------
    // OSD helpers
    // ---------------------------------------------------------------------

    pub fn show_osd_slider(&mut self, kind: OsdKind, now: u64) {
        let cfg = &self.data.config;
        if !cfg.osd.enabled || cfg.power.game_mode {
            return;
        }
        match &kind {
            OsdKind::Volume if !cfg.osd.show_volume => return,
            OsdKind::Brightness if !cfg.osd.show_brightness => return,
            _ => {}
        }
        let delay = cfg.osd.hide_delay_ms.max(800);
        self.ui.osd_kind = kind;
        self.ui.osd_visible = true;
        self.ui.osd_hide_at = now + delay;
        self.osd_configure(false);
        self.dirty = true;
    }

    pub fn show_osd_notification(&mut self, item: NotificationItem, now: u64) {
        let cfg = &self.data.config;
        if !cfg.osd.enabled || !cfg.notifications.show_toasts || cfg.notifications.dnd || cfg.power.game_mode {
            return;
        }
        let delay = cfg.notifications.expire_ms.max(1500);
        self.ui.osd_kind = OsdKind::Notification(item);
        self.ui.osd_visible = true;
        self.ui.osd_hide_at = now + delay;
        self.osd_configure(true);
        self.dirty = true;
    }

    fn osd_configure(&mut self, toast: bool) {
        let mon = self.primary_monitor();
        let s = mon.scale.max(0.5);
        let cfg = self.data.config.clone();
        let (lw, lh, x, y) = if toast {
            let lw = 380.0;
            let lh = 88.0;
            (lw, lh, mon.x + mon.width - (lw * s) as i32 - (14.0 * s) as i32, mon.y + (14.0 * s) as i32)
        } else {
            let (lw, lh, x, y) = self.panel_geometry(Surf::Osd, &mon, &cfg);
            (lw, lh, x, y)
        };
        let pw = (lw * s).round().max(1.0) as i32;
        let ph = (lh * s).round().max(1.0) as i32;
        if let Some(wi) = self.win_index(Surf::Osd) {
            let win = &mut self.wins[wi];
            win.gfx.resize(pw as u32, ph as u32, s);
            win.scale = s;
            win.lw = pw as f32 / s;
            win.lh = ph as f32 / s;
            unsafe {
                let _ = SetWindowPos(win.hwnd, HWND_TOPMOST, x, y, pw, ph, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
        }
        self.shown_cache.insert(Surf::Osd, true);
    }

    // ---------------------------------------------------------------------
    // Input handling
    // ---------------------------------------------------------------------

    fn handle_events(&mut self, evs: Vec<Ev>, now: u64) {
        for ev in evs {
            match ev {
                Ev::MouseMove { hwnd, x, y } => {
                    self.cursor_phys = (x, y);
                    if let Some(drag) = self.drag.clone() {
                        if drag.hwnd == hwnd {
                            self.handle_drag(&drag, x, y, now);
                        }
                        continue;
                    }
                    if let Some(wi) = self.win_index_by_hwnd(hwnd) {
                        let scale = self.wins[wi].scale.max(0.1);
                        let lx = x as f32 / scale;
                        let ly = y as f32 / scale;
                        let hover = hit_hover(&self.wins[wi].hits, lx, ly);
                        self.set_hover(hover, now);
                        self.dirty = true;
                    }
                }
                Ev::LDown { hwnd, x, y } => {
                    self.cursor_phys = (x, y);
                    self.handle_lbutton_down(hwnd, x, y, now);
                }
                Ev::LUp { hwnd, x, y } => {
                    let _ = (hwnd, x, y);
                    if self.drag.is_some() {
                        self.drag = None;
                        if self.ui.osd_dragging && self.win_index_by_hwnd(hwnd).map(|wi| self.wins[wi].surf == Surf::Osd).unwrap_or(false) {
                            self.ui.osd_dragging = false;
                        }
                        unsafe {
                            let _ = ReleaseCapture();
                        }
                        self.schedule_save(now);
                        self.dirty = true;
                    }
                }
                Ev::Wheel { hwnd, delta, x, y } => {
                    if delta == 0 {
                        continue;
                    }
                    if let Some(wi) = self.win_index_by_hwnd(hwnd) {
                        let surf = self.wins[wi].surf;
                        let step = -(delta as f32 / 120.0) * 72.0;
                        let mult = delta as f32 / 120.0;
                        let scale = self.wins[wi].scale.max(0.1);
                        let wr = wutil::window_rect(HWND(hwnd));
                        let lx = (x - wr.left) as f32 / scale;
                        let ly = (y - wr.top) as f32 / scale;
                        let (content_h, view_h, win_lh, win_lw) = (self.wins[wi].scroll_content_h, self.wins[wi].scroll_view_h, self.wins[wi].lh, self.wins[wi].lw);
                        match surf {
                            Surf::Nexus => {
                                let max = (self.nexus_scroll_content - self.nexus_scroll_view).max(0.0);
                                self.ui.nexus_scroll = (self.ui.nexus_scroll + step).clamp(0.0, max);
                                self.dirty = true;
                            }
                            Surf::Sidebar => {
                                // Heights come from the last drawn frame, so the
                                // scroll range matches the real card sizes.
                                if view_h > 0.0 {
                                    let max = (content_h - view_h).max(0.0);
                                    match self.ui.sidebar_tab {
                                        SidebarTab::Notifications => self.ui.notif_scroll = (self.ui.notif_scroll + step).clamp(0.0, max),
                                        SidebarTab::Clipboard => self.ui.clip_scroll = (self.ui.clip_scroll + step).clamp(0.0, max),
                                        SidebarTab::Controls => {}
                                    }
                                    self.dirty = true;
                                }
                            }
                            Surf::Dashboard => {
                                // Wheel over the tab bar switches tabs (Caelestia Tabs).
                                let n = self.data.config.dashboard.tabs.len();
                                if n > 1 && ly <= 66.0 {
                                    let cur = self.ui.dashboard_tab.min(n - 1);
                                    let next = if delta < 0 { (cur + 1).min(n - 1) } else { cur.saturating_sub(1) };
                                    if next != cur {
                                        self.ui.dashboard_tab = next;
                                        if self.data.config.dashboard.tabs.get(next).map(|s| s == "notes").unwrap_or(false) {
                                            self.ensure_note_selected();
                                        }
                                        self.dirty = true;
                                    }
                                }
                            }
                            Surf::Osd => match self.ui.osd_kind.clone() {
                                OsdKind::Brightness => {
                                    let v = (self.data.brightness + mult * 5.0).clamp(15.0, 100.0);
                                    self.apply_slider(SliderId::Brightness, v, now);
                                }
                                OsdKind::Volume => {
                                    let info = self.audio.step_volume(mult * 0.05);
                                    self.data.audio = info;
                                    self.show_osd_slider(OsdKind::Volume, now);
                                    self.dirty = true;
                                }
                                OsdKind::Notification(_) => {}
                            },
                            Surf::Bar(_) => {
                                // Caelestia scroll actions: top half = volume,
                                // bottom half = brightness (left/right halves
                                // for a horizontal bar).
                                let vertical = matches!(self.data.config.bar.position, BarPosition::Left | BarPosition::Right);
                                let first_half = if vertical { ly < win_lh * 0.5 } else { lx < win_lw * 0.5 };
                                if first_half {
                                    let info = self.audio.step_volume(mult * 0.05);
                                    self.data.audio = info;
                                    self.show_osd_slider(OsdKind::Volume, now);
                                } else {
                                    let v = (self.data.brightness + mult * 5.0).clamp(15.0, 100.0);
                                    self.apply_slider(SliderId::Brightness, v, now);
                                }
                                self.dirty = true;
                            }
                            _ => {}
                        }
                    }
                }
                Ev::Char { ch } => {
                    // Only printable characters: Tab (selection), Enter and
                    // Backspace arrive as keys and must not edit the text.
                    if ch >= ' ' {
                        self.on_char(ch, now);
                    }
                }
                Ev::Key { hwnd, vk } => {
                    self.on_key(hwnd, vk, now);
                }
                Ev::Activate { hwnd, inactive } => {
                    if inactive && self.modal_depth == 0 {
                        if let Some(wi) = self.win_index_by_hwnd(hwnd) {
                            if let Some(p) = self.wins[wi].surf.panel() {
                                if self.panel_open(p) {
                                    self.close_panel(p, now);
                                }
                            }
                        }
                    }
                }
                Ev::Hotkey { id } => self.handle_hotkey(id, now),
                Ev::Tray { event } => {
                    // NIN_SELECT = 0x0400, WM_LBUTTONUP = 0x0202, WM_LBUTTONDBLCLK = 0x0203, WM_RBUTTONUP = 0x0205
                    if event == 0x0203 {
                        self.open_panel(Panel::Nexus, now);
                    } else if event == 0x0202 || event == 0x0400 {
                        self.toggle_panel(Panel::Launcher, now);
                    } else if event == 0x0205 {
                        self.toggle_panel(Panel::Session, now);
                    }
                }
                Ev::DisplayChange => {
                    self.refresh_monitors();
                }
                Ev::EndSession(ending) => {
                    if ending {
                        if self.config_dirty_since.is_some() {
                            self.save_config_now();
                        }
                        wshell::set_taskbar_visible(true);
                        installer::restore_explorer_ui();
                        installer::write_clean_exit(true);
                        self.exit_requested = true;
                    }
                }
            }
        }
    }

    fn handle_lbutton_down(&mut self, hwnd: isize, x: i32, y: i32, now: u64) {
        let Some(wi) = self.win_index_by_hwnd(hwnd) else { return };
        let surf = self.wins[wi].surf;
        let scale = self.wins[wi].scale.max(0.1);
        let lx = x as f32 / scale;
        let ly = y as f32 / scale;
        let hit = hit_any(&self.wins[wi].hits, lx, ly);
        let Some(hit) = hit else {
            if surf == Surf::Overview {
                self.close_panel(Panel::Overview, now);
            }
            return;
        };
        match hit.kind {
            HitKind::Click(action) => {
                self.handle_action(action, Some(surf), now);
            }
            HitKind::Slider { id, min, max, value } => {
                let rect = hit.rect;
                let v = slider_value_at(rect, lx, ly, min, max);
                let _ = value;
                if surf == Surf::Osd {
                    // Show the numeric value on the handle while it is held.
                    self.ui.osd_dragging = true;
                    self.ui.osd_hide_at = now + self.data.config.osd.hide_delay_ms.max(800);
                }
                self.drag = Some(Drag { kind: DragKind::Slider { sid: id, min, max, rect }, hwnd });
                unsafe {
                    SetCapture(HWND(hwnd));
                }
                self.apply_slider(id, v, now);
            }
            HitKind::Text(field) => {
                self.ui.focus = Some(field);
                if field == TextField::WeatherLocation && !self.ui.weather_buf_loaded {
                    self.ui.weather_buf = self.data.config.weather.location.clone();
                    self.ui.weather_buf_loaded = true;
                }
                self.dirty = true;
            }
            HitKind::WidgetMove(idx) => {
                if let Some(wc) = self.data.config.widgets.items.get(idx) {
                    self.drag = Some(Drag {
                        kind: DragKind::WidgetMove { idx, start_frac: (wc.x, wc.y), start_cursor: (lx, ly) },
                        hwnd,
                    });
                    unsafe {
                        SetCapture(HWND(hwnd));
                    }
                }
            }
            HitKind::WidgetResize(idx) => {
                if let Some(wc) = self.data.config.widgets.items.get(idx) {
                    self.drag = Some(Drag {
                        kind: DragKind::WidgetResize { idx, start_wh: (wc.w, wc.h), start_cursor: (lx, ly) },
                        hwnd,
                    });
                    unsafe {
                        SetCapture(HWND(hwnd));
                    }
                }
            }
        }
    }

    fn handle_drag(&mut self, drag: &Drag, x: i32, y: i32, now: u64) {
        let Some(wi) = self.win_index_by_hwnd(drag.hwnd) else { return };
        let scale = self.wins[wi].scale.max(0.1);
        let (lw, lh) = (self.wins[wi].lw.max(1.0), self.wins[wi].lh.max(1.0));
        let lx = x as f32 / scale;
        let ly = y as f32 / scale;
        match &drag.kind {
            DragKind::Slider { sid, min, max, rect } => {
                let v = slider_value_at(*rect, lx, ly, *min, *max);
                self.apply_slider(*sid, v, now);
            }
            DragKind::WidgetMove { idx, start_frac, start_cursor, .. } => {
                let dx = (lx - start_cursor.0) / lw;
                let dy = (ly - start_cursor.1) / lh;
                if let Some(wc) = self.data.config.widgets.items.get_mut(*idx) {
                    wc.x = (start_frac.0 + dx).clamp(0.0, 1.0 - wc.w);
                    wc.y = (start_frac.1 + dy).clamp(0.0, 1.0 - wc.h);
                }
                self.dirty = true;
            }
            DragKind::WidgetResize { idx, start_wh, start_cursor, .. } => {
                let dx = (lx - start_cursor.0) / lw;
                let dy = (ly - start_cursor.1) / lh;
                if let Some(wc) = self.data.config.widgets.items.get_mut(*idx) {
                    wc.x = wc.x.min(1.0 - 0.12);
                    wc.y = wc.y.min(1.0 - 0.10);
                    wc.w = (start_wh.0 + dx).clamp(0.12, 0.5).min(1.0 - wc.x);
                    wc.h = (start_wh.1 + dy).clamp(0.10, 0.5).min(1.0 - wc.y);
                }
                self.dirty = true;
            }
        }
    }

    fn on_char(&mut self, ch: char, now: u64) {
        let Some(f) = self.ui.focus else { return };
        match f {
            TextField::Launcher => {
                self.ui.launcher_query.push(ch);
                self.ui.launcher_sel = 0;
            }
            TextField::NexusSearch => {
                self.ui.nexus_search.push(ch);
                self.ui.nexus_scroll = 0.0;
            }
            TextField::ClipSearch => {
                self.ui.clip_search.push(ch);
                self.ui.clip_scroll = 0.0;
            }
            TextField::EmojiSearch => {
                self.ui.emoji_search.push(ch);
                self.ui.emoji_picked = None;
            }
            TextField::WeatherLocation => {
                self.ui.weather_buf.push(ch);
            }
            TextField::NoteTitle => {
                self.ui.note_title_buf.push(ch);
                self.commit_note_buffers(now);
            }
            TextField::NoteBody => {
                self.ui.note_body_buf.push(ch);
                self.commit_note_buffers(now);
            }
        }
        self.dirty = true;
    }

    fn on_backspace(&mut self, now: u64) {
        let Some(f) = self.ui.focus else { return };
        match f {
            TextField::Launcher => {
                self.ui.launcher_query.pop();
                self.ui.launcher_sel = 0;
            }
            TextField::NexusSearch => {
                self.ui.nexus_search.pop();
                self.ui.nexus_scroll = 0.0;
            }
            TextField::ClipSearch => {
                self.ui.clip_search.pop();
            }
            TextField::EmojiSearch => {
                self.ui.emoji_search.pop();
                self.ui.emoji_picked = None;
            }
            TextField::WeatherLocation => {
                self.ui.weather_buf.pop();
            }
            TextField::NoteTitle => {
                self.ui.note_title_buf.pop();
                self.commit_note_buffers(now);
            }
            TextField::NoteBody => {
                let _ = self.ui.note_body_buf.pop();
                self.commit_note_buffers(now);
            }
        }
        self.dirty = true;
    }

    fn on_enter(&mut self, now: u64) {
        match self.ui.focus {
            Some(TextField::Launcher) => {
                let res = shell_panels::launcher::results(&self.data, &self.ui);
                if !res.is_empty() {
                    let i = self.ui.launcher_sel.min(res.len() - 1);
                    self.handle_action(Action::LauncherRun(res[i].clone()), Some(Surf::Launcher), now);
                }
            }
            Some(TextField::WeatherLocation) => {
                self.handle_action(Action::ApplyWeather, Some(Surf::Nexus), now);
            }
            Some(TextField::NoteTitle) => {
                self.ui.focus = Some(TextField::NoteBody);
                self.dirty = true;
            }
            Some(TextField::NoteBody) => {
                self.ui.note_body_buf.push('\n');
                self.commit_note_buffers(now);
                self.dirty = true;
            }
            Some(TextField::NexusSearch) => {
                let page = shell_settings::search(&self.ui.nexus_search).first().map(|p| p.id.to_string());
                if let Some(id) = page {
                    self.handle_action(Action::NexusPage(id), Some(Surf::Nexus), now);
                } else {
                    self.ui.focus = None;
                    self.dirty = true;
                }
            }
            _ => {
                self.ui.focus = None;
                self.dirty = true;
            }
        }
    }

    fn on_key(&mut self, hwnd: isize, vk: u32, now: u64) {
        match vk {
            0x1B => {
                // Escape
                if let Some(wi) = self.win_index_by_hwnd(hwnd) {
                    if let Some(p) = self.wins[wi].surf.panel() {
                        if self.panel_open(p) {
                            self.close_panel(p, now);
                        }
                    }
                } else if self.panel_open(Panel::Launcher) {
                    self.close_panel(Panel::Launcher, now);
                }
            }
            0x08 => self.on_backspace(now),
            0x0D => self.on_enter(now),
            0x26 | 0x28 | 0x09 => {
                if self.panel_open(Panel::Launcher) {
                    let len = shell_panels::launcher::results(&self.data, &self.ui).len();
                    if len > 0 {
                        let cur = self.ui.launcher_sel.min(len - 1);
                        let next = if vk == 0x26 { if cur == 0 { len - 1 } else { cur - 1 } } else { (cur + 1) % len };
                        self.ui.launcher_sel = next;
                        self.dirty = true;
                    }
                }
            }
            _ => {}
        }
    }

    fn handle_hotkey(&mut self, id: i32, now: u64) {
        match id {
            HK_LAUNCHER => self.toggle_panel(Panel::Launcher, now),
            HK_NEXUS => self.toggle_panel(Panel::Nexus, now),
            HK_DASHBOARD => self.toggle_panel(Panel::Dashboard, now),
            HK_SIDEBAR => self.toggle_panel(Panel::Sidebar, now),
            HK_OVERVIEW => self.toggle_panel(Panel::Overview, now),
            HK_CLIPBOARD => {
                let already = self.panel_open(Panel::Sidebar) && self.ui.sidebar_tab == SidebarTab::Clipboard;
                if already {
                    self.close_panel(Panel::Sidebar, now);
                } else {
                    self.ui.sidebar_tab = SidebarTab::Clipboard;
                    self.open_panel(Panel::Sidebar, now);
                }
            }
            HK_EMOJI => self.toggle_panel(Panel::Emoji, now),
            HK_LOCK => self.toggle_panel(Panel::Lock, now),
            HK_SESSION => self.toggle_panel(Panel::Session, now),
            HK_OSD_VOL_UP | HK_OSD_VOL_DOWN => {
                let delta = if id == HK_OSD_VOL_UP { 0.05 } else { -0.05 };
                let info = self.audio.step_volume(delta);
                self.data.audio = info;
                self.show_osd_slider(OsdKind::Volume, now);
            }
            HK_PANIC_RESTORE => {
                wshell::set_taskbar_visible(true);
                installer::restore_explorer_ui();
                self.data.config.integrations.replace_taskbar = false;
                self.save_config_now();
                installer::write_clean_exit(true);
                self.exit_requested = true;
            }
            HK_TILE_FOCUS_LEFT => self.tiler.focus_dir(TileDir::Left),
            HK_TILE_FOCUS_RIGHT => self.tiler.focus_dir(TileDir::Right),
            HK_TILE_FOCUS_UP => self.tiler.focus_dir(TileDir::Up),
            HK_TILE_FOCUS_DOWN => self.tiler.focus_dir(TileDir::Down),
            HK_TILE_SWAP_LEFT => self.tiler.swap_dir(TileDir::Left),
            HK_TILE_SWAP_RIGHT => self.tiler.swap_dir(TileDir::Right),
            HK_TILE_SWAP_UP => self.tiler.swap_dir(TileDir::Up),
            HK_TILE_SWAP_DOWN => self.tiler.swap_dir(TileDir::Down),
            HK_TILE_FLOAT => self.tiler.toggle_float_focused(),
            HK_TILE_FULLSCREEN => self.tiler.toggle_fullscreen_focused(),
            HK_TILE_CLOSE => self.tiler.close_focused(),
            HK_TILE_LAYOUT => {
                let next = match self.data.config.tiling.layout {
                    TilingLayout::Dwindle => TilingLayout::Master,
                    TilingLayout::Master => TilingLayout::Monocle,
                    TilingLayout::Monocle => TilingLayout::Dwindle,
                };
                self.data.config.tiling.layout = next;
                self.schedule_save(now);
                self.dirty = true;
            }
            _ if id >= HK_CUSTOM_BASE && id < HK_CUSTOM_BASE + 10 => {
                let idx = (id - HK_CUSTOM_BASE) as usize;
                if let Some(sc) = self.data.config.shortcuts.custom.get(idx).cloned() {
                    self.open_target(&sc.path, now);
                }
            }
            _ => {}
        }
    }

    fn toggle_panel(&mut self, p: Panel, now: u64) {
        if self.panel_open(p) {
            self.close_panel(p, now);
        } else {
            self.open_panel(p, now);
        }
    }

    fn open_target(&mut self, path: &str, now: u64) {
        let p = path.trim();
        if p.is_empty() {
            return;
        }
        let res = if p.starts_with("http://") || p.starts_with("https://") || p.starts_with("mailto:") || p.starts_with("ms-settings:") {
            apps::open_url(p)
        } else if Path::new(p).is_dir() {
            apps::open_folder(p)
        } else {
            apps::shell_execute(p, "")
        };
        if let Err(e) = res {
            self.push_notification("Caelestia", "Could not open item", &e, now);
        }
    }

    fn pick(&mut self, title: &str, folder: bool, filter_name: &str, filter_spec: &str) -> Option<String> {
        self.modal_depth += 1;
        let res = system::pick_path(title, folder, filter_name, filter_spec);
        self.modal_depth = self.modal_depth.saturating_sub(1);
        // Re-activate the panel that was open before the dialog.
        for p in Panel::ALL {
            if p != Panel::Overview && self.panel_open(p) {
                if let Some(wi) = self.win_index(Surf::from_panel(p)) {
                    let h = self.wins[wi].hwnd;
                    wutil::show_active(h);
                }
            }
        }
        res
    }

    fn launch_app(&mut self, app: &AppEntry, now: u64) {
        let res = apps::launch_app(app);
        match res {
            Ok(()) => {
                let mut cfg = self.data.config.clone();
                cfg.launcher.recent.retain(|id| id != &app.id);
                cfg.launcher.recent.insert(0, app.id.clone());
                cfg.launcher.recent.truncate(20);
                self.data.config = cfg;
                self.schedule_save(now);
            }
            Err(e) => {
                self.push_notification("Launcher", "Could not launch app", &e, now);
            }
        }
        if self.panel_open(Panel::Launcher) {
            self.close_panel(Panel::Launcher, now);
        }
        self.dirty = true;
    }

    // ---------------------------------------------------------------------
    // Actions
    // ---------------------------------------------------------------------

    pub fn handle_action(&mut self, action: Action, src: Option<Surf>, now: u64) {
        match action {
            Action::None => {}
            Action::ClosePanel => {
                if let Some(s) = src {
                    if let Some(p) = s.panel() {
                        self.close_panel(p, now);
                    }
                }
            }
            Action::OpenPanel(p) => self.open_panel(p, now),
            Action::TogglePanel(p) => self.toggle_panel(p, now),
            Action::LauncherRun(res) => match res {
                LauncherResult::App { app_idx } => {
                    if let Some(app) = self.data.apps.get(app_idx).cloned() {
                        self.launch_app(&app, now);
                    }
                }
                LauncherResult::Plugin { idx } => {
                    if let Some(cmd) = self.data.plugin_commands.get(idx).cloned() {
                        if let Err(e) = apps::open_url(&cmd.url) {
                            self.push_notification("Plugins", "Could not open link", &e, now);
                        }
                        self.close_panel(Panel::Launcher, now);
                    }
                }
                LauncherResult::Action { idx } => {
                    if let Some(def) = LAUNCH_ACTIONS.get(idx) {
                        let act = shell_panels::launcher::action_for_id(def.id, &self.data);
                        if !matches!(act, Action::None) {
                            self.handle_action(act, src, now);
                        }
                        if self.panel_open(Panel::Launcher) {
                            self.close_panel(Panel::Launcher, now);
                        }
                    }
                }
                LauncherResult::Calc { value, .. } => {
                    let text = value;
                    let _ = clip::write_text(&text);
                    self.last_clipboard_seq = clip::sequence();
                    self.push_notification("Launcher", "Calculator", &format!("Copied {text} to the clipboard"), now);
                    self.close_panel(Panel::Launcher, now);
                }
                LauncherResult::Scheme { id, label } => {
                    self.handle_action(Action::SetScheme(id), src, now);
                    self.ui.nexus_notice = Some((format!("Color scheme: {label}"), now));
                    if self.panel_open(Panel::Launcher) {
                        self.close_panel(Panel::Launcher, now);
                    }
                }
                LauncherResult::Wallpaper { idx } => {
                    if let Some(wp) = self.data.wallpapers.get(idx).cloned() {
                        self.request_wallpaper(wp.path);
                        self.close_panel(Panel::Launcher, now);
                    }
                }
            },
            Action::LauncherClear => {
                self.ui.launcher_query.clear();
                self.ui.launcher_sel = 0;
                self.ui.focus = Some(TextField::Launcher);
                self.dirty = true;
            }
            Action::EmojiClear => {
                self.ui.emoji_search.clear();
                self.ui.emoji_picked = None;
                self.ui.focus = Some(TextField::EmojiSearch);
                self.dirty = true;
            }
            Action::LaunchApp(id) => {
                if let Some(app) = self.data.apps.iter().find(|a| a.id == id).cloned() {
                    self.launch_app(&app, now);
                } else {
                    // Pinned entry not indexed yet; try ShellExecute with the id as a path.
                    if let Err(e) = apps::shell_execute(&id, "") {
                        self.push_notification("Launcher", "Could not launch app", &e, now);
                    }
                }
            }
            Action::CopyText(s) => {
                let _ = clip::write_text(&s);
                if matches!(src, Some(Surf::Emoji)) {
                    self.ui.emoji_picked = Some(s.clone());
                    self.dirty = true;
                }
            }
            Action::ToggleFavorite(id) => {
                let mut cfg = self.data.config.clone();
                if cfg.launcher.favorites.contains(&id) {
                    cfg.launcher.favorites.retain(|x| x != &id);
                } else {
                    cfg.launcher.favorites.push(id);
                }
                self.data.config = cfg;
                self.layout_dirty = true;
                self.schedule_save(now);
                self.dirty = true;
            }
            Action::HideApp(id) => {
                let mut cfg = self.data.config.clone();
                if cfg.launcher.hidden_apps.contains(&id) {
                    cfg.launcher.hidden_apps.retain(|x| x != &id);
                } else {
                    cfg.launcher.hidden_apps.push(id.clone());
                    cfg.launcher.favorites.retain(|x| x != &id);
                    cfg.launcher.recent.retain(|x| x != &id);
                    cfg.dock.pinned.retain(|x| x != &id);
                }
                self.data.config = cfg;
                self.schedule_save(now);
                self.layout_dirty = true;
                self.dirty = true;
            }
            Action::DockTogglePin(id) => {
                let mut cfg = self.data.config.clone();
                if cfg.dock.pinned.contains(&id) {
                    cfg.dock.pinned.retain(|x| x != &id);
                } else {
                    cfg.dock.pinned.push(id);
                }
                self.data.config = cfg;
                self.layout_dirty = true;
                self.schedule_save(now);
                self.dirty = true;
            }
            Action::NexusPage(id) => {
                self.ui.focus_nexus_page(&id);
                self.ui.nexus_scroll = 0.0;
                self.data.config.nexus.last_page = id;
                self.schedule_save(now);
                self.dirty = true;
            }
            Action::SetFlag(flag, val) => self.apply_flag(flag, val, now),
            Action::SetChoice(choice, val) => self.apply_choice(choice, val, now),
            Action::SetScheme(id) => {
                let mut cfg = self.data.config.clone();
                cfg.appearance.scheme = id;
                cfg.appearance.dynamic_colors = false;
                cfg.appearance.accent_from_wallpaper = false;
                self.data.config = cfg;
                let pal = resolve_palette(&self.data.config, self.seed);
                self.retarget_palette(pal, now);
                self.schedule_save(now);
                self.dirty = true;
            }
            Action::SetAccent(hex) => {
                let mut cfg = self.data.config.clone();
                cfg.appearance.accent = hex.clone();
                cfg.appearance.dynamic_colors = false;
                cfg.appearance.accent_from_wallpaper = false;
                self.data.config = cfg;
                let pal = resolve_palette(&self.data.config, self.seed);
                self.retarget_palette(pal, now);
                self.schedule_save(now);
                self.dirty = true;
            }
            Action::SetWallpaper(path) => {
                self.request_wallpaper(path);
                self.dirty = true;
            }
            Action::RescanWallpapers => {
                self.start_wallpaper_scan();
                self.ui.nexus_notice = Some(("Rescanning wallpaper folder…".into(), now));
                self.dirty = true;
            }
            Action::BrowseWallpaper => {
                if let Some(path) = self.pick("Choose a wallpaper", false, "Images", "*.png;*.jpg;*.jpeg;*.webp;*.bmp") {
                    self.request_wallpaper(path);
                }
                self.dirty = true;
            }
            Action::BrowseWallpaperDir => {
                if let Some(dir) = self.pick("Choose a wallpaper folder", true, "", "") {
                    let mut cfg = self.data.config.clone();
                    cfg.wallpaper.directory = dir;
                    self.data.config = cfg;
                    self.start_wallpaper_scan();
                    self.schedule_save(now);
                    self.ui.nexus_notice = Some(("Wallpaper folder updated".into(), now));
                }
                self.dirty = true;
            }
            Action::OpenWallpaperFolder => {
                let dir = shell_core::paths::wallpaper_dir(&self.data.config.wallpaper.directory);
                let _ = std::fs::create_dir_all(&dir);
                if let Err(e) = apps::open_folder(&dir.to_string_lossy()) {
                    self.ui.nexus_notice = Some((format!("Could not open folder: {e}"), now));
                }
                self.dirty = true;
            }
            Action::MediaCommand(cmd) => {
                let sc = match cmd {
                    MediaCmd::Toggle => MediaCommand::Toggle,
                    MediaCmd::Next => MediaCommand::Next,
                    MediaCmd::Prev => MediaCommand::Previous,
                };
                let _ = self.media_cmd.send(sc);
                if matches!(cmd, MediaCmd::Toggle) {
                    self.data.media.playing = !self.data.media.playing;
                }
                self.dirty = true;
            }
            Action::WorkspaceSwitch(idx) => {
                let cur = self.data.active_workspace;
                if idx != cur {
                    desktop::switch_to_workspace(cur, idx);
                    self.data.active_workspace = idx;
                    for ws in &mut self.data.workspaces {
                        ws.active = ws.index == idx;
                    }
                    self.refresh_windows(now, true);
                }
                self.dirty = true;
            }
            Action::WindowActivate(hwnd) => {
                if self.panel_open(Panel::Overview) {
                    self.close_panel(Panel::Overview, now);
                }
                if let Some(w) = self.data.windows.iter().find(|w| w.hwnd == hwnd).cloned() {
                    let cur = self.data.active_workspace;
                    desktop::activate_window(&w, cur);
                    self.last_win_refresh = 0;
                }
                self.dirty = true;
            }
            Action::WindowClose(hwnd) => {
                desktop::close_window(hwnd);
                self.last_win_refresh = 0;
                self.dirty = true;
            }
            Action::WindowMinimize(hwnd) => {
                desktop::minimize_window(hwnd);
                self.last_win_refresh = 0;
                self.dirty = true;
            }
            Action::DashboardTab(i) => {
                let n = self.data.config.dashboard.tabs.len();
                self.ui.dashboard_tab = i.min(n.saturating_sub(1));
                if self.data.config.dashboard.tabs.get(self.ui.dashboard_tab).map(|s| s == "notes").unwrap_or(false) {
                    self.ensure_note_selected();
                }
                self.dirty = true;
            }
            Action::SetSidebarTab(tab) => {
                self.ui.sidebar_tab = tab;
                if tab != SidebarTab::Notifications {
                    self.ui.notif_scroll = 0.0;
                }
                if !self.panel_open(Panel::Sidebar) {
                    self.open_panel(Panel::Sidebar, now);
                }
                self.dirty = true;
            }
            Action::CalendarPrev => {
                let (y, m) = shell_core::format::shift_month(self.ui.cal_year, self.ui.cal_month, -1);
                self.ui.cal_year = y;
                self.ui.cal_month = m;
                let d = self.ui.cal_sel.2.min(shell_core::format::days_in_month(y, m));
                self.ui.cal_sel = (y, m, d);
                self.dirty = true;
            }
            Action::CalendarNext => {
                let (y, m) = shell_core::format::shift_month(self.ui.cal_year, self.ui.cal_month, 1);
                self.ui.cal_year = y;
                self.ui.cal_month = m;
                let d = self.ui.cal_sel.2.min(shell_core::format::days_in_month(y, m));
                self.ui.cal_sel = (y, m, d);
                self.dirty = true;
            }
            Action::CalendarToday => {
                let c = self.data.clock;
                self.ui.cal_year = c.year;
                self.ui.cal_month = c.month;
                self.ui.cal_sel = (c.year, c.month, c.day);
                self.dirty = true;
            }
            Action::CalendarSelect(y, m, d) => {
                self.ui.cal_year = y;
                self.ui.cal_month = m;
                self.ui.cal_sel = (y, m, d);
                self.dirty = true;
            }
            Action::NotesAdd => {
                let mut cfg = self.data.config.clone();
                let max_id = cfg.notes.iter().map(|n| n.id).max().unwrap_or(0);
                cfg.notes.push(Note { id: max_id.max(now) + 1, title: "Untitled".into(), body: String::new(), updated_at: now });
                let idx = cfg.notes.len() - 1;
                self.data.config = cfg;
                self.select_note(idx);
                self.ui.focus = Some(TextField::NoteTitle);
                self.schedule_save(now);
                self.dirty = true;
            }
            Action::NotesDelete(id) => {
                let mut cfg = self.data.config.clone();
                cfg.notes.retain(|n| n.id != id);
                self.data.config = cfg;
                self.schedule_save(now);
                if self.data.config.notes.is_empty() {
                    self.ui.note_edit_index = None;
                    self.ui.note_title_buf.clear();
                    self.ui.note_body_buf.clear();
                    self.ui.focus = None;
                } else {
                    let old = self.ui.note_edit_index.unwrap_or(0);
                    let idx = old.min(self.data.config.notes.len() - 1);
                    self.select_note(idx);
                }
                self.dirty = true;
            }
            Action::NotesSelect(i) => {
                self.select_note(i);
                self.ui.focus = None;
                self.dirty = true;
            }
            Action::NotificationDismiss(id) => {
                self.data.notifications.retain(|n| n.id != id);
                self.notif_dirty_since = Some(now);
                self.dirty = true;
            }
            Action::NotificationActivate(id) => {
                if let Some(n) = self.data.notifications.iter_mut().find(|n| n.id == id) {
                    n.read = true;
                }
                self.notif_dirty_since = Some(now);
                self.dirty = true;
            }
            Action::ClearNotifications => {
                self.data.notifications.clear();
                self.notif_dirty_since = Some(now);
                self.dirty = true;
            }
            Action::ClipboardCopy(id) => {
                if let Some(e) = self.data.clipboard.iter().find(|e| e.id == id).cloned() {
                    match e.kind {
                        ClipKind::Text => {
                            if let Some(t) = &e.text {
                                let _ = clip::write_text(t);
                            }
                        }
                        ClipKind::Image => {
                            if let Some(p) = &e.image_path {
                                if let Ok(img) = shell_core::ImageData::load(Path::new(p), None) {
                                    let _ = clip::write_image(&img);
                                }
                            }
                        }
                    }
                    self.last_clipboard_seq = clip::sequence();
                    if self.panel_open(Panel::Sidebar) {
                        self.close_panel(Panel::Sidebar, now);
                    }
                }
                self.dirty = true;
            }
            Action::ClipboardDelete(id) => {
                if let Some(pos) = self.data.clipboard.iter().position(|e| e.id == id) {
                    let e = self.data.clipboard.remove(pos);
                    if let Some(p) = e.image_path {
                        let _ = std::fs::remove_file(p);
                    }
                    self.clipboard_dirty_since = Some(now);
                }
                self.dirty = true;
            }
            Action::ClipboardClear => {
                for e in self.data.clipboard.drain(..) {
                    if let Some(p) = e.image_path {
                        let _ = std::fs::remove_file(p);
                    }
                }
                self.clipboard_dirty_since = Some(now);
                self.dirty = true;
            }
            Action::ToggleWifi(on) => {
                let _ = self.net_cmd.send(NetCmd::Wifi(on));
            }
            Action::ToggleBluetooth(on) => {
                let _ = self.net_cmd.send(NetCmd::Bluetooth(on));
            }
            Action::ToggleMute => {
                let info = self.audio.toggle_mute();
                self.data.audio = info;
                self.show_osd_slider(OsdKind::Volume, now);
            }
            Action::CyclePowerPlan => {
                let _ = self.power_cmd.send(PowerCmd::Cycle);
            }
            Action::SetPowerPlan(guid) => {
                let _ = self.power_cmd.send(PowerCmd::Set(guid));
            }
            Action::Screenshot => {
                let mon = self.primary_monitor();
                match system::capture_screen(mon.x, mon.y, mon.width, mon.height) {
                    Ok(img) => {
                        let dir = shell_core::paths::home_dir().join("Pictures").join("Caelestia Screenshots");
                        let _ = std::fs::create_dir_all(&dir);
                        let c = &self.data.clock;
                        let name = format!("Screenshot_{:04}{:02}{:02}_{:02}{:02}{:02}.png", c.year, c.month, c.day, c.hour, c.minute, c.second);
                        let path = dir.join(name);
                        match img.encode_png() {
                            Ok(png) => match std::fs::write(&path, png) {
                                Ok(()) => self.push_notification("Screenshot", "Screenshot saved", &path.to_string_lossy(), now),
                                Err(e) => self.push_notification("Screenshot", "Screenshot failed", &e.to_string(), now),
                            },
                            Err(e) => self.push_notification("Screenshot", "Screenshot failed", &e, now),
                        }
                    }
                    Err(e) => self.push_notification("Screenshot", "Screenshot failed", &e, now),
                }
                self.dirty = true;
            }
            Action::LockWindows => match system::lock_workstation() {
                Ok(()) => {
                    self.dirty = true;
                }
                Err(e) => self.push_notification("Lock", "Could not lock Windows", &e, now),
            },
            Action::SessionAction(act) => self.do_session_action(act, now),
            Action::OpenUrl(url) => {
                if let Err(e) = apps::open_url(&url) {
                    self.ui.nexus_notice = Some((format!("Could not open link: {e}"), now));
                }
                self.dirty = true;
            }
            Action::OpenPath(path) => {
                self.open_target(&path, now);
                self.dirty = true;
            }
            Action::OpenConfigFolder => {
                let dir = shell_core::paths::data_dir();
                let _ = std::fs::create_dir_all(&dir);
                if let Err(e) = apps::open_folder(&dir.to_string_lossy()) {
                    self.ui.nexus_notice = Some((format!("Could not open folder: {e}"), now));
                }
                self.dirty = true;
            }
            Action::OpenDataFolder => {
                let dir = shell_core::paths::data_dir();
                let _ = std::fs::create_dir_all(&dir);
                let _ = apps::open_folder(&dir.to_string_lossy());
                self.dirty = true;
            }
            Action::RestoreExplorer => {
                wshell::set_taskbar_visible(true);
                installer::restore_explorer_ui();
                let mut cfg = self.data.config.clone();
                cfg.integrations.replace_taskbar = false;
                self.data.config = cfg;
                self.apply_taskbar();
                self.schedule_save(now);
                self.ui.nexus_notice = Some(("Windows taskbar restored".into(), now));
                self.dirty = true;
            }
            Action::ToggleDashboardTab(id) => {
                let all = ["dashboard", "media", "performance", "calendar", "notes"];
                let mut cfg = self.data.config.clone();
                if cfg.dashboard.tabs.iter().any(|t| t == &id) {
                    if cfg.dashboard.tabs.len() <= 1 {
                        self.ui.nexus_notice = Some(("At least one dashboard tab is required".into(), now));
                        self.dirty = true;
                        return;
                    }
                    cfg.dashboard.tabs.retain(|t| t != &id);
                } else {
                    cfg.dashboard.tabs = all.iter().filter(|t| **t == id || cfg.dashboard.tabs.iter().any(|x| x == *t)).map(|t| t.to_string()).collect();
                }
                if cfg.dashboard.default_tab >= cfg.dashboard.tabs.len() {
                    cfg.dashboard.default_tab = 0;
                }
                self.data.config = cfg;
                let n = self.data.config.dashboard.tabs.len();
                self.ui.dashboard_tab = self.ui.dashboard_tab.min(n.saturating_sub(1));
                self.schedule_save(now);
                self.dirty = true;
            }
            Action::SetDashboardDefault(i) => {
                let n = self.data.config.dashboard.tabs.len();
                let mut cfg = self.data.config.clone();
                cfg.dashboard.default_tab = i.min(n.saturating_sub(1));
                self.data.config = cfg;
                self.schedule_save(now);
                self.dirty = true;
            }
            Action::AddWidget(kind) => {
                let mut cfg = self.data.config.clone();
                let len = cfg.widgets.items.len();
                let (w, h) = match kind {
                    WidgetKind::Clock => (0.27, 0.20),
                    WidgetKind::System => (0.21, 0.19),
                    _ => (0.22, 0.22),
                };
                let x = (0.06 + 0.05 * (len % 8) as f32).min(1.0 - w);
                let y = (0.12 + 0.05 * (len % 6) as f32).min(1.0 - h);
                cfg.widgets.items.push(WidgetConfig {
                    kind,
                    x,
                    y,
                    w,
                    h,
                    note_index: 0,
                    plugin_id: if kind == WidgetKind::PluginNote {
                        self.data.plugin_notes.first().map(|p| p.plugin_id.clone()).unwrap_or_default()
                    } else {
                        String::new()
                    },
                });
                cfg.widgets.edit_mode = true;
                self.data.config = cfg;
                self.schedule_save(now);
                self.dirty = true;
            }
            Action::RemoveWidget(i) => {
                let mut cfg = self.data.config.clone();
                if i < cfg.widgets.items.len() {
                    cfg.widgets.items.remove(i);
                }
                self.data.config = cfg;
                self.schedule_save(now);
                self.dirty = true;
            }
            Action::ResetWidgets => {
                let mut cfg = self.data.config.clone();
                cfg.widgets.items = WidgetsConfig::default().items;
                self.data.config = cfg;
                self.schedule_save(now);
                self.dirty = true;
            }
            Action::AddCustomShortcut => {
                if self.data.config.shortcuts.custom.len() >= 10 {
                    self.ui.nexus_notice = Some(("Limit of 10 custom shortcuts reached".into(), now));
                } else if let Some(path) = self.pick("Choose an app or file for the shortcut", false, "Programs and shortcuts", "*.exe;*.lnk;*.bat;*.cmd;*.*") {
                    let label = Path::new(&path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| path.clone());
                    let mut cfg = self.data.config.clone();
                    cfg.shortcuts.custom.push(CustomShortcut { label, path });
                    self.data.config = cfg;
                    self.register_hotkeys();
                    self.schedule_save(now);
                    self.ui.nexus_notice = Some(("Custom shortcut added".into(), now));
                }
                self.dirty = true;
            }
            Action::RemoveCustomShortcut(i) => {
                let mut cfg = self.data.config.clone();
                if i < cfg.shortcuts.custom.len() {
                    cfg.shortcuts.custom.remove(i);
                }
                self.data.config = cfg;
                self.register_hotkeys();
                self.schedule_save(now);
                self.dirty = true;
            }
            Action::RemoveExclusion(name) => {
                let mut cfg = self.data.config.clone();
                cfg.clipboard.exclusions.retain(|e| e != &name);
                self.data.config = cfg;
                self.schedule_save(now);
                self.dirty = true;
            }
            Action::ReloadCalendar => {
                self.reload_calendar();
                self.ui.nexus_notice = Some(("Calendar reloaded".into(), now));
            }
            Action::BrowseIcs => {
                if let Some(path) = self.pick("Choose an ICS calendar file", false, "iCalendar files", "*.ics") {
                    let mut cfg = self.data.config.clone();
                    cfg.calendar.events_file = path;
                    self.data.config = cfg;
                    self.reload_calendar();
                    self.schedule_save(now);
                    self.ui.nexus_notice = Some(("Calendar file loaded".into(), now));
                }
                self.dirty = true;
            }
            Action::ApplyWeather => {
                let mut cfg = self.data.config.clone();
                cfg.weather.location = self.ui.weather_buf.trim().to_string();
                self.data.config = cfg;
                self.ui.focus = None;
                self.ui.weather_buf_loaded = true;
                self.request_weather();
                self.schedule_save(now);
                self.ui.nexus_notice = Some(("Weather location applied".into(), now));
                self.dirty = true;
            }
            Action::PluginImport => {
                if let Some(path) = self.pick("Import a plugin manifest", false, "Plugin manifests", "*.json") {
                    match self.plugins.import_file(Path::new(&path)) {
                        Ok(m) => {
                            self.sync_plugins();
                            self.ui.nexus_notice = Some((format!("Imported plugin {}", m.name), now));
                        }
                        Err(e) => self.ui.nexus_notice = Some((format!("Import failed: {e}"), now)),
                    }
                    self.layout_dirty = true;
                }
                self.dirty = true;
            }
            Action::PluginOpenFolder => {
                let dir = self.plugins.dir.clone();
                let _ = std::fs::create_dir_all(&dir);
                if let Err(e) = apps::open_folder(&dir.to_string_lossy()) {
                    self.ui.nexus_notice = Some((format!("Could not open folder: {e}"), now));
                }
                self.dirty = true;
            }
            Action::PluginToggle(id, enabled) => {
                let mut cfg = self.data.config.clone();
                if enabled {
                    cfg.plugins.disabled.retain(|x| x != &id);
                } else if !cfg.plugins.disabled.contains(&id) {
                    cfg.plugins.disabled.push(id);
                }
                self.data.config = cfg;
                self.sync_plugins();
                self.schedule_save(now);
                self.layout_dirty = true;
                self.dirty = true;
            }
            Action::PluginRemove(id) => {
                if self.plugins.remove_plugin(&id) {
                    let mut cfg = self.data.config.clone();
                    cfg.plugins.disabled.retain(|x| x != &id);
                    self.data.config = cfg;
                    self.sync_plugins();
                    self.schedule_save(now);
                    self.layout_dirty = true;
                    self.ui.nexus_notice = Some(("Plugin removed".into(), now));
                } else {
                    self.ui.nexus_notice = Some(("Could not remove plugin".into(), now));
                }
                self.dirty = true;
            }
            Action::InstallApp => {
                let exe = std::env::current_exe().unwrap_or_default();
                match installer::install_from(&exe) {
                    Ok(st) => {
                        self.refresh_install_view();
                        self.schedule_save(now);
                        self.ui.nexus_notice = Some((format!("Installed to {}", st.install_dir.display()), now));
                    }
                    Err(e) => self.ui.nexus_notice = Some((format!("Install failed: {e}"), now)),
                }
                self.dirty = true;
            }
            Action::UninstallApp => {
                let running_inside = self.data.install.running_from_install;
                match installer::uninstall(false) {
                    Ok(msg) => {
                        let mut cfg = self.data.config.clone();
                        cfg.integrations.autostart = false;
                        cfg.integrations.replace_taskbar = false;
                        self.data.config = cfg;
                        self.refresh_install_view();
                        self.save_config_now();
                        wshell::set_taskbar_visible(true);
                        self.layout_dirty = true;
                        self.ui.nexus_notice = Some(("Uninstalled. Windows taskbar restored.".into(), now));
                        if let Some(t) = &mut self.tray {
                            let icon = unsafe { LoadIconW(None, IDI_APPLICATION).unwrap_or_default() };
                            t.add("Caelestia for Windows", icon);
                        }
                        if running_inside {
                            self.exit_requested = true;
                        }
                        let _ = msg;
                    }
                    Err(e) => self.ui.nexus_notice = Some((format!("Uninstall failed: {e}"), now)),
                }
                self.dirty = true;
            }
            Action::ToastOpenSidebar => {
                if self.ui.osd_visible {
                    self.ui.osd_visible = false;
                    self.hide_win(Surf::Osd);
                }
                self.ui.sidebar_tab = SidebarTab::Notifications;
                self.open_panel(Panel::Sidebar, now);
            }
        }
    }

    fn do_session_action(&mut self, act: SessionAction, now: u64) {
        match act {
            SessionAction::Lock => {
                if self.panel_open(Panel::Session) {
                    self.close_panel(Panel::Session, now);
                }
                self.open_panel(Panel::Lock, now);
                if let Err(e) = system::lock_workstation() {
                    self.push_notification("Lock", "Could not lock Windows", &e, now);
                }
            }
            _ => {
                // Destructive actions started outside the session menu (for
                // example from the launcher) open the session menu with that
                // action already in its confirm state, so nothing runs unseen.
                if !self.panel_open(Panel::Session) {
                    self.open_panel(Panel::Session, now);
                    self.ui.session_confirm = Some(act);
                    self.dirty = true;
                    return;
                }
                if self.ui.session_confirm != Some(act) {
                    self.ui.session_confirm = Some(act);
                    self.dirty = true;
                    return;
                }
                self.ui.session_confirm = None;
                if self.panel_open(Panel::Session) {
                    self.close_panel(Panel::Session, now);
                }
                match act {
                    SessionAction::Sleep => {
                        if let Err(e) = system::sleep() {
                            self.push_notification("Session", "Sleep failed", &e, now);
                        }
                    }
                    SessionAction::LogOut => {
                        if self.config_dirty_since.is_some() {
                            self.save_config_now();
                        }
                        wshell::set_taskbar_visible(true);
                        installer::restore_explorer_ui();
                        installer::write_clean_exit(true);
                        if let Err(e) = system::sign_out() {
                            installer::write_clean_exit(false);
                            self.push_notification("Session", "Log out failed", &e, now);
                        }
                    }
                    SessionAction::Restart => {
                        if self.config_dirty_since.is_some() {
                            self.save_config_now();
                        }
                        wshell::set_taskbar_visible(true);
                        installer::restore_explorer_ui();
                        installer::write_clean_exit(true);
                        if let Err(e) = system::restart() {
                            installer::write_clean_exit(false);
                            self.push_notification("Session", "Restart failed", &e, now);
                        }
                    }
                    SessionAction::Shutdown => {
                        if self.config_dirty_since.is_some() {
                            self.save_config_now();
                        }
                        wshell::set_taskbar_visible(true);
                        installer::restore_explorer_ui();
                        installer::write_clean_exit(true);
                        if let Err(e) = system::shutdown() {
                            installer::write_clean_exit(false);
                            self.push_notification("Session", "Shutdown failed", &e, now);
                        }
                    }
                    SessionAction::Lock => {}
                }
            }
        }
    }

    fn apply_flag(&mut self, flag: Flag, val: bool, now: u64) {
        let mut cfg = self.data.config.clone();
        let mut layout = false;
        let mut palette = false;
        let mut hotkeys = false;
        let mut plugins = false;
        let mut taskbar = false;
        let mut weather = false;
        let mut notice: Option<String> = None;
        match flag {
            Flag::Animations => cfg.appearance.animations = val,
            Flag::ReducedMotion => cfg.appearance.reduced_motion = val,
            Flag::DynamicColors => {
                cfg.appearance.dynamic_colors = val;
                palette = true;
            }
            Flag::AccentFromWallpaper => {
                cfg.appearance.accent_from_wallpaper = val;
                palette = true;
            }
            Flag::Clock24h => cfg.appearance.clock_24h = val,
            Flag::ShowSeconds => cfg.appearance.show_seconds = val,
            Flag::BarEnabled => cfg.bar.enabled = val,
            Flag::BarAutoHide => cfg.bar.auto_hide = val,
            Flag::BarShowLogo => cfg.bar.show_logo = val,
            Flag::BarShowWorkspaces => cfg.bar.show_workspaces = val,
            Flag::BarShowActiveWindow => cfg.bar.show_active_window = val,
            Flag::BarShowClock => cfg.bar.show_clock = val,
            Flag::BarShowStatusIcons => cfg.bar.show_status_icons = val,
            Flag::BarShowPower => cfg.bar.show_power = val,
            Flag::BarShowTools => cfg.bar.show_tools = val,
            Flag::BarShowBattery => cfg.bar.show_battery = val,
            Flag::BarShowMedia => cfg.bar.show_media_button = val,
            Flag::DockEnabled => cfg.dock.enabled = val,
            Flag::DockMagnify => cfg.dock.magnify = val,
            Flag::DockAutoHide => cfg.dock.auto_hide = val,
            Flag::LauncherFuzzy => cfg.launcher.fuzzy = val,
            Flag::LauncherShowCategories => cfg.launcher.show_categories = val,
            Flag::LauncherDangerous => cfg.launcher.enable_dangerous_actions = val,
            Flag::DashboardEnabled => cfg.dashboard.enabled = val,
            Flag::DashboardShowWeather => cfg.dashboard.show_weather = val,
            Flag::DashboardShowResources => cfg.dashboard.show_resources = val,
            Flag::DashboardShowNotifications => cfg.dashboard.show_notifications = val,
            Flag::SidebarEnabled => cfg.sidebar.enabled = val,
            Flag::SidebarQuickControls => cfg.sidebar.show_quick_controls = val,
            Flag::OsdEnabled => cfg.osd.enabled = val,
            Flag::OsdShowVolume => cfg.osd.show_volume = val,
            Flag::OsdShowBrightness => cfg.osd.show_brightness = val,
            Flag::NotificationsDnd => cfg.notifications.dnd = val,
            Flag::NotificationsGrouping => cfg.notifications.grouping = val,
            Flag::NotificationsShowToasts => cfg.notifications.show_toasts = val,
            Flag::ClipboardEnabled => cfg.clipboard.enabled = val,
            Flag::ClipboardPersistImages => cfg.clipboard.persist_images = val,
            Flag::ClipboardPaused => {
                cfg.clipboard.paused = val;
                if !val {
                    self.last_clipboard_seq = clip::sequence();
                }
            }
            Flag::WeatherEnabled => {
                cfg.weather.enabled = val;
                if val {
                    weather = true;
                }
            }
            Flag::WallpaperSlideshow => {
                cfg.wallpaper.slideshow = val;
                if val {
                    self.last_slideshow = now;
                }
            }
            Flag::WidgetsEditMode => cfg.widgets.edit_mode = val,
            Flag::KeepAwake => {
                cfg.power.keep_awake = val;
                system::set_keep_awake(val);
            }
            Flag::GameMode => {
                cfg.power.game_mode = val;
                if val {
                    for q in Panel::ALL {
                        if self.panel_open(q) {
                            self.close_panel(q, now);
                        }
                    }
                    if self.ui.osd_visible {
                        self.ui.osd_visible = false;
                        self.hide_win(Surf::Osd);
                    }
                }
            }
            Flag::ShortcutsEnabled => {
                cfg.shortcuts.enabled = val;
                hotkeys = true;
            }
            Flag::PluginsEnabled => {
                cfg.plugins.enabled = val;
                plugins = true;
            }
            Flag::ReplaceTaskbar => {
                cfg.integrations.replace_taskbar = val;
                taskbar = true;
            }
            Flag::Autostart => match installer::set_autostart(val) {
                Ok(()) => {
                    cfg.integrations.autostart = val;
                    self.refresh_install_view();
                }
                Err(e) => notice = Some(format!("Autostart change failed: {e}")),
            },
            Flag::RecoveryHotkey => {
                cfg.integrations.recovery_hotkey = val;
                hotkeys = true;
            }
            Flag::WelcomeEvent => cfg.integrations.show_welcome_event = val,
            Flag::TilingEnabled => {
                cfg.tiling.enabled = val;
                hotkeys = true;
            }
            Flag::TilingReserveSidebar => cfg.tiling.reserve_sidebar = val,
            Flag::TilingReserveBar => cfg.tiling.reserve_bar = val,
            Flag::TilingReserveDock => cfg.tiling.reserve_dock = val,
            Flag::TilingHotkeys => {
                cfg.tiling.hotkeys = val;
                hotkeys = true;
            }
        }
        if matches!(
            flag,
            Flag::BarEnabled
                | Flag::BarAutoHide
                | Flag::DockEnabled
                | Flag::DockAutoHide
                | Flag::GameMode
                | Flag::SidebarEnabled
                | Flag::ReplaceTaskbar
                | Flag::TilingEnabled
                | Flag::TilingReserveSidebar
                | Flag::TilingReserveBar
                | Flag::TilingReserveDock
        ) {
            layout = true;
        }
        self.data.config = cfg;
        self.data.tokens = shell_core::Tokens::from_config(&self.data.config);
        if palette {
            let pal = resolve_palette(&self.data.config, self.seed);
            self.retarget_palette(pal, now);
        }
        if hotkeys {
            self.register_hotkeys();
        }
        if plugins {
            self.sync_plugins();
        }
        if taskbar {
            self.apply_taskbar();
            self.layout_dirty = true;
        }
        if weather {
            self.request_weather();
        }
        if layout {
            self.layout_dirty = true;
        }
        if let Some(n) = notice {
            self.ui.nexus_notice = Some((n, now));
        }
        self.schedule_save(now);
        self.dirty = true;
    }

    fn apply_choice(&mut self, choice: Choice, val: String, now: u64) {
        let mut cfg = self.data.config.clone();
        let mut layout = false;
        let mut palette = false;
        let mut weather = false;
        match choice {
            Choice::AppMode => {
                cfg.appearance.mode = if val == "light" { "light".into() } else { "dark".into() };
                palette = true;
            }
            Choice::ColorVariant => {
                cfg.appearance.variant = ColorVariant::from_id(&val);
                palette = true;
            }
            Choice::BarPosition => {
                cfg.bar.position = match val.as_str() {
                    "right" => BarPosition::Right,
                    "top" => BarPosition::Top,
                    "bottom" => BarPosition::Bottom,
                    _ => BarPosition::Left,
                };
                layout = true;
            }
            Choice::BarMonitor => {
                cfg.bar.monitor_mode = if val == "all" { MonitorMode::All } else { MonitorMode::Primary };
                layout = true;
            }
            Choice::DockMonitor => {
                cfg.dock.monitor_mode = if val == "all" { MonitorMode::All } else { MonitorMode::Primary };
                layout = true;
            }
            Choice::WeatherUnits => {
                cfg.weather.units = if val == "fahrenheit" { "fahrenheit".into() } else { "celsius".into() };
                weather = true;
            }
            Choice::FontFamily => cfg.appearance.font_family = val,
            Choice::TilingLayout => cfg.tiling.layout = TilingLayout::from_id(&val),
            Choice::Scheme | Choice::Accent => {}
        }
        self.data.config = cfg;
        self.data.tokens = shell_core::Tokens::from_config(&self.data.config);
        if palette {
            let pal = resolve_palette(&self.data.config, self.seed);
            self.retarget_palette(pal, now);
        }
        if weather && self.data.config.weather.enabled {
            self.request_weather();
        }
        if layout {
            self.layout_dirty = true;
        }
        self.schedule_save(now);
        self.dirty = true;
    }

    fn apply_slider(&mut self, sid: SliderId, value: f32, now: u64) {
        match sid {
            SliderId::Volume => {
                let v = value.clamp(0.0, 1.0);
                let mut info = self.audio.set_volume(v);
                if info.muted && v > 0.001 {
                    info = self.audio.set_muted(false);
                }
                let changed = (info.volume - self.data.audio.volume).abs() > 0.001 || info.muted != self.data.audio.muted;
                self.data.audio = info;
                if changed {
                    self.show_osd_slider(OsdKind::Volume, now);
                }
                self.dirty = true;
            }
            SliderId::Brightness => {
                self.data.brightness = value.clamp(15.0, 100.0);
                let _ = system::set_brightness(self.data.brightness);
                self.show_osd_slider(OsdKind::Brightness, now);
                self.dirty = true;
            }
            SliderId::MediaSeek => {
                let frac = value.clamp(0.0, 1.0);
                let ms = (frac * self.data.media.duration_ms as f32) as u64;
                self.data.media.position_ms = ms;
                let _ = self.media_cmd.send(MediaCommand::Seek(ms));
                self.dirty = true;
            }
            _ => {
                let mut cfg = self.data.config.clone();
                let mut layout = false;
                let mut trim_clip = false;
                match sid {
                    SliderId::Transparency => cfg.appearance.transparency = value.clamp(0.4, 1.0),
                    SliderId::RoundingScale => cfg.appearance.rounding_scale = value.clamp(0.5, 1.6),
                    SliderId::SpacingScale => cfg.appearance.spacing_scale = value.clamp(0.75, 1.4),
                    SliderId::FontScale => cfg.appearance.font_scale = value.clamp(0.8, 1.4),
                    SliderId::AnimationScale => cfg.appearance.animation_scale = value.clamp(0.25, 2.0),
                    SliderId::BarMargin => {
                        cfg.bar.margin = value.clamp(0.0, 40.0);
                        layout = true;
                    }
                    SliderId::DockIconSize => {
                        cfg.dock.icon_size = value.clamp(32.0, 64.0);
                        layout = true;
                    }
                    SliderId::SidebarWidth => {
                        cfg.sidebar.width = value.clamp(360.0, 560.0);
                        layout = true;
                    }
                    SliderId::LauncherMaxShown => {
                        cfg.launcher.max_shown = value.round().clamp(3.0, 12.0) as usize;
                        self.ui.launcher_sel = 0;
                    }
                    SliderId::ClipboardMax => {
                        cfg.clipboard.max_entries = value.round().clamp(5.0, 500.0) as usize;
                        trim_clip = true;
                    }
                    SliderId::NotifyMaxHistory => {
                        cfg.notifications.max_history = value.round().clamp(10.0, 500.0) as usize;
                        let max = cfg.notifications.max_history;
                        self.data.notifications.truncate(max);
                        self.notif_dirty_since = Some(now);
                    }
                    SliderId::NotifyExpireMs => cfg.notifications.expire_ms = (value.round() as u64).clamp(1500, 15000),
                    SliderId::WeatherInterval => cfg.weather.interval_minutes = value.round().clamp(5.0, 240.0) as u64,
                    SliderId::SlideMinutes => cfg.wallpaper.slideshow_minutes = value.round().clamp(5.0, 240.0) as u64,
                    SliderId::TilingGapsIn => cfg.tiling.gaps_in = value.clamp(0.0, 24.0),
                    SliderId::TilingGapsOut => cfg.tiling.gaps_out = value.clamp(0.0, 40.0),
                    SliderId::TilingMfact => cfg.tiling.mfact = value.clamp(0.25, 0.8),
                    _ => {}
                }
                self.data.config = cfg;
                self.data.tokens = shell_core::Tokens::from_config(&self.data.config);
                if trim_clip {
                    self.trim_clipboard(self.data.config.clipboard.max_entries);
                    self.clipboard_dirty_since = Some(now);
                }
                if layout {
                    self.layout_dirty = true;
                }
                self.schedule_save(now);
                self.dirty = true;
            }
        }
    }
}

fn slider_value_at(rect: Rect, lx: f32, ly: f32, min: f32, max: f32) -> f32 {
    let t = if rect.h > rect.w {
        1.0 - (ly - rect.y) / rect.h.max(1.0)
    } else {
        (lx - rect.x) / rect.w.max(1.0)
    };
    min + t.clamp(0.0, 1.0) * (max - min)
}
