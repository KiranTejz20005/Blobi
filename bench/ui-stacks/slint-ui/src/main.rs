//! Slint, three ways:
//!   (default)   software renderer hosted in our own layered window
//!   --winit-sw  software renderer through the stock winit backend
//!   --winit-gl  FemtoVG (OpenGL) renderer through the stock winit backend
#![windows_subsystem = "windows"]
use common::shell::{self, Ulw};
use common::{Align, Args, Driver, Frame, WIN_H, WIN_W};
use slint::platform::software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType, TargetPixel};
use slint::platform::{Platform, PlatformError, WindowAdapter};
use slint::{Color, ComponentHandle, Image, ModelRc, PhysicalPosition, PhysicalSize, SharedPixelBuffer, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

slint::slint! {
    struct CardD { x: length, y: length, w: length, h: length, r: length, c: color }
    struct TextD { x: length, y: length, w: length, size: length, weight: int, c: color, center: bool, s: string }
    struct RingD { x: length, y: length, d: length, thick: length, c: color, cmd: string }

    export component Ui inherits Window {
        in property <length> bx; in property <length> bw; in property <length> bh; in property <length> br;
        in property <float> content; in property <float> clock-a;
        in property <string> clock;
        in property <[CardD]> cards; in property <[TextD]> texts; in property <[RingD]> rings;
        in property <image> img;
        in property <length> ix; in property <length> iy; in property <length> iw;
        in property <color> track;
        no-frame: true;
        always-on-top: true;
        background: transparent;
        default-font-family: "Segoe UI";
        width: 800px;
        height: 450px;
        Rectangle {
            x: root.bx; y: 0; width: root.bw; height: root.bh;
            border-radius: root.br; background: #0B0B0D; clip: false;
        }
        if root.clock-a > 0: Text {
            x: 300px; y: 6px; width: 200px; horizontal-alignment: center;
            text: root.clock; font-size: 13px; font-weight: 600; color: white.with-alpha(root.clock-a);
        }
        if root.content > 0: Rectangle {
            x: root.bx; y: 0; width: root.bw; height: root.bh; clip: true;
            Rectangle {
                x: -root.bx; y: 0; width: 800px; height: 450px;
                for c in root.cards: Rectangle {
                    x: c.x; y: c.y; width: c.w; height: c.h; border-radius: c.r; background: c.c.with-alpha(root.content);
                }
                Image { x: root.ix; y: root.iy; width: root.iw; height: root.iw; source: root.img; opacity: root.content; }
                for r in root.rings: Rectangle {
                    x: r.x; y: r.y; width: r.d; height: r.d;
                    Rectangle {
                        width: 100%; height: 100%; border-radius: r.d / 2;
                        border-width: r.thick; border-color: root.track.with-alpha(root.content);
                    }
                    Path {
                        width: 100%; height: 100%; viewbox-width: r.d / 1px; viewbox-height: r.d / 1px;
                        commands: r.cmd; stroke: r.c.with-alpha(root.content); stroke-width: r.thick;
                        stroke-line-cap: round;
                    }
                }
                for t in root.texts: Text {
                    x: t.x; y: t.y; width: t.w; text: t.s; font-size: t.size; font-weight: t.weight;
                    color: t.c.with-alpha(root.content); wrap: no-wrap;
                    horizontal-alignment: t.center ? center : left;
                }
            }
        }
    }
}

fn color(rgb: u32) -> Color {
    Color::from_argb_encoded(0xFF00_0000 | rgb)
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

/// Static scene content, set on the first open.
fn fill(ui: &Ui) {
    let s = common::scene();
    ui.set_cards(model(s.cards.iter().map(|c| CardD { x: c.x, y: c.y, w: c.w, h: c.h, r: c.r, c: color(c.rgb) }).collect()));
    ui.set_texts(model(
        s.texts
            .iter()
            .map(|t| TextD {
                x: t.x, y: t.y, w: t.w, size: t.size, weight: if t.semibold { 600 } else { 400 },
                c: color(t.rgb), center: t.align == Align::Center, s: t.s.as_str().into(),
            })
            .collect(),
    ));
    ui.set_rings(model(
        s.rings
            .iter()
            .map(|r| {
                let e = r.r + r.thick / 2.0;
                let (sn, cs) = (r.frac * std::f32::consts::TAU).sin_cos();
                let large = (r.frac > 0.5) as u8;
                let cmd = format!("M {e} {} A {} {} 0 {large} 1 {} {}", e - r.r, r.r, r.r, e + r.r * sn, e - r.r * cs);
                RingD { x: r.cx - e, y: r.cy - e, d: 2.0 * e, thick: r.thick, c: color(r.rgb), cmd: cmd.into() }
            })
            .collect(),
    ));
    ui.set_img(Image::from_rgba8(SharedPixelBuffer::clone_from_slice(&common::image_rgba(), 256, 256)));
    ui.set_ix(s.image.0);
    ui.set_iy(s.image.1);
    ui.set_iw(s.image.2);
    ui.set_track(color(common::TRACK_RGB));
}

fn apply(ui: &Ui, f: Frame, ox: f32, filled: &mut bool) {
    if f.content > 0.0 && !*filled {
        fill(ui);
        *filled = true;
    }
    ui.set_bx(f.x - ox);
    ui.set_bw(f.w);
    ui.set_bh(f.h);
    ui.set_br(f.r);
    ui.set_content(f.content);
    ui.set_clock_a(f.clock);
    if f.clock > 0.0 {
        ui.set_clock(common::clock_string().as_str().into());
    }
}

// --------------------------------------------- software renderer, own window

#[repr(C)]
#[derive(Clone, Copy)]
struct Bgra([u8; 4]);

impl TargetPixel for Bgra {
    fn blend(&mut self, c: PremultipliedRgbaColor) {
        let k = 255 - c.alpha as u16;
        let m = |d: u8, s: u8| (s as u16 + (d as u16 * k + 127) / 255).min(255) as u8;
        let d = self.0;
        self.0 = [m(d[0], c.blue), m(d[1], c.green), m(d[2], c.red), m(d[3], c.alpha)];
    }
    fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Bgra([b, g, r, 255])
    }
    fn background() -> Self {
        Bgra([0; 4])
    }
}

struct Host {
    win: Rc<MinimalSoftwareWindow>,
    t0: Instant,
}
impl Platform for Host {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.win.clone())
    }
    fn duration_since_start(&self) -> core::time::Duration {
        self.t0.elapsed()
    }
}

fn run_layered(mut d: Driver) {
    shell::dpi_aware();
    let win = MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer);
    slint::platform::set_platform(Box::new(Host { win: win.clone(), t0: Instant::now() })).expect("platform");
    let ui = Ui::new().expect("ui");
    win.set_size(PhysicalSize::new(WIN_W, WIN_H));
    ui.show().expect("show");
    let hwnd = shell::create_window(false);
    // One full-size surface: the partial renderer keeps idle frames cheap.
    let mut surf = Ulw::new(WIN_W as i32, WIN_H as i32);
    let (mut shown, mut filled) = (false, false);
    while !d.done() {
        shell::pump(d.wait_hint(), &[]);
        if !d.tick() {
            continue;
        }
        let f = d.frame();
        apply(&ui, f, 0.0, &mut filled);
        slint::platform::update_timers_and_animations();
        win.request_redraw();
        win.draw_if_needed(|r| {
            let px = surf.pixels();
            // SAFETY: Bgra is a 4-byte, align-1 POD, so the cast keeps bounds.
            let px = unsafe { std::slice::from_raw_parts_mut(px.as_mut_ptr() as *mut Bgra, px.len() / 4) };
            r.render(px, WIN_W as usize);
        });
        d.rendered();
        surf.present(hwnd, 0);
        d.work_done();
        if !shown {
            shell::show(hwnd);
            shown = true;
        }
        if d.animating() {
            shell::vsync();
        }
        d.presented();
    }
    d.finish();
}

// ------------------------------------------------------- stock winit backend

/// Frames are driven from winit's RedrawRequested, which Slint handles right
/// after this callback; a frame counts as presented when the next one starts.
struct Run {
    d: Driver,
    ui: slint::Weak<Ui>,
    filled: bool,
    pending: bool,
    first: bool,
}

impl Run {
    fn redraw(&mut self) {
        if std::mem::take(&mut self.pending) {
            self.d.presented();
        }
        let due = self.d.tick();
        if self.d.done() {
            let _ = slint::quit_event_loop();
            return;
        }
        let ui = self.ui.unwrap();
        if due {
            let f = self.d.frame();
            apply(&ui, f, 0.0, &mut self.filled);
            self.pending = true;
        }
        let first = std::mem::take(&mut self.first);
        let wait = if first { Duration::ZERO } else { self.d.wait_hint() };
        let w = self.ui.clone();
        // Asking again from inside the handler would be swallowed: go through
        // the event loop.
        slint::Timer::single_shot(wait, move || {
            if let Some(u) = w.upgrade() {
                u.window().request_redraw();
            }
        });
    }
}

fn run_winit(d: Driver, renderer: &str) {
    use slint::winit_030::{winit, EventResult, WinitWindowAccessor};
    use winit::platform::windows::WindowAttributesExtWindows;
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name(renderer.into())
        .with_winit_window_attributes_hook(|a| {
            a.with_active(false).with_skip_taskbar(true).with_undecorated_shadow(false)
        })
        .select()
        .expect("backend");
    let ui = Ui::new().expect("ui");
    let (x, y) = common::window_pos();
    ui.window().set_position(PhysicalPosition::new(x, y));
    let run = Rc::new(RefCell::new(Run { d, ui: ui.as_weak(), filled: false, pending: false, first: true }));
    let (r2, mut hardened) = (run.clone(), false);
    let layered = renderer == "software";
    ui.window().on_winit_window_event(move |w, e| {
        if !hardened {
            hardened = true;
            w.with_winit_window(|w: &winit::window::Window| {
                if layered {
                    let _ = w.set_cursor_hittest(false);
                }
                if let Ok(RawWindowHandle::Win32(h)) = w.window_handle().map(|h| h.as_raw()) {
                    shell::harden(h.hwnd.get() as _, layered);
                }
            });
        }
        if matches!(e, winit::event::WindowEvent::RedrawRequested) {
            r2.borrow_mut().redraw();
        }
        EventResult::Propagate
    });
    ui.run().expect("run");
    run.borrow_mut().d.finish();
}

fn main() {
    let d = Driver::new(Args::parse());
    if d.has("--winit-sw") {
        run_winit(d, "software")
    } else if d.has("--winit-gl") {
        run_winit(d, "femtovg")
    } else {
        run_layered(d)
    }
}
