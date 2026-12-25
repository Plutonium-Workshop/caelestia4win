#![windows_subsystem = "windows"]
//! Caelestia for Windows: native Rust desktop shell for Windows 11.

mod shell;
mod ui;
mod workers;

use crate::shell::Shell;
use shell_installer as installer;
use shell_windows::shell as wshell;

fn print_status() {
    let st = installer::status();
    println!("Caelestia for Windows status");
    println!("  installed            : {}", st.installed);
    println!("  running from install : {}", st.running_from_install);
    println!("  install dir          : {}", st.install_dir.display());
    println!("  installed exe        : {}", st.installed_exe.display());
    println!("  watchdog installed   : {}", st.watchdog_installed);
    println!("  assets installed     : {}", st.assets_installed);
    println!("  start menu shortcut  : {}", st.shortcut_exists);
    println!("  autostart            : {}", st.autostart);
    println!("  config               : {}", shell_core::paths::config_path().display());
    println!("  data dir             : {}", shell_core::paths::data_dir().display());
    println!("  Windows taskbar visible: {}", wshell::taskbar_visible());
}

fn print_help() {
    println!("Caelestia for Windows");
    println!("Usage: caelestia4win [option]");
    println!("  (no option)          Start the shell");
    println!("  --after-recovery     Start after the watchdog recovered a crash");
    println!("  --install            Install to %LOCALAPPDATA%\\Caelestia4Win, add a Start menu shortcut and autostart");
    println!("  --uninstall          Remove the installed copy, shortcut and autostart");
    println!("  --autostart on|off   Enable or disable start with Windows");
    println!("  --status             Show installation and shell status");
    println!("  --restore            Restore the Windows taskbar and Explorer");
    println!("  --version            Print the version");
}

/// GUI-subsystem processes get no console window. When started from a terminal
/// for CLI flags, attach to the parent console so `--status`, `--help` and
/// `--install` can still print. Pipes and redirected handles stay untouched.
fn ensure_stdio() {
    unsafe {
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::INVALID_HANDLE_VALUE;
        use windows::Win32::Storage::FileSystem::{
            CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_GENERIC_READ, FILE_GENERIC_WRITE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
        };
        use windows::Win32::System::Console::{AttachConsole, GetStdHandle, SetStdHandle, ATTACH_PARENT_PROCESS, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE};
        let have_out = matches!(GetStdHandle(STD_OUTPUT_HANDLE), Ok(h) if h.0 != 0 && h != INVALID_HANDLE_VALUE);
        if have_out {
            return;
        }
        if AttachConsole(ATTACH_PARENT_PROCESS).is_ok() {
            let name: Vec<u16> = "CONOUT$\0".encode_utf16().collect();
            if let Ok(h) = CreateFileW(
                PCWSTR(name.as_ptr()),
                FILE_GENERIC_WRITE.0 | FILE_GENERIC_READ.0,
                FILE_SHARE_WRITE | FILE_SHARE_READ,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            ) {
                let _ = SetStdHandle(STD_OUTPUT_HANDLE, h);
                let _ = SetStdHandle(STD_ERROR_HANDLE, h);
            }
        }
    }
}

fn main() {
    ensure_stdio();
    // COM apartment must exist before shell links (--install) or any D2D call.
    unsafe {
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = args.first().map(|s| s.as_str()).unwrap_or("");
    match arg {
        "--help" | "-h" => {
            print_help();
            return;
        }
        "--version" | "-V" => {
            println!("caelestia4win {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        "--status" => {
            print_status();
            return;
        }
        "--restore" => {
            wshell::set_taskbar_visible(true);
            installer::restore_explorer_ui();
            installer::write_clean_exit(true);
            println!("Windows taskbar and Explorer restored.");
            return;
        }
        "--install" => {
            let exe = std::env::current_exe().unwrap_or_default();
            match installer::install_from(&exe) {
                Ok(st) => {
                    println!("Installed to {}", st.install_dir.display());
                    println!("Start menu shortcut: {}", st.shortcut_exists);
                    println!("Watchdog: {}", st.watchdog_installed);
                    println!("Run it from the Start menu entry \"Caelestia for Windows\".");
                }
                Err(e) => {
                    eprintln!("Install failed: {e}");
                    std::process::exit(1);
                }
            }
            return;
        }
        "--uninstall" => {
            // Restore first so the taskbar is back before files are removed.
            installer::restore_explorer_ui();
            wshell::set_taskbar_visible(true);
            match installer::uninstall(false) {
                Ok(msg) => println!("{msg}"),
                Err(e) => {
                    eprintln!("Uninstall failed: {e}");
                    std::process::exit(1);
                }
            }
            return;
        }
        "--autostart" => {
            let on = matches!(args.get(1).map(|s| s.as_str()), Some("on") | Some("true") | Some("1"));
            match installer::set_autostart(on) {
                Ok(()) => println!("Autostart {}", if on { "enabled" } else { "disabled" }),
                Err(e) => {
                    eprintln!("Autostart failed: {e}");
                    std::process::exit(1);
                }
            }
            return;
        }
        _ => {}
    }

    let after_recovery = arg == "--after-recovery";

    // DPI awareness must be set before any window or D2D call.
    shell_windows::display::init_dpi_awareness();

    // Single instance: a second launch just exits.
    let (_mutex, already_running) = wshell::single_instance_mutex("Local\\Caelestia4WinShell");
    if already_running {
        println!("Caelestia for Windows is already running.");
        std::process::exit(0);
    }

    // Safety net: if the shell panics, restore Explorer and the taskbar before
    // the process dies. The watchdog does the same if the process is killed.
    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        eprintln!("[caelestia] panic: {info}");
        shell_windows::tiling::emergency_release();
        wshell::set_taskbar_visible(true);
        installer::restore_explorer_ui();
        installer::write_clean_exit(false);
        prev_hook(info);
    }));

    let mut sh = match Shell::new(after_recovery) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Could not start Caelestia for Windows: {e}");
            wshell::set_taskbar_visible(true);
            installer::restore_explorer_ui();
            std::process::exit(1);
        }
    };
    let assets = shell_core::paths::assets_dir();
    sh.start(&assets);
    println!("[caelestia] running: {} hotkeys, {} monitors", sh.data.hotkeys_active, sh.data.monitors.len());
    println!("[caelestia] hotkeys: Ctrl+Alt+Space launcher, Ctrl+Alt+S Nexus, Ctrl+Alt+D dashboard, Ctrl+Alt+N sidebar, Ctrl+Alt+O overview, Ctrl+Alt+C clipboard, Ctrl+Alt+E emoji, Ctrl+Alt+L lock overlay, Ctrl+Alt+Q session");
    println!("[caelestia] recovery: Ctrl+Alt+Shift+R restores the Windows taskbar and exits");

    sh.run();

    let frames = sh.frames.max(1);
    println!(
        "[caelestia] exited cleanly after {} frames, average draw {:.2} ms",
        sh.frames,
        sh.draw_ms_sum / frames as f64
    );
}
