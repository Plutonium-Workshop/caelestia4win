//! Installed application enumeration (Win32 Start Menu shortcuts + packaged /
//! Store apps via `Get-StartApps`), icon extraction and launching.

use crate::util::{from_wide, wide};
use shell_core::models::AppEntry;
use shell_core::ImageData;
use std::collections::HashSet;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use windows::core::{ComInterface, PCWSTR};
use windows::Win32::Foundation::HINSTANCE;
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    HDC, HGDIOBJ,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READ,
};
use windows::Win32::UI::Shell::{
    SHGetFileInfoW, SHParseDisplayName, IShellLinkW, ShellExecuteW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_PIDL,
    SLGP_RAWPATH, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO, SW_SHOWNORMAL};

/// Extracts an `HICON` into RGBA pixels. The caller still owns the icon.
pub fn hicon_to_image(hicon: windows::Win32::UI::WindowsAndMessaging::HICON) -> Option<ImageData> {
    if hicon.is_invalid() {
        return None;
    }
    unsafe {
        let mut ii = ICONINFO::default();
        GetIconInfo(hicon, &mut ii).ok()?;
        let hbm = ii.hbmColor;
        if hbm.is_invalid() || hbm.is_invalid() && ii.hbmMask.is_invalid() {
            return None;
        }
        let mut bm = BITMAP::default();
        if GetObjectW(hbm, std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut core::ffi::c_void)) == 0 {
            return None;
        }
        let w = bm.bmWidth.max(1).min(256) as u32;
        let h = bm.bmHeight.max(1).min(256) as u32;
        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(h as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let hdc: HDC = GetDC(None);
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let lines = GetDIBits(hdc, hbm, 0, h, Some(buf.as_mut_ptr() as *mut core::ffi::c_void), &mut bmi, DIB_RGB_COLORS);
        ReleaseDC(None, hdc);
        let _ = DeleteObject(HGDIOBJ(hbm.0));
        if !ii.hbmMask.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(ii.hbmMask.0));
        }
        if lines == 0 {
            return None;
        }
        let mut pixels = vec![0u8; buf.len()];
        let mut any_alpha = false;
        for (i, px) in buf.chunks_exact(4).enumerate() {
            // BGRA -> RGBA
            let (b, g, r, a) = (px[0], px[1], px[2], px[3]);
            if a != 0 {
                any_alpha = true;
            }
            let o = i * 4;
            pixels[o] = r;
            pixels[o + 1] = g;
            pixels[o + 2] = b;
            pixels[o + 3] = a;
        }
        if !any_alpha {
            // Legacy icons without an alpha channel: derive alpha from luminance.
            for px in pixels.chunks_exact_mut(4) {
                let lum = ((px[0] as u32 + px[1] as u32 + px[2] as u32) / 3) as u8;
                px[3] = if lum > 4 { 255 } else { 0 };
            }
        }
        Some(ImageData::new(w, h, pixels))
    }
}

fn icon_from_path(path: &str) -> Option<ImageData> {
    unsafe {
        let w = wide(path);
        let mut info = SHFILEINFOW::default();
        let r = SHGetFileInfoW(
            PCWSTR(w.as_ptr()),
            windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if r == 0 || info.hIcon.is_invalid() {
            return None;
        }
        let img = hicon_to_image(info.hIcon);
        let _ = DestroyIcon(info.hIcon);
        img
    }
}

fn icon_from_aumid(aumid: &str) -> Option<ImageData> {
    unsafe {
        let name = format!("shell:AppsFolder\\{aumid}");
        let w = wide(&name);
        let mut pidl: *mut windows::Win32::UI::Shell::Common::ITEMIDLIST = std::ptr::null_mut();
        if SHParseDisplayName(PCWSTR(w.as_ptr()), None, &mut pidl, 0, None).is_err() || pidl.is_null() {
            return None;
        }
        let mut info = SHFILEINFOW::default();
        let r = SHGetFileInfoW(
            PCWSTR(pidl as *const u16),
            windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_PIDL | SHGFI_ICON | SHGFI_LARGEICON,
        );
        CoTaskMemFree(Some(pidl as *const core::ffi::c_void));
        if r == 0 || info.hIcon.is_invalid() {
            return None;
        }
        let img = hicon_to_image(info.hIcon);
        let _ = DestroyIcon(info.hIcon);
        img
    }
}

fn infer_category(name: &str, target: &str) -> &'static str {
    let s = format!("{name} {target}").to_lowercase();
    let has = |keys: &[&str]| keys.iter().any(|k| s.contains(k));
    if has(&["steam", "game", "epic", "riot", "battle.net", "minecraft", "roblox", "xbox"]) {
        "Games"
    } else if has(&["visual studio", "vs code", "code.exe", "cursor", "jetbrains", "intellij", "pycharm", "android studio", "github", "git bash", "terminal", "powershell", "cmd.exe", "postman", "docker", "sublime", "neovim", "rustrover", "windows terminal"]) {
        "Development"
    } else if has(&["chrome", "edge", "firefox", "brave", "opera", "vivaldi", "browser", "tor"]) {
        "Internet"
    } else if has(&["spotify", "music", "vlc", "media player", "films", "movies", "netflix", "audacity", "obs", "mpv", "foobar", "itunes", "podcast", "photos", "camera", "clipchamp"]) {
        "Media"
    } else if has(&["discord", "slack", "teams", "zoom", "telegram", "whatsapp", "signal", "skype", "outlook", "mail", "thunderbird", "messenger"]) {
        "Communication"
    } else if has(&["word", "excel", "powerpoint", "onenote", "office", "libreoffice", "acrobat", "notion", "obsidian", "evernote", "todoist", "calendar", "calculator", "notepad", "onenote"]) {
        "Office"
    } else if has(&["settings", "control panel", "task manager", "registry", "explorer", "file explorer", "snipping tool", "paint", "clock", "store", "security", "terminal"]) {
        "System"
    } else if has(&["photoshop", "gimp", "blender", "krita", "figma", "inkscape", "affinity", "paint.net", "illustrator", "premiere"]) {
        "Graphics"
    } else {
        "Other"
    }
}

fn collect_lnk(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 6 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_lnk(&p, out, depth + 1);
        } else if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("lnk")).unwrap_or(false) {
            out.push(p);
        }
    }
}

fn read_shortcut(path: &Path) -> Option<(String, String, String)> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = link.cast().ok()?;
        let wpath = wide(&path.to_string_lossy());
        if file.Load(PCWSTR(wpath.as_ptr()), STGM_READ).is_err() {
            return None;
        }
        let mut target_buf = [0u16; 1024];
        let _ = link.GetPath(&mut target_buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32);
        let target = from_wide(&target_buf);
        let mut args_buf = [0u16; 1024];
        let _ = link.GetArguments(&mut args_buf);
        let args = from_wide(&args_buf);
        let mut desc_buf = [0u16; 512];
        let _ = link.GetDescription(&mut desc_buf);
        let desc = from_wide(&desc_buf);
        Some((target, args, desc))
    }
}

fn skip_shortcut(name: &str, target: &str) -> bool {
    let n = name.to_lowercase();
    if ["uninstall", "readme", "release notes", "documentation", "website", "help", "license", "safe mode"]
        .iter()
        .any(|k| n.contains(k))
    {
        return true;
    }
    let t = target.to_lowercase();
    if t.ends_with(".chm") || t.ends_with(".txt") || t.ends_with(".html") || t.ends_with(".htm") || t.ends_with(".url") {
        return true;
    }
    // Skip shortcuts to uninstallers and documentation executables.
    let file = Path::new(target).file_name().and_then(|f| f.to_str()).unwrap_or("").to_lowercase();
    if file.starts_with("unins") || file.starts_with("uninstall") {
        return true;
    }
    if target.is_empty() {
        return true;
    }
    false
}

fn clean_name(raw: &str) -> String {
    raw.trim().trim_end_matches(" - Shortcut").trim().to_string()
}

fn start_menu_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(pd) = std::env::var("ProgramData") {
        dirs.push(PathBuf::from(pd).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Ok(ad) = std::env::var("APPDATA") {
        dirs.push(PathBuf::from(ad).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    dirs
}

fn enumerate_lnk_apps() -> Vec<AppEntry> {
    let mut files = Vec::new();
    for d in start_menu_dirs() {
        collect_lnk(&d, &mut files, 0);
    }
    files.sort();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for path in files {
        let name = clean_name(&path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
        if name.is_empty() || !seen.insert(name.to_lowercase()) {
            continue;
        }
        let Some((target, args, desc)) = read_shortcut(&path) else { continue };
        if skip_shortcut(&name, &target) {
            continue;
        }
        // Raw path may still contain environment variables; expand them.
        let target = expand_env(&target);
        let icon = icon_from_path(&target).or_else(|| icon_from_path(&path.to_string_lossy()));
        let category = infer_category(&name, &target);
        let description = if desc.trim().is_empty() {
            Path::new(&target)
                .file_name()
                .map(|f| f.to_string_lossy().to_string())
                .unwrap_or_default()
        } else {
            desc.trim().to_string()
        };
        let lnk = path.to_string_lossy().to_string();
        out.push(AppEntry {
            id: format!("lnk:{}", lnk.to_lowercase()),
            name,
            description,
            category: category.into(),
            target: lnk,
            arguments: args,
            aumid: None,
            icon,
        });
    }
    out
}

fn expand_env(s: &str) -> String {
    // Expand %VAR% sequences using the current environment.
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('%') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        if let Some(j) = after.find('%') {
            let var = &after[..j];
            if !var.is_empty() {
                if let Ok(v) = std::env::var(var) {
                    out.push_str(&v);
                } else {
                    out.push('%');
                    out.push_str(var);
                    out.push('%');
                }
                rest = &after[j + 1..];
                continue;
            }
        }
        out.push('%');
        rest = after;
    }
    out.push_str(rest);
    out
}

fn enumerate_packaged_apps(existing_names: &HashSet<String>) -> Vec<AppEntry> {
    let script = "[Console]::OutputEncoding=[Text.Encoding]::UTF8; Get-StartApps | Select-Object Name,AppID | ConvertTo-Json -Compress";
    let out = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output();
    let Ok(out) = out else { return Vec::new() };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let text = text.trim().trim_start_matches('\u{feff}');
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else { return Vec::new() };
    let items: Vec<&serde_json::Value> = match &v {
        serde_json::Value::Array(a) => a.iter().collect(),
        serde_json::Value::Object(_) => vec![&v],
        _ => Vec::new(),
    };
    let mut out_apps = Vec::new();
    let mut seen = HashSet::new();
    for item in items {
        let name = item.get("Name").and_then(|n| n.as_str()).unwrap_or("").trim().to_string();
        let aumid = item.get("AppID").and_then(|n| n.as_str()).unwrap_or("").trim().to_string();
        if name.is_empty() || aumid.is_empty() {
            continue;
        }
        let low = name.to_lowercase();
        if existing_names.contains(&low) || !seen.insert(low) {
            continue;
        }
        // Only packaged apps need the AppsFolder launch path. Classic entries
        // that slipped in as bare executable names are already covered by .lnk files.
        let looks_packaged = aumid.contains('!') || aumid.contains("Microsoft.") || aumid.contains("Windows.");
        if !looks_packaged {
            continue;
        }
        let icon = icon_from_aumid(&aumid);
        out_apps.push(AppEntry {
            id: format!("uwp:{}", aumid.to_lowercase()),
            name: name.clone(),
            description: "Packaged Windows app".into(),
            category: infer_category(&name, &aumid).into(),
            target: String::new(),
            arguments: String::new(),
            aumid: Some(aumid),
            icon,
        });
    }
    out_apps
}

/// Enumerates installed apps. Call off the UI thread: PowerShell startup and
/// icon extraction can take a second or two on a cold start.
pub fn enumerate_apps() -> Vec<AppEntry> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let mut apps = enumerate_lnk_apps();
    let names: HashSet<String> = apps.iter().map(|a| a.name.to_lowercase()).collect();
    apps.extend(enumerate_packaged_apps(&names));
    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    apps
}

/// Launches an app entry using the shell so shortcuts and packaged apps use
/// their registered launch behavior (elevation, AUMID, working directory).
pub fn launch_app(app: &AppEntry) -> Result<(), String> {
    if let Some(aumid) = &app.aumid {
        let params = format!("shell:AppsFolder\\{aumid}");
        return shell_execute("explorer.exe", &params);
    }
    if app.target.is_empty() {
        return Err("App has no launch target".into());
    }
    shell_execute(&app.target, &app.arguments)
}

pub fn shell_execute(file: &str, args: &str) -> Result<(), String> {
    unsafe {
        let verb = wide("open");
        let f = wide(file);
        let a = wide(args);
        let r: HINSTANCE = if args.is_empty() {
            ShellExecuteW(None, PCWSTR(verb.as_ptr()), PCWSTR(f.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL)
        } else {
            ShellExecuteW(None, PCWSTR(verb.as_ptr()), PCWSTR(f.as_ptr()), PCWSTR(a.as_ptr()), PCWSTR::null(), SW_SHOWNORMAL)
        };
        if r.0 as isize > 32 {
            Ok(())
        } else {
            Err(format!("ShellExecute failed (code {})", r.0 as isize))
        }
    }
}

pub fn open_url(url: &str) -> Result<(), String> {
    let lower = url.to_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://") || lower.starts_with("mailto:") || lower.starts_with("ms-settings:")) {
        return Err("Blocked URL scheme".into());
    }
    shell_execute(url, "")
}

pub fn open_folder(path: &str) -> Result<(), String> {
    shell_execute("explorer.exe", path)
}
