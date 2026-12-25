//! Nexus settings catalog: page metadata, groups, and search.

use shell_core::fuzzy::score;

#[derive(Clone, Copy, Debug)]
pub struct NexusPage {
    pub id: &'static str,
    pub title: &'static str,
    pub icon: &'static str,
    pub group: &'static str,
    pub description: &'static str,
    pub keywords: &'static str,
}

pub const PAGES: &[NexusPage] = &[
    NexusPage { id: "wallpaper", title: "Wallpaper", icon: "wallpaper", group: "Desktop", description: "Browse wallpapers, switch the background and start a slideshow.", keywords: "background picture image slideshow dynamic colors theme extraction directory folder" },
    NexusPage { id: "appearance", title: "Appearance", icon: "palette", group: "Desktop", description: "Appearance mode, color scheme, accent and general look.", keywords: "dark light mode theme scheme accent dynamic colors material" },
    NexusPage { id: "colors", title: "Colors", icon: "colors", group: "Desktop", description: "Material color roles, variants and palette preview.", keywords: "palette variant tonal spot vibrant expressive fidelity content fruit salad rainbow primary secondary tertiary surface" },
    NexusPage { id: "typography", title: "Typography", icon: "text_fields", group: "Desktop", description: "Font family, font scale and clock format.", keywords: "font text size scale clock 24 hour seconds family" },
    NexusPage { id: "animations", title: "Animations", icon: "animation", group: "Desktop", description: "Animation speed, disable switches and reduced motion.", keywords: "motion speed duration easing reduce accessibility" },
    NexusPage { id: "transparency", title: "Transparency", icon: "opacity", group: "Desktop", description: "Surface opacity for panels and cards.", keywords: "opacity alpha transparent glass blur surface" },
    NexusPage { id: "panels", title: "Panels", icon: "view_sidebar", group: "Shell", description: "Enable and configure the desktop, bar, dock, OSD and widgets.", keywords: "panel surfaces osd desktop widgets edit mode" },
    NexusPage { id: "bar", title: "Bar", icon: "toolbar", group: "Shell", description: "Bar edge, monitor, margin, visibility and components.", keywords: "bar top bottom left right position edge monitor margin autohide workspace clock tray media battery power" },
    NexusPage { id: "tiling", title: "Window manager", icon: "grid_view", group: "Shell", description: "Hyprland-style tiling, gaps, reserved panel space and window rules.", keywords: "tiling hyprland dwindle master monocle tile window manager gaps floating reserve sidebar layout workspace" },
    NexusPage { id: "dock", title: "Dock", icon: "dock", group: "Shell", description: "Dock icons, magnification, pinned apps and auto-hide.", keywords: "dock magnify zoom icons pinned apps auto hide" },
    NexusPage { id: "launcher", title: "Launcher", icon: "search", group: "Shell", description: "Search behavior, action prefix, favorites and hidden apps.", keywords: "launcher apps search fuzzy favorites recent actions prefix dangerous hide" },
    NexusPage { id: "dashboard", title: "Dashboard", icon: "space_dashboard", group: "Shell", description: "Visible dashboard tabs and cards.", keywords: "dashboard tabs media performance calendar notes weather resources notifications" },
    NexusPage { id: "notifications", title: "Notifications", icon: "notifications", group: "Shell", description: "Do Not Disturb, grouping, history limits and popups.", keywords: "notification dnd do not disturb grouping history expire toast" },
    NexusPage { id: "widgets", title: "Widgets", icon: "widgets", group: "Shell", description: "Desktop widgets, edit mode and layout.", keywords: "widget clock system note plugin desktop edit drag resize layout" },
    NexusPage { id: "display", title: "Display", icon: "monitor", group: "System", description: "Connected displays, resolution, refresh rate and scaling.", keywords: "monitor display screen resolution refresh hz scale dpi multi" },
    NexusPage { id: "network", title: "Network", icon: "wifi", group: "System", description: "Wi-Fi and Bluetooth radios and network adapters.", keywords: "wifi wireless bluetooth ethernet adapter ssid radio internet" },
    NexusPage { id: "audio", title: "Audio", icon: "volume_up", group: "System", description: "Output device and volume.", keywords: "sound volume mute speaker output device audio" },
    NexusPage { id: "power", title: "Power", icon: "bolt", group: "System", description: "Power plans, keep awake, game mode and battery.", keywords: "power plan battery keep awake game mode sleep performance" },
    NexusPage { id: "system", title: "System integrations", icon: "settings_suggest", group: "System", description: "Weather, clipboard, calendar, hotkeys, taskbar replacement and recovery.", keywords: "system weather clipboard calendar hotkey taskbar explorer replacement recovery autostart integration" },
    NexusPage { id: "shortcuts", title: "Keyboard shortcuts", icon: "keyboard", group: "System", description: "Global hotkeys for shell panels and custom shortcuts.", keywords: "keyboard hotkey shortcut keys ctrl alt custom commands" },
    NexusPage { id: "plugins", title: "Plugins", icon: "extension", group: "Extend", description: "Sandboxed declarative plugins and contributions.", keywords: "plugin extension manifest sandbox links commands notes" },
    NexusPage { id: "startup", title: "Application startup", icon: "rocket_launch", group: "Extend", description: "Start at sign-in, install location and shell replacement safety.", keywords: "startup autostart login run install uninstall startup folder boot" },
    NexusPage { id: "updates", title: "Updates", icon: "system_update", group: "Extend", description: "Version information and bundled assets.", keywords: "update version about build assets fonts licenses" },
];

pub fn page(id: &str) -> Option<NexusPage> {
    PAGES.iter().find(|p| p.id == id).copied()
}

/// Fuzzy search over page titles and keywords; best matches first.
pub fn search(query: &str) -> Vec<NexusPage> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return PAGES.to_vec();
    }
    let mut scored: Vec<(i32, usize, NexusPage)> = Vec::new();
    for (i, p) in PAGES.iter().enumerate() {
        let hay_title = p.title.to_lowercase();
        let hay = format!("{} {} {}", p.title, p.keywords, p.description).to_lowercase();
        let title_hit = hay_title.contains(&q);
        let exact_word = hay.split(|c: char| !c.is_alphanumeric()).any(|w| w == q);
        let prefix_word = hay.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(&q));
        let s = if title_hit {
            score(&q, &hay_title).map(|v| v + 500)
        } else {
            score(&q, &hay).map(|v| v + if exact_word { 300 } else if prefix_word { 220 } else { 0 })
        };
        if let Some(v) = s {
            scored.push((v, i, *p));
        }
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, _, p)| p).collect()
}

/// Groups in display order.
pub fn groups() -> Vec<&'static str> {
    let mut out = Vec::new();
    for p in PAGES {
        if !out.contains(&p.group) {
            out.push(p.group);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_finds_pages_by_keyword() {
        assert_eq!(search("wifi")[0].id, "network");
        assert!(search("zzzzzz").is_empty());
        assert_eq!(search("").len(), PAGES.len());
    }
    #[test]
    fn all_ids_unique() {
        let mut ids: Vec<&str> = PAGES.iter().map(|p| p.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), PAGES.len());
    }
}
