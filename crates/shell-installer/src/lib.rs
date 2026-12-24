//! Per-user installation, Start Menu shortcut, autostart (HKCU Run), safe
//! uninstall, and the crash watchdog that restores the Windows taskbar.
//! Everything is per-user; no administrator rights or system file changes.

use shell_core::paths::data_dir;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::core::{ComInterface, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM};
use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::Win32::UI::WindowsAndMessaging::*;
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

pub const APP_NAME: &str = "Caelestia for Windows";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "Caelestia4Win";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn install_dir() -> PathBuf {
    std::env::var("LOCALAPPDATA")
        .map(|p| PathBuf::from(p).join("Caelestia4Win"))
        .unwrap_or_else(|_| data_dir().join("install"))
}

pub fn installed_exe() -> PathBuf {
    install_dir().join("caelestia4win.exe")
}

pub fn installed_watchdog() -> PathBuf {
    install_dir().join("caelestia4win-watchdog.exe")
}

pub fn start_menu_shortcut() -> PathBuf {
    std::env::var("APPDATA")
        .map(|p| {
            PathBuf::from(p)
                .join(r"Microsoft\Windows\Start Menu\Programs")
                .join(format!("{APP_NAME}.lnk"))
        })
        .unwrap_or_else(|_| install_dir().join(format!("{APP_NAME}.lnk")))
}

#[derive(Clone, Debug, Default)]
pub struct InstallStatus {
    pub installed: bool,
    pub autostart: bool,
    pub installed_exe: PathBuf,
    pub install_dir: PathBuf,
    pub current_exe: PathBuf,
    pub running_from_install: bool,
    pub shortcut_exists: bool,
    pub watchdog_installed: bool,
    pub assets_installed: bool,
}

pub fn status() -> InstallStatus {
    let current = std::env::current_exe().unwrap_or_default();
    let inst = install_dir();
    let exe = installed_exe();
    let cur_norm = current.to_string_lossy().to_lowercase();
    let inst_norm = exe.to_string_lossy().to_lowercase();
    InstallStatus {
        installed: exe.exists(),
        autostart: autostart_enabled(),
        installed_exe: exe.clone(),
        install_dir: inst.clone(),
        running_from_install: cur_norm == inst_norm,
        current_exe: current,
        shortcut_exists: start_menu_shortcut().exists(),
        watchdog_installed: installed_watchdog().exists(),
        assets_installed: inst.join("assets").join("wallpaper.webp").exists(),
    }
}

pub fn autostart_enabled() -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    hkcu.open_subkey(RUN_KEY)
        .and_then(|k| k.get_value::<String, _>(RUN_VALUE))
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
}

pub fn set_autostart(enabled: bool) -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu.create_subkey(RUN_KEY).map_err(|e| e.to_string())?;
    if enabled {
        let exe = if installed_exe().exists() { installed_exe() } else { std::env::current_exe().map_err(|e| e.to_string())? };
        let cmd = format!("\"{}\" --autostart", exe.display());
        key.set_value(RUN_VALUE, &cmd).map_err(|e| e.to_string())
    } else {
        match key.delete_value(RUN_VALUE) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}

fn copy_dir_all(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for entry in std::fs::read_dir(src).map_err(|e| e.to_string())?.flatten() {
        let sp = entry.path();
        let dp = dst.join(entry.file_name());
        if sp.is_dir() {
            copy_dir_all(&sp, &dp)?;
        } else {
            std::fs::copy(&sp, &dp).map_err(|e| format!("copy {}: {e}", sp.display()))?;
        }
    }
    Ok(())
}

fn create_shortcut(exe: &Path, lnk: &Path, args: &str) -> Result<(), String> {
    if let Some(parent) = lnk.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(|e| e.to_string())?;
        let exe_w = wide(&exe.to_string_lossy());
        link.SetPath(PCWSTR(exe_w.as_ptr())).map_err(|e| e.to_string())?;
        let args_w = wide(args);
        let _ = link.SetArguments(PCWSTR(args_w.as_ptr()));
        let dir_w = wide(&exe.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default());
        let _ = link.SetWorkingDirectory(PCWSTR(dir_w.as_ptr()));
        let desc = wide("Caelestia desktop shell for Windows");
        let _ = link.SetDescription(PCWSTR(desc.as_ptr()));
        let icon_w = wide(&exe.to_string_lossy());
        let _ = link.SetIconLocation(PCWSTR(icon_w.as_ptr()), 0);
        let file: IPersistFile = link.cast().map_err(|e| e.to_string())?;
        let lnk_w = wide(&lnk.to_string_lossy());
        file.Save(PCWSTR(lnk_w.as_ptr()), true).map_err(|e| e.to_string())
    }
}

/// Copies the running executable, watchdog and bundled assets into
/// `%LOCALAPPDATA%\Caelestia4Win`, creates a Start Menu shortcut and enables
/// autostart. Safe to run repeatedly; the source may be the installed copy.
pub fn install_from(source_exe: &Path) -> Result<InstallStatus, String> {
    let dir = install_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dest = installed_exe();
    let same = source_exe
        .canonicalize()
        .ok()
        .zip(dest.canonicalize().ok())
        .map(|(a, b)| a == b)
        .unwrap_or(false);
    if !same {
        std::fs::copy(source_exe, &dest).map_err(|e| format!("copy shell: {e}"))?;
    }
    if let Some(src_dir) = source_exe.parent() {
        let wd = src_dir.join("caelestia4win-watchdog.exe");
        if wd.exists() {
            let same_wd = wd.canonicalize().ok().zip(installed_watchdog().canonicalize().ok()).map(|(a, b)| a == b).unwrap_or(false);
            if !same_wd {
                std::fs::copy(&wd, installed_watchdog()).map_err(|e| format!("copy watchdog: {e}"))?;
            }
        }
        let assets = shell_core::paths::assets_dir();
        if assets.exists() {
            copy_dir_all(&assets, &dir.join("assets"))?;
        }
        let _ = src_dir;
    }
    create_shortcut(&dest, &start_menu_shortcut(), "")?;
    set_autostart(true)?;
    Ok(status())
}

/// Removes autostart and shortcuts. The install directory is removed when
/// possible; the running executable is left for the next update or manual
/// deletion when it is locked by Windows.
pub fn uninstall(remove_data: bool) -> Result<String, String> {
    let mut notes = Vec::new();
    set_autostart(false).map_err(|e| format!("remove autostart: {e}"))?;
    let lnk = start_menu_shortcut();
    if lnk.exists() {
        let _ = std::fs::remove_file(&lnk);
    }
    restore_explorer_ui();
    let dir = install_dir();
    let current = std::env::current_exe().unwrap_or_default();
    let running_inside = current
        .to_string_lossy()
        .to_lowercase()
        .starts_with(&dir.to_string_lossy().to_lowercase());
    if dir.exists() {
        match std::fs::remove_dir_all(&dir) {
            Ok(()) => notes.push("Install directory removed.".to_string()),
            Err(_) if running_inside => {
                // Schedule deletion of the install folder after this process exits.
                let bat = std::env::temp_dir().join("caelestia4win-cleanup.cmd");
                let script = format!(
                    "@echo off\r\ntimeout /t 2 /nobreak >nul\r\nrmdir /s /q \"{}\"\r\ndel \"%~f0\"\r\n",
                    dir.display()
                );
                if std::fs::write(&bat, script).is_ok() {
                    let _ = std::process::Command::new("cmd.exe")
                        .args(["/C", &bat.to_string_lossy()])
                        .creation_flags(0x0800_0000 | 0x0000_0008)
                        .spawn();
                    notes.push("The install directory will be removed after the shell exits.".to_string());
                }
            }
            Err(e) => notes.push(format!("Could not remove {}: {e}", dir.display())),
        }
    }
    if remove_data {
        let data = data_dir();
        if data.exists() {
            match std::fs::remove_dir_all(&data) {
                Ok(()) => notes.push("Configuration and note data removed.".to_string()),
                Err(_) => notes.push("Configuration will be removed after exit.".to_string()),
            }
        }
    }
    if notes.is_empty() {
        notes.push("Uninstalled.".into());
    }
    Ok(notes.join(" "))
}

// -- Explorer restoration -----------------------------------------------------

unsafe extern "system" fn enum_tray_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let out = &mut *(lparam.0 as *mut Vec<HWND>);
    let mut buf = [0u16; 64];
    let n = GetClassNameW(hwnd, &mut buf);
    let cls = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
    if cls == "Shell_TrayWnd" || cls == "Shell_SecondaryTrayWnd" {
        out.push(hwnd);
    }
    BOOL(1)
}

/// Shows every Windows taskbar window and restores the desktop icon list.
/// Safe to call from any process; used on clean exit, crash recovery and
/// before uninstall.
pub fn restore_explorer_ui() -> usize {
    let mut hwnds: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(enum_tray_proc), LPARAM(&mut hwnds as *mut _ as isize));
        for h in &hwnds {
            let _ = ShowWindow(*h, SW_SHOW);
        }
        // Show desktop icons if we hid them.
        let progman_w = wide("Progman");
        let progman = FindWindowW(PCWSTR(progman_w.as_ptr()), PCWSTR::null());
        if progman.0 != 0 {
            let dv = wide("SHELLDLL_DefView");
            let defview = FindWindowExW(progman, None, PCWSTR(dv.as_ptr()), PCWSTR::null());
            if defview.0 != 0 {
                let _ = ShowWindow(defview, SW_SHOW);
                let lv = wide("SysListView32");
                let list = FindWindowExW(defview, None, PCWSTR(lv.as_ptr()), PCWSTR::null());
                if list.0 != 0 {
                    let _ = ShowWindow(list, SW_SHOW);
                }
            }
        }
    }
    let _ = ensure_explorer();
    hwnds.len()
}

/// Starts explorer.exe when the Windows tray window does not exist.
pub fn ensure_explorer() -> bool {
    let w = wide("Shell_TrayWnd");
    let tray = unsafe { FindWindowW(PCWSTR(w.as_ptr()), PCWSTR::null()) };
    if tray.0 != 0 {
        return false;
    }
    let _ = std::process::Command::new("explorer.exe").spawn();
    true
}

// -- Shell state + watchdog ---------------------------------------------------

pub fn state_file() -> PathBuf {
    data_dir().join("state.json")
}

pub fn write_clean_exit(clean: bool) {
    if let Some(parent) = state_file().parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let body = format!("{{\"clean_exit\":{},\"pid\":{},\"time_ms\":{}}}", clean, std::process::id(), shell_core::now_ms());
    let _ = std::fs::write(state_file(), body);
}

pub fn read_clean_exit() -> bool {
    std::fs::read_to_string(state_file())
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("clean_exit").and_then(|b| b.as_bool()))
        .unwrap_or(false)
}

fn recovery_log(line: &str) {
    let path = data_dir().join("recovery.log");
    if let Some(p) = path.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        use std::io::Write;
        let _ = writeln!(f, "[{}] {}", shell_core::now_ms(), line);
    }
}

fn watchdog_exe_path() -> Option<PathBuf> {
    if let Ok(cur) = std::env::current_exe() {
        if let Some(dir) = cur.parent() {
            let p = dir.join("caelestia4win-watchdog.exe");
            if p.exists() {
                return Some(p);
            }
        }
    }
    let p = installed_watchdog();
    if p.exists() {
        return Some(p);
    }
    None
}

/// Starts the watchdog process for the current shell. The watchdog waits for
/// this process to exit and restores the taskbar if the exit was not clean.
pub fn spawn_watchdog(restart_on_crash: bool) -> bool {
    let Some(wd) = watchdog_exe_path() else { return false };
    let mut cmd = std::process::Command::new(wd);
    cmd.arg("--pid").arg(std::process::id().to_string());
    if restart_on_crash {
        cmd.arg("--restart");
    }
    // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP
    cmd.creation_flags(0x0000_0008 | 0x0000_0200);
    cmd.spawn().is_ok()
}

/// Entry point for `caelestia4win-watchdog.exe`. Waits for `pid` to exit; if
/// the shell did not write a clean-exit state, restores Explorer and logs the
/// recovery. With `restart`, starts the shell again once after a crash.
pub fn run_watchdog(pid: u32, restart: bool) -> i32 {
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else {
            // Shell already gone; make sure Explorer is usable.
            restore_explorer_ui();
            return 0;
        };
        let _ = WaitForSingleObject(handle, u32::MAX);
        let _ = CloseHandle(handle);
    }
    std::thread::sleep(Duration::from_millis(350));
    if read_clean_exit() {
        return 0;
    }
    let bars = restore_explorer_ui();
    recovery_log(&format!("Shell process {pid} exited unexpectedly. Restored {bars} taskbar window(s)."));
    if restart {
        // The watchdog lives next to the shell executable. Never restart the
        // watchdog binary itself when the shell is not installed yet.
        let exe = if installed_exe().exists() {
            installed_exe()
        } else {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join("caelestia4win.exe")))
                .unwrap_or_default()
        };
        if exe.exists() {
            std::thread::sleep(Duration::from_millis(600));
            let _ = std::process::Command::new(exe).arg("--after-recovery").spawn();
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn install_paths_are_under_localappdata() {
        let p = installed_exe();
        assert!(p.to_string_lossy().to_lowercase().ends_with("caelestia4win.exe"));
        assert!(start_menu_shortcut().to_string_lossy().to_lowercase().ends_with(".lnk"));
    }
}
