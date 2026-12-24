# Caelestia for Windows

A native desktop shell for Windows 11 that recreates the look and feature set of [Caelestia Shell](https://github.com/caelestia-dots/shell) with real Windows integrations. It is written in Rust and draws every pixel with Direct2D, DirectWrite, D3D11 and DirectComposition. It does not use Electron, Tauri, a webview, HTML, CSS or JavaScript.

The Windows taskbar is only hidden while the shell runs. Explorer keeps running, the Windows sign-in screen stays native, and every change is reversible.

![Caelestia for Windows desktop](docs/screenshots/01-desktop.jpg)

All screenshots in this README are real captures from the running release build on a 2560×1440 display. They are scaled to 1440×810 and saved as JPEG for the repository.

## Screenshots

| | |
|---|---|
| ![Launcher](docs/screenshots/02-launcher.jpg) **Launcher** — apps, search, `>` actions, `=`, `@` and `#` modes | ![Dashboard](docs/screenshots/03-dashboard.jpg) **Dashboard** — weather, clock, calendar, stats and notifications |
| ![Dashboard Performance tab](docs/screenshots/03b-performance.jpg) **Dashboard → Performance** — real CPU, memory, storage, network and power data | ![Sidebar notifications](docs/screenshots/04-sidebar.jpg) **Sidebar → Notifications** — Windows toasts mirrored by the notification listener |
| ![Sidebar controls](docs/screenshots/04b-controls.jpg) **Sidebar → Controls** — Wi-Fi, Bluetooth, DND, volume, brightness and power | ![Overview](docs/screenshots/05-overview.jpg) **Overview** — live DWM window thumbnails and workspace pills |
| ![Nexus](docs/screenshots/06-nexus.jpg) **Nexus → Wallpaper** — 22 settings pages, search, wallpaper preview | ![Nexus System integrations](docs/screenshots/06b-integrations.jpg) **Nexus → System integrations** — weather, clipboard, taskbar and recovery |
| ![Lock overlay](docs/screenshots/07-lock.jpg) **Lock overlay** — system stats, now playing and the button that opens native Windows sign-in | ![Session menu](docs/screenshots/08-session.jpg) **Session menu** — lock, sleep, log out, restart and shut down |
| ![Emoji picker](docs/screenshots/09-emoji.jpg) **Emoji picker** — 48 emoji with search and click-to-copy | |

## What works

- **Desktop layer** — bundled wallpaper and custom wallpaper folders, dynamic Material colours extracted from the wallpaper, wallpaper slideshow, desktop widgets (Clock, System, Note, plugin note cards) with edit mode for moving and resizing. The desktop layer is placed above the Windows desktop icon host, below normal app windows.
- **Bar and dock** — translucent vertical bar (left edge in the screenshots) with logo, workspace pill, active app, quick controls and clock; bottom dock with app icons and hover magnification.
- **Launcher** — fuzzy search over indexed Start Menu and UWP apps, favorites and recents, categories, `>` action mode with safe confirmations, calculator (`=12*7` gives `84`, Enter copies the result), wallpaper mode (`@`) and colour-scheme mode (`#`), plugin launcher commands.
- **Dashboard** — Overview, Media, Performance, Calendar and Notes tabs. Real weather (Open-Meteo for a set location; wttr.in auto-detect when the location is empty; no API key), clock, profile, system rings, notification summary, now playing, ICS calendar file, and notes saved on disk.
- **Sidebar** — Notifications (mirrors real Windows toasts through WinRT `UserNotificationListener`, with history saved to disk), Clipboard history (text and images, search, pause, clear, delete entries) and Controls (Wi-Fi and Bluetooth radios, Do Not Disturb, keep awake, game mode, power plan, volume, brightness, screenshot, Nexus, lock).
- **Overview** — blurred desktop backdrop, workspace pills that read real Windows Virtual Desktops, and a grid of live DWM thumbnails with focus and close buttons.
- **OSD** — volume and brightness sliders and notification toasts on a separate topmost window.
- **Lock overlay** — a Caelestia-style overlay with clock, weather, system info, now playing and notifications. The **Lock Windows** button calls the real `LockWorkStation()`. Windows asks for the PIN, password or Windows Hello on its own secure sign-in screen. Caelestia4Win never asks for or stores a password.
- **Session menu** — Lock, Sleep, Log out, Restart, Shut down, Cancel.
- **Emoji picker** — 48 emoji with search; clicking an emoji copies it to the clipboard.
- **Nexus settings** — 22 pages in 4 groups, fuzzy search (`Ctrl+K`), persisted JSON configuration in `%APPDATA%\caelestia4win\config.json`. Pages cover wallpaper, appearance, colours, typography, animations, transparency, panels, bar, dock, launcher, dashboard, notifications, widgets, display, network, audio, power, system integrations, keyboard shortcuts, plugins, startup and updates.
- **Plugins** — JSON manifests only, no executable code. The host validates and loads manifests from `%APPDATA%\caelestia4win\plugins\`. The seeded plugin `caelestia.quicklinks` adds two launcher commands, a quick link and a note widget.
- **Tray, autostart and installer** — own tray icon when the Windows taskbar is visible, `HKCU\...\Run` autostart, Start menu shortcut, copy of both executables and assets to `%LOCALAPPDATA%\Caelestia4Win`.
- **Watchdog recovery** — a separate `caelestia4win-watchdog.exe` waits on the shell process. If the shell dies without a clean exit, the watchdog shows the Windows taskbar, writes `recovery.log`, and restarts the shell once with `--after-recovery`.
- **CLI** — `--install`, `--uninstall`, `--autostart on|off`, `--status`, `--restore`, `--version`, `--help`.

## Hotkeys

| Hotkey | Action |
|---|---|
| `Ctrl+Alt+Space` | Open launcher |
| `Ctrl+Alt+S` | Open Nexus settings |
| `Ctrl+Alt+D` | Open dashboard |
| `Ctrl+Alt+N` | Open sidebar |
| `Ctrl+Alt+O` | Open overview |
| `Ctrl+Alt+C` | Open sidebar on the Clipboard tab |
| `Ctrl+Alt+E` | Open emoji picker |
| `Ctrl+Alt+L` | Open lock overlay |
| `Ctrl+Alt+Q` | Open session menu |
| `Ctrl+Alt+Up` / `Ctrl+Alt+Down` | Volume up / down with OSD |
| `Ctrl+Alt+0`…`9` | Custom shortcuts defined in Nexus → Keyboard shortcuts |
| `Ctrl+Alt+Shift+R` | Emergency: restore the Windows taskbar, write a clean-exit state and exit |

## Taskbar replacement and safety

- Explorer is never killed, replaced or modified. Caelestia4Win only calls `ShowWindow(SW_HIDE)` on `Shell_TrayWnd` / `Shell_SecondaryTrayWnd` while `integrations.replace_taskbar` is true and game mode is off.
- The taskbar is shown again on clean exit, on `--restore`, on `--uninstall`, by the panic hook, and by the watchdog after a crash.
- The setting lives in **Nexus → System integrations → Replace Windows taskbar**. Turning it off keeps the Windows taskbar and still gives you the bar, dock and panels.
- `Ctrl+Alt+Shift+R` (or the Nexus **Restore Explorer** action) restores the taskbar and also turns the `replace_taskbar` setting off, so the next launch keeps the Windows taskbar. Turn the toggle on again to return to the full desktop mode.
- After a crash the watchdog restores Explorer and restarts the shell; the restarted shell keeps the configured setting and shows a "Shell recovered" note in the sidebar.
- Everything is per-user. No administrator rights, system files, services or drivers are installed.

## Build

Requirements: Windows 10 or 11 x64 and a stable Rust toolchain (edition 2021). No Node.js, Python or C++ build tools are needed for the GNU toolchain.

```bash
cargo build --release -p caelestia4win --bins
cargo test --workspace
```

This project was developed and verified with `stable-x86_64-pc-windows-gnu` and its bundled `rust-lld`:

```bash
SC="$HOME/.rustup/toolchains/stable-x86_64-pc-windows-gnu/lib/rustlib/x86_64-pc-windows-gnu"
export PATH="$HOME/.cargo/bin:$SC/bin:$PATH"
cargo build --release -p caelestia4win --bins
```

The MSVC toolchain was not tried. Output: `target/release/caelestia4win.exe` (3,257,344 bytes) and `target/release/caelestia4win-watchdog.exe` (406,528 bytes). Both are Windows GUI-subsystem programs, so a Start menu, autostart or watchdog launch opens no console window. When a CLI flag is given from a terminal, the shell attaches to the parent console (or keeps the inherited pipe) so `--status`, `--help` and `--install` still print.

## Run

```bash
target/release/caelestia4win.exe
```

On the test machine this printed:

```
[caelestia] assets: C:\Users\Mizzery\Documents\GitHub\caelestia4win\assets
[caelestia] fonts loaded: ["GoogleSansFlex.ttf", "MaterialSymbolsRounded.ttf"] errors: []
[caelestia] running: 12 hotkeys, 1 monitors
[caelestia] indexed 128 applications
```

### Command line

| Command | Effect |
|---|---|
| `--install` | Copy `caelestia4win.exe`, `caelestia4win-watchdog.exe` and `assets\` to `%LOCALAPPDATA%\Caelestia4Win`, create the Start menu shortcut "Caelestia for Windows", and enable autostart. |
| `--uninstall` | Show Explorer and the taskbar, remove the shortcut and autostart value, and delete the install directory. User data in `%APPDATA%\caelestia4win` stays. |
| `--autostart on\|off` | Add or remove the `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` value `Caelestia4Win`. |
| `--status` | Print install state, paths, autostart state, config paths and whether the Windows taskbar is visible. |
| `--restore` | Show the Windows taskbar and desktop icons and write a clean-exit state. Use this if a shell process was killed without its watchdog. |
| `--version`, `--help` | Version and usage. |

### Data files

| Path | Contents |
|---|---|
| `%APPDATA%\caelestia4win\config.json` | All settings (Nexus). |
| `%APPDATA%\caelestia4win\state.json` | Clean-exit marker used by the watchdog. |
| `%APPDATA%\caelestia4win\recovery.log` | Crash recovery entries from the watchdog. |
| `%APPDATA%\caelestia4win\notifications.json` | Mirrored notification history. |
| `%APPDATA%\caelestia4win\clipboard.json` | Clipboard history. |
| `%APPDATA%\caelestia4win\plugins\` | Declarative plugin manifests. |

## Demo flow

This flow was run on the test machine with the release build.

1. Start `caelestia4win.exe`. The Windows taskbar hides, the bundled wallpaper, Note/Clock/System widgets, bar and dock appear, weather loads and 128 apps are indexed.
2. Press `Ctrl+Alt+Space`. The launcher opens and takes keyboard focus. Type `=12*7` to see `84` and the hint "Enter copies the result". Clear the search to browse apps and categories.
3. Press `Ctrl+Alt+D`. The dashboard opens with live weather, clock, profile, rings, notifications and now playing. Click **Performance** to see real CPU, memory, storage, network and power data.
4. Press `Ctrl+Alt+D` again, then `Ctrl+Alt+N`. The sidebar shows mirrored Windows notifications. Click **Controls** for radios, volume, brightness and power.
5. Press `Ctrl+Alt+O`. The overview shows real DWM thumbnails: File Explorer, Brave and other open windows, including minimized windows.
6. Press `Ctrl+Alt+S`. Nexus opens with 22 pages. Click **System integrations** to see weather and clipboard settings.
7. Try `Ctrl+Alt+E` (emoji picker), `Ctrl+Alt+Q` (session menu) and `Ctrl+Alt+L` (lock overlay). Do not press destructive session buttons or **Lock Windows** unless you want Windows to actually lock or sign out.
8. Press `Ctrl+Alt+Shift+R` to restore the Windows taskbar and exit. Watchdog test: start the shell again, kill only `caelestia4win.exe` in Task Manager, and watch the taskbar return. The watchdog restarts the shell and logs the recovery in `recovery.log`.

## Measured performance

Measured on the release build on the test machine:

- Windows 11 Home 10.0.26300, single display 2560×1440 at 100% scaling.
- AMD Ryzen 5 7530U (6 cores, 12 logical processors), 15.2 GB RAM.

| Metric | Value | How it was measured |
|---|---|---|
| Idle CPU, 10 s sample | 250 ms CPU time = **2.5% of one logical core** (about 0.2% of the whole 12-thread CPU) | `Get-Process` `TotalProcessorTime` before and after 10 s idle |
| Working set | **111.5 MB** | `WorkingSet64` |
| Private memory | **87.5 MB** | `PrivateMemorySize64` |
| Threads / handles | 46 / 2108 | `Get-Process` |
| Frame draw time, idle session | **5.41 ms** average over 359 frames | Average of the shell's own `BeginDraw`/`EndDraw` timing, printed on clean exit |
| Frame draw time, session with panels and overview thumbnails | **10.75 ms** average over 2771 frames | Same counter on clean exit |
| Release binaries | `caelestia4win.exe` 3,257,344 bytes; `caelestia4win-watchdog.exe` 406,528 bytes | `ls -l` |

The frame timing is CPU-side draw submission time for the single-threaded immediate-mode UI. It is not GPU frame time, and it is not a display frame rate: the shell redraws on input, timers and animation frames, not continuously. The working set was measured before the compiler-warning cleanup, which does not change runtime behaviour.

## Verified in the running app

These items were observed directly in the release build during the final pass:

- Startup with 12 hotkeys registered, 1 monitor, 128 indexed applications, both fonts loaded.
- Desktop wallpaper, Note/Clock/System widgets, bar and dock with real app icons.
- Launcher opens with the hotkey, takes focus and lists installed apps with categories.
- Dashboard opens and renders real weather ("Broken Arrow, -1 °C, Clear"), date, notifications, now playing, rings; the Performance tab shows real CPU, memory, storage, network, power plan and the honest "n/a" explanation for GPU and temperature.
- Sidebar: Notifications tab shows real mirrored Windows notifications with full two-to-three-line bodies and the status line "Mirroring Windows notifications into the sidebar."; Controls tab shows Wi-Fi, Bluetooth, DND, keep awake, game mode, power plan, volume, brightness and system status. Clicking the Controls tab switches the page.
- Overview shows real live DWM thumbnails and the header "128 apps indexed · 1 workspace".
- Nexus opens, all 22 pages fit in the sidebar without clipping, and clicking "System integrations" opens that page with live weather status.
- Session menu and emoji picker render correctly.
- Lock overlay renders clock, weather, user, system info, rings, now playing, notifications and the native-lock explanation.
- `Ctrl+Alt+Shift+R` restores the Windows taskbar, writes `"clean_exit":true` and exits with code 0 and the frame statistics.
- Watchdog: killing `caelestia4win.exe` with `Stop-Process -Force` made the watchdog restore the taskbar, append "Shell process 13568 exited unexpectedly. Restored 1 taskbar window(s)." to `recovery.log`, start a new shell process with `--after-recovery` and start a new watchdog. The restarted shell showed the desktop again and the sidebar listed the "Shell recovered" notification.
- `--install` copied both executables and assets, created the Start menu shortcut and enabled autostart; `--uninstall` removed all of it; `--status` matched each state.
- `cargo test --workspace`: 25 tests pass. `cargo check --workspace --all-targets`: no warnings.
- After the final audit fixes: both release executables are PE32+ GUI-subsystem binaries; `--version`, `--status`, `--help`, `--install` and `--uninstall` print correctly when captured from a terminal; and the shell starts, registers its windows (`Caelestia Desktop(0)`, `Caelestia Bar(0)`, `Caelestia Dock(0)`) and spawns the watchdog. The test workstation locked before the launcher toggle and session-confirm interactions could be rechecked by hand.

## Not verified in the final pass

- Starting the installed copy from the Start menu (install and uninstall themselves were verified).
- A wallpaper folder other than the bundled wallpaper, slideshow playback and dynamic colour extraction from a custom image.
- Dragging or resizing widgets in edit mode.
- Toggling Wi-Fi or Bluetooth radios (the test machine uses Ethernet; the Wi-Fi tile shows "Not connected").
- Actual sign-in launch through autostart.
- Media play/pause/next buttons, and the Media, Calendar and Notes tabs beyond what the dashboard Overview shows.
- Clicking an emoji to copy it, opening the clipboard tab with saved content, and volume/brightness OSD interaction in the final pass (the notification toast and sidebar controls were seen).
- The launcher "Toggle keep awake", "Toggle game mode" and "Toggle Wi-Fi" actions now resolve against the current state, and destructive launcher actions open the session menu with that action in its confirm state. These three paths were compiled and reviewed but not re-run interactively, because the workstation was locked during the last live check.
- Pressing **Lock Windows** or the sign-out, sleep, restart and shut-down buttons (they call the native Windows APIs but were not triggered on purpose).
- Switching between Windows Virtual Desktops (the test machine had only one desktop).
- Deleting, editing or reordering notes; importing a plugin file.
- The multi-monitor layout and DPI scaling other than 100% (one 2560×1440 display at 100% was used).

## Known limits and honest notes

- **Windows only.** Linux components used by the original Caelestia Shell (Hyprland, Quickshell, systemd, KDE, Wayland) do not exist on Windows. Each is replaced with the closest Windows API or left out; nothing is imitated.
- **Lock overlay is not the Windows sign-in screen.** Windows keeps its secure sign-in. The overlay is a staged screen with a button that calls `LockWorkStation()`; it does not block input and does not accept or check passwords.
- **GPU utilisation and temperature** are shown as `n/a` and "—" on the test machine because Windows exposes no usable GPU Engine counter or temperature sensor there. The UI says so and shows no estimated numbers.
- **Wi-Fi** showed "Not connected" because the test machine was on Ethernet. Bluetooth and Wi-Fi radio switches use the Windows radios API.
- **Brightness** uses a software gamma ramp when the display exposes no hardware brightness control; the screenshot shows the "Software gamma ramp" note.
- **Notifications** need Windows notification access, which the user grants once. The sidebar status line reports the listener state.
- **Emoji** render as monochrome glyphs on this machine, not colour emoji.
- **No automatic self-update.** The Updates page shows version and bundled assets; updating means building or copying a newer build and running `--install` again.
- **Taskbar replacement** is applied when the shell starts and when the **Replace Windows taskbar** toggle changes. If another process shows the Windows taskbar while the shell runs, the shell leaves it alone; toggle the setting off and on again to hide it, and `--restore` always brings the Windows taskbar back.
- **One instance per session.** A second start prints "Caelestia for Windows is already running." and exits.
- **The desktop layer is hidden when taskbar replacement is off or game mode is on.** The bar, dock and panels still work. Desktop icons stay available in that mode.
- **Weather** needs internet access (Open-Meteo). Without it the last error is shown in Nexus → System integrations.

## Repository layout

| Crate | Lines (Rust) | Role |
|---|---|---|
| `crates/shell-core` | ~3,440 | Models, config schema and persistence, paths, fuzzy match, Material palette generation, plugin manifest schema, formatting, calendar and search helpers. |
| `crates/shell-renderer` | ~1,130 | D3D11 → DXGI composition swap chain → Direct2D device context → DirectComposition visual, HWND render target fallback, DirectWrite text, glyph/icon rendering, image cache, rounded shapes and gradients. |
| `crates/shell-windows` | ~2,160 | Window creation and activation, popup options, taskbar show/hide, desktop icon host handling, DWM thumbnails, virtual desktops, global hotkeys, tray icon, display enumeration, audio, power and system APIs. |
| `crates/shell-services` | ~1,535 | Background workers: app indexing, metrics, weather, media (SMTC), notifications (WinRT), clipboard, network, power plans, brightness. |
| `crates/shell-panels` | ~4,660 | Immediate-mode UI for desktop, bar, dock, launcher, dashboard, sidebar, overview, Nexus, OSD, session, emoji and lock overlay, plus the shared canvas, hit regions and skin. |
| `crates/shell-settings` | ~100 | Nexus page catalog, groups, fuzzy search and tests. |
| `crates/shell-plugins` | ~160 | Declarative plugin host: seeding, validation, loading, import and removal. |
| `crates/shell-installer` | ~400 | Per-user install/uninstall, Start menu shortcut, autostart, Explorer restore, clean-exit state and watchdog logic. |
| `crates/caelestia4win` | ~4,300 | Root binary: CLI, shell state, message loop, event handling, action dispatch, worker polling, drawing orchestration, plus the watchdog binary. |

Other paths:

- `assets/` — bundled wallpaper (`wallpaper.webp`), `caelestia-logo.svg`, `dino.png`, and the fonts `GoogleSansFlex.ttf` and `MaterialSymbolsRounded.ttf` with their license files.
- `docs/screenshots/` — the real screenshots used in this README.
- `docs/architecture.md` — how the pieces fit together.
- `site/` — the static project website (see below).

Total: about 17,900 lines of Rust in 9 crates. Dependencies: `windows` 0.52, `serde`, `serde_json`, `image`, `winreg`. No webview, browser engine, scripting runtime or Python.

## Website

A static landing page for the project lives in [`site/`](site/). It has no framework and no build step: it is `index.html`, `styles.css`, `app.js` and a small `assets/` folder. The page uses the same palette as the shell (Caelestia default dark scheme), the bundled wallpaper, the logo mark and a subset of Google Sans Flex, with real screenshots from `docs/screenshots/`.

To host it on Cloudflare Pages, connect this repository with the framework preset `None`, an empty build command and build output directory `site`; or upload the `site` folder directly (`npx wrangler pages deploy site --project-name caelestia4win`). Editing notes, asset rebuild commands and the full deployment steps are in [`site/README.md`](site/README.md).

## License

GPL-3.0-or-later. See [LICENSE](LICENSE). Fonts keep their own licenses in `assets/fonts/`. Caelestia for Windows is an independent reimplementation inspired by Caelestia Shell; it is not the original project.
