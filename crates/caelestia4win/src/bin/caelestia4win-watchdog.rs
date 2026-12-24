#![windows_subsystem = "windows"]
//! Watchdog for Caelestia for Windows. Waits for the shell process to exit;
//! if the exit was not clean it restores Explorer and the Windows taskbar,
//! logs the recovery and optionally restarts the shell once.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut pid: Option<u32> = None;
    let mut restart = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--pid" => {
                if i + 1 < args.len() {
                    pid = args[i + 1].parse().ok();
                    i += 1;
                }
            }
            "--restart" => restart = true,
            _ => {}
        }
        i += 1;
    }
    let code = match pid {
        Some(p) => shell_installer::run_watchdog(p, restart),
        None => {
            shell_installer::restore_explorer_ui();
            0
        }
    };
    std::process::exit(code);
}
