//! Direct2D + DirectWrite. One exe, three presenters:
//!   (default)  D3D11 hardware device, flip swapchain, DirectComposition
//!   --warp     the same on a WARP device
//!   --soft     Direct2D software rasteriser into a DIB, UpdateLayeredWindow
//! --hybrid (GPU modes): the pill is always drawn by the --soft path; the
//!   device exists only while open and is released after 2 s closed.
//! --slim: ask D3D11 for no driver worker threads.
//! d3d11.dll and dcomp.dll are loaded on demand so --soft never maps them.
#![windows_subsystem = "windows"]
use common::shell::{self, Ulw};
use common::{Align, Args, Driver, Frame, Scene, WIN_H, WIN_W};
use std::ffi::c_void;
use std::time::Instant;
use windows::core::{s, w, Interface, Result, HRESULT, HSTRING, PCSTR};
use windows::Win32::Foundation::{FreeLibrary, HANDLE, HMODULE, HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::HDC;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_numerics::Vector2;

fn col(rgb: u32, a: f32) -> D2D1_COLOR_F {
    let c = |s: u32| ((rgb >> s) & 0xFF) as f32 / 255.0;
    D2D1_COLOR_F { r: c(16), g: c(8), b: c(0), a }
}
fn rc(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }
}

/// Device-independent resources: survive a device release.
struct Shared {
    factory: ID2D1Factory1,
    dw: IDWriteFactory,
    family: HSTRING,
    round: ID2D1StrokeStyle,
    scene: Scene,
    layouts: Vec<IDWriteTextLayout>,
    arcs: Vec<ID2D1PathGeometry>,
    image: Option<Vec<u8>>,
}

impl Shared {
    fn new() -> Result<Shared> {
        // SAFETY: plain COM factory creation on this thread.
        unsafe {
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut fonts = None;
            dw.GetSystemFontCollection(&mut fonts, false)?;
            let (mut i, mut found) = (0, Default::default());
            fonts.unwrap().FindFamilyName(w!("Segoe UI Variable Text"), &mut i, &mut found)?;
            let family = HSTRING::from(if found.as_bool() { "Segoe UI Variable Text" } else { "Segoe UI" });
            let props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                miterLimit: 10.0,
                ..Default::default()
            };
            let round = (*factory).CreateStrokeStyle(&props, None)?;
            Ok(Shared { factory, dw, family, round, scene: common::scene(), layouts: vec![], arcs: vec![], image: None })
        }
    }

    fn layout(&self, s: &str, size: f32, semibold: bool, align: Align, w: f32) -> Result<IDWriteTextLayout> {
        let wt = if semibold { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
        // SAFETY: strings outlive the calls.
        unsafe {
            let f = self.dw.CreateTextFormat(
                &self.family, None, wt, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("en-us"),
            )?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            if align == Align::Center {
                f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            }
            let u: Vec<u16> = s.encode_utf16().collect();
            self.dw.CreateTextLayout(&u, &f, w, size * 2.0)
        }
    }

    /// Built on the first open, then kept.
    fn ensure_open(&mut self) -> Result<()> {
        if !self.layouts.is_empty() {
            return Ok(());
        }
        self.layouts = self
            .scene
            .texts
            .iter()
            .map(|t| self.layout(&t.s, t.size, t.semibold, t.align, t.w))
            .collect::<Result<_>>()?;
        for r in &self.scene.rings {
            let (s, c) = (r.frac * std::f32::consts::TAU).sin_cos();
            // SAFETY: the sink is used and closed here.
            unsafe {
                let g = (*self.factory).CreatePathGeometry()?;
                let k = g.Open()?;
                k.BeginFigure(Vector2 { x: r.cx, y: r.cy - r.r }, D2D1_FIGURE_BEGIN_HOLLOW);
                k.AddArc(&D2D1_ARC_SEGMENT {
                    point: Vector2 { x: r.cx + r.r * s, y: r.cy - r.r * c },
                    size: D2D_SIZE_F { width: r.r, height: r.r },
                    rotationAngle: 0.0,
                    sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                    arcSize: if r.frac > 0.5 { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
                });
                k.EndFigure(D2D1_FIGURE_END_OPEN);
                k.Close()?;
                self.arcs.push(g);
            }
        }
        let mut px = common::image_rgba();
        px.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
        self.image = Some(px);
        Ok(())
    }
}

/// Resources that belong to one render target.
#[derive(Default)]
struct Target {
    brush: Option<ID2D1SolidColorBrush>,
    image: Option<ID2D1Bitmap>,
}

/// Draw one frame. `ox` shifts the scene left (pill-sized surfaces).
fn draw(rt: &ID2D1RenderTarget, t: &mut Target, sh: &mut Shared, f: Frame, ox: f32) -> Result<()> {
    if f.content > 0.0 {
        sh.ensure_open()?;
    }
    // SAFETY: all resources belong to rt or are device independent.
    unsafe {
        if t.brush.is_none() {
            t.brush = Some(rt.CreateSolidColorBrush(&col(0, 1.0), None)?);
        }
        let b = t.brush.clone().unwrap();
        rt.BeginDraw();
        rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        rt.Clear(Some(&col(0, 0.0)));
        b.SetColor(&col(common::BODY_RGB, 1.0));
        let body = D2D1_ROUNDED_RECT { rect: rc(f.x - ox, 0.0, f.w, f.h), radiusX: f.r, radiusY: f.r };
        rt.FillRoundedRectangle(&body, &b);
        if f.clock > 0.0 {
            let l = sh.layout(&common::clock_string(), 13.0, true, Align::Center, 200.0)?;
            b.SetColor(&col(0xFFFFFF, f.clock));
            rt.DrawTextLayout(Vector2 { x: WIN_W as f32 / 2.0 - 100.0 - ox, y: 6.0 }, &l, &b, D2D1_DRAW_TEXT_OPTIONS_NONE);
        }
        if f.content > 0.0 {
            if t.image.is_none() {
                let p = D2D1_BITMAP_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    dpiX: 96.0,
                    dpiY: 96.0,
                };
                let px = sh.image.as_ref().unwrap();
                t.image = Some(rt.CreateBitmap(D2D_SIZE_U { width: 256, height: 256 }, Some(px.as_ptr() as _), 1024, &p)?);
            }
            rt.PushAxisAlignedClip(&body.rect, D2D1_ANTIALIAS_MODE_ALIASED);
            for c in &sh.scene.cards {
                b.SetColor(&col(c.rgb, f.content));
                rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rc(c.x, c.y, c.w, c.h), radiusX: c.r, radiusY: c.r }, &b);
            }
            let (x, y, w, h) = sh.scene.image;
            rt.DrawBitmap(t.image.as_ref().unwrap(), Some(&rc(x, y, w, h)), f.content, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
            for (r, a) in sh.scene.rings.iter().zip(&sh.arcs) {
                b.SetColor(&col(common::TRACK_RGB, f.content));
                let e = D2D1_ELLIPSE { point: Vector2 { x: r.cx, y: r.cy }, radiusX: r.r, radiusY: r.r };
                rt.DrawEllipse(&e, &b, r.thick, None);
                b.SetColor(&col(r.rgb, f.content));
                rt.DrawGeometry(a, &b, r.thick, &sh.round);
            }
            for (tx, l) in sh.scene.texts.iter().zip(&sh.layouts) {
                b.SetColor(&col(tx.rgb, f.content));
                rt.DrawTextLayout(Vector2 { x: tx.x, y: tx.y }, l, &b, D2D1_DRAW_TEXT_OPTIONS_CLIP);
            }
            rt.PopAxisAlignedClip();
        }
        rt.EndDraw(None, None)
    }
}

fn px_format() -> D2D1_PIXEL_FORMAT {
    D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }
}

// ------------------------------------------------------------ software + ULW

struct Soft {
    hwnd: *mut c_void,
    rt: ID2D1DCRenderTarget,
    tgt: Target,
    pill: Option<Ulw>,
    full: Option<Ulw>,
}

impl Soft {
    fn new(sh: &Shared) -> Result<Soft> {
        let p = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: px_format(),
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        // SAFETY: valid properties pointer.
        let rt = unsafe { (*sh.factory).CreateDCRenderTarget(&p)? };
        Ok(Soft { hwnd: shell::create_window(false), rt, tgt: Target::default(), pill: None, full: None })
    }
    fn draw(&mut self, sh: &mut Shared, f: Frame) -> Result<()> {
        // The pill uses its own small surface; the big one is freed at rest.
        let ox = if f.closed { f.x as i32 } else { 0 };
        let s = if f.closed {
            self.full = None;
            self.pill.get_or_insert_with(|| Ulw::new(f.w as i32, f.h as i32))
        } else {
            self.full.get_or_insert_with(|| Ulw::new(WIN_W as i32, WIN_H as i32))
        };
        // SAFETY: the DC outlives the binding.
        unsafe { self.rt.BindDC(HDC(s.dc), &RECT { left: 0, top: 0, right: s.w, bottom: s.h })? };
        draw(&self.rt, &mut self.tgt, sh, f, ox as f32)
    }
    fn present(&self, f: Frame) {
        let (s, dx) = if f.closed { (&self.pill, f.x as i32) } else { (&self.full, 0) };
        s.as_ref().unwrap().present(self.hwnd, dx);
    }
}

// ------------------------------------------------------- D3D11 + composition

type CreateD3D = unsafe extern "system" fn(
    *mut c_void, i32, *mut c_void, u32, *const c_void, u32, u32, *mut *mut c_void, *mut i32, *mut *mut c_void,
) -> HRESULT;
type CreateDComp = unsafe extern "system" fn(*mut c_void, *const windows::core::GUID, *mut *mut c_void) -> HRESULT;

struct Lib(HMODULE);
impl Lib {
    unsafe fn open(name: windows::core::PCWSTR) -> Result<Lib> {
        Ok(Lib(LoadLibraryW(name)?))
    }
    unsafe fn get(&self, name: PCSTR) -> unsafe extern "system" fn() -> isize {
        GetProcAddress(self.0, name).expect("export")
    }
}
impl Drop for Lib {
    fn drop(&mut self) {
        // SAFETY: balances LoadLibraryW; declared last in Gpu so it drops
        // after every COM object made by the library.
        unsafe { let _ = FreeLibrary(self.0); }
    }
}

struct Gpu {
    tgt: Target,
    _bmp: ID2D1Bitmap1,
    ctx: ID2D1DeviceContext,
    _visual: IDCompositionVisual2,
    _target: IDCompositionTarget,
    dcomp: IDCompositionDesktopDevice,
    wait: HANDLE,
    chain: IDXGISwapChain2,
    imm: ID3D11DeviceContext,
    dxgi: IDXGIDevice3,
    _libs: [Lib; 2],
}

impl Gpu {
    fn new(sh: &Shared, hwnd: *mut c_void, warp: bool, slim: bool) -> Result<Gpu> {
        // SAFETY: signatures match the documented exports, out pointers are
        // live locals, and returned interfaces are owned exactly once.
        unsafe {
            let (d3d_lib, dc_lib) = (Lib::open(w!("d3d11.dll"))?, Lib::open(w!("dcomp.dll"))?);
            let create: CreateD3D = std::mem::transmute(d3d_lib.get(s!("D3D11CreateDevice")));
            let create_dc: CreateDComp = std::mem::transmute(dc_lib.get(s!("DCompositionCreateDevice2")));
            let mut flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT.0 as u32;
            if slim {
                flags |= (D3D11_CREATE_DEVICE_SINGLETHREADED
                    | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS)
                    .0 as u32;
            }
            let (mut dev, mut imm) = (std::ptr::null_mut(), std::ptr::null_mut());
            let kind = if warp { 5 } else { 1 }; // D3D_DRIVER_TYPE_WARP / _HARDWARE
            create(
                std::ptr::null_mut(), kind, std::ptr::null_mut(), flags, std::ptr::null(), 0,
                D3D11_SDK_VERSION, &mut dev, std::ptr::null_mut(), &mut imm,
            )
            .ok()?;
            let dev = ID3D11Device::from_raw(dev);
            let imm = ID3D11DeviceContext::from_raw(imm);
            let dxgi: IDXGIDevice3 = dev.cast()?;
            let fac: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: WIN_W,
                Height: WIN_H,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0 as u32,
                ..Default::default()
            };
            let chain: IDXGISwapChain2 = fac.CreateSwapChainForComposition(&dev, &desc, None)?.cast()?;
            chain.SetMaximumFrameLatency(1)?;
            let wait = chain.GetFrameLatencyWaitableObject();
            let d2d = sh.factory.CreateDevice(&dxgi)?;
            let ctx = d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let bp = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: px_format(),
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let surf: IDXGISurface = chain.GetBuffer(0)?;
            let bmp = ctx.CreateBitmapFromDxgiSurface(&surf, Some(&bp))?;
            ctx.SetTarget(&bmp);
            let mut raw = std::ptr::null_mut();
            create_dc(dxgi.as_raw(), &IDCompositionDesktopDevice::IID, &mut raw).ok()?;
            let dcomp = IDCompositionDesktopDevice::from_raw(raw);
            let target = dcomp.CreateTargetForHwnd(HWND(hwnd), true)?;
            let visual = dcomp.CreateVisual()?;
            visual.SetContent(&chain)?;
            target.SetRoot(&visual)?;
            Ok(Gpu {
                tgt: Target::default(), _bmp: bmp, ctx, _visual: visual, _target: target, dcomp, wait, chain, imm, dxgi,
                _libs: [d3d_lib, dc_lib],
            })
        }
    }
    fn draw(&mut self, sh: &mut Shared, f: Frame) -> Result<()> {
        draw(&self.ctx, &mut self.tgt, sh, f, 0.0)
    }
    fn present(&self) -> Result<()> {
        // SAFETY: the chain is valid; sync interval 1.
        unsafe { self.chain.Present(1, DXGI_PRESENT(0)).ok() }
    }
    fn commit(&self) -> Result<()> {
        // SAFETY: valid device.
        unsafe { self.dcomp.Commit() }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        // SAFETY: standard teardown: unbind, trim, flush; fields then release.
        unsafe {
            self.ctx.SetTarget(None);
            self.imm.ClearState();
            self.imm.Flush();
            self.dxgi.Trim();
            let _ = windows::Win32::Foundation::CloseHandle(self.wait);
        }
    }
}

fn main() -> Result<()> {
    let mut d = Driver::new(Args::parse());
    shell::dpi_aware();
    let (soft_only, warp, hybrid, slim) = (d.has("--soft"), d.has("--warp"), d.has("--hybrid"), d.has("--slim"));
    let mut sh = Shared::new()?;
    let mut soft = if soft_only || hybrid { Some(Soft::new(&sh)?) } else { None };
    let mut soft_shown = false;
    let hwnd = if soft_only { std::ptr::null_mut() } else { shell::create_window(true) };
    let mut gpu: Option<Gpu> = None;
    let mut gpu_shown = false;

    while !d.done() {
        // Pace on the swapchain when it is the one animating.
        match &gpu {
            Some(g) if gpu_shown && d.animating() => shell::pump(std::time::Duration::ZERO, &[g.wait.0]),
            _ => shell::pump(d.wait_hint(), &[]),
        }
        if hybrid && gpu.is_some() && d.closed_for().is_some_and(|s| s > 2.0) {
            let t = Instant::now();
            gpu = None;
            d.notes.push(("release_ms".into(), t.elapsed().as_secs_f64() * 1e3));
        }
        if !d.tick() {
            continue;
        }
        let f = d.frame();
        if soft_only || (hybrid && f.closed) {
            let s = soft.as_mut().unwrap();
            s.draw(&mut sh, f)?;
            d.rendered();
            s.present(f);
            d.work_done();
            if !soft_shown {
                shell::show(s.hwnd);
                soft_shown = true;
            }
            if gpu_shown {
                // The pill is up underneath; now drop the GPU window.
                shell::vsync();
                shell::hide(hwnd);
                gpu_shown = false;
            } else if d.animating() {
                shell::vsync();
            }
            d.presented();
            continue;
        }
        if gpu.is_none() {
            let t = Instant::now();
            gpu = Some(Gpu::new(&sh, hwnd, warp, slim)?);
            d.notes.push(("create_ms".into(), t.elapsed().as_secs_f64() * 1e3));
        }
        let g = gpu.as_mut().unwrap();
        let t = Instant::now();
        g.draw(&mut sh, f)?;
        d.rendered();
        g.present()?;
        d.work_done();
        if !gpu_shown {
            g.commit()?;
            shell::show(hwnd);
            gpu_shown = true;
            d.notes.push(("first_draw_ms".into(), t.elapsed().as_secs_f64() * 1e3));
            if let Some(s) = soft.as_mut().filter(|_| soft_shown) {
                shell::vsync();
                shell::hide(s.hwnd);
                soft_shown = false;
                s.full = None;
            }
        }
        d.presented();
    }
    d.finish();
    Ok(())
}
