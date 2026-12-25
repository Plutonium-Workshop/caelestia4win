# Release 2 research: Hyprland-style window management

Goal for the second release: apps must respect the shell. When the sidebar (or the
bar, dock and other panels) is on screen, apps should not sit under it. New apps
should open in the free space, like they do on Hyprland.

This note records how Hyprland does this and how the same behaviour can be built
on Windows. It does not describe code that exists today.

## 1. How Hyprland works

Hyprland is a Wayland compositor and a dynamic tiling window manager. It owns
window placement, so a client cannot choose to overlap another client.

- **Tiling is the default.** A new window is put into the layout of the active
  workspace. It does not land at an arbitrary spot. Floating is an exception
  that the user or a window rule asks for.
  ([tiled.sh overview](https://tiled.sh/learn/hyprland-tiling))
- **Layouts.** `general:layout` selects `dwindle` (default), `master`,
  `scrolling` or `monocle`. Dwindle is a binary tree: each new window splits the
  focused window's space. The split side follows the parent's width/height ratio
  unless `preserve_split` is set. Master keeps one (or more) master windows and
  stacks the others in a side column (`mfact` default 0.55). Monocle shows one
  window at a time. Scrolling lays columns out on a tape.
  ([config options](https://wiki.hypr.land/configuring/core/config-options),
  [dwindle](https://wiki.hypr.land/configuring/layouts/dwindle-layout),
  [master](https://wiki.hypr.land/configuring/layouts/master-layout),
  [scrolling](https://wiki.hypr.land/configuring/layouts/scrolling-layout))
- **Gaps.** `gaps_in` (default 5) is the gap between windows. `gaps_out` (default
  20) is the gap between tiled windows and the monitor edge. Workspace rules can
  override both per workspace.
- **Work area and reserved areas.** Each workspace has a `CSpace`.
  `recheckWorkArea()` takes the monitor's logical box, subtracts the monitor's
  reserved area (`logicalBoxMinusReserved()`), then subtracts `gaps_out`. The
  result is the area that tiled windows share. Fullscreen windows ignore the
  reserved area and cover the whole monitor.
  ([Space.cpp](https://github.com/hyprwm/Hyprland/blob/main/src/layout/space/Space.cpp),
  [WindowTarget.cpp](https://github.com/hyprwm/Hyprland/blob/main/src/layout/target/WindowTarget.cpp),
  [DeepWiki: layout system](https://deepwiki.com/hyprwm/Hyprland/5.3-layout-system-and-targets))
- **Where the reserved area comes from.** Layer-shell surfaces (bars, panels)
  can set an `exclusiveZone`. Hyprland arranges those surfaces first and shrinks
  the usable area for the others. A monitor can also declare a custom
  `reserved_area`.
  ([LayerArrangement.cpp](https://github.com/hyprwm/Hyprland/blob/main/src/desktop/view/LayerArrangement.cpp),
  [monitors](https://wiki.hypr.land/configuring/core/monitors))
- **Window rules.** Rules match on properties such as `class`, `initial_class`,
  `title`, `modal`, `float`, `workspace` or `xwayland`, and apply effects such
  as `float`, `tile`, `size`, `move`, `center`, `workspace`, `pin`,
  `fullscreen`. `tile` and `float` decide whether a window joins the layout.
  Most effects are evaluated once, when the window opens.
  ([window rules](https://wiki.hypr.land/configuring/core/rules/window-rules),
  [rules overview](https://wiki.hypr.land/configuring/core/rules))
- **Dispatchers.** `float`, `fullscreen`, `center`, `move`, `resize`, `swap`,
  `pseudo`, `group` and workspace dispatchers let the user change placement from
  key binds. A **special workspace** is a scratchpad that toggles over the active
  workspace.
  ([dispatchers](https://wiki.hypr.land/configuring/core/dispatchers))
- **Groups.** Several windows can share one tile as tabs.

### How Caelestia uses this

Caelestia Shell is a Quickshell client, so its panels are layer-shell surfaces.

- The bar reserves its width with `exclusiveZone` (`BarWrapper.qml`,
  `exclusiveZone: contentWidth`). That is why Hyprland tiles apps beside the bar
  and not under it.
- The drawer window (`drawers/ContentWindow.qml`) uses
  `ExclusionMode.Ignore` and sits in the `Top` layer. The sidebar is a drawer
  inside that window. In the Hyprland edition the sidebar **overlays** apps; it
  does not reserve space. Only the bar and a thin border exclusion do.
  (`modules/drawers/Exclusions.qml`, `modules/sidebar/Wrapper.qml` in the
  Caelestia reference source.)
- The KDE port of Caelestia has a `reserveSidebar` setting that adds the sidebar
  width to the exclusion zone when the sidebar opens.
  ([caelestia-kde Exclusions.qml](https://github.com/caelestia-kde/caelestia/blob/main/shell/modules/drawers/Exclusions.qml),
  [Quickshell PanelWindow](https://quickshell.org/docs/types/Quickshell/PanelWindow))

**Consequence for release 2:** "copy Hyprland" means two things together:

1. Give the shell a real work area: monitor size minus reserved strips (bar,
   dock, and the sidebar while it is open) minus gaps.
2. Make the shell place app windows in that work area, because Windows apps
   place themselves.

Hyprland's own sidebar does not do (1). Our sidebar must reserve its width
while open if it should stop covering apps.

## 2. What Windows gives us

Windows is a stacking compositor. Apps choose their own size and position.
Maximized windows fill the monitor work area (`GetMonitorInfoW().rcWork`,
`SPI_GETWORKAREA`). Three APIs matter:

### 2.1 Reserving a strip: AppBar

`SHAppBarMessage` with `ABM_NEW`, `ABM_QUERYPOS`, `ABM_SETPOS` and `ABM_REMOVE`
registers a window as an application desktop toolbar. The system subtracts the
committed rectangle from the desktop work area, so maximized windows no longer
cover it. The bar should answer `ABN_POSCHANGED` and re-negotiate.
([Application Desktop Toolbars](https://learn.microsoft.com/en-us/windows/win32/shell/application-desktop-toolbars),
[SHAppBarMessage](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shappbarmessage),
[ABM_SETPOS](https://learn.microsoft.com/en-us/windows/win32/shell/abm-setpos))

Limits:

- Only maximized windows move or resize by themselves. Normal windows keep
  their old rectangle. So AppBar alone cannot make "apps open a different way".
- `ABM_REMOVE` must run on exit, panic and watchdog recovery. A missing remove
  leaves a permanent reservation.
- It is global per desktop and the shell would need to re-apply it on display
  changes, DPI changes and taskbar setting changes.

Use it for the bar, the dock and the open sidebar. Use the tiler below for
normal windows.

### 2.2 Watching and moving app windows

Every Windows tiling manager (GlazeWM, komorebi, FancyWM) uses the same basic
machinery:

- `SetWinEventHook` with `WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS` and a
  message pump on its own thread. Events: show/hide/destroy, cloak/uncloak,
  foreground, minimize start/end, move/size end, location change.
  ([SetWinEventHook](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwineventhook),
  [GlazeWM window listener](https://github.com/glzr-io/glazewm/blob/main/packages/wm-platform/src/platform_impl/windows/window_listener.rs),
  [FancyZones deep dive](https://github.com/microsoft/PowerToys/wiki/Fancy-Zones-deep-dive))
- An initial `EnumWindows` scan, then a filter: visible, titled, not cloaked
  (`DWMWA_CLOAKED`), not a tool window, not minimized, not on another virtual
  desktop (`IVirtualDesktopManager`), not a fullscreen game, and not one of the
  shell's own windows.
- `SetWindowPos` with `SWP_NOACTIVATE | SWP_NOZORDER` to apply the layout.
  `GetWindowRect` includes invisible resize borders, so use
  `DWMWA_EXTENDED_FRAME_BOUNDS` to convert a wanted visual rectangle into the
  outer rectangle.
  ([komorebi architecture notes](https://github.com/NineFiveB/YTile/blob/main/docs/komorebi-architecture-digest.md),
  [komorebi overview](https://komorebi.lgug2z.com/about/overview))
- Window rules for float/ignore/tile exceptions. FancyWM, for example, skips
  minimized, fullscreen, topmost, child/popup, pinned and higher-privilege
  windows by default.
  ([FancyWM wiki](https://github.com/FancyWM/fancywm/wiki))

### 2.3 Limits we must design around

- **Elevated windows cannot be moved by a normal process.** UIPI makes
  `SetWindowPos` fail with `ERROR_ACCESS_DENIED` when the target runs at a
  higher integrity level (for example "Run as administrator"). GlazeWM and
  komorebi both skip such windows. GlazeWM needs a signed `uiAccess` binary
  installed in Program Files to manage them. We should detect elevation, never
  put such a window in a tile, and optionally tile around its rectangle.
  ([GlazeWM #867](https://github.com/glzr-io/glazewm/issues/867),
  [GlazeWM PR #12](https://github.com/MichaelT025/glazewm/pull/12),
  [komorebi #1237](https://github.com/LGUG2Z/komorebi/issues/1237))
- **UWP and WinUI apps** live inside host windows and may be cloaked while they
  start. Apply the layout only after the window settles; retry once.
- **Aero Snap and the maximize button** change geometry behind our back.
  Listen for the change, and either re-tile or mark that window as floating.
- **Users drag windows.** Stop managing a window during a drag and re-tile it
  at `EVENT_SYSTEM_MOVESIZEEND`, unless it was moved to another monitor.
- **Virtual desktops** are not a public API. The shell already maps windows to
  desktops and switches with `Win+Ctrl+Arrow`. Tiling state should be kept per
  Windows desktop, and only windows on the current desktop should be laid out.
- **No window animation API.** DWM does not expose per-window geometry
  animation. Geometry changes will be instant, as in other Windows tilers.
- **Min size and aspect hints.** Some apps refuse to shrink below a minimum
  size. The layout must accept the resulting gap.
- **Fullscreen apps and games** must bypass both tiling and AppBar reservation.
  Game mode should turn the whole feature off.

## 3. Proposed design for release 2

### 3.1 Work area

```
work area = monitor rect
          - shell reserved strips (bar, dock, sidebar while open)
          - gaps_out
```

This mirrors `CSpace::recheckWorkArea`: logical monitor box minus reserved area,
then minus gaps. `gaps_in` separates tiles. Fullscreen windows ignore both.

The sidebar is reserved only while it is visible. The bar is reserved while the
bar is enabled. The reservation is applied with AppBar when a strip is on
screen, so maximized apps react without the tiler. The tiler applies the same
work area to normal windows.

### 3.2 Layout engine

Start with **dwindle** (binary tree, dynamic split direction, `force_split`,
`preserve_split`, default split ratio 1.0). Add **master** (`mfact`, `new_status`)
and **monocle** later. Each Windows virtual desktop gets its own tree. State: an
ordered tree of window handles plus a floating set.

Commands to expose: focus left/right/up/down, swap/move window, resize tree
ratio (keyboard or mouse on border), toggle float, toggle fullscreen, toggle
pseudo, cycle layout, focus next/previous, close. Keybinds need a modifier that
does not clash with Windows; account for the shell's existing `Ctrl+Alt+...`
hotkeys.

### 3.3 New module and integration

- New `crates/shell-windows/src/tiling.rs` (or a separate `shell-tiling` crate if
  it grows): WinEvent hook thread, eligibility filter, per-monitor work area,
  layout tree, `SetWindowPos` applier, window rules.
- `shell-windows::display` already gives monitor rects and `rcWork`; extend it
  with AppBar register/update/remove helpers that take an edge and a rectangle.
- `caelestia4win::Shell` owns the manager. It feeds `panel_open(Panel::Sidebar)`
  and layout changes (`sync_layout`) into the work-area calculation, and
  disables the manager in game mode.
- `Config` gains a `tiling` section: `enabled` (default off in release 2 until
  tested), `layout`, `gaps_in`, `gaps_out`, `reserve_sidebar`, `rules`.
- Nexus gets a Window manager page: switch, layout, gaps, rule list, a
  "skip elevated windows" note, and the keybind list.
- Cleanup: remove AppBar registration on exit, panic and watchdog recovery, and
  write an unmanaged/clean state like `state.json`.

### 3.4 Window rules (first version)

Match by executable name, window class and title. Actions: `tile`, `float`,
`ignore`, `workspace`, `monitor`. Seed rules for known exceptions: shell
windows (always ignored), task manager, settings dialogs, game launchers, UWP
hosts, and windows whose process is elevated (auto-detected). Keep the same
once-at-open semantics as Hyprland.

### 3.5 Phases

1. **Work area only.** AppBar helpers. Reserve bar and dock; reserve the
   sidebar while it is open. Maximized apps shrink when the sidebar opens.
   No window hook yet. This alone fixes "sidebar clips into apps" for maximized
   windows and can be tested on its own.
2. **Read-only tiler.** Enumeration, filter, work-area maths, dry-run log of
   the rectangles it would set. No `SetWindowPos`.
3. **Dwindle core.** Place newly opened windows and re-tile on open/close. Add
   hotkeys and a manual kill switch.
4. **Floating, fullscreen, rules, workspace/desktop switching, drag handling.**
5. **Master/monocle, groups, resize, Nexus page, polish.**

Steps 1 and 3–4 are independently useful. Step 2 lowers the risk of moving
windows before the rules are right.

## 4. Open questions

- Should the sidebar reserve space always while open, or only when it would
  cover a tiled window? Caelestia KDE makes it a setting (`reserveSidebar`).
- Should the bar and dock reserve space only when the taskbar is replaced?
  When the Windows taskbar is visible it already reserves its edge.
- What happens to a dragged window: float it, or snap it back to its tile?
  Hyprland monitors follow a `move` dispatcher; on Windows the drag is native.
- Should tiling be on by default at release, or opt-in through Nexus?
- Elevation: keep the tiler normal-privilege (skip elevated windows) or offer
  an optional elevated install path? Normal privilege fits the project's
  per-user rule.

## 5. Implementation status (first cut)

Phases 1–4 are in place:

- `shell-windows::tiling::Reservations` registers the bar, the dock and the open
  sidebar as AppBars. `Shell::reservation_wants` builds the strips and
  `Shell::tiling_areas` turns the live work area into the tiler's rectangles
  (monitor work area, minus strips the system has not cut, minus `gaps_out`).
- `shell-windows::tiling::Tiler` tiles normal windows in `dwindle`, `master` and
  `monocle` layouts with `gaps_in`, `mfact`, float/ignore rules and
  drag-to-float. It runs from the UI loop every ~90 ms (`Shell::tiling_step`), so
  it needs no WinEvent hook thread. The cost is up to ~90 ms of latency before a
  new window snaps into its tile.
- Hotkeys (Ctrl+Alt+Shift + arrows, H/J/K/L, V, F, Q, C) are registered when
  shortcuts, tiling and `tiling.hotkeys` are on. A disabled tiling switch or game
  mode releases the reservations and stops the tiler.
- Nexus has a "Window manager" page (switch, layout, gaps, master size, reserve
  toggles, hotkey list, live counts). Settings live in the `tiling` section of
  `config.json`.

Live checks on the test PC (Windows 11, 2560x1440, desktop locked during the
check): with the sidebar open the system work area shrank from 2560 to 2110 px
on the right; two tiled windows and later a UWP app opened while the sidebar was
open were tiled in the reduced area; a maximized window shrank when the sidebar
opened and grew back when it closed; dwindle -> master -> monocle -> dwindle via
the layout hotkey produced the expected rectangles; closing a tile made the
other tiles expand; killing the shell process released every AppBar reservation.
The Nexus page rendered correctly.

Not covered yet: live checks of the hotkeys that need a foreground window
(focus, swap, float, maximize, close) and of mouse-drag-to-float were not
possible while the desktop was locked; those paths are covered by unit tests and
code review only. Mouse resizing of split ratios, groups, pseudotiling, per
virtual-desktop layout memory, tiling around elevated windows (they are skipped)
and a rule editor in Nexus are not implemented.

## Sources

- Hyprland wiki: [config options](https://wiki.hypr.land/configuring/core/config-options),
  [dwindle](https://wiki.hypr.land/configuring/layouts/dwindle-layout),
  [master](https://wiki.hypr.land/configuring/layouts/master-layout),
  [scrolling](https://wiki.hypr.land/configuring/layouts/scrolling-layout),
  [window rules](https://wiki.hypr.land/configuring/core/rules/window-rules),
  [dispatchers](https://wiki.hypr.land/configuring/core/dispatchers),
  [monitors](https://wiki.hypr.land/configuring/core/monitors)
- Hyprland source: [Space.cpp](https://github.com/hyprwm/Hyprland/blob/main/src/layout/space/Space.cpp),
  [LayerArrangement.cpp](https://github.com/hyprwm/Hyprland/blob/main/src/desktop/view/LayerArrangement.cpp),
  [WindowTarget.cpp](https://github.com/hyprwm/Hyprland/blob/main/src/layout/target/WindowTarget.cpp),
  [DeepWiki: layout system](https://deepwiki.com/hyprwm/Hyprland/5.3-layout-system-and-targets)
- Caelestia: [caelestia-dots/shell](https://github.com/caelestia-dots/shell),
  [caelestia-kde Exclusions.qml](https://github.com/caelestia-kde/caelestia/blob/main/shell/modules/drawers/Exclusions.qml),
  [Quickshell PanelWindow](https://quickshell.org/docs/types/Quickshell/PanelWindow),
  [Hyprland and Quickshell](https://tiled.sh/learn/how-hyprland-and-quickshell-interact)
- Windows: [Application Desktop Toolbars](https://learn.microsoft.com/en-us/windows/win32/shell/application-desktop-toolbars),
  [SHAppBarMessage](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shappbarmessage),
  [SetWinEventHook](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwineventhook),
  [FancyZones deep dive](https://github.com/microsoft/PowerToys/wiki/Fancy-Zones-deep-dive)
- Windows tilers: [GlazeWM window listener](https://github.com/glzr-io/glazewm/blob/main/packages/wm-platform/src/platform_impl/windows/window_listener.rs),
  [GlazeWM #867](https://github.com/glzr-io/glazewm/issues/867),
  [GlazeWM PR #12](https://github.com/MichaelT025/glazewm/pull/12),
  [komorebi overview](https://komorebi.lgug2z.com/about/overview),
  [komorebi #1237](https://github.com/LGUG2Z/komorebi/issues/1237),
  [komorebi architecture notes](https://github.com/NineFiveB/YTile/blob/main/docs/komorebi-architecture-digest.md),
  [FancyWM wiki](https://github.com/FancyWM/fancywm/wiki)
