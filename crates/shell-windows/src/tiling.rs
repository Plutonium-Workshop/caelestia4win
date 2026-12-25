//! Hyprland-style work area reservation and tiling window management.
//!
//! Two parts live here:
//!
//! - `Reservations`: registers shell surfaces (bar, dock, sidebar) as AppBars
//!   with `SHAppBarMessage`, so Windows removes their strips from the monitor
//!   work area. This is the Windows version of Hyprland's exclusive zones.
//! - `Tiler`: keeps normal app windows tiled inside the remaining work area.
//!   Windows has no compositor-side placement, so the tiler polls top-level
//!   windows and applies a dwindle / master / monocle layout with
//!   `SetWindowPos`.
//!
//! Rules that follow Hyprland: tiling is the default for normal windows;
//! floating, maximized, minimized, topmost, owned (dialogs) and borderless
//! fullscreen windows stay out of the layout; elevated windows (Run as
//! administrator) cannot be moved by a normal-privilege process, so they are
//! skipped; a window dragged with the mouse becomes floating.

use crate::desktop::virtual_desktop_manager;
use crate::util::from_wide;
use shell_core::config::{TilingConfig, TilingLayout};
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::mem::size_of;
use std::sync::Mutex;
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, BOOL, HANDLE, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{MonitorFromWindow, MONITOR_DEFAULTTONEAREST};
use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::Shell::{
    IVirtualDesktopManager, SHAppBarMessage, ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA,
};
use windows::Win32::UI::WindowsAndMessaging::*;

// ---------------------------------------------------------------------------
// AppBar reservations
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Top,
    Right,
    Bottom,
}

impl Edge {
    fn abe(self) -> u32 {
        match self {
            Edge::Left => ABE_LEFT,
            Edge::Top => ABE_TOP,
            Edge::Right => ABE_RIGHT,
            Edge::Bottom => ABE_BOTTOM,
        }
    }
}

/// An edge strip the shell wants reserved on a monitor.
#[derive(Clone, Debug)]
pub struct Reservation {
    /// Window that owns the AppBar registration (bar, dock or sidebar surface).
    pub hwnd: isize,
    pub edge: Edge,
    /// Screen-coordinate rectangle flush with the monitor edge.
    pub rect: RECT,
    /// `MonitorInfo::hmonitor` of the monitor this strip belongs to.
    pub monitor: isize,
}

#[derive(Default)]
pub struct Reservations {
    active: HashMap<isize, (Edge, RECT)>,
}

/// HWNDs currently registered as AppBars, for the panic hook and exit cleanup.
static APPBAR_HWNDS: Mutex<Vec<isize>> = Mutex::new(Vec::new());

fn rect_eq(a: &RECT, b: &RECT) -> bool {
    a.left == b.left && a.top == b.top && a.right == b.right && a.bottom == b.bottom
}

fn appbar_new(hwnd: HWND, edge: Edge) -> bool {
    let mut abd = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: hwnd,
        uCallbackMessage: 0,
        uEdge: edge.abe(),
        rc: RECT::default(),
        lParam: LPARAM(0),
    };
    unsafe { SHAppBarMessage(ABM_NEW, &mut abd) != 0 }
}

/// Negotiates the docked rectangle with the system (`ABM_QUERYPOS` then
/// `ABM_SETPOS`) and keeps the wanted thickness on the docked edge.
fn appbar_query_set(hwnd: HWND, edge: Edge, rect: RECT) -> Option<RECT> {
    let mut abd = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: hwnd,
        uCallbackMessage: 0,
        uEdge: edge.abe(),
        rc: rect,
        lParam: LPARAM(0),
    };
    unsafe {
        SHAppBarMessage(ABM_QUERYPOS, &mut abd);
        let thickness = match edge {
            Edge::Left | Edge::Right => rect.right - rect.left,
            Edge::Top | Edge::Bottom => rect.bottom - rect.top,
        };
        match edge {
            Edge::Left => abd.rc.right = abd.rc.left + thickness,
            Edge::Right => abd.rc.left = abd.rc.right - thickness,
            Edge::Top => abd.rc.bottom = abd.rc.top + thickness,
            Edge::Bottom => abd.rc.top = abd.rc.bottom - thickness,
        }
        SHAppBarMessage(ABM_SETPOS, &mut abd);
        Some(abd.rc)
    }
}

fn appbar_remove(hwnd: HWND) {
    let mut abd = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: hwnd,
        ..Default::default()
    };
    unsafe {
        SHAppBarMessage(ABM_REMOVE, &mut abd);
    }
}

impl Reservations {
    /// Makes the system reservations match `wants`: new strips are registered,
    /// changed strips are re-negotiated and strips that are no longer wanted
    /// are removed.
    pub fn apply(&mut self, wants: &[Reservation]) {
        let wanted: HashSet<isize> = wants.iter().map(|w| w.hwnd).collect();
        let stale: Vec<isize> = self.active.keys().copied().filter(|h| !wanted.contains(h)).collect();
        for h in stale {
            appbar_remove(HWND(h));
            self.active.remove(&h);
        }
        for w in wants {
            let unchanged = self.active.get(&w.hwnd).map(|(e, r)| *e == w.edge && rect_eq(r, &w.rect)).unwrap_or(false);
            if unchanged {
                continue;
            }
            let hwnd = HWND(w.hwnd);
            if !self.active.contains_key(&w.hwnd) {
                let _ = appbar_new(hwnd, w.edge);
            }
            if appbar_query_set(hwnd, w.edge, w.rect).is_some() {
                self.active.insert(w.hwnd, (w.edge, w.rect));
            }
        }
        if let Ok(mut list) = APPBAR_HWNDS.lock() {
            list.clear();
            list.extend(self.active.keys().copied());
        }
    }

    /// Releases every AppBar reservation owned by this process.
    pub fn release_all(&mut self) {
        for h in self.active.keys().copied().collect::<Vec<_>>() {
            appbar_remove(HWND(h));
        }
        self.active.clear();
        if let Ok(mut list) = APPBAR_HWNDS.lock() {
            list.clear();
        }
    }

    pub fn active_count(&self) -> usize {
        self.active.len()
    }
}

/// Removes every AppBar registration made by this process. Called from the
/// panic hook so a crash never leaves a strip reserved.
pub fn emergency_release() {
    if let Ok(mut list) = APPBAR_HWNDS.lock() {
        for h in list.iter() {
            appbar_remove(HWND(*h));
        }
        list.clear();
    }
}

// ---------------------------------------------------------------------------
// Geometry
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhysRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl PhysRect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w: w.max(1), h: h.max(1) }
    }

    pub fn from_rect(r: &RECT) -> Self {
        Self::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
    }

    pub fn right(&self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }

    fn cx(&self) -> i32 {
        self.x + self.w / 2
    }

    fn cy(&self) -> i32 {
        self.y + self.h / 2
    }

    fn close_to(&self, other: &PhysRect, tol: i32) -> bool {
        (self.x - other.x).abs() <= tol
            && (self.y - other.y).abs() <= tol
            && (self.right() - other.right()).abs() <= tol
            && (self.bottom() - other.bottom()).abs() <= tol
    }
}

/// Monitor rectangle plus the work area the tiler may use (already minus the
/// reserved strips and outer gaps).
#[derive(Clone, Copy, Debug)]
pub struct MonitorArea {
    pub hmon: isize,
    pub rect: PhysRect,
    pub work: PhysRect,
    pub scale: f32,
}

/// Subtracts the overlapping part of an edge-flush strip from `work`.
pub fn subtract_strip(work: &mut PhysRect, edge: Edge, strip: &RECT) {
    let ix = work.x.max(strip.left);
    let iy = work.y.max(strip.top);
    let ir = work.right().min(strip.right);
    let ib = work.bottom().min(strip.bottom);
    if ir <= ix || ib <= iy {
        return;
    }
    match edge {
        Edge::Left => {
            let cut = ir - work.x;
            work.x += cut;
            work.w = (work.w - cut).max(1);
        }
        Edge::Right => {
            work.w = (work.w - (work.right() - ix)).max(1);
        }
        Edge::Top => {
            let cut = ib - work.y;
            work.y += cut;
            work.h = (work.h - cut).max(1);
        }
        Edge::Bottom => {
            work.h = (work.h - (work.bottom() - iy)).max(1);
        }
    }
}

// ---------------------------------------------------------------------------
// Layout tree
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SplitDir {
    /// First child on the left, second child on the right.
    Horizontal,
    /// First child on top, second child below.
    Vertical,
}

#[derive(Clone, Debug)]
enum Node {
    Leaf(isize),
    Split { dir: SplitDir, ratio: f32, a: Box<Node>, b: Box<Node> },
}

#[derive(Clone, Debug, Default)]
struct Space {
    root: Option<Node>,
    /// Insertion order. Used for the master and monocle layouts and for the
    /// working set of windows.
    order: Vec<isize>,
    /// Leaf that was focused last. New windows split this leaf.
    focus: Option<isize>,
}

fn node_contains(node: Option<&Node>, h: isize) -> bool {
    match node {
        None => false,
        Some(Node::Leaf(id)) => *id == h,
        Some(Node::Split { a, b, .. }) => node_contains(Some(a), h) || node_contains(Some(b), h),
    }
}

fn first_leaf(node: Option<&Node>) -> Option<isize> {
    match node? {
        Node::Leaf(id) => Some(*id),
        Node::Split { a, .. } => first_leaf(Some(a)),
    }
}

fn split_rect(rect: PhysRect, dir: SplitDir, ratio: f32, gap: i32) -> (PhysRect, PhysRect) {
    let r = ratio.clamp(0.1, 0.9);
    match dir {
        SplitDir::Horizontal => {
            let avail = (rect.w - gap).max(2);
            let wa = ((avail as f32 * r).round() as i32).clamp(1, avail - 1);
            (
                PhysRect::new(rect.x, rect.y, wa, rect.h),
                PhysRect::new(rect.x + wa + gap, rect.y, avail - wa, rect.h),
            )
        }
        SplitDir::Vertical => {
            let avail = (rect.h - gap).max(2);
            let ha = ((avail as f32 * r).round() as i32).clamp(1, avail - 1);
            (
                PhysRect::new(rect.x, rect.y, rect.w, ha),
                PhysRect::new(rect.x, rect.y + ha + gap, rect.w, avail - ha),
            )
        }
    }
}

/// Dwindle insert: replace `focus` with a split of `focus` and `new`. The
/// split direction follows the leaf's width/height ratio, like Hyprland.
fn insert_node(node: Node, focus: isize, new: isize, rect: PhysRect, gap: i32) -> (Node, bool) {
    match node {
        Node::Leaf(id) => {
            if id == focus {
                let dir = if rect.w > rect.h { SplitDir::Horizontal } else { SplitDir::Vertical };
                (
                    Node::Split { dir, ratio: 0.5, a: Box::new(Node::Leaf(id)), b: Box::new(Node::Leaf(new)) },
                    true,
                )
            } else {
                (Node::Leaf(id), false)
            }
        }
        Node::Split { dir, ratio, a, b } => {
            let (ra, rb) = split_rect(rect, dir, ratio, gap);
            let (na, ok) = insert_node(*a, focus, new, ra, gap);
            if ok {
                return (Node::Split { dir, ratio, a: Box::new(na), b }, true);
            }
            let (nb, ok2) = insert_node(*b, focus, new, rb, gap);
            (Node::Split { dir, ratio, a: Box::new(na), b: Box::new(nb) }, ok2)
        }
    }
}

fn remove_node(node: Node, target: isize) -> Option<Node> {
    match node {
        Node::Leaf(id) => {
            if id == target {
                None
            } else {
                Some(Node::Leaf(id))
            }
        }
        Node::Split { dir, ratio, a, b } => {
            let na = remove_node(*a, target);
            let nb = remove_node(*b, target);
            match (na, nb) {
                (Some(na), Some(nb)) => Some(Node::Split { dir, ratio, a: Box::new(na), b: Box::new(nb) }),
                (Some(na), None) => Some(na),
                (None, Some(nb)) => Some(nb),
                (None, None) => None,
            }
        }
    }
}

fn swap_node(node: &mut Node, x: isize, y: isize) {
    match node {
        Node::Leaf(id) => {
            if *id == x {
                *id = y;
            } else if *id == y {
                *id = x;
            }
        }
        Node::Split { a, b, .. } => {
            swap_node(a, x, y);
            swap_node(b, x, y);
        }
    }
}

fn layout_node(node: &Node, rect: PhysRect, gap: i32, out: &mut Vec<(isize, PhysRect)>) {
    match node {
        Node::Leaf(id) => out.push((*id, rect)),
        Node::Split { dir, ratio, a, b } => {
            let (ra, rb) = split_rect(rect, *dir, *ratio, gap);
            layout_node(a, ra, gap, out);
            layout_node(b, rb, gap, out);
        }
    }
}

impl Space {
    fn contains(&self, h: isize) -> bool {
        node_contains(self.root.as_ref(), h)
    }

    fn insert(&mut self, new: isize, work: PhysRect, gap: i32) {
        let focus = self.focus.filter(|f| self.contains(*f)).or_else(|| first_leaf(self.root.as_ref()));
        self.order.push(new);
        match self.root.take() {
            None => self.root = Some(Node::Leaf(new)),
            Some(node) => {
                let focus = focus.unwrap_or(new);
                let (node, ok) = insert_node(node, focus, new, work, gap);
                // If the focused leaf is gone, split the first leaf instead.
                let fallback = first_leaf(Some(&node));
                let node = match (ok, fallback) {
                    (true, _) | (false, None) => node,
                    (false, Some(f)) => insert_node(node, f, new, work, gap).0,
                };
                self.root = Some(node);
            }
        }
        self.focus = Some(new);
    }

    fn remove(&mut self, h: isize) {
        if let Some(node) = self.root.take() {
            self.root = remove_node(node, h);
        }
        self.order.retain(|x| *x != h);
        if self.focus == Some(h) {
            self.focus = None;
        }
    }

    fn swap(&mut self, a: isize, b: isize) {
        if let Some(root) = self.root.as_mut() {
            swap_node(root, a, b);
        }
        let ia = self.order.iter().position(|x| *x == a);
        let ib = self.order.iter().position(|x| *x == b);
        if let (Some(ia), Some(ib)) = (ia, ib) {
            self.order.swap(ia, ib);
        }
    }

    fn layout(&self, kind: TilingLayout, work: PhysRect, gap: i32, mfact: f32) -> Vec<(isize, PhysRect)> {
        let mut out = Vec::new();
        match kind {
            TilingLayout::Dwindle => {
                if let Some(root) = &self.root {
                    layout_node(root, work, gap, &mut out);
                }
            }
            TilingLayout::Master => {
                let mut ids = self.order.clone();
                if ids.is_empty() {
                    return out;
                }
                let master = ids.remove(0);
                if ids.is_empty() {
                    out.push((master, work));
                    return out;
                }
                let f = mfact.clamp(0.25, 0.8);
                let avail = (work.w - gap).max(2);
                let mw = ((avail as f32 * f).round() as i32).clamp(1, avail - 1);
                out.push((master, PhysRect::new(work.x, work.y, mw, work.h)));
                let sx = work.x + mw + gap;
                let sw = (work.right() - sx).max(1);
                let n = ids.len() as i32;
                let usable = (work.h - gap * (n - 1)).max(n);
                let base = usable / n;
                let extra = usable % n;
                let mut sy = work.y;
                for (i, id) in ids.iter().enumerate() {
                    let h = base + if (i as i32) < extra { 1 } else { 0 };
                    out.push((*id, PhysRect::new(sx, sy, sw, h)));
                    sy += h + gap;
                }
            }
            TilingLayout::Monocle => {
                for id in &self.order {
                    out.push((*id, work));
                }
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------
// Win32 helpers
// ---------------------------------------------------------------------------

unsafe extern "system" fn enum_window_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<HWND>);
    list.push(hwnd);
    BOOL(1)
}

fn window_text(hwnd: HWND) -> String {
    let mut buf = [0u16; 512];
    let len = unsafe { GetWindowTextW(hwnd, &mut buf) };
    if len <= 0 {
        return String::new();
    }
    from_wide(&buf[..len as usize])
}

fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) };
    if len <= 0 {
        return String::new();
    }
    from_wide(&buf[..len as usize])
}

fn exe_path(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        if ok && len > 0 {
            Some(from_wide(&buf[..len as usize]))
        } else {
            None
        }
    }
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    let r = unsafe {
        DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut c_void, size_of::<u32>() as u32)
    };
    r.is_ok() && cloaked != 0
}

fn ext_rect(hwnd: HWND) -> Option<PhysRect> {
    let mut r = RECT::default();
    let ok = unsafe {
        DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut RECT as *mut c_void, size_of::<RECT>() as u32)
    };
    if ok.is_ok() {
        return Some(PhysRect::from_rect(&r));
    }
    outer_rect(hwnd)
}

fn outer_rect(hwnd: HWND) -> Option<PhysRect> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut r).ok().map(|_| PhysRect::from_rect(&r)) }
}

fn rule_matches(rules: &[String], exe_file: &str, class: &str, title: &str) -> bool {
    if rules.is_empty() {
        return false;
    }
    let exe = exe_file.to_lowercase();
    let cls = class.to_lowercase();
    let ttl = title.to_lowercase();
    rules.iter().any(|rule| {
        let p = rule.trim().to_lowercase();
        !p.is_empty() && (exe.contains(&p) || cls.contains(&p) || ttl.contains(&p))
    })
}

fn pick_neighbor(rects: &HashMap<isize, PhysRect>, cur: isize, from: PhysRect, dir: Dir) -> Option<isize> {
    let mut best: Option<(i64, isize)> = None;
    for (h, r) in rects {
        if *h == cur {
            continue;
        }
        let dx = r.cx() - from.cx();
        let dy = r.cy() - from.cy();
        let primary = match dir {
            Dir::Left => -dx,
            Dir::Right => dx,
            Dir::Up => -dy,
            Dir::Down => dy,
        };
        if primary <= 8 {
            continue;
        }
        let secondary = match dir {
            Dir::Left | Dir::Right => dy.abs(),
            Dir::Up | Dir::Down => dx.abs(),
        };
        let score = primary as i64 + secondary as i64 * 3;
        if best.map(|(s, _)| score < s).unwrap_or(true) {
            best = Some((score, *h));
        }
    }
    best.map(|(_, h)| h)
}

// ---------------------------------------------------------------------------
// Tiler
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct Applied {
    target: PhysRect,
    actual: PhysRect,
}

#[derive(Clone, Debug)]
struct Cand {
    hwnd: isize,
    visual: PhysRect,
    mon: isize,
}

pub struct Tiler {
    spaces: HashMap<isize, Space>,
    floating: HashSet<isize>,
    /// Last laid-out target rectangle of every leaf, used for focus and swap
    /// direction decisions between ticks.
    rects: HashMap<isize, PhysRect>,
    targets: HashMap<isize, PhysRect>,
    applied: HashMap<isize, Applied>,
    elev_cache: HashMap<u32, bool>,
    vdm: Option<IVirtualDesktopManager>,
    active: bool,
    mouse_was_down: bool,
    last_tiled_focus: Option<isize>,
}

impl Default for Tiler {
    fn default() -> Self {
        Self::new()
    }
}

impl Tiler {
    pub fn new() -> Self {
        Self {
            spaces: HashMap::new(),
            floating: HashSet::new(),
            rects: HashMap::new(),
            targets: HashMap::new(),
            applied: HashMap::new(),
            elev_cache: HashMap::new(),
            vdm: virtual_desktop_manager(),
            active: false,
            mouse_was_down: false,
            last_tiled_focus: None,
        }
    }

    /// Stops tiling and forgets the layout. Windows stay where they are.
    pub fn deactivate(&mut self) {
        if !self.active && self.spaces.is_empty() && self.floating.is_empty() {
            return;
        }
        self.spaces.clear();
        self.floating.clear();
        self.rects.clear();
        self.targets.clear();
        self.applied.clear();
        self.mouse_was_down = false;
        self.last_tiled_focus = None;
        self.active = false;
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Number of tiled windows (for the Nexus status card and logs).
    pub fn tiled_count(&self) -> usize {
        self.spaces.values().map(|s| s.order.len()).sum()
    }

    pub fn floating_count(&self) -> usize {
        self.floating.len()
    }

    fn process_elevated(&mut self, pid: u32) -> bool {
        if let Some(v) = self.elev_cache.get(&pid) {
            return *v;
        }
        let elevated = unsafe {
            let Ok(proc) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                self.elev_cache.insert(pid, true);
                return true;
            };
            let mut token = HANDLE(0);
            let mut result = true;
            if OpenProcessToken(proc, TOKEN_QUERY, &mut token).is_ok() {
                let mut elev = TOKEN_ELEVATION::default();
                let mut ret = 0u32;
                if GetTokenInformation(
                    token,
                    TokenElevation,
                    Some(&mut elev as *mut TOKEN_ELEVATION as *mut c_void),
                    size_of::<TOKEN_ELEVATION>() as u32,
                    &mut ret,
                )
                .is_ok()
                {
                    result = elev.TokenIsElevated != 0;
                }
                let _ = CloseHandle(token);
            }
            let _ = CloseHandle(proc);
            result
        };
        self.elev_cache.insert(pid, elevated);
        elevated
    }

    fn collect(&mut self, cfg: &TilingConfig, areas: &[MonitorArea]) -> Vec<Cand> {
        let mut hwnds: Vec<HWND> = Vec::new();
        unsafe {
            let _ = EnumWindows(Some(enum_window_proc), LPARAM(&mut hwnds as *mut Vec<HWND> as isize));
        }
        let me = unsafe { GetCurrentProcessId() };
        let mut out = Vec::new();
        for hwnd in hwnds {
            unsafe {
                if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() || IsZoomed(hwnd).as_bool() {
                    continue;
                }
                let class = class_name(hwnd);
                if class.is_empty()
                    || matches!(
                        class.as_str(),
                        "Progman"
                            | "WorkerW"
                            | "Shell_TrayWnd"
                            | "Shell_SecondaryTrayWnd"
                            | "Windows.UI.Core.CoreWindow"
                            | "ApplicationManager_DesktopShellWindow"
                            | "MultitaskingViewFrame"
                            | "ForegroundStaging"
                    )
                    || class.starts_with("Caelestia")
                {
                    continue;
                }
                let mut pid = 0u32;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                if pid == 0 || pid == me {
                    continue;
                }
                let title = window_text(hwnd);
                if title.trim().is_empty() {
                    continue;
                }
                let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
                let st = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
                let app_window = ex & WS_EX_APPWINDOW.0 != 0;
                // Tool windows, always-on-top windows and owned dialogs float.
                if ex & WS_EX_TOOLWINDOW.0 != 0 && !app_window {
                    continue;
                }
                if ex & WS_EX_TOPMOST.0 != 0 {
                    continue;
                }
                if GetWindow(hwnd, GW_OWNER).0 != 0 && !app_window {
                    continue;
                }
                if is_cloaked(hwnd) {
                    continue;
                }
                let Some(exe_full) = exe_path(pid) else { continue };
                let exe_file = exe_full.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
                if rule_matches(&cfg.ignore_rules, &exe_file, &class, &title) {
                    continue;
                }
                if rule_matches(&cfg.float_rules, &exe_file, &class, &title) {
                    continue;
                }
                let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST).0 as isize;
                let Some(area) = areas.iter().find(|a| a.hmon == hmon) else { continue };
                let Some(visual) = ext_rect(hwnd) else { continue };
                // Borderless fullscreen windows (games, video players) stay alone.
                let no_caption = (st & WS_CAPTION.0) != WS_CAPTION.0;
                if ((st & WS_POPUP.0) != 0 || no_caption)
                    && visual.w >= area.rect.w * 97 / 100
                    && visual.h >= area.rect.h * 97 / 100
                {
                    continue;
                }
                if let Some(vdm) = &self.vdm {
                    if let Ok(on) = vdm.IsWindowOnCurrentVirtualDesktop(hwnd) {
                        if !on.as_bool() {
                            continue;
                        }
                    }
                }
                if self.process_elevated(pid) {
                    continue;
                }
                out.push(Cand { hwnd: hwnd.0 as isize, visual, mon: hmon });
            }
        }
        out
    }

    /// One reconcile pass. `areas` are the current per-monitor work areas
    /// (monitor minus reserved strips minus outer gaps). `interactive` is true
    /// while the shell itself is dragging a panel slider, so no window is moved.
    pub fn tick(&mut self, cfg: &TilingConfig, areas: &[MonitorArea], interactive: bool) {
        if !cfg.enabled || areas.is_empty() {
            self.deactivate();
            return;
        }
        self.active = true;
        let hmons: HashSet<isize> = areas.iter().map(|a| a.hmon).collect();
        self.spaces.retain(|k, _| hmons.contains(k));
        if interactive {
            return;
        }
        let lbutton = unsafe { (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0 };
        if lbutton {
            self.mouse_was_down = true;
            return;
        }

        let mut cands = self.collect(cfg, areas);
        // Prune dead floating flags (windows that no longer exist).
        self.floating.retain(|h| unsafe { IsWindow(HWND(*h)).as_bool() });

        // A tiled window that moved while the mouse button was held was dragged
        // by the user. Let it float where it is instead of snapping it back.
        if self.mouse_was_down {
            self.mouse_was_down = false;
            let mut to_float: Vec<isize> = Vec::new();
            for c in &cands {
                if self.floating.contains(&c.hwnd) {
                    continue;
                }
                let tiled = self.spaces.values().any(|s| s.contains(c.hwnd));
                if !tiled {
                    continue;
                }
                if let Some(t) = self.targets.get(&c.hwnd) {
                    if !c.visual.close_to(t, 14) {
                        to_float.push(c.hwnd);
                    }
                }
            }
            for h in to_float {
                self.floating.insert(h);
                for sp in self.spaces.values_mut() {
                    sp.remove(h);
                }
            }
        }

        let fg = unsafe { GetForegroundWindow().0 as isize };
        let floating = &self.floating;
        let spaces = &mut self.spaces;
        let mut new_targets: HashMap<isize, PhysRect> = HashMap::new();
        let mut new_rects: HashMap<isize, PhysRect> = HashMap::new();

        for area in areas {
            let gap = (cfg.gaps_in.clamp(0.0, 24.0) * area.scale).round() as i32;
            let area_ids: HashSet<isize> = cands.iter().filter(|c| c.mon == area.hmon).map(|c| c.hwnd).collect();
            let space = spaces.entry(area.hmon).or_default();

            // Drop leaves that closed, minimized, maximized, got cloaked or
            // left this monitor.
            for h in space.order.clone() {
                if !area_ids.contains(&h) {
                    space.remove(h);
                }
            }
            if space.focus.map(|f| !space.contains(f)).unwrap_or(false) {
                space.focus = space.order.last().copied();
            }

            // Adopt newly opened windows (or restored ones). Spatial order keeps
            // bulk adoption on the first tick deterministic.
            let mut new: Vec<&Cand> = cands
                .iter()
                .filter(|c| c.mon == area.hmon && !floating.contains(&c.hwnd) && !space.contains(c.hwnd))
                .collect();
            new.sort_by_key(|c| (c.visual.y, c.visual.x));
            for c in new {
                space.insert(c.hwnd, area.work, gap);
            }

            // Follow the foreground window when it is a tiled leaf.
            if space.contains(fg) {
                space.focus = Some(fg);
            }

            let laid = space.layout(cfg.layout, area.work, gap, cfg.mfact);
            for (h, r) in &laid {
                new_targets.insert(*h, *r);
                new_rects.insert(*h, *r);
            }
        }
        if new_targets.contains_key(&fg) {
            self.last_tiled_focus = Some(fg);
        }
        let _ = &mut cands;

        let visual: HashMap<isize, PhysRect> = cands.iter().map(|c| (c.hwnd, c.visual)).collect();
        for (h, target) in &new_targets {
            let Some(cur) = visual.get(h).copied() else { continue };
            if cur.close_to(target, 1) {
                self.applied.remove(h);
                continue;
            }
            if let Some(a) = self.applied.get(h) {
                if a.target == *target && a.actual.close_to(&cur, 1) {
                    // The window refused this rectangle (minimum size or fixed
                    // size); do not fight it every tick.
                    continue;
                }
            }
            let actual = apply_rect(*h, target).unwrap_or(cur);
            self.applied.insert(*h, Applied { target: *target, actual });
        }
        self.applied.retain(|k, _| new_targets.contains_key(k));
        self.targets = new_targets;
        self.rects = new_rects;
    }

    // -----------------------------------------------------------------------
    // Hotkey operations
    // -----------------------------------------------------------------------

    /// Foreground window if it belongs to another process (never one of the
    /// shell's own panel windows).
    fn foreground_app(&self) -> Option<isize> {
        unsafe {
            let fg = GetForegroundWindow();
            if fg.0 == 0 {
                return None;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(fg, Some(&mut pid));
            if pid == 0 || pid == GetCurrentProcessId() {
                return None;
            }
            Some(fg.0 as isize)
        }
    }

    /// Window that directional focus and swap commands start from: the
    /// foreground window when it is a tiled leaf, otherwise the leaf that was
    /// focused last.
    fn active_tiled(&self) -> Option<isize> {
        if let Some(fg) = self.foreground_app() {
            if self.spaces.values().any(|s| s.contains(fg)) {
                return Some(fg);
            }
        }
        self.last_tiled_focus.filter(|h| self.spaces.values().any(|s| s.contains(*h)))
    }

    fn activate(&mut self, h: isize) {
        unsafe {
            let hwnd = HWND(h);
            if !IsWindow(hwnd).as_bool() {
                return;
            }
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(hwnd);
            let _ = BringWindowToTop(hwnd);
        }
        if self.spaces.values().any(|s| s.contains(h)) {
            self.last_tiled_focus = Some(h);
        }
    }

    pub fn focus_dir(&mut self, dir: Dir) {
        let Some(cur) = self.active_tiled() else { return };
        let Some(&from) = self.rects.get(&cur) else { return };
        let Some(nxt) = pick_neighbor(&self.rects, cur, from, dir) else { return };
        self.activate(nxt);
    }

    /// Swaps the focused tiled window with its neighbour in `dir` (Hyprland's
    /// `swapwindow`). Focus stays on the moved window. Does nothing when the
    /// foreground window is not a tiled leaf.
    pub fn swap_dir(&mut self, dir: Dir) {
        let Some(cur) = self.foreground_app() else { return };
        if !self.spaces.values().any(|s| s.contains(cur)) {
            return;
        }
        let Some(&from) = self.rects.get(&cur) else { return };
        let Some(other) = pick_neighbor(&self.rects, cur, from, dir) else { return };
        let mut moved = false;
        for sp in self.spaces.values_mut() {
            if sp.contains(cur) && sp.contains(other) {
                sp.swap(cur, other);
                moved = true;
            }
        }
        if moved {
            self.applied.remove(&cur);
            self.applied.remove(&other);
            self.rects.remove(&cur);
            self.rects.remove(&other);
            self.activate(cur);
        }
    }

    /// Toggles the foreground window between tiled and floating. A floating
    /// window keeps its current rectangle; tiling it again appends it to the
    /// layout. Windows that are floating for another reason (owned dialogs,
    /// rules, topmost) are left alone.
    pub fn toggle_float_focused(&mut self) {
        let Some(cur) = self.foreground_app() else { return };
        if self.floating.contains(&cur) {
            self.floating.remove(&cur);
            return;
        }
        let tiled = self.spaces.values().any(|s| s.contains(cur));
        if !tiled {
            return;
        }
        self.floating.insert(cur);
        for sp in self.spaces.values_mut() {
            sp.remove(cur);
        }
        self.rects.remove(&cur);
        self.targets.remove(&cur);
        self.applied.remove(&cur);
    }

    /// Maximizes or restores the foreground app window inside the work area.
    pub fn toggle_fullscreen_focused(&mut self) {
        let Some(h) = self.foreground_app() else { return };
        unsafe {
            let hwnd = HWND(h);
            if !IsWindow(hwnd).as_bool() {
                return;
            }
            if IsZoomed(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            } else {
                let _ = ShowWindow(hwnd, SW_MAXIMIZE);
            }
        }
        self.applied.remove(&h);
    }

    /// Closes the foreground app window (never one of the shell's own windows).
    pub fn close_focused(&mut self) {
        let Some(h) = self.foreground_app() else { return };
        unsafe {
            let _ = PostMessageW(HWND(h), WM_CLOSE, None, None);
        }
    }
}

/// Applies `target` (a visual rectangle) to a window, converting it to the
/// outer window rectangle through the DWM extended frame bounds. Returns the
/// visual rectangle the window has right after the call.
fn apply_rect(h: isize, target: &PhysRect) -> Option<PhysRect> {
    unsafe {
        let hwnd = HWND(h);
        if !IsWindow(hwnd).as_bool() {
            return None;
        }
        let outer = outer_rect(hwnd)?;
        let mut ext = RECT::default();
        let has_ext = DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut ext as *mut RECT as *mut c_void,
            size_of::<RECT>() as u32,
        )
        .is_ok();
        if has_ext {
            // Invisible resize borders: outer = ext grown by (dl, dt, dr, db).
            let dl = ext.left - outer.x;
            let dt = ext.top - outer.y;
            let dr = outer.right() - ext.right;
            let db = outer.bottom() - ext.bottom;
            let x = target.x - dl;
            let y = target.y - dt;
            let w = (target.w + dl + dr).max(1);
            let hh = (target.h + dt + db).max(1);
            let _ = SetWindowPos(hwnd, HWND(0), x, y, w, hh, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
        } else {
            let _ = SetWindowPos(hwnd, HWND(0), target.x, target.y, target.w, target.h, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
        }
        ext_rect(hwnd)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: i32, y: i32, w: i32, h: i32) -> PhysRect {
        PhysRect::new(x, y, w, h)
    }

    #[test]
    fn dwindle_splits_wide_and_tall_leaves_correctly() {
        let mut sp = Space::default();
        let work = r(0, 0, 1000, 600);
        sp.insert(1, work, 10);
        // First leaf is 1000x600: wider than tall, so the next window splits side by side.
        sp.insert(2, work, 10);
        let laid = sp.layout(TilingLayout::Dwindle, work, 10, 0.55);
        let get = |id: isize| laid.iter().find(|(h, _)| *h == id).unwrap().1;
        assert_eq!(get(1), r(0, 0, 495, 600));
        assert_eq!(get(2), r(505, 0, 495, 600));
        // The focused (new) half is taller than wide (495x600), so the next window stacks below it.
        sp.insert(3, work, 10);
        let laid = sp.layout(TilingLayout::Dwindle, work, 10, 0.55);
        let get = |id: isize| laid.iter().find(|(h, _)| *h == id).unwrap().1;
        assert_eq!(get(1), r(0, 0, 495, 600));
        assert_eq!(get(2), r(505, 0, 495, 295));
        assert_eq!(get(3), r(505, 305, 495, 295));
    }

    #[test]
    fn removing_a_leaf_collapses_its_parent() {
        let mut sp = Space::default();
        let work = r(0, 0, 1000, 600);
        sp.insert(1, work, 0);
        sp.insert(2, work, 0);
        sp.remove(2);
        let laid = sp.layout(TilingLayout::Dwindle, work, 10, 0.55);
        assert_eq!(laid, vec![(1, r(0, 0, 1000, 600))]);
        sp.remove(1);
        assert!(sp.root.is_none());
        assert!(sp.order.is_empty());
    }

    #[test]
    fn master_lays_out_master_and_stack() {
        let mut sp = Space::default();
        let work = r(0, 0, 1000, 500);
        sp.insert(1, work, 0);
        sp.insert(2, work, 0);
        sp.insert(3, work, 0);
        let laid = sp.layout(TilingLayout::Master, work, 10, 0.55);
        let get = |id: isize| laid.iter().find(|(h, _)| *h == id).unwrap().1;
        // master = first inserted window, 55% of 990 px
        assert_eq!(get(1), r(0, 0, 545, 500));
        // two stacked windows in the remaining column, 10 px apart
        assert_eq!(get(2), r(555, 0, 445, 245));
        assert_eq!(get(3), r(555, 255, 445, 245));
    }

    #[test]
    fn swap_and_neighbour_pick() {
        let mut sp = Space::default();
        let work = r(0, 0, 1000, 600);
        sp.insert(1, work, 0);
        sp.insert(2, work, 0);
        let beside = sp.layout(TilingLayout::Dwindle, work, 0, 0.55);
        let rects: HashMap<isize, PhysRect> = beside.into_iter().collect();
        assert_eq!(pick_neighbor(&rects, 1, r(0, 0, 500, 600), Dir::Right), Some(2));
        assert_eq!(pick_neighbor(&rects, 2, r(500, 0, 500, 600), Dir::Left), Some(1));
        assert_eq!(pick_neighbor(&rects, 1, r(0, 0, 500, 600), Dir::Up), None);
        sp.swap(1, 2);
        assert!(node_contains(sp.root.as_ref(), 1));
        assert_eq!(sp.order, vec![2, 1]);
    }

    #[test]
    fn rules_match_exe_class_or_title() {
        let rules = vec!["taskmgr".to_string(), "pavu".to_string()];
        assert!(rule_matches(&rules, "taskmgr.exe", "TaskManagerWindow", "Task Manager"));
        assert!(rule_matches(&rules, "foo.exe", "Pavucontrol", "Volume"));
        assert!(!rule_matches(&rules, "notepad.exe", "Notepad", "Untitled"));
    }

    #[test]
    fn subtract_strip_cuts_edge() {
        let mut work = r(0, 0, 1920, 1080);
        subtract_strip(&mut work, Edge::Left, &RECT { left: 0, top: 0, right: 80, bottom: 1080 });
        assert_eq!(work, r(80, 0, 1840, 1080));
        subtract_strip(&mut work, Edge::Right, &RECT { left: 1470, top: 0, right: 1920, bottom: 1080 });
        assert_eq!(work, r(80, 0, 1390, 1080));
        let mut work = r(0, 0, 1920, 1080);
        subtract_strip(&mut work, Edge::Top, &RECT { left: 0, top: 0, right: 1920, bottom: 78 });
        subtract_strip(&mut work, Edge::Bottom, &RECT { left: 0, top: 980, right: 1920, bottom: 1080 });
        assert_eq!(work, r(0, 78, 1920, 902));
    }
}
