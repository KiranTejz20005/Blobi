//! eframe (egui) with the glow (OpenGL) renderer.
//! egui has no "presented" hook, so a frame counts as presented when the next
//! pass starts, i.e. after the vsynced swap returned.
#![windows_subsystem = "windows"]
use common::{shell, Align, Args, Driver, Frame as Geo, Scene, WIN_H, WIN_W};
use eframe::egui::{self, *};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::Arc;
use std::time::Duration;

struct App {
    d: Driver,
    scene: Scene,
    image: Option<TextureHandle>,
    galleys: Vec<Arc<Galley>>,
    geo: Option<Geo>,
    pending: bool,
    hardened: bool,
}

fn col(rgb: u32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, (a * 255.0).round() as u8)
}
fn font(size: f32, semibold: bool) -> FontId {
    FontId::new(size, if semibold { FontFamily::Name("semi".into()) } else { FontFamily::Proportional })
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        if !self.hardened {
            if let Ok(RawWindowHandle::Win32(h)) = frame.window_handle().map(|h| h.as_raw()) {
                shell::harden(h.hwnd.get() as _, false);
            }
            self.hardened = true;
        }
        if std::mem::take(&mut self.pending) {
            self.d.presented();
        }
        let ctx = ui.ctx().clone();
        let due = self.d.tick();
        if self.d.done() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        let first = self.geo.is_none();
        if due || first {
            self.geo = Some(self.d.frame());
            self.pending = true;
        }
        self.paint(&ctx, self.geo.unwrap());
        if self.pending {
            self.d.rendered();
        }
        // One extra pass after the first frame so its present is observed.
        match self.d.wait_hint() {
            _ if first => ctx.request_repaint(),
            Duration::ZERO => ctx.request_repaint(),
            d => ctx.request_repaint_after(d + Duration::from_millis(1)),
        }
    }
}

impl App {
    fn paint(&mut self, ctx: &Context, f: Geo) {
        let p = ctx.layer_painter(LayerId::background());
        let body = Rect::from_min_size(pos2(f.x, 0.0), vec2(f.w, f.h));
        p.rect_filled(body, f.r, col(common::BODY_RGB, 1.0));
        if f.clock > 0.0 {
            let pos = pos2(WIN_W as f32 / 2.0, 6.0);
            p.text(pos, Align2::CENTER_TOP, common::clock_string(), font(13.0, true), col(0xFFFFFF, f.clock));
        }
        if f.content <= 0.0 {
            return;
        }
        let p = p.with_clip_rect(body);
        if self.galleys.is_empty() {
            self.galleys = self
                .scene
                .texts
                .iter()
                .map(|t| p.layout_no_wrap(t.s.clone(), font(t.size, t.semibold), Color32::PLACEHOLDER))
                .collect();
        }
        let image = self.image.get_or_insert_with(|| {
            let px = ColorImage::from_rgba_unmultiplied([256, 256], &common::image_rgba());
            ctx.load_texture("img", px, TextureOptions::LINEAR)
        });
        for c in &self.scene.cards {
            p.rect_filled(Rect::from_min_size(pos2(c.x, c.y), vec2(c.w, c.h)), c.r, col(c.rgb, f.content));
        }
        let (x, y, w, h) = self.scene.image;
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        p.image(image.id(), Rect::from_min_size(pos2(x, y), vec2(w, h)), uv, col(0xFFFFFF, f.content));
        for r in &self.scene.rings {
            p.circle_stroke(pos2(r.cx, r.cy), r.r, Stroke::new(r.thick, col(common::TRACK_RGB, f.content)));
            let n = 48;
            let pts: Vec<Pos2> = (0..=n)
                .map(|i| {
                    let (s, c) = (r.frac * std::f32::consts::TAU * i as f32 / n as f32).sin_cos();
                    pos2(r.cx + r.r * s, r.cy - r.r * c)
                })
                .collect();
            p.circle_filled(pts[0], r.thick / 2.0, col(r.rgb, f.content));
            p.circle_filled(pts[n], r.thick / 2.0, col(r.rgb, f.content));
            p.add(Shape::line(pts, Stroke::new(r.thick, col(r.rgb, f.content))));
        }
        for (t, g) in self.scene.texts.iter().zip(&self.galleys) {
            let dx = if t.align == Align::Center { (t.w - g.size().x) / 2.0 } else { 0.0 };
            p.galley_with_override_text_color(pos2(t.x + dx, t.y), g.clone(), col(t.rgb, f.content));
        }
    }
}

fn main() {
    let d = Driver::new(Args::parse());
    let (x, y) = common::window_pos();
    let vp = ViewportBuilder::default()
        .with_title("blobi ui bench")
        .with_inner_size([WIN_W as f32, WIN_H as f32])
        .with_position([x as f32, y as f32])
        .with_decorations(false)
        .with_resizable(false)
        .with_transparent(true)
        .with_has_shadow(false)
        .with_always_on_top()
        .with_active(false)
        .with_taskbar(false);
    let opts = eframe::NativeOptions { viewport: vp, renderer: eframe::Renderer::Glow, ..Default::default() };
    // The app is consumed by eframe; get the driver back through this slot.
    let slot = Arc::new(std::sync::Mutex::new(None::<App>));
    struct Shared(Arc<std::sync::Mutex<Option<App>>>);
    impl eframe::App for Shared {
        fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
            [0.0; 4]
        }
        fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
            self.0.lock().unwrap().as_mut().unwrap().ui(ui, frame)
        }
    }
    *slot.lock().unwrap() = Some(App {
        d, scene: common::scene(), image: None, galleys: vec![], geo: None, pending: false, hardened: false,
    });
    let s2 = slot.clone();
    eframe::run_native(
        "blobi ui bench",
        opts,
        Box::new(move |cc| {
            let mut fonts = FontDefinitions::empty();
            for (name, file, fam) in [
                ("ui", "segoeui.ttf", FontFamily::Proportional),
                ("semi", "seguisb.ttf", FontFamily::Name("semi".into())),
            ] {
                let bytes = std::fs::read(format!("C:\\Windows\\Fonts\\{file}")).expect(file);
                fonts.font_data.insert(name.into(), Arc::new(FontData::from_owned(bytes)));
                fonts.families.insert(fam, vec![name.into()]);
            }
            fonts.families.insert(FontFamily::Monospace, vec!["ui".into()]);
            cc.egui_ctx.set_fonts(fonts);
            Ok(Box::new(Shared(s2)))
        }),
    )
    .expect("eframe");
    slot.lock().unwrap().as_mut().unwrap().d.finish();
}
