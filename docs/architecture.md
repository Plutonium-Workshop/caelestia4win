# Architecture

Caelestia for Windows is a single native process (`caelestia4win.exe`) plus a small watchdog process (`caelestia4win-watchdog.exe`). The shell owns no services, drivers or system files. Everything is per-user and reads or controls Windows through public Win32, WinRT, DXGI, DWM, Direct2D, DirectWrite and DirectComposition APIs.

## Crate map

```
caelestia4win (binary: CLI, Shell, UI loop, workers glue, watchdog bin)
 ├─ shell-panels      immediate-mode drawing + hit regions for every surface
 │   ├─ shell-renderer   D3D11 / D2D / DirectWrite / DirectComposition
 │   ├─ shell-core       models, config, palette, fuzzy, plugins schema, format
 │   └─ shell-settings   Nexus page catalog and search
 ├─ shell-services    background workers (apps, metrics, weather, media, notifications, clipboard, network, power, brightness)
 ├─ shell-windows     Win32 windowing, shell integration, hotkeys, tray, DWM thumbnails, audio, displays, tiling window manager
 ├─ shell-installer   install/uninstall, shortcut, autostart, Explorer restore, watchdog
 ├─ shell-plugins     declarative plugin host
 ├─ shell-core
 └─ shell-settings
```

`shell-panels` does not own any window. It draws into a generic surface and records hit regions. The binary decides which surface is visible and dispatches input.

## Rendering

- `shell-renderer::Graphics::new()` creates a D3D11 device (`D3D11CreateDevice` with BGRA support), a Direct2D 1.1 device context, and a DirectWrite factory.
- `create_surface` builds a DXGI composition swap chain (`CreateSwapChainForComposition`, premultiplied alpha, flip sequential) and a DirectComposition visual tree. Every panel window is a `WS_EX_NOREDIRECTIONBITMAP` popup with transparent background; DirectComposition composites the panel with per-pixel alpha.
- `create_hwnd_surface` is the fallback and is used for the opaque Overview window, because DWM thumbnail registration needs a normal redirection-surface HWND.
- Each `RenderSurface` owns a `geo_factory` taken from its render target (`rt.GetFactory()`); geometry and brushes must come from the same Direct2D factory as the target, otherwise `D2DERR_WRONG_STATE`/factory-mismatch errors occur.
- `RenderSurface::begin()` starts D2D drawing, applies the logical-size transform, clears to transparent and draws the frame; `end()` calls `EndDraw` and presents.
- The renderer exposes a flat drawing API used by panels: rounded rects, circles, gradients, lines, images (cached decoded textures), text with DirectWrite (family, weight, wrapping, alignment, clipping) and Material Symbol glyphs (loaded as a private font collection, drawn as text with `FontFace::Icon`).
- The surface and window bitmaps are dropped before `ResizeBuffers` so display changes do not fail with a held back-buffer reference.

## Windows and surfaces

Both binaries use the Windows GUI subsystem, so normal launches never show a console window. For CLI flags, `main` attaches to the parent console (or uses the inherited pipe) before printing.

The `Surf` enum has 12 variants: `Desktop(monitor)`, `Bar(monitor)`, `Dock(monitor)`, `Launcher`, `Dashboard`, `Sidebar`, `Overview`, `Session`, `Nexus`, `Emoji`, `Osd` and `Lock`. Desktop, bar and dock exist per monitor; panels are created on demand. The OSD is a separate topmost window driven by `show_osd_slider` / `show_osd_notification`; it is not a `Panel` variant. Geometry is computed per monitor in `Shell::panel_geometry` and `chrome_geometry`.

- **Desktop** window is a bottom-most popup placed above Windows' desktop icon host (`place_desktop_above_host`), below normal windows. It exists only when `integrations.replace_taskbar` is true and game mode is off. It draws the wallpaper, widgets, and edit-mode handles.
- **Panels** (launcher, dashboard, sidebar, Nexus, session, emoji, overview, lock) are created on demand, positioned per monitor and shown with `show_active`, which attaches to the foreground thread, brings the window to top, activates it and sets focus. This is what makes a hotkey-opened launcher receive typing.
- **Bar and dock** are non-activating topmost popups.
- **OSD** is a separate topmost window driven directly by `show_osd_slider` / `show_osd_notification`; it is not a `Panel` variant.

### Message pump

`Shell::run` drives a raw `PeekMessageW(PM_REMOVE)` loop without `DispatchMessage`, then sleeps 4 ms while a frame or animation is pending and 12 ms when idle. Messages are interpreted directly:

- `WM_PAINT` is passed to `DefWindowProcW` immediately. Skipping this causes an endless repaint loop because the window stays marked dirty.
- `WM_ERASEBKGND` is skipped to avoid flicker.
- `TranslateMessage` is called for key-down messages so `WM_CHAR` arrives for text fields.
- Mouse, wheel, key, focus, activation, hotkey, tray, display-change and session-end messages become `Ev` values. `WM_ACTIVATE` with `inactive = true` closes non-modal panels.
- Global hotkeys are registered on the UI thread (`RegisterHotKey` with `MOD_NOREPEAT`) so they arrive in the same queue.

## Immediate-mode UI and hit testing

Panels draw and register hits in the same pass. `Canvas` wraps the renderer and collects:

- `Hit { rect, hover, kind }` with `HitKind::Click(Action)`, `Slider { id, min, max, value }`, `Text(TextField)`, `WidgetMove` and `WidgetResize`;
- thumbnail slots (`ThumbSlot`) for the Overview, filled by DWM after drawing;
- scroll content and view heights for the sidebar, Nexus pages and dashboard.

Input sets UI state (hover, focus, drag, scroll) and redraws. Click handling walks the hit list in reverse order (topmost first). Sliders capture the mouse and update on drag via `SliderId`. `Action` is a single enum covering every command: open/close panels, switch tabs, toggle flags, change choices, slider values, launch apps, media control, session actions, notifications, plugin actions, settings changes.

## State, data flow and persistence

`Shell` owns `AppData` (models for clock, weather, metrics, media, notifications, clipboard, audio, network, power, apps, windows, workspaces, calendar events, palettes, install status, plugin view) and `UiState` (open panel, animations, focus, scroll offsets, Nexus page/search, text fields, popup menus, drag state). `dirty` requests a redraw; animation in progress requests the next frame; otherwise the loop wakes every 12 ms to poll timers (clock second, slideshow, worker channels) and stays idle without drawing.

Background workers in `workers.rs` communicate with the UI thread through `std::sync::mpsc` channels:

| Worker | Source of truth |
|---|---|
| Apps | Start Menu shortcuts (`.lnk`), UWP/AppX packages, resolved icons; indexed into about 128 entries on the test PC |
| Metrics | `GetSystemTimes`/`GetProcessTimes`, `GlobalMemoryStatusEx`, `GetDiskFreeSpaceEx`, IP Helper (`GetIfTable2`), GPU Engine PDH counter (optional), power/battery APIs, `CallNtPowerInformation` |
| Weather | Open-Meteo geocoding and forecast HTTP APIs through WinHTTP |
| Media | WinRT `GlobalSystemMediaTransportControlsSessionManager` with thumbnail art |
| Notifications | WinRT `UserNotificationListener` (after user permission) mirroring system toasts, plus the shell's own events |
| Clipboard | `AddClipboardFormatListener` window messages reading `CF_UNICODETEXT` and `CF_DIB`/bitmaps |
| Network | WinRT radios (`Radio`) for Wi-Fi/Bluetooth, IP Helper for adapters |
| Power | `PowerGetActiveScheme` / `PowerSetActiveScheme` and enumeration of plans |
| Brightness | `SetDeviceGammaRamp` software gamma ramp (the UI labels it as a software ramp) |
| Audio | Core Audio (`IMMDeviceEnumerator`, endpoint volume) |

Persistence:

- `config.json` — serialized `Config` (all Nexus settings, notes, favorites, widget layout, shortcuts, plugin toggles, hotkey recovery flag, `replace_taskbar`). Saved atomically via temp file + rename when dirty.
- `state.json` — `{clean_exit, pid, time_ms}` written on start and exit for the watchdog.
- `notifications.json`, `clipboard.json` — history capped by config.
- `plugins\*.json` — validated plugin manifests.
- `recovery.log` — watchdog append-only log.

## Material palette and dynamic colours

`shell-core::palette` builds tonal palettes from a seed colour and the chosen scheme variant (tonal spot, vibrant, expressive, fidelity, content, neutral, monochrome) and maps them to Material 3 roles (`primary`, `on_primary`, `secondary`, `tertiary`, `surface`, `surface_container_*`, `outline`, `error`, and so on). On wallpaper change the colour service extracts a seed colour from the image, rebuilds the palette and animates the shell palette from the old roles to the new ones (`pal_from`/`target` tween). Schemes can also be picked explicitly in Nexus → Colors or from the launcher `#` mode.

## Overview and thumbnails

`Overview` is drawn on an opaque HWND surface so DWM thumbnails can be registered on it. The panel records a `ThumbSlot { rect, hwnd }` for each open window from `WindowInfo` (enumerated with `EnumWindows`, filtered to visible, titled, non-cloaked, non-tool windows and mapped to Windows virtual desktops with `IVirtualDesktopManager`). The shell registers `DwmRegisterThumbnail` for each slot, updates destination rectangles every frame with `DwmUpdateThumbnailProperties`, and unregisters stale thumbnails with `DwmUnregisterThumbnail` when the overview closes. Normal shell windows ask DWM for rounded corners through `DwmSetWindowAttribute(DWMWA_WINDOW_CORNER_PREFERENCE)`. Windows in other virtual desktops are moved to with `Win+Ctrl+Left/Right` injected through `SendInput`; the active desktop is read from `HKCU\...\Explorer\VirtualDesktops` and `SessionInfo\<id>\VirtualDesktops`.

## Window manager (Hyprland-style)

`shell-windows::tiling` gives the shell a Hyprland-like work area and tiling model. It has two parts.

- **`Reservations`** registers the bar, the dock and the open sidebar as AppBars with `SHAppBarMessage` (`ABM_NEW`, `ABM_QUERYPOS`, `ABM_SETPOS`, `ABM_REMOVE`). The system then removes those strips from the monitor work area, so maximized windows shrink beside the sidebar while it is open and grow back when it closes. The strips come from `Shell::reservation_wants`; auto-hiding surfaces and game mode reserve nothing. Reservations are released on exit, in the panic hook (`tiling::emergency_release`) and by Windows when the process ends.
- **`Tiler`** keeps normal app windows tiled in the remaining work area. It runs inside the UI loop (`Shell::tiling_step`, about every 90 ms) instead of a WinEvent hook: it enumerates top-level windows, filters them (own process, cloaked/virtual desktop, tool windows, owned dialogs, topmost, elevated, minimized/maximized, borderless fullscreen, float/ignore rules) and applies the layout with `SetWindowPos`, converting visual rectangles to outer rectangles through `DWMWA_EXTENDED_FRAME_BOUNDS`. Layouts are `dwindle` (binary split tree; split direction follows the leaf's width/height ratio), `master` (first inserted window plus a stacked column, `mfact`) and `monocle`. Each monitor has its own tree. A window dragged with the mouse becomes floating.
- **Work area.** `Shell::tiling_areas` takes the monitor rectangle (with taskbar replacement) or the live system work area (without it), subtracts any wanted strips that the system has not already cut, and insets by `tiling.gaps_out`. `tiling.gaps_in` separates tiles. This mirrors Hyprland's `CSpace::recheckWorkArea`.
- **Hotkeys** (`Ctrl+Alt+Shift` + arrows, H/J/K/L, V, F, Q, C) are registered in `shell-windows::hotkeys::register_tiling` when `shortcuts.enabled`, `tiling.enabled` and `tiling.hotkeys` are on. Focus and swap act on the foreground tiled window; float, maximize and close act only on the foreground app window.
- **Limits.** A normal-privilege process cannot move elevated (Run as administrator) windows, so they stay floating. Geometry changes are instant (DWM has no per-window animation API). Tiling state is rebuilt for the current virtual desktop when the desktop changes. Rules live in `config.json` (`tiling.float_rules`, `tiling.ignore_rules`; substring match on exe file name, class or title). Nexus has a Window manager page for switches, layout, gaps, master size and status.

## Explorer, taskbar and desktop layer

- `set_taskbar_visible(false)` hides `Shell_TrayWnd` and `Shell_SecondaryTrayWnd` with `ShowWindow(SW_HIDE)`; `set_taskbar_visible(true)` shows them. `restore_explorer_ui()` also shows the desktop icon list under `Progman` and starts `explorer.exe` if the tray window is missing.
- When taskbar replacement is on, the desktop layer window is created above the icon host and the Windows desktop icons are hidden behind it. When the setting is off or game mode is on, the desktop layer is hidden and Explorer's desktop stays in use.
- The panic hook and the watchdog both call Explorer restoration. `--restore`, `--uninstall` and `Ctrl+Alt+Shift+R` do the same and mark a clean exit so the watchdog does not restart.

## Watchdog

`shell-installer::spawn_watchdog` launches `caelestia4win-watchdog.exe --pid <shell pid> [--restart]` detached. `run_watchdog` opens the process with `PROCESS_SYNCHRONIZE`, waits, sleeps 350 ms, and reads `state.json`. If `clean_exit` is true it exits. Otherwise it calls `restore_explorer_ui()`, appends to `recovery.log`, and, with `--restart`, starts the sibling `caelestia4win.exe --after-recovery` once. The restarted shell registers the watchdog without `--restart`, so a repeated crash only restores the taskbar and does not loop forever. The fixed bug here: when not installed, the restart target must be the sibling `caelestia4win.exe`, never the watchdog's own executable.

## Installer

- `install_dir()` = `%LOCALAPPDATA%\Caelestia4Win`.
- `install_from` copies the running exe, the sibling watchdog exe and `assets\`; creates the Start menu shortcut `Caelestia for Windows.lnk` through `IShellLinkW`/`IPersistFile` (COM must be initialized — the CLI does `CoInitializeEx` before parsing arguments); and writes the `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` value `Caelestia4Win` = `"<installed exe>" --autostart`.
- `uninstall` removes autostart, the shortcut, restores Explorer and removes the install directory. If the running exe lives inside that directory, a detached `cmd.exe` cleanup script removes it after exit.

## Plugins

Plugins are JSON manifests validated against `shell-core::plugins::PluginManifest`. Contributions are declarative: `launcher_command`, `quick_link`, and `note_widget`. Targets must pass `validate_target` (https/http/mailto/ms-settings only). No script, DLL or executable plugin loading exists. `PluginHost` seeds `caelestia.quicklinks.json`, loads enabled manifests, tracks disabled ids, and supports import and removal from Nexus.

## Testing

- `shell-core`: 20 tests for fuzzy scoring, palette roles and contrast, formatting, config round-trip, calendar and search helpers.
- `shell-settings`: 2 tests for fuzzy page search ranking and unique page ids.
- `shell-plugins`, `shell-installer`, `shell-services`: 1 test each for the plugin host, install paths and service helpers.

Live checks are manual because the shell depends on an interactive Windows session: hotkeys, focus, DWM thumbnails and DirectComposition cannot be exercised on a headless CI runner. See the README for what was verified and measured on the test machine.

## Trade-offs and limits

- DirectComposition + per-pixel alpha gives smooth rounded, translucent panels, but every panel is its own topmost popup window; focus handling needs explicit activation code.
- DWM thumbnails require an opaque redirection surface, so the Overview is its own window rather than a layer inside the desktop surface.
- The UI is redrawn immediately on input and timer ticks instead of compositing cached layers; idle CPU stays low because nothing requests frames while no animation or timer needs them.
- Windows does not expose a supported public API to switch virtual desktops directly, so the shell sends the system's own `Win+Ctrl+Arrow` shortcut.
- GPU utilisation (PDH GPU Engine) and temperature (WMI thermal zone) are absent on some machines; the UI reports `n/a` and explains why instead of inventing a value.
- The sign-in screen belongs to Windows; the shell only provides a lock overlay that hands off to `LockWorkStation()`.
