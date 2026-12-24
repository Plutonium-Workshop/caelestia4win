//! Direct2D + DirectWrite renderer for the shell.
//!
//! Every top-level surface is GPU-backed. The preferred path is Direct3D 11 →
//! DXGI composition swap chain → Direct2D device context, bound to a
//! DirectComposition visual on a `WS_EX_NOREDIRECTIONBITMAP` window. That path
//! gives true per-pixel alpha (rounded translucent Caelestia cards) presented
//! by DWM. If DirectComposition is unavailable the surface falls back to an
//! `ID2D1HwndRenderTarget`. Drawing code works in logical DIPs; `RenderSurface`
//! applies the monitor DPI scale (and an optional panel animation transform) so
//! the same layout looks correct at 100%, 125%, 150% and 200% scaling.
//! Images are decoded by `shell-core` and uploaded once per surface/cache key.

use shell_core::{Color, ImageData, Rect};
use std::collections::HashMap;
use std::path::Path;
use windows::core::{ComInterface, PCWSTR};
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, IDXGIDevice, IDXGIFactory2, IDXGISurface, IDXGISwapChain1, DXGI_SCALING_STRETCH,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Foundation::Numerics::Matrix3x2;

// ---------------------------------------------------------------------------
// Text styling
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontFace {
    Body,
    Icon,
    Mono,
    Emoji,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VAlign {
    Top,
    Center,
    Bottom,
}

#[derive(Clone, Copy, Debug)]
pub struct TextStyle {
    pub size: f32,
    /// CSS-style weight: 400 regular, 500 medium, 600 semibold, 700 bold.
    pub weight: u32,
    pub color: Color,
    pub align: HAlign,
    pub valign: VAlign,
    pub wrap: bool,
    pub ellipsis: bool,
    pub font: FontFace,
    pub line_height: Option<f32>,
}

impl TextStyle {
    pub fn new(size: f32, color: Color) -> Self {
        Self {
            size,
            weight: 400,
            color,
            align: HAlign::Left,
            valign: VAlign::Center,
            wrap: false,
            ellipsis: true,
            font: FontFace::Body,
            line_height: None,
        }
    }
    pub fn weight(mut self, w: u32) -> Self {
        self.weight = w;
        self
    }
    pub fn medium(self) -> Self {
        self.weight(500)
    }
    pub fn semibold(self) -> Self {
        self.weight(600)
    }
    pub fn bold(self) -> Self {
        self.weight(700)
    }
    pub fn align(mut self, a: HAlign) -> Self {
        self.align = a;
        self
    }
    pub fn valign(mut self, v: VAlign) -> Self {
        self.valign = v;
        self
    }
    pub fn wrap(mut self) -> Self {
        self.wrap = true;
        self.ellipsis = false;
        self
    }
    pub fn no_ellipsis(mut self) -> Self {
        self.ellipsis = false;
        self
    }
    pub fn font(mut self, f: FontFace) -> Self {
        self.font = f;
        self
    }
    pub fn icon(size: f32, color: Color) -> Self {
        Self::new(size, color).font(FontFace::Icon).no_ellipsis()
    }
    pub fn mono(size: f32, color: Color) -> Self {
        Self::new(size, color).font(FontFace::Mono)
    }
    pub fn line_height(mut self, h: f32) -> Self {
        self.line_height = Some(h);
        self
    }
}

// ---------------------------------------------------------------------------
// Shared device-independent factory
// ---------------------------------------------------------------------------

/// Shared GPU objects: one D3D11 device, one Direct2D device and one
/// DirectComposition device for every surface in the process.
pub struct GpuCore {
    d3d_device: ID3D11Device,
    dxgi_factory: IDXGIFactory2,
    d2d_device: ID2D1Device,
    dcomp_device: IDCompositionDevice,
}

impl GpuCore {
    fn new() -> Result<Self, String> {
        unsafe {
            let mut d3d: Option<ID3D11Device> = None;
            let mut ctx: Option<windows::Win32::Graphics::Direct3D11::ID3D11DeviceContext> = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut d3d),
                None,
                Some(&mut ctx),
            )
            .map_err(|e| format!("D3D11CreateDevice: {e}"))?;
            let d3d_device = d3d.ok_or("D3D11 device missing")?;
            let dxgi_device: IDXGIDevice = d3d_device.cast().map_err(|e| format!("IDXGIDevice: {e}"))?;
            let dxgi_factory: IDXGIFactory2 = CreateDXGIFactory2(0).map_err(|e| format!("CreateDXGIFactory2: {e}"))?;
            let d2d_device = D2D1CreateDevice(&dxgi_device, None).map_err(|e| format!("D2D1CreateDevice: {e}"))?;
            let dcomp_device: IDCompositionDevice =
                DCompositionCreateDevice(&dxgi_device).map_err(|e| format!("DCompositionCreateDevice: {e}"))?;
            Ok(Self { d3d_device, dxgi_factory, d2d_device, dcomp_device })
        }
    }
}

pub struct Graphics {
    pub factory: ID2D1Factory,
    pub dwrite: IDWriteFactory5,
    pub fonts: IDWriteFontCollection,
    pub fonts_loaded: Vec<String>,
    pub font_errors: Vec<String>,
    gpu: Option<GpuCore>,
    pub gpu_error: Option<String>,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

impl Graphics {
    /// Loads the bundled fonts together with the system font set. All bundled
    /// fonts are added as private font files; nothing is installed system-wide.
    pub fn new(font_files: &[&Path]) -> Result<Self, String> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
                .map_err(|e| format!("Direct2D factory: {e}"))?;
            let dwrite: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
                .map_err(|e| format!("DirectWrite factory: {e}"))?;

            let mut fonts_loaded = Vec::new();
            let mut font_errors = Vec::new();
            let mut collection: Option<IDWriteFontCollection> = None;
            match dwrite.CreateFontSetBuilder2() {
                Ok(builder) => {
                    if let Ok(sys) = dwrite.GetSystemFontSet() {
                        let _ = builder.AddFontSet(&sys);
                    }
                    for path in font_files {
                        if !path.exists() {
                            font_errors.push(format!("missing font file {}", path.display()));
                            continue;
                        }
                        let w = wide(&path.to_string_lossy());
                        match dwrite.CreateFontFileReference(PCWSTR(w.as_ptr()), None) {
                            Ok(file) => match builder.AddFontFile(&file) {
                                Ok(()) => fonts_loaded.push(
                                    path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                                ),
                                Err(e) => font_errors.push(format!("{}: {e}", path.display())),
                            },
                            Err(e) => font_errors.push(format!("{}: {e}", path.display())),
                        }
                    }
                    match builder.CreateFontSet().and_then(|set| dwrite.CreateFontCollectionFromFontSet(&set)) {
                        Ok(c) => match c.cast::<IDWriteFontCollection>() {
                            Ok(base) => collection = Some(base),
                            Err(e) => font_errors.push(format!("font collection cast: {e}")),
                        },
                        Err(e) => font_errors.push(format!("font set: {e}")),
                    }
                }
                Err(e) => font_errors.push(format!("font set builder: {e}")),
            }
            if collection.is_none() {
                let mut sys: Option<IDWriteFontCollection> = None;
                if let Err(e) = dwrite.GetSystemFontCollection(&mut sys, false) {
                    font_errors.push(format!("system fonts: {e}"));
                }
                collection = sys;
            }
            let fonts = collection.ok_or_else(|| "no DirectWrite font collection available".to_string())?;
            let (gpu, gpu_error) = match GpuCore::new() {
                Ok(core) => (Some(core), None),
                Err(e) => {
                    eprintln!("[caelestia] DirectComposition unavailable, using HWND render targets: {e}");
                    (None, Some(e))
                }
            };
            Ok(Self { factory, dwrite, fonts, fonts_loaded, font_errors, gpu, gpu_error })
        }
    }

    /// Creates a per-pixel-alpha DirectComposition surface. The window must use
    /// `WS_EX_NOREDIRECTIONBITMAP`. Returns an error so callers can fall back.
    fn create_comp_surface(
        &self,
        core: &GpuCore,
        hwnd: HWND,
        pixel_w: u32,
        pixel_h: u32,
        scale: f32,
    ) -> Result<RenderSurface, String> {
        unsafe {
            let pw = pixel_w.max(1);
            let ph = pixel_h.max(1);
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: pw,
                Height: ph,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: false.into(),
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: 0,
            };
            let swap: IDXGISwapChain1 = core
                .dxgi_factory
                .CreateSwapChainForComposition(&core.d3d_device, &desc, None::<&windows::Win32::Graphics::Dxgi::IDXGIOutput>)
                .map_err(|e| format!("CreateSwapChainForComposition: {e}"))?;
            let context = core
                .d2d_device
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
                .map_err(|e| format!("CreateDeviceContext: {e}"))?;
            context.SetDpi(96.0, 96.0);
            let bitmap = make_swap_bitmap(&context, &swap)?;
            context.SetTarget(&bitmap);
            let target = core
                .dcomp_device
                .CreateTargetForHwnd(hwnd, true)
                .map_err(|e| format!("CreateTargetForHwnd: {e}"))?;
            let visual = core.dcomp_device.CreateVisual().map_err(|e| format!("CreateVisual: {e}"))?;
            visual.SetContent(&swap).map_err(|e| format!("SetContent: {e}"))?;
            target.SetRoot(&visual).map_err(|e| format!("SetRoot: {e}"))?;
            core.dcomp_device.Commit().map_err(|e| format!("DComp Commit: {e}"))?;
            let rt: ID2D1RenderTarget = context.cast().map_err(|e| format!("context cast: {e}"))?;
            let geo_factory: ID2D1Factory = rt.GetFactory().map_err(|e| format!("GetFactory: {e}"))?;
            Ok(RenderSurface {
                hwnd,
                rt,
                hwnd_rt: None,
                comp: Some(CompState {
                    swap,
                    context,
                    _target: target,
                    _visual: visual,
                    bitmap: Some(bitmap),
                }),
                geo_factory,
                dwrite: self.dwrite.clone(),
                fonts: self.fonts.clone(),
                body_family: "Google Sans Flex".into(),
                scale,
                width: pw as f32 / scale.max(0.1),
                height: ph as f32 / scale.max(0.1),
                pixel_w: pw,
                pixel_h: ph,
                brushes: HashMap::new(),
                formats: HashMap::new(),
                bitmaps: HashMap::new(),
                extra_scale: 1.0,
                extra_tx: 0.0,
                extra_ty: 0.0,
                in_frame: false,
            })
        }
    }

    /// Creates the preferred composited surface, falling back to a classic
    /// HWND render target when DirectComposition is not available.
    pub fn create_surface(&self, hwnd: HWND, pixel_w: u32, pixel_h: u32, scale: f32) -> Result<RenderSurface, String> {
        if let Some(core) = &self.gpu {
            match self.create_comp_surface(core, hwnd, pixel_w, pixel_h, scale) {
                Ok(s) => return Ok(s),
                Err(e) => eprintln!("[caelestia] composited surface failed ({e}); using HWND render target"),
            }
        }
        self.create_hwnd_surface(hwnd, pixel_w, pixel_h, scale)
    }

    /// Creates an opaque HWND render target surface without DirectComposition.
    /// The overview uses this path so DWM can composite live window thumbnails
    /// into the window's redirection surface.
    pub fn create_hwnd_surface(&self, hwnd: HWND, pixel_w: u32, pixel_h: u32, scale: f32) -> Result<RenderSurface, String> {
        unsafe {
            let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_IGNORE,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd,
                pixelSize: D2D_SIZE_U { width: pixel_w.max(1), height: pixel_h.max(1) },
                presentOptions: D2D1_PRESENT_OPTIONS_NONE,
            };
            let rt = self
                .factory
                .CreateHwndRenderTarget(&rt_props, &hwnd_props)
                .map_err(|e| format!("CreateHwndRenderTarget: {e}"))?;
            let _ = rt.SetDpi(96.0, 96.0);
            let base: ID2D1RenderTarget = rt.cast().map_err(|e| format!("hwnd rt cast: {e}"))?;
            let geo_factory: ID2D1Factory = base.GetFactory().map_err(|e| format!("GetFactory: {e}"))?;
            Ok(RenderSurface {
                hwnd,
                rt: base,
                hwnd_rt: Some(rt),
                comp: None,
                geo_factory,
                dwrite: self.dwrite.clone(),
                fonts: self.fonts.clone(),
                body_family: "Google Sans Flex".into(),
                scale,
                width: pixel_w as f32 / scale.max(0.1),
                height: pixel_h as f32 / scale.max(0.1),
                pixel_w,
                pixel_h,
                brushes: HashMap::new(),
                formats: HashMap::new(),
                bitmaps: HashMap::new(),
                extra_scale: 1.0,
                extra_tx: 0.0,
                extra_ty: 0.0,
                in_frame: false,
            })
        }
    }
}

// ---------------------------------------------------------------------------
// Render surface
// ---------------------------------------------------------------------------

#[derive(Clone, PartialEq, Eq, Hash)]
struct FormatKey {
    family: u8,
    size_x10: u32,
    weight: u32,
    align: u8,
    valign: u8,
    wrap: bool,
    ellipsis: bool,
    line_height_x10: u32,
}

struct CachedBitmap {
    bitmap: ID2D1Bitmap,
    width: u32,
    height: u32,
}

struct CompState {
    swap: IDXGISwapChain1,
    context: ID2D1DeviceContext,
    _target: IDCompositionTarget,
    _visual: IDCompositionVisual,
    /// Must be dropped before `ResizeBuffers`, otherwise the old backbuffer is
    /// still referenced and the resize fails with DXGI_ERROR_INVALID_CALL.
    bitmap: Option<ID2D1Bitmap1>,
}

unsafe fn make_swap_bitmap(context: &ID2D1DeviceContext, swap: &IDXGISwapChain1) -> Result<ID2D1Bitmap1, String> {
    let surface: IDXGISurface = swap.GetBuffer(0).map_err(|e| format!("swap GetBuffer: {e}"))?;
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        colorContext: std::mem::ManuallyDrop::new(None),
    };
    context
        .CreateBitmapFromDxgiSurface(&surface, Some(&props))
        .map_err(|e| format!("CreateBitmapFromDxgiSurface: {e}"))
}

pub struct RenderSurface {
    pub hwnd: HWND,
    rt: ID2D1RenderTarget,
    hwnd_rt: Option<ID2D1HwndRenderTarget>,
    comp: Option<CompState>,
    /// Factory that belongs to this surface's render target. Direct2D requires
    /// every geometry to come from the same factory as the target it is drawn on.
    geo_factory: ID2D1Factory,
    dwrite: IDWriteFactory5,
    fonts: IDWriteFontCollection,
    body_family: String,
    pub scale: f32,
    pub width: f32,
    pub height: f32,
    pub pixel_w: u32,
    pub pixel_h: u32,
    brushes: HashMap<u32, ID2D1SolidColorBrush>,
    formats: HashMap<FormatKey, IDWriteTextFormat>,
    bitmaps: HashMap<String, CachedBitmap>,
    extra_scale: f32,
    extra_tx: f32,
    extra_ty: f32,
    in_frame: bool,
}

impl RenderSurface {
    pub fn set_font_family(&mut self, family: &str) {
        if self.body_family != family {
            self.body_family = family.to_string();
            self.formats.clear();
        }
    }

    pub fn clear_image_cache(&mut self) {
        self.bitmaps.clear();
    }

    pub fn remove_image(&mut self, key: &str) {
        self.bitmaps.remove(key);
    }

    /// Resizes the swap-chain backbuffer. Returns true when the size changed.
    pub fn resize(&mut self, pixel_w: u32, pixel_h: u32, scale: f32) -> bool {
        let pw = pixel_w.max(1);
        let ph = pixel_h.max(1);
        self.scale = scale;
        self.width = pw as f32 / scale;
        self.height = ph as f32 / scale;
        if pw == self.pixel_w && ph == self.pixel_h {
            return false;
        }
        self.pixel_w = pw;
        self.pixel_h = ph;
        unsafe {
            if let Some(hwnd_rt) = &self.hwnd_rt {
                let _ = hwnd_rt.Resize(&D2D_SIZE_U { width: pw, height: ph });
            } else if let Some(comp) = &mut self.comp {
                comp.context.SetTarget(None::<&ID2D1Image>);
                comp.bitmap = None;
                match comp.swap.ResizeBuffers(0, pw, ph, DXGI_FORMAT_UNKNOWN, 0) {
                    Ok(()) => match make_swap_bitmap(&comp.context, &comp.swap) {
                        Ok(bm) => {
                            comp.context.SetTarget(&bm);
                            comp.bitmap = Some(bm);
                        }
                        Err(e) => eprintln!("[caelestia] resize bitmap failed: {e}"),
                    },
                    Err(e) => eprintln!("[caelestia] ResizeBuffers({pw}x{ph}) failed: {e}"),
                }
            }
        }
        true
    }

    /// Recreates the device-dependent render target after a device loss.
    /// Composited surfaces share a process-wide D3D device; on loss the caller
    /// normally restarts the shell, so we only clear caches here.
    pub fn recreate(&mut self) -> Result<(), String> {
        if self.comp.is_some() {
            self.brushes.clear();
            self.bitmaps.clear();
            return Ok(());
        }
        unsafe {
            let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
                dpiX: 96.0,
                dpiY: 96.0,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd: self.hwnd,
                pixelSize: D2D_SIZE_U { width: self.pixel_w.max(1), height: self.pixel_h.max(1) },
                presentOptions: D2D1_PRESENT_OPTIONS_NONE,
            };
            let new_rt = self.geo_factory.CreateHwndRenderTarget(&rt_props, &hwnd_props).map_err(|e| e.to_string())?;
            let _ = new_rt.SetDpi(96.0, 96.0);
            self.rt = new_rt.cast().map_err(|e| e.to_string())?;
            self.geo_factory = self.rt.GetFactory().map_err(|e| e.to_string())?;
            self.hwnd_rt = Some(new_rt);
            self.brushes.clear();
            self.bitmaps.clear();
            Ok(())
        }
    }

    fn brush(&mut self, color: Color) -> ID2D1SolidColorBrush {
        let key = u32::from_ne_bytes([color.r, color.g, color.b, color.a]);
        if let Some(b) = self.brushes.get(&key) {
            return b.clone();
        }
        let (r, g, b, a) = color.to_d2d();
        let c = D2D1_COLOR_F { r, g, b, a };
        let brush = unsafe { self.rt.CreateSolidColorBrush(&c, None) }.expect("solid brush");
        self.brushes.insert(key, brush.clone());
        brush
    }

    fn format(&mut self, style: &TextStyle) -> Option<IDWriteTextFormat> {
        let family_id = match style.font {
            FontFace::Body => 0,
            FontFace::Icon => 1,
            FontFace::Mono => 2,
            FontFace::Emoji => 3,
        };
        let key = FormatKey {
            family: family_id,
            size_x10: (style.size * 10.0).round().max(10.0) as u32,
            weight: style.weight,
            align: match style.align { HAlign::Left => 0, HAlign::Center => 1, HAlign::Right => 2 },
            valign: match style.valign { VAlign::Top => 0, VAlign::Center => 1, VAlign::Bottom => 2 },
            wrap: style.wrap,
            ellipsis: style.ellipsis,
            line_height_x10: style.line_height.map(|h| (h * 10.0) as u32).unwrap_or(0),
        };
        if let Some(f) = self.formats.get(&key) {
            return Some(f.clone());
        }
        let families: &[&str] = match style.font {
            FontFace::Body => {
                // The configured family is tried first, then bundled and system fallbacks.
                // We cannot borrow a temporary slice, so handle below.
                &[]
            }
            FontFace::Icon => &["Material Symbols Rounded", "Segoe MDL2 Assets"],
            FontFace::Mono => &["Cascadia Mono", "Consolas", "Courier New"],
            FontFace::Emoji => &["Segoe UI Emoji", "Segoe UI Symbol"],
        };
        let candidates: Vec<String> = if style.font == FontFace::Body {
            vec![
                self.body_family.clone(),
                "Google Sans Flex".into(),
                "Segoe UI Variable Display".into(),
                "Segoe UI".into(),
            ]
        } else {
            families.iter().map(|s| s.to_string()).collect()
        };
        let dweight = DWRITE_FONT_WEIGHT(style.weight as i32);
        let locale = wide("en-us");
        let mut created: Option<IDWriteTextFormat> = None;
        unsafe {
            for fam in &candidates {
                let fw = wide(fam);
                if let Ok(fmt) = self.dwrite.CreateTextFormat(
                    PCWSTR(fw.as_ptr()),
                    &self.fonts,
                    dweight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    style.size,
                    PCWSTR(locale.as_ptr()),
                ) {
                    let _ = fmt.SetTextAlignment(match style.align {
                        HAlign::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                        HAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                        HAlign::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
                    });
                    let _ = fmt.SetParagraphAlignment(match style.valign {
                        VAlign::Top => DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
                        VAlign::Center => DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
                        VAlign::Bottom => DWRITE_PARAGRAPH_ALIGNMENT_FAR,
                    });
                    let _ = fmt.SetWordWrapping(if style.wrap {
                        DWRITE_WORD_WRAPPING_WRAP
                    } else {
                        DWRITE_WORD_WRAPPING_NO_WRAP
                    });
                    if let Some(lh) = style.line_height {
                        let _ = fmt.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, lh, lh * 0.82);
                    }
                    if style.ellipsis && !style.wrap {
                        if let Ok(sign) = self.dwrite.CreateEllipsisTrimmingSign(&fmt) {
                            let trimming = DWRITE_TRIMMING {
                                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                                delimiter: 0,
                                delimiterCount: 0,
                            };
                            let _ = fmt.SetTrimming(&trimming, &sign);
                        }
                    }
                    created = Some(fmt);
                    break;
                }
            }
        }
        if let Some(f) = &created {
            self.formats.insert(key, f.clone());
        }
        created
    }

    /// Starts a frame and clears the client area with `background`. On a
    /// composited surface the alpha channel is honoured (premultiplied clear),
    /// so `Color::TRANSPARENT` gives a fully transparent window.
    pub fn begin(&mut self, background: Color) {
        unsafe {
            self.rt.BeginDraw();
            self.rt.SetTransform(&Matrix3x2::identity());
            if self.comp.is_some() {
                let (r, g, b, a) = background.to_d2d();
                self.rt.Clear(Some(&D2D1_COLOR_F { r: r * a, g: g * a, b: b * a, a }));
            } else {
                let (r, g, b, _) = background.to_d2d();
                self.rt.Clear(Some(&D2D1_COLOR_F { r, g, b, a: 1.0 }));
            }
            self.apply_view();
        }
        self.in_frame = true;
    }

    fn apply_view(&self) {
        let s = self.scale * self.extra_scale;
        let t = Matrix3x2 {
            M11: s,
            M12: 0.0,
            M21: 0.0,
            M22: s,
            M31: self.extra_tx * self.scale,
            M32: self.extra_ty * self.scale,
        };
        unsafe {
            self.rt.SetTransform(&t);
        }
    }

    /// Applies an extra content scale and translation (logical DIPs) used by
    /// panel open / morph animations.
    pub fn set_view(&mut self, extra_scale: f32, tx: f32, ty: f32) {
        self.extra_scale = extra_scale;
        self.extra_tx = tx;
        self.extra_ty = ty;
        if self.in_frame {
            self.apply_view();
        }
    }

    /// Finishes the frame. Returns false if the device was lost and the caller
    /// should recreate the surface.
    pub fn end(&mut self) -> bool {
        self.in_frame = false;
        unsafe {
            let end_res = self.rt.EndDraw(None, None);
            if let Err(e) = end_res {
                // D2DERR_RECREATE_TARGET = 0x8899000C
                if e.code().0 as u32 == 0x8899_000C {
                    return false;
                }
                eprintln!("[caelestia] EndDraw failed: {e}");
            }
            if let Some(comp) = &self.comp {
                let hr = comp.swap.Present(1, 0);
                if hr.is_err() {
                    let code = hr.0 as u32;
                    if code == 0x887A_0005 || code == 0x887A_0007 {
                        eprintln!("[caelestia] swap chain device removed (0x{code:08x})");
                        return false;
                    }
                }
            }
            true
        }
    }

    // -- primitives ---------------------------------------------------------

    pub fn fill_rect(&mut self, r: Rect, color: Color) {
        if color.a == 0 || r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let b = self.brush(color);
        unsafe {
            self.rt.FillRectangle(&d2rect(r), &b);
        }
    }

    pub fn fill_round(&mut self, r: Rect, radius: f32, color: Color) {
        if color.a == 0 || r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let radius = radius.clamp(0.0, r.w.min(r.h) * 0.5);
        let rr = D2D1_ROUNDED_RECT { rect: d2rect(r), radiusX: radius, radiusY: radius };
        let b = self.brush(color);
        unsafe {
            self.rt.FillRoundedRectangle(&rr, &b);
        }
    }

    /// Fills a rectangle with independently rounded corners: top-left,
    /// top-right, bottom-right, bottom-left.
    pub fn fill_round_corners(&mut self, r: Rect, tl: f32, tr: f32, br: f32, bl: f32, color: Color) {
        if color.a == 0 || r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        unsafe {
            let Ok(geo) = self.geo_factory.CreatePathGeometry() else { return };
            let Ok(sink) = geo.Open() else { return };
            let m = r.w.min(r.h);
            let (tl, tr, br, bl) = (tl.min(m), tr.min(m), br.min(m), bl.min(m));
            sink.BeginFigure(D2D_POINT_2F { x: r.x + tl, y: r.y }, D2D1_FIGURE_BEGIN_FILLED);
            sink.AddLine(D2D_POINT_2F { x: r.right() - tr, y: r.y });
            if tr > 0.0 {
                sink.AddArc(&arc_seg(r.right(), r.y + tr, tr, -90.0, 90.0));
            }
            sink.AddLine(D2D_POINT_2F { x: r.right(), y: r.bottom() - br });
            if br > 0.0 {
                sink.AddArc(&arc_seg(r.right() - br, r.bottom(), br, 0.0, 90.0));
            }
            sink.AddLine(D2D_POINT_2F { x: r.x + bl, y: r.bottom() });
            if bl > 0.0 {
                sink.AddArc(&arc_seg(r.x, r.bottom() - bl, bl, 90.0, 90.0));
            }
            sink.AddLine(D2D_POINT_2F { x: r.x, y: r.y + tl });
            if tl > 0.0 {
                sink.AddArc(&arc_seg(r.x + tl, r.y, tl, 180.0, 90.0));
            }
            let _ = sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            let _ = sink.Close();
            let b = self.brush(color);
            self.rt.FillGeometry(&geo, &b, None);
        }
    }

    pub fn stroke_round(&mut self, r: Rect, radius: f32, color: Color, width: f32) {
        if color.a == 0 || r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let radius = radius.clamp(0.0, r.w.min(r.h) * 0.5);
        let rr = D2D1_ROUNDED_RECT { rect: d2rect(r), radiusX: radius, radiusY: radius };
        let b = self.brush(color);
        unsafe {
            self.rt.DrawRoundedRectangle(&rr, &b, width, None);
        }
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, color: Color) {
        if color.a == 0 || r <= 0.0 {
            return;
        }
        let e = D2D1_ELLIPSE { point: D2D_POINT_2F { x: cx, y: cy }, radiusX: r, radiusY: r };
        let b = self.brush(color);
        unsafe {
            self.rt.FillEllipse(&e, &b);
        }
    }

    pub fn stroke_circle(&mut self, cx: f32, cy: f32, r: f32, color: Color, width: f32) {
        if color.a == 0 || r <= 0.0 {
            return;
        }
        let e = D2D1_ELLIPSE { point: D2D_POINT_2F { x: cx, y: cy }, radiusX: r, radiusY: r };
        let b = self.brush(color);
        unsafe {
            self.rt.DrawEllipse(&e, &b, width, None);
        }
    }

    pub fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, color: Color, width: f32) {
        if color.a == 0 {
            return;
        }
        let b = self.brush(color);
        unsafe {
            self.rt.DrawLine(D2D_POINT_2F { x: x1, y: y1 }, D2D_POINT_2F { x: x2, y: y2 }, &b, width, None);
        }
    }

    /// Draws an arc. Angles use a clock face: 0 degrees is 12 o'clock and
    /// positive angles move clockwise. A sweep of >= 359.9 draws a full ring.
    pub fn arc(&mut self, cx: f32, cy: f32, r: f32, start_deg: f32, sweep_deg: f32, color: Color, width: f32) {
        if color.a == 0 || r <= 0.0 || sweep_deg.abs() < 0.05 {
            return;
        }
        if sweep_deg.abs() >= 359.9 {
            self.stroke_circle(cx, cy, r, color, width);
            return;
        }
        unsafe {
            let Ok(geo) = self.geo_factory.CreatePathGeometry() else { return };
            let Ok(sink) = geo.Open() else { return };
            let a0 = (start_deg - 90.0).to_radians();
            let a1 = (start_deg + sweep_deg - 90.0).to_radians();
            let p0 = D2D_POINT_2F { x: cx + r * a0.cos(), y: cy + r * a0.sin() };
            let p1 = D2D_POINT_2F { x: cx + r * a1.cos(), y: cy + r * a1.sin() };
            sink.BeginFigure(p0, D2D1_FIGURE_BEGIN_HOLLOW);
            let seg = D2D1_ARC_SEGMENT {
                point: p1,
                size: D2D_SIZE_F { width: r, height: r },
                rotationAngle: 0.0,
                sweepDirection: if sweep_deg >= 0.0 {
                    D2D1_SWEEP_DIRECTION_CLOCKWISE
                } else {
                    D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE
                },
                arcSize: if sweep_deg.abs() > 180.0 { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
            };
            sink.AddArc(&seg);
            let _ = sink.EndFigure(D2D1_FIGURE_END_OPEN);
            let _ = sink.Close();
            let b = self.brush(color);
            self.rt.DrawGeometry(&geo, &b, width, None);
        }
    }

    /// Linear gradient fill. `vertical = true` goes top -> bottom, otherwise
    /// left -> right.
    pub fn gradient_round(&mut self, r: Rect, radius: f32, c0: Color, c1: Color, vertical: bool) {
        if r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        unsafe {
            let (r0, g0, b0, a0) = c0.to_d2d();
            let (r1, g1, b1, a1) = c1.to_d2d();
            let stops = [
                D2D1_GRADIENT_STOP { position: 0.0, color: D2D1_COLOR_F { r: r0, g: g0, b: b0, a: a0 } },
                D2D1_GRADIENT_STOP { position: 1.0, color: D2D1_COLOR_F { r: r1, g: g1, b: b1, a: a1 } },
            ];
            let Ok(coll) = self.rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else {
                return;
            };
            let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: D2D_POINT_2F { x: r.x, y: r.y },
                endPoint: D2D_POINT_2F {
                    x: if vertical { r.x } else { r.right() },
                    y: if vertical { r.bottom() } else { r.y },
                },
            };
            let Ok(brush) = self.rt.CreateLinearGradientBrush(&props, None, &coll) else { return };
            let radius = radius.clamp(0.0, r.w.min(r.h) * 0.5);
            if radius > 0.0 {
                let rr = D2D1_ROUNDED_RECT { rect: d2rect(r), radiusX: radius, radiusY: radius };
                self.rt.FillRoundedRectangle(&rr, &brush);
            } else {
                self.rt.FillRectangle(&d2rect(r), &brush);
            }
        }
    }

    pub fn push_clip(&mut self, r: Rect) {
        unsafe {
            self.rt.PushAxisAlignedClip(&d2rect(r), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
    }

    pub fn pop_clip(&mut self) {
        unsafe {
            self.rt.PopAxisAlignedClip();
        }
    }

    // -- text ---------------------------------------------------------------

    pub fn text(&mut self, text: &str, r: Rect, style: &TextStyle) {
        if text.is_empty() || style.color.a == 0 || r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let Some(fmt) = self.format(style) else { return };
        let utf16: Vec<u16> = text.encode_utf16().collect();
        let brush = self.brush(style.color);
        unsafe {
            self.rt.DrawText(
                &utf16,
                &fmt,
                &d2rect(r),
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    /// Draws a Material Symbols ligature glyph. If ligatures are unavailable
    /// for any reason the raw name is drawn in a small fallback size, which
    /// makes font problems visible during development instead of blank icons.
    pub fn icon(&mut self, name: &str, r: Rect, size: f32, color: Color) {
        if name.is_empty() || color.a == 0 {
            return;
        }
        let style = TextStyle::icon(size, color).align(HAlign::Center);
        let Some(fmt) = self.format(&style) else { return };
        let utf16: Vec<u16> = name.encode_utf16().collect();
        let brush = self.brush(color);
        unsafe {
            let layout = self.dwrite.CreateTextLayout(&utf16, &fmt, r.w.max(1.0), r.h.max(1.0));
            match layout {
                Ok(layout) => {
                    if let Ok(typo) = self.dwrite.CreateTypography() {
                        let feat1 = DWRITE_FONT_FEATURE {
                            nameTag: DWRITE_FONT_FEATURE_TAG_STANDARD_LIGATURES,
                            parameter: 1,
                        };
                        let feat2 = DWRITE_FONT_FEATURE {
                            nameTag: DWRITE_FONT_FEATURE_TAG_CONTEXTUAL_ALTERNATES,
                            parameter: 1,
                        };
                        let _ = typo.AddFontFeature(feat1);
                        let _ = typo.AddFontFeature(feat2);
                        let range = DWRITE_TEXT_RANGE { startPosition: 0, length: utf16.len() as u32 };
                        let _ = layout.SetTypography(&typo, range);
                    }
                    self.rt.DrawTextLayout(D2D_POINT_2F { x: r.x, y: r.y }, &layout, &brush, D2D1_DRAW_TEXT_OPTIONS_CLIP);
                }
                Err(_) => {
                    self.rt.DrawText(&utf16, &fmt, &d2rect(r), &brush, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
                }
            }
        }
    }

    /// Measures single-line text using the current body/mono/icon style.
    pub fn measure_text(&mut self, text: &str, size: f32, weight: u32, font: FontFace) -> (f32, f32) {
        let mut style = TextStyle::new(size, Color::WHITE).weight(weight).font(font).no_ellipsis();
        style.align = HAlign::Left;
        let Some(fmt) = self.format(&style) else { return (0.0, size * 1.3) };
        let utf16: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            match self.dwrite.CreateTextLayout(&utf16, &fmt, 4096.0, 4096.0) {
                Ok(layout) => {
                    let mut m = DWRITE_TEXT_METRICS::default();
                    match layout.GetMetrics(&mut m) {
                        Ok(()) => (m.widthIncludingTrailingWhitespace, m.height),
                        Err(_) => (0.0, size * 1.3),
                    }
                }
                Err(_) => (0.0, size * 1.3),
            }
        }
    }

    // -- images -------------------------------------------------------------

    fn ensure_bitmap(&mut self, key: &str, img: &ImageData) -> Option<(ID2D1Bitmap, u32, u32)> {
        if let Some(c) = self.bitmaps.get(key) {
            if c.width == img.width && c.height == img.height {
                return Some((c.bitmap.clone(), c.width, c.height));
            }
        }
        if img.width == 0 || img.height == 0 {
            return None;
        }
        // Convert straight-alpha RGBA to premultiplied BGRA.
        let mut bgra = vec![0u8; img.pixels.len()];
        for (src, dst) in img.pixels.chunks_exact(4).zip(bgra.chunks_exact_mut(4)) {
            let a = src[3] as u32;
            dst[0] = ((src[2] as u32 * a + 127) / 255) as u8;
            dst[1] = ((src[1] as u32 * a + 127) / 255) as u8;
            dst[2] = ((src[0] as u32 * a + 127) / 255) as u8;
            dst[3] = src[3];
        }
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        let bitmap = unsafe {
            self.rt
                .CreateBitmap(
                    D2D_SIZE_U { width: img.width, height: img.height },
                    Some(bgra.as_ptr() as *const core::ffi::c_void),
                    img.width * 4,
                    &props,
                )
                .ok()?
        };
        self.bitmaps.insert(key.to_string(), CachedBitmap { bitmap: bitmap.clone(), width: img.width, height: img.height });
        Some((bitmap, img.width, img.height))
    }

    /// Draws an image scaled to fit inside `dest`, preserving aspect ratio
    /// ("contain"). No rounding is applied.
    pub fn image_fit(&mut self, key: &str, img: &ImageData, dest: Rect, opacity: f32) {
        if let Some((bm, w, h)) = self.ensure_bitmap(key, img) {
            let ia = w as f32 / h.max(1) as f32;
            let da = dest.w / dest.h.max(1.0);
            let (dw, dh) = if ia > da { (dest.w, dest.w / ia) } else { (dest.h * ia, dest.h) };
            let r = Rect::new(dest.x + (dest.w - dw) * 0.5, dest.y + (dest.h - dh) * 0.5, dw, dh);
            unsafe {
                self.rt.DrawBitmap(&bm, Some(&d2rect(r)), opacity.clamp(0.0, 1.0), D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
            }
        }
    }

    /// Draws an image filling `dest`, cropping the overflow ("cover"), with a
    /// rounded-rectangle or circle clip.
    pub fn image_cover(&mut self, key: &str, img: &ImageData, dest: Rect, radius: f32, circle: bool, opacity: f32) {
        if dest.w <= 0.0 || dest.h <= 0.0 {
            return;
        }
        let Some((bm, iw, ih)) = self.ensure_bitmap(key, img) else { return };
        let ia = iw as f32 / ih.max(1) as f32;
        let da = dest.w / dest.h.max(1.0);
        let (sw, sh) = if ia > da { (ih as f32 * da, ih as f32) } else { (iw as f32, iw as f32 / da) };
        let src = D2D_RECT_F {
            left: (iw as f32 - sw) * 0.5,
            top: (ih as f32 - sh) * 0.5,
            right: (iw as f32 + sw) * 0.5,
            bottom: (ih as f32 + sh) * 0.5,
        };
        unsafe {
            if circle || radius > 0.0 {
                let geom: Option<ID2D1Geometry> = if circle {
                    self.geo_factory
                        .CreateEllipseGeometry(&D2D1_ELLIPSE {
                            point: D2D_POINT_2F { x: dest.cx(), y: dest.cy() },
                            radiusX: dest.w * 0.5,
                            radiusY: dest.h * 0.5,
                        })
                        .ok()
                        .and_then(|g| g.cast::<ID2D1Geometry>().ok())
                } else {
                    let rad = radius.min(dest.w.min(dest.h) * 0.5);
                    self.geo_factory
                        .CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT {
                            rect: d2rect(dest),
                            radiusX: rad,
                            radiusY: rad,
                        })
                        .ok()
                        .and_then(|g| g.cast::<ID2D1Geometry>().ok())
                };
                if let Some(geom) = geom {
                    let mut params = D2D1_LAYER_PARAMETERS {
                        contentBounds: d2rect(dest),
                        geometricMask: std::mem::ManuallyDrop::new(Some(geom)),
                        maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                        maskTransform: Matrix3x2::identity(),
                        opacity: 1.0,
                        opacityBrush: std::mem::ManuallyDrop::new(None),
                        layerOptions: D2D1_LAYER_OPTIONS_NONE,
                    };
                    self.rt.PushLayer(&params, None::<&ID2D1Layer>);
                    self.rt.DrawBitmap(&bm, Some(&d2rect(dest)), opacity.clamp(0.0, 1.0), D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&src));
                    self.rt.PopLayer();
                    std::mem::ManuallyDrop::drop(&mut params.geometricMask);
                    std::mem::ManuallyDrop::drop(&mut params.opacityBrush);
                    return;
                }
            }
            self.rt.DrawBitmap(&bm, Some(&d2rect(dest)), opacity.clamp(0.0, 1.0), D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&src));
        }
    }
}

fn d2rect(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() }
}

fn arc_seg(cx: f32, cy: f32, r: f32, mid_deg: f32, sweep_deg: f32) -> D2D1_ARC_SEGMENT {
    let a1 = (mid_deg + sweep_deg * 0.5 - 90.0).to_radians();
    D2D1_ARC_SEGMENT {
        point: D2D_POINT_2F { x: cx + r * a1.cos(), y: cy + r * a1.sin() },
        size: D2D_SIZE_F { width: r, height: r },
        rotationAngle: 0.0,
        sweepDirection: if sweep_deg >= 0.0 { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE },
        arcSize: if sweep_deg.abs() > 180.0 { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
    }
}
