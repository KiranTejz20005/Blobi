//! The graphics device, the windows it presents to, and an off-screen target for tests.
use super::image::Pixels;
use super::{Canvas, Gfx};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use windows::core::{Error, Interface, Result};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HMODULE, HWND};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Driver {
    /// The graphics card, or Windows' software renderer when there is none.
    Auto,
    /// Always software: slower, but the same everywhere.
    Software,
}

pub struct Device {
    /// Tells uploads made for one device from those of the next.
    pub(crate) id: u64,
    d3d: ID3D11Device,
    imm: ID3D11DeviceContext,
    /// The graphics card, rather than software.
    card: bool,
    dxgi: IDXGIDevice3,
    d2d: ID2D1Device,
    params: IDWriteRenderingParams2,
    /// Contexts for recording groups, one per nesting depth in use.
    spare: RefCell<Vec<ID2D1DeviceContext>>,
    pub(crate) brush: ID2D1SolidColorBrush,
    /// By their ends and stops, as bits.
    pub(crate) gradients: RefCell<HashMap<Vec<u32>, ID2D1Brush>>,
}

thread_local! {
    static NEXT: Cell<u64> = const { Cell::new(1) };
}

fn format() -> D2D1_PIXEL_FORMAT {
    D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }
}

/// The slow half of making a device: loading the driver. Done on another thread, so that nothing on
/// screen waits for it.
pub struct Driving {
    d3d: ID3D11Device,
    imm: ID3D11DeviceContext,
}
// SAFETY: a D3D11 device made without SINGLETHREADED may be used from any thread, and its immediate
// context from one at a time: this owns the only references and is moved, never shared.
unsafe impl Send for Driving {}

impl Driving {
    pub fn new(driver: Driver) -> Result<Driving> {
        let make = |kind| {
            let (mut dev, mut imm) = (None, None);
            // SAFETY: out pointers are to locals; no software module is passed.
            unsafe {
                D3D11CreateDevice(
                    None,
                    kind,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS,
                    Some(&[D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_10_0]),
                    D3D11_SDK_VERSION,
                    Some(&mut dev),
                    None,
                    Some(&mut imm),
                )?;
            }
            Ok::<_, Error>(Driving { d3d: dev.unwrap(), imm: imm.unwrap() })
        };
        match driver {
            Driver::Auto => make(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| make(D3D_DRIVER_TYPE_WARP)),
            Driver::Software => make(D3D_DRIVER_TYPE_WARP),
        }
    }
}

impl Device {
    pub fn new(gfx: &Gfx, driver: Driver) -> Result<Rc<Device>> {
        Device::on(gfx, Driving::new(driver)?)
    }

    pub fn on(gfx: &Gfx, Driving { d3d, imm }: Driving) -> Result<Rc<Device>> {
        let dxgi: IDXGIDevice3 = d3d.cast()?;
        // SAFETY: COM calls on objects made above, on this thread.
        unsafe {
            dxgi.SetMaximumFrameLatency(AHEAD)?;
            let d2d = gfx.d2d.CreateDevice(&dxgi)?;
            // Close to how Skia blends greyscale text on Windows: contrast 0.5 and a mild gamma.
            let factory: IDWriteFactory2 = gfx.dwrite.cast()?;
            let params = factory.CreateCustomRenderingParams(1.4, 0.0, 0.5, 0.0, DWRITE_PIXEL_GEOMETRY_FLAT, DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC, DWRITE_GRID_FIT_MODE_DISABLED)?;
            let ctx = d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let brush = ctx.CreateSolidColorBrush(&D2D1_COLOR_F::default(), None)?;
            let id = NEXT.with(|n| n.replace(n.get() + 1));
            // Windows' software renderer says so of itself.
            let card = dxgi.GetAdapter()?.cast::<IDXGIAdapter1>()?.GetDesc1()?.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0;
            let device = Device { id, card, d3d, imm, dxgi, d2d, params, spare: RefCell::new(vec![]), brush, gradients: RefCell::default() };
            device.give_back(ctx);
            Ok(Rc::new(device))
        }
    }

    pub(crate) fn context(&self) -> Result<ID2D1DeviceContext> {
        if let Some(c) = self.spare.borrow_mut().pop() {
            return Ok(c);
        }
        // SAFETY: a context made and used on this thread.
        unsafe {
            let c = self.d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            self.prepare(&c);
            Ok(c)
        }
    }
    fn prepare(&self, c: &ID2D1DeviceContext) {
        // SAFETY: plain state setters.
        unsafe {
            c.SetDpi(96.0, 96.0);
            c.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            c.SetTextRenderingParams(&self.params);
        }
    }
    pub(crate) fn give_back(&self, c: ID2D1DeviceContext) {
        self.prepare(&c);
        self.spare.borrow_mut().push(c);
    }

    pub fn is_card(&self) -> bool {
        self.card
    }

    /// Whether the card was reset, unplugged or updated: everything on it is gone.
    pub fn lost(&self) -> bool {
        // SAFETY: no pointers.
        unsafe { self.d3d.GetDeviceRemovedReason() }.is_err()
    }

    /// Draws one of everything where nobody sees it. The first use of each kind of drawing makes the
    /// driver prepare for it, which takes longer than a frame may.
    pub fn rehearse(self: &Rc<Device>, gfx: &Gfx) -> Result<()> {
        Target::new(self, 512, 256)?.paint(gfx, 1.0, true, |c| c.rehearse())
    }

    /// Gives memory back while nothing is moving.
    pub fn trim(&self) {
        // SAFETY: called between frames, with nothing being drawn.
        unsafe {
            self.imm.ClearState();
            self.imm.Flush();
            self.d2d.ClearResources(0);
            self.dxgi.Trim();
        }
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: the last user of these objects is letting go of them.
        unsafe {
            self.imm.ClearState();
            self.imm.Flush();
            self.dxgi.Trim();
        }
    }
}

/// Puts pictures on windows. It belongs to no graphics device, so what a window shows can come from
/// one device now and from another at the next frame.
pub struct Composer(IDCompositionDesktopDevice);

impl Composer {
    pub fn new() -> Result<Composer> {
        // SAFETY: no rendering device is needed for showing swap chains, which is all this does.
        Ok(Composer(unsafe { DCompositionCreateDevice2(None)? }))
    }
    /// The place in a window where pictures are shown. The window must be one of this thread's.
    pub fn mount(&self, hwnd: HWND) -> Result<Mount> {
        // SAFETY: COM calls on objects made here.
        unsafe {
            let target = self.0.CreateTargetForHwnd(hwnd, true)?;
            let visual = self.0.CreateVisual()?;
            target.SetRoot(&visual)?;
            Ok(Mount { dcomp: self.0.clone(), _target: target, visual })
        }
    }
}

pub struct Mount {
    dcomp: IDCompositionDesktopDevice,
    _target: IDCompositionTarget,
    visual: IDCompositionVisual2,
}

impl Mount {
    /// Shows what this target has been painted with from here on; None for nothing.
    pub fn show(&self, target: Option<&Target>) -> Result<()> {
        // SAFETY: COM calls on live objects.
        unsafe {
            match target {
                Some(t) => {
                    self.visual.SetOffsetX2(t.left as f32)?;
                    self.visual.SetContent(&t.chain)?
                }
                None => self.visual.SetContent(None)?,
            }
            self.dcomp.Commit()
        }
    }
}

/// The frames of one window on one device.
pub struct Target {
    device: Rc<Device>,
    ctx: ID2D1DeviceContext,
    chain: IDXGISwapChain2,
    bitmap: Option<ID2D1Bitmap1>,
    ready: HANDLE,
    /// The window's pixels from here on, for a target that is only a part of it.
    pub left: i32,
    pub width: u32,
    pub height: u32,
}

/// How many frames may be on their way to the screen. With one, drawing would have to fit between two
/// refreshes together with everything Windows does with it, or every other refresh would be missed.
const AHEAD: u32 = 2;
const FLAGS: DXGI_SWAP_CHAIN_FLAG = DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT;

impl Target {
    pub fn new(device: &Rc<Device>, width: u32, height: u32) -> Result<Target> {
        // SAFETY: COM calls on objects made here; the handle is closed once, in `drop`.
        unsafe {
            let factory: IDXGIFactory2 = device.dxgi.GetAdapter()?.GetParent()?;
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: width.max(1),
                Height: height.max(1),
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: AHEAD + 1,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: FLAGS.0 as u32,
                ..Default::default()
            };
            let chain: IDXGISwapChain2 = factory.CreateSwapChainForComposition(&device.d3d, &desc, None)?.cast()?;
            chain.SetMaximumFrameLatency(AHEAD)?;
            let ctx = device.d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            device.prepare(&ctx);
            let bitmap = Some(back_buffer(&ctx, &chain)?);
            let ready = chain.GetFrameLatencyWaitableObject();
            Ok(Target { device: device.clone(), ctx, chain, bitmap, ready, left: 0, width, height })
        }
    }

    pub fn device(&self) -> &Rc<Device> {
        &self.device
    }
    /// Signalled once for each frame there is room for. Wait for it before painting.
    pub fn ready(&self) -> HANDLE {
        self.ready
    }

    pub fn resize(&mut self, width: u32, height: u32) -> Result<()> {
        if (width, height) == (self.width, self.height) {
            return Ok(());
        }
        // SAFETY: every reference to the old buffers is dropped before they are resized.
        unsafe {
            self.ctx.SetTarget(None);
            self.bitmap = None;
            self.device.imm.ClearState();
            self.device.imm.Flush();
            self.chain.ResizeBuffers(0, width.max(1), height.max(1), DXGI_FORMAT_UNKNOWN, FLAGS)?;
            self.bitmap = Some(back_buffer(&self.ctx, &self.chain)?);
        }
        (self.width, self.height) = (width, height);
        Ok(())
    }

    /// Paints one frame and hands it over for the next refresh. `late`: the one before has not been
    /// taken, so this goes in its place rather than waiting behind it.
    pub fn paint(&self, gfx: &Gfx, scale: f32, late: bool, f: impl FnOnce(&mut Canvas)) -> Result<()> {
        // SAFETY: begin and end are paired; the canvas does not outlive them.
        unsafe {
            self.ctx.BeginDraw();
            self.ctx.Clear(None);
            f(&mut Canvas::new(self.ctx.clone(), &self.device, gfx, scale).from(self.left));
            self.ctx.EndDraw(None, None)?;
            self.chain.Present(!late as u32, DXGI_PRESENT(0)).ok()
        }
    }
}

impl Drop for Target {
    fn drop(&mut self) {
        // SAFETY: nothing waits on the handle any more; the buffers are let go of before the chain.
        unsafe {
            self.ctx.SetTarget(None);
            let _ = CloseHandle(self.ready);
        }
    }
}

unsafe fn back_buffer(ctx: &ID2D1DeviceContext, chain: &IDXGISwapChain2) -> Result<ID2D1Bitmap1> {
    let surface: IDXGISurface = chain.GetBuffer(0)?;
    let props = D2D1_BITMAP_PROPERTIES1 { pixelFormat: format(), dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, ..Default::default() };
    let bitmap = ctx.CreateBitmapFromDxgiSurface(&surface, Some(&props))?;
    ctx.SetTarget(&bitmap);
    Ok(bitmap)
}

/// Paints into memory instead of a window.
pub struct Offscreen;

impl Offscreen {
    pub fn render(device: &Rc<Device>, gfx: &Gfx, width: u32, height: u32, scale: f32, f: impl FnOnce(&mut Canvas)) -> Result<Pixels> {
        let size = D2D_SIZE_U { width, height };
        let props = |options| D2D1_BITMAP_PROPERTIES1 { pixelFormat: format(), dpiX: 96.0, dpiY: 96.0, bitmapOptions: options, ..Default::default() };
        // SAFETY: the mapped rows are read only while mapped, within pitch * height.
        unsafe {
            let ctx = device.d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            device.prepare(&ctx);
            let target = ctx.CreateBitmap(size, None, 0, &props(D2D1_BITMAP_OPTIONS_TARGET))?;
            ctx.SetTarget(&target);
            ctx.BeginDraw();
            ctx.Clear(None);
            f(&mut Canvas::new(ctx.clone(), device, gfx, scale));
            ctx.EndDraw(None, None)?;
            let read = ctx.CreateBitmap(size, None, 0, &props(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW))?;
            read.CopyFromBitmap(None, &target, None)?;
            let map = read.Map(D2D1_MAP_OPTIONS_READ)?;
            let mut data = Vec::with_capacity((width * height * 4) as usize);
            for y in 0..height {
                data.extend_from_slice(std::slice::from_raw_parts(map.bits.add((y * map.pitch) as usize), (width * 4) as usize));
            }
            read.Unmap()?;
            Ok(Pixels { width, height, data })
        }
    }
}
