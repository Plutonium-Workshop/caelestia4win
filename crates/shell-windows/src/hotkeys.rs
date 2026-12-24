//! Global hotkeys via `RegisterHotKey`. Hotkeys are registered on the UI
//! thread and delivered as `WM_HOTKEY` messages to the thread message queue.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
};
use windows::Win32::UI::WindowsAndMessaging::WM_HOTKEY;

pub const HK_LAUNCHER: i32 = 1;
pub const HK_NEXUS: i32 = 2;
pub const HK_DASHBOARD: i32 = 3;
pub const HK_SIDEBAR: i32 = 4;
pub const HK_OVERVIEW: i32 = 5;
pub const HK_CLIPBOARD: i32 = 6;
pub const HK_LOCK: i32 = 7;
pub const HK_SESSION: i32 = 8;
pub const HK_OSD_VOL_UP: i32 = 9;
pub const HK_OSD_VOL_DOWN: i32 = 10;
pub const HK_PANIC_RESTORE: i32 = 11;
pub const HK_CUSTOM_BASE: i32 = 100;
pub const HK_EMOJI: i32 = 12;

pub const VK_SPACE: u32 = 0x20;
pub const VK_S: u32 = 0x53;
pub const VK_D: u32 = 0x44;
pub const VK_N: u32 = 0x4E;
pub const VK_O: u32 = 0x4F;
pub const VK_C: u32 = 0x43;
pub const VK_L: u32 = 0x4C;
pub const VK_Q: u32 = 0x51;
pub const VK_E: u32 = 0x45;
pub const VK_R: u32 = 0x52;

fn mods(ctrl: bool, alt: bool, shift: bool, win: bool) -> HOT_KEY_MODIFIERS {
    let mut m = MOD_NOREPEAT;
    if ctrl {
        m |= MOD_CONTROL;
    }
    if alt {
        m |= MOD_ALT;
    }
    if shift {
        m |= MOD_SHIFT;
    }
    if win {
        m |= MOD_WIN;
    }
    m
}

/// Registers a hotkey on the current thread. Returns false when another app
/// already owns the combination.
pub fn register(id: i32, ctrl: bool, alt: bool, shift: bool, win: bool, vk: u32) -> bool {
    unsafe { RegisterHotKey(HWND::default(), id, mods(ctrl, alt, shift, win), vk).is_ok() }
}

pub fn unregister(id: i32) {
    unsafe {
        let _ = UnregisterHotKey(HWND::default(), id);
    }
}

pub fn unregister_all() {
    for id in [HK_LAUNCHER, HK_NEXUS, HK_DASHBOARD, HK_SIDEBAR, HK_OVERVIEW, HK_CLIPBOARD, HK_LOCK, HK_SESSION,
        HK_OSD_VOL_UP, HK_OSD_VOL_DOWN, HK_PANIC_RESTORE, HK_EMOJI] {
        unregister(id);
    }
    for i in 0..10 {
        unregister(HK_CUSTOM_BASE + i);
    }
}

/// Registers the standard Caelestia for Windows shortcut set. Returns the IDs
/// that were accepted (others are owned by another application).
pub fn register_defaults() -> Vec<i32> {
    let mut ok = Vec::new();
    let list: [(i32, bool, bool, bool, bool, u32); 12] = [
        (HK_LAUNCHER, true, true, false, false, VK_SPACE),
        (HK_NEXUS, true, true, false, false, VK_S),
        (HK_DASHBOARD, true, true, false, false, VK_D),
        (HK_SIDEBAR, true, true, false, false, VK_N),
        (HK_OVERVIEW, true, true, false, false, VK_O),
        (HK_CLIPBOARD, true, true, false, false, VK_C),
        (HK_LOCK, true, true, false, false, VK_L),
        (HK_SESSION, true, true, false, false, VK_Q),
        (HK_EMOJI, true, true, false, false, VK_E),
        (HK_OSD_VOL_UP, true, true, false, false, 0x26),   // Up
        (HK_OSD_VOL_DOWN, true, true, false, false, 0x28), // Down
        (HK_PANIC_RESTORE, true, true, true, false, VK_R),
    ];
    for (id, c, a, s, w, vk) in list {
        if register(id, c, a, s, w, vk) {
            ok.push(id);
        }
    }
    ok
}

/// Human-readable shortcut table for Nexus and docs.
pub fn shortcut_list() -> Vec<(&'static str, &'static str)> {
    vec![
        ("Ctrl+Alt+Space", "Open launcher"),
        ("Ctrl+Alt+S", "Open Nexus settings"),
        ("Ctrl+Alt+D", "Open dashboard"),
        ("Ctrl+Alt+N", "Open notification sidebar"),
        ("Ctrl+Alt+O", "Open overview"),
        ("Ctrl+Alt+C", "Open clipboard history"),
        ("Ctrl+Alt+E", "Open emoji picker"),
        ("Ctrl+Alt+L", "Lock screen overlay"),
        ("Ctrl+Alt+Q", "Open session menu"),
        ("Ctrl+Alt+Up/Down", "Volume up / down (with OSD)"),
        ("Ctrl+Alt+0..9", "Custom shortcuts"),
        ("Ctrl+Alt+Shift+R", "Emergency: restore taskbar and exit shell"),
    ]
}

pub fn key_name(vk: u32) -> &'static str {
    match vk {
        0x30..=0x39 => "0-9",
        0x41..=0x5A => "A-Z",
        _ => "key",
    }
}

pub fn _hotkey_message() -> u32 {
    WM_HOTKEY
}
