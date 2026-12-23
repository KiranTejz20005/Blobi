//! winit + wgpu + glyphon. DX12 through a DirectComposition visual (the only
//! wgpu presentation path with premultiplied alpha on Windows); --vulkan tries
//! the Vulkan backend instead. MemoryHints::MemoryUsage is on.
#![windows_subsystem = "windows"]
use common::{shell, Align, Args, Driver, Frame, Scene, WIN_H, WIN_W};
use glyphon::{
    Attrs, Buffer, Cache, Color, ColorMode, Family, FontSystem, Metrics, Resolution, Shaping, SwashCache, TextArea,
    TextAtlas, TextBounds, TextRenderer, Viewport, Weight, Wrap,
};
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::platform::windows::WindowAttributesExtWindows;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowId, WindowLevel};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Shape {
    rect: [f32; 4],
    color: [f32; 4],
    param: [f32; 4],
}

fn rgba(rgb: u32, a: f32) -> [f32; 4] {
    let c = |s: u32| ((rgb >> s) & 0xFF) as f32 / 255.0;
    [c(16), c(8), c(0), a]
}

struct Gfx {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipe: wgpu::RenderPipeline,
    bind: wgpu::BindGroup,
    vbuf: wgpu::Buffer,
    fonts: FontSystem,
    swash: SwashCache,
    viewport: Viewport,
    atlas: TextAtlas,
    text: TextRenderer,
    bufs: Vec<Buffer>,
    scene: Scene,
    window: Arc<Window>,
}

fn shape(fonts: &mut FontSystem, s: &str, size: f32, semibold: bool, align: Align, w: f32) -> Buffer {
    let mut b = Buffer::new_empty(Metrics::new(size, size * 1.33));
    let wt = if semibold { Weight::SEMIBOLD } else { Weight::NORMAL };
    b.set_wrap(Wrap::None);
    b.set_size(Some(w), None);
    let al = (align == Align::Center).then_some(glyphon::cosmic_text::Align::Center);
    b.set_text(s, &Attrs::new().family(Family::Name("Segoe UI")).weight(wt), Shaping::Advanced, al);
    b.shape_until_scroll(fonts, false);
    b
}

impl Gfx {
    fn new(window: Arc<Window>, vulkan: bool) -> Gfx {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = if vulkan { wgpu::Backends::VULKAN } else { wgpu::Backends::DX12 };
        desc.backend_options.dx12.presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
        let instance = wgpu::Instance::new(desc);
        let surface = instance.create_surface(window.clone()).expect("surface");
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .expect("adapter");
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        }))
        .expect("device");
        let caps = surface.get_capabilities(&adapter);
        let alpha = caps
            .alpha_modes
            .iter()
            .copied()
            .find(|m| *m == wgpu::CompositeAlphaMode::PreMultiplied)
            .unwrap_or(caps.alpha_modes[0]);
        eprintln!("alpha modes {:?}", caps.alpha_modes);
        let format = wgpu::TextureFormat::Bgra8Unorm;
        surface.configure(
            &device,
            &wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format,
                width: WIN_W,
                height: WIN_H,
                present_mode: wgpu::PresentMode::Fifo,
                alpha_mode: alpha,
                view_formats: vec![],
                desired_maximum_frame_latency: 1,
                color_space: wgpu::SurfaceColorSpace::Auto,
            },
        );
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: 256, height: 256, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            tex.as_image_copy(),
            &common::image_rgba(),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(1024), rows_per_image: None },
            tex.size(),
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            min_filter: wgpu::FilterMode::Linear,
            mag_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let module = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));
        let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 48,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4],
                })],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipe.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&tex.create_view(&Default::default())),
                },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        let vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 64 * 48,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut db = glyphon::fontdb::Database::new();
        for f in ["segoeui.ttf", "seguisb.ttf"] {
            db.load_font_file(format!("C:\\Windows\\Fonts\\{f}")).expect(f);
        }
        let fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
        let cache = Cache::new(&device);
        let viewport = Viewport::new(&device, &cache);
        let mut atlas = TextAtlas::with_color_mode(&device, &queue, &cache, format, ColorMode::Web);
        let text = TextRenderer::new(&mut atlas, &device, Default::default(), None);
        Gfx {
            surface, device, queue, pipe, bind, vbuf, fonts, swash: SwashCache::new(), viewport, atlas, text,
            bufs: vec![], scene: common::scene(), window,
        }
    }

    fn draw(&mut self, f: Frame) -> Option<wgpu::SurfaceTexture> {
        let mut v = vec![Shape {
            rect: [f.x, 0.0, f.w, f.h],
            color: rgba(common::BODY_RGB, 1.0),
            param: [0.0, f.r, 0.0, 0.0],
        }];
        if f.content > 0.0 {
            if self.bufs.is_empty() {
                let fonts = &mut self.fonts;
                self.bufs =
                    self.scene.texts.iter().map(|t| shape(fonts, &t.s, t.size, t.semibold, t.align, t.w)).collect();
            }
            for c in &self.scene.cards {
                v.push(Shape { rect: [c.x, c.y, c.w, c.h], color: rgba(c.rgb, f.content), param: [0.0, c.r, 0.0, 0.0] });
            }
            let (x, y, w, h) = self.scene.image;
            v.push(Shape { rect: [x, y, w, h], color: [1.0, 1.0, 1.0, f.content], param: [2.0, 0.0, 0.0, 0.0] });
            for r in &self.scene.rings {
                let e = r.r + r.thick / 2.0;
                let rect = [r.cx - e, r.cy - e, 2.0 * e, 2.0 * e];
                v.push(Shape { rect, color: rgba(common::TRACK_RGB, f.content), param: [1.0, r.r, r.thick, 1.0] });
                v.push(Shape { rect, color: rgba(r.rgb, f.content), param: [1.0, r.r, r.thick, r.frac] });
            }
        }
        self.queue.write_buffer(&self.vbuf, 0, bytemuck::cast_slice(&v));
        let bounds = TextBounds {
            left: f.x as i32,
            top: 0,
            right: (f.x + f.w) as i32,
            bottom: f.h as i32,
        };
        let color = |rgb: u32, a: f32| Color::rgba((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, (a * 255.0) as u8);
        let clock = (f.clock > 0.0)
            .then(|| shape(&mut self.fonts, &common::clock_string(), 13.0, true, Align::Center, 200.0));
        let mut areas = Vec::with_capacity(41);
        if let Some(b) = &clock {
            areas.push(TextArea {
                buffer: b, left: WIN_W as f32 / 2.0 - 100.0, top: 6.0, scale: 1.0, bounds,
                default_color: color(0xFFFFFF, f.clock), custom_glyphs: &[],
            });
        }
        if f.content > 0.0 {
            for (t, b) in self.scene.texts.iter().zip(&self.bufs) {
                areas.push(TextArea {
                    buffer: b, left: t.x, top: t.y, scale: 1.0, bounds,
                    default_color: color(t.rgb, f.content), custom_glyphs: &[],
                });
            }
        }
        self.viewport.update(&self.queue, Resolution { width: WIN_W, height: WIN_H });
        self.text
            .prepare(&self.device, &self.queue, &mut self.fonts, &mut self.atlas, &self.viewport, areas, &mut self.swash)
            .expect("text prepare");
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            _ => return None,
        };
        let view = frame.texture.create_view(&Default::default());
        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipe);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.set_vertex_buffer(0, self.vbuf.slice(..));
            pass.draw(0..4, 0..1);
            let x = f.x.max(0.0) as u32;
            let (w, h) = ((f.w as u32).min(WIN_W - x), (f.h as u32).min(WIN_H));
            pass.set_scissor_rect(x, 0, w, h);
            pass.draw(0..4, 1..v.len() as u32);
            self.text.render(&self.atlas, &self.viewport, &mut pass).expect("text render");
        }
        self.queue.submit(Some(enc.finish()));
        Some(frame)
    }
}

struct App {
    d: Driver,
    g: Option<Gfx>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.g.is_some() {
            return;
        }
        let (x, y) = common::window_pos();
        let attrs = Window::default_attributes()
            .with_title("blobi ui bench")
            .with_inner_size(PhysicalSize::new(WIN_W, WIN_H))
            .with_position(PhysicalPosition::new(x, y))
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_visible(false)
            .with_active(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_skip_taskbar(true)
            .with_no_redirection_bitmap(true);
        let w = Arc::new(el.create_window(attrs).expect("window"));
        let _ = w.set_cursor_hittest(false);
        let g = Gfx::new(w.clone(), self.d.has("--vulkan"));
        if let Ok(RawWindowHandle::Win32(h)) = w.window_handle().map(|h| h.as_raw()) {
            shell::harden(h.hwnd.get() as _, true);
        }
        w.set_visible(true);
        w.request_redraw();
        self.g = Some(g);
    }
    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        let Some(g) = self.g.as_mut() else { return };
        if matches!(e, WindowEvent::RedrawRequested) && !self.d.done() {
            let f = self.d.frame();
            if let Some(t) = g.draw(f) {
                g.window.pre_present_notify();
                g.queue.present(t);
                g.atlas.trim();
                self.d.presented();
            }
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let Some(g) = &self.g else { return };
        if self.d.tick() {
            g.window.request_redraw();
        }
        if self.d.done() {
            return el.exit();
        }
        el.set_control_flow(ControlFlow::WaitUntil(Instant::now() + self.d.wait_hint()));
    }
}

fn main() {
    let d = Driver::new(Args::parse());
    let el = EventLoop::new().expect("event loop");
    let mut app = App { d, g: None };
    el.run_app(&mut app).expect("run");
    app.d.finish();
}
