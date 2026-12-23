//! tiny-skia + cosmic-text (swash) + UpdateLayeredWindow.
//! Loads only Segoe UI regular and semibold; --system-fonts scans every
//! installed font instead, which is what glyph fallback would need.
#![windows_subsystem = "windows"]
use common::shell::{self, Ulw};
use common::{Align, Args, Driver, Frame, Scene, WIN_H, WIN_W};
use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent, Weight, Wrap};
use tiny_skia::*;

struct Ui {
    fonts: FontSystem,
    cache: SwashCache,
    scene: Scene,
    bufs: Vec<Buffer>,
    arcs: Vec<(Path, Path)>,
    image: Option<Pixmap>,
}

/// Surfaces are BGRA, tiny-skia writes RGBA: swap red and blue on the way in.
fn col(rgb: u32, a: f32) -> Color {
    let c = |s: u32| ((rgb >> s) & 0xFF) as f32 / 255.0;
    Color::from_rgba(c(0), c(8), c(16), a).unwrap()
}

fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
    const K: f32 = 0.552_284_8;
    let (k, rt, b) = (r * (1.0 - K), x + w, y + h);
    let mut p = PathBuilder::new();
    p.move_to(x + r, y);
    p.line_to(rt - r, y);
    p.cubic_to(rt - k, y, rt, y + k, rt, y + r);
    p.line_to(rt, b - r);
    p.cubic_to(rt, b - k, rt - k, b, rt - r, b);
    p.line_to(x + r, b);
    p.cubic_to(x + k, b, x, b - k, x, b - r);
    p.line_to(x, y + r);
    p.cubic_to(x, y + k, x + k, y, x + r, y);
    p.close();
    p.finish().unwrap()
}

fn arc(cx: f32, cy: f32, r: f32, frac: f32) -> Path {
    let n = (64.0 * frac).ceil().max(2.0);
    let mut p = PathBuilder::new();
    for i in 0..=n as u32 {
        let (s, c) = (frac * std::f32::consts::TAU * i as f32 / n).sin_cos();
        let (x, y) = (cx + r * s, cy - r * c);
        if i == 0 { p.move_to(x, y) } else { p.line_to(x, y) }
    }
    p.finish().unwrap()
}

impl Ui {
    fn new(system_fonts: bool) -> Ui {
        let fonts = if system_fonts {
            FontSystem::new()
        } else {
            let mut db = cosmic_text::fontdb::Database::new();
            for f in ["segoeui.ttf", "seguisb.ttf"] {
                db.load_font_file(format!("C:\\Windows\\Fonts\\{f}")).expect(f);
            }
            FontSystem::new_with_locale_and_db("en-US".into(), db)
        };
        Ui { fonts, cache: SwashCache::new(), scene: common::scene(), bufs: vec![], arcs: vec![], image: None }
    }

    fn shape(&mut self, s: &str, size: f32, semibold: bool, align: Align, w: f32) -> Buffer {
        let mut b = Buffer::new_empty(Metrics::new(size, size * 1.33));
        let wt = if semibold { Weight::SEMIBOLD } else { Weight::NORMAL };
        b.set_wrap(Wrap::None);
        b.set_size(Some(w), None);
        let al = (align == Align::Center).then_some(cosmic_text::Align::Center);
        b.set_text(s, &Attrs::new().family(Family::Name("Segoe UI")).weight(wt), Shaping::Advanced, al);
        b.shape_until_scroll(&mut self.fonts, false);
        b
    }

    fn ensure_open(&mut self) {
        if !self.bufs.is_empty() {
            return;
        }
        let texts = self.scene.texts.clone();
        self.bufs = texts.iter().map(|t| self.shape(&t.s, t.size, t.semibold, t.align, t.w)).collect();
        self.arcs = self.scene.rings.iter().map(|r| (arc(r.cx, r.cy, r.r, 1.0), arc(r.cx, r.cy, r.r, r.frac))).collect();
        let mut px = common::image_rgba();
        px.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
        self.image = Pixmap::from_vec(px, IntSize::from_wh(256, 256).unwrap());
    }

    fn draw(&mut self, px: &mut [u8], w: u32, h: u32, f: Frame, ox: f32) {
        px.fill(0);
        let mut pm = PixmapMut::from_bytes(px, w, h).unwrap();
        let mut paint = Paint { anti_alias: true, ..Default::default() };
        let id = Transform::identity();
        paint.set_color(col(common::BODY_RGB, 1.0));
        pm.fill_path(&rrect(f.x - ox, 0.0, f.w, f.h, f.r), &paint, FillRule::Winding, id, None);
        // The body rect, in pixels, clips everything inside it.
        let clip = ((f.x - ox) as i32, ((f.x - ox + f.w) as i32).min(w as i32), (f.h as i32).min(h as i32));
        if f.clock > 0.0 {
            let b = self.shape(&common::clock_string(), 13.0, true, Align::Center, 200.0);
            let pos = (WIN_W as f32 / 2.0 - 100.0 - ox, 6.0);
            text(pm.data_mut(), w, clip, &b, pos, 0xFFFFFF, f.clock, &mut self.fonts, &mut self.cache);
        }
        if f.content <= 0.0 {
            return;
        }
        self.ensure_open();
        // tiny-skia clips with a full-size mask only; painting into a cropped
        // height and testing x per card is much cheaper and gives this result.
        let ch = clip.2 as u32;
        let mut pm = PixmapMut::from_bytes(&mut pm.data_mut()[..(w * ch * 4) as usize], w, ch).unwrap();
        for c in &self.scene.cards {
            let x = c.x.max(clip.0 as f32);
            let cw = (c.x + c.w).min(clip.1 as f32) - x;
            if cw > 2.0 * c.r {
                paint.set_color(col(c.rgb, f.content));
                pm.fill_path(&rrect(x, c.y, cw, c.h, c.r), &paint, FillRule::Winding, id, None);
            }
        }
        let (x, y, iw, _) = self.scene.image;
        let ip = PixmapPaint { opacity: f.content, quality: FilterQuality::Bilinear, ..Default::default() };
        if x >= clip.0 as f32 {
            let t = Transform::from_scale(iw / 256.0, iw / 256.0).post_translate(x, y);
            pm.draw_pixmap(0, 0, self.image.as_ref().unwrap().as_ref(), &ip, t, None);
        }
        for (r, (track, a)) in self.scene.rings.iter().zip(&self.arcs) {
            if r.cx - r.r < clip.0 as f32 || r.cx + r.r > clip.1 as f32 {
                continue;
            }
            let st = Stroke { width: r.thick, line_cap: LineCap::Round, ..Default::default() };
            paint.set_color(col(common::TRACK_RGB, f.content));
            pm.stroke_path(track, &paint, &st, id, None);
            paint.set_color(col(r.rgb, f.content));
            pm.stroke_path(a, &paint, &st, id, None);
        }
        for (t, b) in self.scene.texts.iter().zip(&self.bufs) {
            text(pm.data_mut(), w, clip, b, (t.x, t.y), t.rgb, f.content, &mut self.fonts, &mut self.cache);
        }
    }
}

/// Blend cached glyph masks over premultiplied BGRA pixels.
#[allow(clippy::too_many_arguments)]
fn text(
    px: &mut [u8], w: u32, clip: (i32, i32, i32), b: &Buffer, pos: (f32, f32), rgb: u32, a: f32,
    fonts: &mut FontSystem, cache: &mut SwashCache,
) {
    let c = [rgb & 0xFF, (rgb >> 8) & 0xFF, (rgb >> 16) & 0xFF, 255];
    let alpha = (a * 256.0) as u32;
    for run in b.layout_runs() {
        for g in run.glyphs {
            let p = g.physical((pos.0, pos.1 + run.line_y), 1.0);
            let Some(img) = cache.get_image(fonts, p.cache_key) else { continue };
            if img.content != SwashContent::Mask {
                continue;
            }
            let (gx, gy) = (p.x + img.placement.left, p.y - img.placement.top);
            for (j, row) in img.data.chunks_exact(img.placement.width.max(1) as usize).enumerate() {
                let y = gy + j as i32;
                if y < 0 || y >= clip.2 {
                    continue;
                }
                for (i, m) in row.iter().enumerate() {
                    let x = gx + i as i32;
                    if *m == 0 || x < clip.0 || x >= clip.1 {
                        continue;
                    }
                    let m = *m as u32 * alpha / 256;
                    let o = ((y as u32 * w + x as u32) * 4) as usize;
                    for k in 0..4 {
                        let d = px[o + k] as u32;
                        px[o + k] = ((c[k] * m + d * (255 - m) + 127) / 255) as u8;
                    }
                }
            }
        }
    }
}

fn main() {
    let mut d = Driver::new(Args::parse());
    shell::dpi_aware();
    let mut ui = Ui::new(d.has("--system-fonts"));
    let hwnd = shell::create_window(false);
    let (mut pill, mut full): (Option<Ulw>, Option<Ulw>) = (None, None);
    let mut shown = false;
    while !d.done() {
        shell::pump(d.wait_hint(), &[]);
        if !d.tick() {
            continue;
        }
        let f = d.frame();
        let (s, ox) = if f.closed {
            full = None;
            (pill.get_or_insert_with(|| Ulw::new(f.w as i32, f.h as i32)), f.x)
        } else {
            (full.get_or_insert_with(|| Ulw::new(WIN_W as i32, WIN_H as i32)), 0.0)
        };
        let (w, h) = (s.w as u32, s.h as u32);
        ui.draw(s.pixels(), w, h, f, ox);
        d.rendered();
        s.present(hwnd, ox as i32);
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
