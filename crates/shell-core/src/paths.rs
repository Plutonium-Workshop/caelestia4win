//! Path resolution for config, data, wallpapers and bundled assets.

use std::path::{Path, PathBuf};

pub fn data_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        PathBuf::from(appdata).join("caelestia4win")
    } else {
        home_dir().join(".config").join("caelestia4win")
    }
}

pub fn home_dir() -> PathBuf {
    std::env::var("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

pub fn clipboard_dir() -> PathBuf {
    data_dir().join("clipboard")
}

pub fn state_path() -> PathBuf {
    data_dir().join("state.json")
}

pub fn default_wallpaper_dir() -> PathBuf {
    home_dir().join("Pictures").join("Wallpapers")
}

pub fn events_path() -> PathBuf {
    home_dir().join("Documents").join("Caelestia").join("events.ics")
}

/// Locates the bundled `assets` directory for both a cargo run and an
/// installed copy (`<install dir>/assets`).
pub fn assets_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("CAELESTIA4WIN_ASSETS") {
        let p = PathBuf::from(dir);
        if p.exists() {
            return p;
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let p = dir.join("assets");
            if p.exists() {
                return p;
            }
            // target/debug/caelestia4win.exe -> repository assets
            for up in [2usize, 3] {
                if let Some(repo) = dir.ancestors().nth(up) {
                    let p = repo.join("assets");
                    if p.exists() {
                        return p;
                    }
                }
            }
        }
    }
    let cwd_assets = PathBuf::from("assets");
    if cwd_assets.exists() {
        return cwd_assets;
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

pub fn asset(rel: &str) -> PathBuf {
    assets_dir().join(rel)
}

pub fn bundled_wallpaper() -> PathBuf {
    asset("wallpaper.webp")
}

pub fn wallpaper_dir(configured: &str) -> PathBuf {
    if configured.trim().is_empty() {
        default_wallpaper_dir()
    } else {
        PathBuf::from(configured)
    }
}

pub fn is_image_file(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(),
        Some("png" | "jpg" | "jpeg" | "webp" | "bmp")
    )
}
