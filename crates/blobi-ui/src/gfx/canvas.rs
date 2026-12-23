//! Painting calls, in the units and with the meanings CSS gives them.
use super::glyphs::{tone, Sheet, Stretch};
use super::{Device, Gfx, Image, Paragraph, Path};
use crate::css::value::Shape as GradientShape;
use crate::css::{Env, Filter, Gradient, Shadow};
use crate::geom::{rect, Color, Point, Rect};
use std::mem::ManuallyDrop;
use std::rc::Rc;
use windows::core::Interface;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_A8_UNORM;
use windows_numerics::{Matrix3x2, Vector2};

/// Maps (x, y) to (a x + c y + e, b x + d y + f).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrix {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}

impl Matrix {
    pub const IDENTITY: Matrix = Matrix { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0 };
    pub fn translate(x: f32, y: f32) -> Matrix {
        Matrix { e: x, f: y, ..Matrix::IDENTITY }
    }
    pub fn scale(x: f32, y: f32) -> Matrix {
        Matrix { a: x, d: y, ..Matrix::IDENTITY }
    }
    pub fn rotate(degrees: f32) -> Matrix {
        let (s, c) = degrees.to_radians().sin_cos();
        Matrix { a: c, b: s, c: -s, d: c, e: 0.0, f: 0.0 }
    }
    /// This, applied inside `outer`.
    pub fn then(self, o: Matrix) -> Matrix {
        Matrix {
            a: self.a * o.a + self.b * o.c,
            b: self.a * o.b + self.b * o.d,
            c: self.c * o.a + self.d * o.c,
            d: self.c * o.b + self.d * o.d,
            e: self.e * o.a + self.f * o.c + o.e,
            f: self.e * o.b + self.f * o.d + o.f,
        }
    }
    pub fn apply(&self, p: Point) -> Point {
        Point { x: p.x * self.a + p.y * self.c + self.e, y: p.x * self.b + p.y * self.d + self.f }
    }
    pub fn invert(&self) -> Option<Matrix> {
        let det = self.a * self.d - self.b * self.c;
        if det.abs() < 1e-9 {
            return None;
        }
        let (a, b, c, d) = (self.d / det, -self.b / det, -self.c / det, self.a / det);
        Some(Matrix { a, b, c, d, e: -(self.e * a + self.f * c), f: -(self.e * b + self.f * d) })
    }
    /// How much lengths grow.
    pub fn factor(&self) -> f32 {
        (self.a * self.d - self.b * self.c).abs().sqrt()
    }
    fn raw(&self) -> Matrix3x2 {
        Matrix3x2 { M11: self.a, M12: self.b, M21: self.c, M22: self.d, M31: self.e, M32: self.f }
    }
}

#[derive(Clone)]
pub enum Shape {
    Rect(Rect),
    /// Corner radii from the top left, clockwise; `true` for Apple's smoother corners.
    Round(Rect, [f32; 4], bool),
    Ellipse(Rect),
    Path(Rc<Path>),
}

impl Shape {
    /// A box with CSS corner radii: when neighbours do not fit they all shrink alike.
    pub fn rounded(r: Rect, mut radii: [f32; 4], squircle: bool) -> Shape {
        let [tl, tr, br, bl] = radii;
        let fit = |side: f32, sum: f32| if sum > side && sum > 0.0 { side / sum } else { 1.0 };
        let k = fit(r.w, tl + tr).min(fit(r.w, bl + br)).min(fit(r.h, tl + bl)).min(fit(r.h, tr + br));
        radii.iter_mut().for_each(|v| *v *= k);
        if radii.iter().all(|v| *v < 0.01) {
            Shape::Rect(r)
        } else {
            Shape::Round(r, radii, squircle)
        }
    }

    /// The same shape grown (or shrunk) by `d` on each side, corners following.
    fn grow(&self, d: f32, dx: f32, dy: f32) -> Shape {
        let grow = |r: &Rect| rect(r.x - d + dx, r.y - d + dy, (r.w + 2.0 * d).max(0.0), (r.h + 2.0 * d).max(0.0));
        match self {
            Shape::Rect(r) => Shape::Rect(grow(r)),
            Shape::Ellipse(r) => Shape::Ellipse(grow(r)),
            Shape::Round(r, radii, sq) => {
                let to = |v: f32| {
                    if v == 0.0 {
                        0.0
                    } else if d > 0.0 && v < d {
                        // CSS eases small corners into large spreads.
                        v + d * (1.0 + (v / d - 1.0).powi(3))
                    } else {
                        (v + d).max(0.0)
                    }
                };
                Shape::rounded(grow(r), radii.map(to), *sq)
            }
            Shape::Path(p) => Shape::Path(p.clone()),
        }
    }

    pub fn bounds(&self) -> Rect {
        match self {
            Shape::Rect(r) | Shape::Round(r, ..) | Shape::Ellipse(r) => *r,
            Shape::Path(p) => p.bounds(),
        }
    }
}

#[derive(Clone)]
pub enum Paint<'a> {
    Color(Color),
    /// Drawn against this box.
    Gradient(&'a Gradient, Rect),
    /// A picture stretched over this box; its edges go on outside it.
    Image(&'a Rc<Image>, Rect),
}

impl From<Color> for Paint<'_> {
    fn from(c: Color) -> Self {
        Paint::Color(c)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stroke {
    pub width: f32,
    pub round_cap: bool,
    pub square_cap: bool,
    pub round_join: bool,
    /// Dash and gap lengths; empty for a solid line.
    pub dash: Vec<f32>,
    pub offset: f32,
}

impl Stroke {
    pub fn new(width: f32) -> Stroke {
        Stroke { width, ..Default::default() }
    }
    pub fn round(width: f32) -> Stroke {
        Stroke { width, round_cap: true, round_join: true, ..Default::default() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StrokeKey(bool, bool, bool, Vec<f32>, f32);

pub struct Canvas<'a> {
    ctx: ID2D1DeviceContext,
    device: &'a Device,
    gfx: &'a Gfx,
    m: Matrix,
    /// Multiplies every colour: the cheap way to fade something that paints once.
    alpha: f32,
    /// Device pixels to a window pixel.
    scale: f32,
}

fn d2(c: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c.r, g: c.g, b: c.b, a: c.a }
}
fn rf(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() }
}
fn vec(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

const EVERYTHING: D2D_RECT_F = D2D_RECT_F { left: -1.0e6, top: -1.0e6, right: 1.0e6, bottom: 1.0e6 };

/// A quarter of |x|^n + |y|^n = 1 with n = 2^1.5, which is CSS `superellipse(1.5)`.
fn superellipse() -> &'static [(f32, f32); 15] {
    static POINTS: std::sync::OnceLock<[(f32, f32); 15]> = std::sync::OnceLock::new();
    POINTS.get_or_init(|| {
        let e = 2.0 / 2.0f32.powf(1.5);
        std::array::from_fn(|i| {
            let t = (i + 1) as f32 / 16.0 * std::f32::consts::FRAC_PI_2;
            (t.sin().powf(e), t.cos().powf(e))
        })
    })
}

fn add_round(sink: &ID2D1GeometrySink, r: Rect, radii: [f32; 4], squircle: bool) {
    // Each corner: where its curve begins and ends, and the box corner it cuts. Dashes are counted
    // from the start of the top edge, as in Chrome.
    let corners = [
        ((r.right() - radii[1], r.y), (r.right(), r.y + radii[1]), radii[1]),
        ((r.right(), r.bottom() - radii[2]), (r.right() - radii[2], r.bottom()), radii[2]),
        ((r.x + radii[3], r.bottom()), (r.x, r.bottom() - radii[3]), radii[3]),
        ((r.x, r.y + radii[0]), (r.x + radii[0], r.y), radii[0]),
    ];
    // SAFETY: one closed figure on an open sink.
    unsafe {
        sink.BeginFigure(vec(r.x + radii[0], r.y), D2D1_FIGURE_BEGIN_FILLED);
        for (i, (from, to, radius)) in corners.into_iter().enumerate() {
            sink.AddLine(vec(from.0, from.1));
            if radius <= 0.0 {
                continue;
            }
            if squircle {
                // The curve's centre is opposite the box corner.
                let c = match i {
                    1 | 3 => (to.0, from.1),
                    _ => (from.0, to.1),
                };
                for (s, k) in superellipse() {
                    sink.AddLine(vec(c.0 + (from.0 - c.0) * k + (to.0 - c.0) * s, c.1 + (from.1 - c.1) * k + (to.1 - c.1) * s));
                }
                sink.AddLine(vec(to.0, to.1));
            } else {
                sink.AddArc(&D2D1_ARC_SEGMENT {
                    point: vec(to.0, to.1),
                    size: D2D_SIZE_F { width: radius, height: radius },
                    rotationAngle: 0.0,
                    sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                    arcSize: D2D1_ARC_SIZE_SMALL,
                });
            }
        }
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
    }
}

fn add_shape(sink: &ID2D1GeometrySink, s: &Shape) {
    match s {
        Shape::Rect(r) => add_round(sink, *r, [0.0; 4], false),
        Shape::Round(r, radii, sq) => add_round(sink, *r, *radii, *sq),
        Shape::Ellipse(r) => {
            // From the right and clockwise, as SVG has it: that is where dashes are counted from.
            // SAFETY: one closed figure on an open sink.
            unsafe {
                sink.BeginFigure(vec(r.right(), r.y + r.h / 2.0), D2D1_FIGURE_BEGIN_FILLED);
                for x in [r.x, r.right()] {
                    sink.AddArc(&D2D1_ARC_SEGMENT {
                        point: vec(x, r.y + r.h / 2.0),
                        size: D2D_SIZE_F { width: r.w / 2.0, height: r.h / 2.0 },
                        rotationAngle: 0.0,
                        sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                        arcSize: D2D1_ARC_SIZE_LARGE,
                    });
                }
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            }
        }
        Shape::Path(_) => {}
    }
}

impl<'a> Canvas<'a> {
    pub(crate) fn new(ctx: ID2D1DeviceContext, device: &'a Device, gfx: &'a Gfx, scale: f32) -> Canvas<'a> {
        let mut c = Canvas { ctx, device, gfx, m: Matrix::scale(scale, scale), alpha: 1.0, scale };
        c.sync();
        c
    }
    /// For a picture that begins this many pixels into the window.
    pub(crate) fn from(mut self, left: i32) -> Canvas<'a> {
        self.m = self.m.then(Matrix::translate(-left as f32, 0.0));
        self.sync();
        self
    }

    pub fn gfx(&self) -> &'a Gfx {
        self.gfx
    }
    pub fn matrix(&self) -> Matrix {
        self.m
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    fn sync(&mut self) {
        // SAFETY: the matrix is read during the call.
        unsafe { self.ctx.SetTransform(&self.m.raw()) }
    }

    /// Draws inside `m`, then puts things back.
    pub fn with(&mut self, m: Matrix, f: impl FnOnce(&mut Self)) {
        let old = self.m;
        self.m = m.then(old);
        self.sync();
        f(self);
        self.m = old;
        self.sync();
    }

    /// Fades every colour drawn inside. Overlapping things show through each other: see `group` for one fade over all.
    pub fn faded(&mut self, by: f32, f: impl FnOnce(&mut Self)) {
        let old = self.alpha;
        self.alpha *= by;
        f(self);
        self.alpha = old;
    }

    fn geometry(&self, s: &Shape) -> Option<ID2D1Geometry> {
        match s {
            Shape::Path(p) => p.geometry.clone(),
            s => Path::build(&self.gfx.d2d, false, |sink| add_shape(sink, s)).geometry,
        }
    }

    fn brush(&self, paint: &Paint) -> Option<ID2D1Brush> {
        // SAFETY: descriptions and stops are read during the calls.
        unsafe {
            match paint {
                Paint::Color(c) => {
                    let c = c.fade(self.alpha);
                    if c.a <= 0.0 {
                        return None;
                    }
                    self.device.brush.SetColor(&d2(c));
                    self.device.brush.cast().ok()
                }
                Paint::Image(image, to) => {
                    let b = image.bitmap(self.device, &self.ctx)?;
                    let props = D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR };
                    let place = Matrix::scale(to.w / image.width, to.h / image.height).then(Matrix::translate(to.x, to.y));
                    self.ctx.CreateBitmapBrush(&b, Some(&props), Some(&D2D1_BRUSH_PROPERTIES { opacity: self.alpha, transform: place.raw() })).ok()?.cast().ok()
                }
                Paint::Gradient(g, r) => {
                    let (length, line) = match g.shape {
                        GradientShape::Angle(deg) => line(*r, deg.to_radians().sin(), -deg.to_radians().cos()),
                        GradientShape::Corner(right, down) => {
                            let n = r.w.hypot(r.h).max(1e-6);
                            line(*r, right * r.h / n, down * r.w / n)
                        }
                        GradientShape::Radial { rx, .. } => (rx.at(r.w), (Vector2::default(), Vector2::default())),
                        GradientShape::Line(a, b) => ((b.x - a.x).hypot(b.y - a.y), (vec(a.x, a.y), vec(b.x, b.y))),
                    };
                    let stops: Vec<D2D1_GRADIENT_STOP> = g.resolved(length).into_iter().map(|(at, c)| D2D1_GRADIENT_STOP { position: at, color: d2(c.fade(self.alpha)) }).collect();
                    let ends = match g.shape {
                        GradientShape::Radial { rx, ry, cx, cy } => [r.x + cx.at(r.w), r.y + cy.at(r.h), rx.at(r.w).max(0.01), ry.at(r.h).max(0.01), 1.0],
                        _ => [line.0.X, line.0.Y, line.1.X, line.1.Y, 0.0],
                    };
                    // Most are the same in the next frame, and making one takes longer than drawing with it.
                    let key: Vec<u32> = ends.into_iter().chain(stops.iter().flat_map(|s| [s.position, s.color.r, s.color.g, s.color.b, s.color.a])).map(f32::to_bits).collect();
                    if let Some(b) = self.device.gradients.borrow().get(&key) {
                        return Some(b.clone());
                    }
                    let stops = self
                        .ctx
                        .CreateGradientStopCollection(&stops, D2D1_COLOR_SPACE_SRGB, D2D1_COLOR_SPACE_SRGB, D2D1_BUFFER_PRECISION_8BPC_UNORM, D2D1_EXTEND_MODE_CLAMP, D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED)
                        .ok()?;
                    let made: ID2D1Brush = match g.shape {
                        GradientShape::Radial { .. } => {
                            let [x, y, rx, ry, _] = ends;
                            let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: vec(x, y), gradientOriginOffset: Vector2::default(), radiusX: rx, radiusY: ry };
                            self.ctx.CreateRadialGradientBrush(&props, None, &stops).ok()?.cast().ok()?
                        }
                        _ => {
                            let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: line.0, endPoint: line.1 };
                            self.ctx.CreateLinearGradientBrush(&props, None, &stops).ok()?.cast().ok()?
                        }
                    };
                    let mut all = self.device.gradients.borrow_mut();
                    if all.len() >= 512 {
                        all.clear();
                    }
                    all.insert(key, made.clone());
                    Some(made)
                }
            }
        }
    }

    pub fn fill<'p>(&mut self, shape: &Shape, paint: impl Into<Paint<'p>>) {
        let Some(b) = self.brush(&paint.into()) else { return };
        // SAFETY: shapes are read during the calls.
        unsafe {
            match shape {
                Shape::Rect(r) => self.ctx.FillRectangle(&rf(*r), &b),
                Shape::Ellipse(r) => self.ctx.FillEllipse(&ellipse(*r), &b),
                // Direct2D's own is uneven when only a few pixels wide.
                Shape::Round(r, k, false) if k.iter().all(|v| *v == k[0]) && r.w.min(r.h) * self.m.factor() >= 4.0 => self.ctx.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rf(*r), radiusX: k[0], radiusY: k[0] }, &b),
                s => {
                    if let Some(g) = self.geometry(s) {
                        self.ctx.FillGeometry(&g, &b, None);
                    }
                }
            }
        }
    }

    /// What is inside `outer` and outside `inner`, as borders and rings are.
    pub fn fill_between<'p>(&mut self, outer: &Shape, inner: &Shape, paint: impl Into<Paint<'p>>) {
        let Some(b) = self.brush(&paint.into()) else { return };
        let ring = Path::build(&self.gfx.d2d, true, |sink| {
            add_shape(sink, outer);
            if !inner.bounds().is_empty() {
                add_shape(sink, inner);
            }
        });
        if let Some(g) = &ring.geometry {
            // SAFETY: geometry and brush live through the call.
            unsafe { self.ctx.FillGeometry(g, &b, None) }
        }
    }

    pub fn stroke<'p>(&mut self, shape: &Shape, stroke: &Stroke, paint: impl Into<Paint<'p>>) {
        if stroke.width <= 0.0 {
            return;
        }
        let Some(b) = self.brush(&paint.into()) else { return };
        let style = self.stroke_style(stroke);
        // SAFETY: everything lives through the calls.
        unsafe {
            match shape {
                Shape::Rect(r) => self.ctx.DrawRectangle(&rf(*r), &b, stroke.width, style.as_ref()),
                Shape::Ellipse(r) if stroke.dash.is_empty() => self.ctx.DrawEllipse(&ellipse(*r), &b, stroke.width, style.as_ref()),
                s => {
                    if let Some(g) = self.geometry(s) {
                        self.ctx.DrawGeometry(&g, &b, stroke.width, style.as_ref());
                    }
                }
            }
        }
    }

    pub fn line(&mut self, from: Point, to: Point, stroke: &Stroke, color: Color) {
        let Some(b) = self.brush(&Paint::Color(color)) else { return };
        let style = self.stroke_style(stroke);
        // SAFETY: everything lives through the call.
        unsafe { self.ctx.DrawLine(vec(from.x, from.y), vec(to.x, to.y), &b, stroke.width, style.as_ref()) }
    }

    fn stroke_style(&self, s: &Stroke) -> Option<ID2D1StrokeStyle> {
        if !s.round_cap && !s.round_join && !s.square_cap && s.dash.is_empty() {
            return None;
        }
        // Direct2D counts dashes in stroke widths.
        let dash: Vec<f32> = s.dash.iter().map(|d| (d / s.width).max(0.0)).collect();
        let key = StrokeKey(s.round_cap, s.square_cap, s.round_join, dash, s.offset / s.width);
        let mut all = self.gfx.strokes.borrow_mut();
        if let Some((_, style)) = all.iter().find(|(k, _)| *k == key) {
            return Some(style.clone());
        }
        let cap = if s.round_cap {
            D2D1_CAP_STYLE_ROUND
        } else if s.square_cap {
            D2D1_CAP_STYLE_SQUARE
        } else {
            D2D1_CAP_STYLE_FLAT
        };
        let props = D2D1_STROKE_STYLE_PROPERTIES1 {
            startCap: cap,
            endCap: cap,
            dashCap: cap,
            lineJoin: if s.round_join { D2D1_LINE_JOIN_ROUND } else { D2D1_LINE_JOIN_MITER_OR_BEVEL },
            miterLimit: 4.0,
            dashStyle: if key.3.is_empty() { D2D1_DASH_STYLE_SOLID } else { D2D1_DASH_STYLE_CUSTOM },
            dashOffset: key.4,
            transformType: D2D1_STROKE_TRANSFORM_TYPE_NORMAL,
        };
        // SAFETY: the dash slice is read during the call.
        let style: ID2D1StrokeStyle = unsafe { self.gfx.d2d.CreateStrokeStyle(&props, (!key.3.is_empty()).then_some(&key.3[..])) }.ok()?.cast().ok()?;
        if all.len() > 64 {
            all.clear();
        }
        all.push((key, style.clone()));
        Some(style)
    }

    /// Text with its top left at `at`.
    pub fn text(&mut self, p: &Paragraph, at: Point, color: Color) {
        self.text_in(p, at, &[color]);
    }
    /// The same with a colour for each run; the last one goes on for any runs left over.
    pub fn text_in(&mut self, p: &Paragraph, at: Point, colors: &[Color]) {
        let at = Point { x: at.x + p.inset, ..at };
        if colors.is_empty() {
            return;
        }
        let color = |span: usize| colors.get(span).copied().unwrap_or(colors[colors.len() - 1]);
        let laid = p.laid();
        for s in laid.stretches.iter().filter(|s| s.colored) {
            self.emoji(s, at, color(s.span));
        }
        for (x, y, w, h, span) in &laid.rules {
            self.fill(&Shape::Rect(rect(at.x + x, at.y + y, *w, *h)), color(*span));
        }
        let m = self.m;
        let upright = m.b == 0.0 && m.c == 0.0 && m.a > 0.0 && (m.a - m.d).abs() < 0.05 * m.a;
        let scale = if upright { m.a } else { m.factor() };
        if scale < 1e-3 {
            return;
        }
        let tones: Vec<u8> = (0..p.spans.len().max(1)).map(|i| tone(color(i))).collect();
        // Where the baseline starts, in the window's pixels.
        let o = m.apply(Point { x: at.x, y: at.y + p.baseline });
        let phase = ((o.x - o.x.floor()) * 64.0).round() as i32;
        let rise = if p.lines > 1 { ((o.y - o.y.round()) * 64.0).round() as i32 } else { 0 };
        let here = [scale, o.x, o.y];
        let rests = p.drawn.last.replace(here) == here;
        let old = p.drawn.sheet.borrow().clone().filter(|s| s.device == self.device.id && s.tones == tones);
        let exact = |s: &Sheet| upright && s.scale == scale && s.phase == phase && s.rise == rise;
        let sheet = match old {
            Some(s) if exact(&s) => s,
            // What moves or zooms is moved as a picture and drawn afresh once it rests: letters that
            // jump from pixel to pixel on their way look unsteady.
            Some(s) if (!rests || !upright) && (0.6..1.35).contains(&(scale / s.scale)) => {
                if upright {
                    self.gfx.unsettled.set(true);
                }
                s
            }
            _ => {
                let (phase, rise) = if upright { (phase, rise) } else { (0, 0) };
                let Some(made) = self.gfx.sheet(&laid, scale, phase, rise, p.baseline, &tones) else { return };
                let parts = made.parts.iter().filter_map(|(span, a)| Some((*span, self.upload(a, made.w as u32, made.h as u32)?))).collect();
                let s = Rc::new(Sheet { device: self.device.id, scale, phase, rise, tones, left: made.left, top: made.top, w: made.w as u32, h: made.h as u32, parts });
                *p.drawn.sheet.borrow_mut() = Some(s.clone());
                s
            }
        };
        let (l, t) = (sheet.left as f32, sheet.top as f32);
        let to = if exact(&sheet) {
            Matrix::translate(o.x.floor() + l, o.y.round() + t)
        } else {
            let k = 1.0 / sheet.scale;
            Matrix::translate(l - sheet.phase as f32 / 64.0, t).then(Matrix::scale(k, k)).then(Matrix::translate(at.x, at.y + p.baseline)).then(m)
        };
        // SAFETY: the bitmaps belong to this device; states changed are put back.
        unsafe {
            self.ctx.SetTransform(&to.raw());
            self.ctx.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
            for (span, bitmap) in &sheet.parts {
                if let Some(b) = self.brush(&Paint::Color(color(*span))) {
                    let all = rf(rect(0.0, 0.0, sheet.w as f32, sheet.h as f32));
                    self.ctx.FillOpacityMask(bitmap, &b, Some(&all), Some(&all));
                }
            }
            self.ctx.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
        self.sync();
    }

    fn upload(&self, alpha: &[u8], w: u32, h: u32) -> Option<ID2D1Bitmap1> {
        let props = D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
        // SAFETY: `alpha` holds w * h bytes and is copied during the call.
        unsafe { self.ctx.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(alpha.as_ptr().cast()), w, &props) }.ok()
    }

    /// Emoji, layer by layer in the font's own colours.
    fn emoji(&mut self, s: &Stretch, at: Point, color: Color) {
        let ids: Vec<u16> = s.letters.iter().map(|l| l.id).collect();
        let zero = vec![0.0f32; ids.len()];
        let Some(first) = s.letters.first() else { return };
        let shifts: Vec<_> = s.letters.iter().map(|l| DWRITE_GLYPH_OFFSET { advanceOffset: l.x - first.x, ascenderOffset: first.y - l.y }).collect();
        let run = DWRITE_GLYPH_RUN {
            fontFace: ManuallyDrop::new(Some(s.face.clone())),
            fontEmSize: s.size,
            glyphCount: ids.len() as u32,
            glyphIndices: ids.as_ptr(),
            glyphAdvances: zero.as_ptr(),
            glyphOffsets: shifts.as_ptr(),
            ..Default::default()
        };
        let from = vec(at.x + first.x, at.y + first.y);
        // SAFETY: the arrays outlive the calls; the face reference is released once; layers are read
        // only while the list stands on them.
        unsafe {
            let layers =
                self.gfx.dwrite.TranslateColorGlyphRun(from, &run, None, DWRITE_GLYPH_IMAGE_FORMATS_COLR | DWRITE_GLYPH_IMAGE_FORMATS_TRUETYPE | DWRITE_GLYPH_IMAGE_FORMATS_CFF, DWRITE_MEASURING_MODE_NATURAL, None, 0);
            match layers {
                Ok(layers) => {
                    while layers.MoveNext().is_ok_and(|b| b.as_bool()) {
                        let Ok(l) = layers.GetCurrentRun() else { break };
                        let l = &(*l).Base;
                        let c = if l.paletteIndex == 0xffff { color } else { Color { r: l.runColor.r, g: l.runColor.g, b: l.runColor.b, a: l.runColor.a } };
                        if let Some(b) = self.brush(&Paint::Color(c)) {
                            self.ctx.DrawGlyphRun(vec(l.baselineOriginX, l.baselineOriginY), &l.glyphRun, None, &b, DWRITE_MEASURING_MODE_NATURAL);
                        }
                    }
                }
                // Letters of the emoji font that have no colours, such as digits.
                Err(_) => {
                    if let Some(b) = self.brush(&Paint::Color(color)) {
                        self.ctx.DrawGlyphRun(from, &run, None, &b, DWRITE_MEASURING_MODE_NATURAL);
                    }
                }
            }
            drop(ManuallyDrop::into_inner(run.fontFace));
        }
    }

    pub fn image(&mut self, image: &Rc<Image>, to: Rect, from: Option<Rect>) {
        let Some(b) = image.bitmap(self.device, &self.ctx) else { return };
        let from = from.map(rf);
        // SAFETY: rectangles are read during the call.
        unsafe { self.ctx.DrawBitmap(&b, Some(&rf(to)), self.alpha, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, from.as_ref().map(|r| r as *const _), None) }
    }

    /// Clips to a shape.
    pub fn clip(&mut self, shape: &Shape, f: impl FnOnce(&mut Self)) {
        if let (Shape::Rect(r), true) = (shape, self.m.b == 0.0 && self.m.c == 0.0) {
            // SAFETY: push and pop are paired.
            unsafe {
                self.ctx.PushAxisAlignedClip(&rf(*r), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                f(self);
                self.ctx.PopAxisAlignedClip();
            }
            return;
        }
        let g = self.geometry(shape);
        self.layer(g, None, 1.0, f);
    }

    /// Everything outside a shape.
    pub fn clip_out(&mut self, shape: &Shape, f: impl FnOnce(&mut Self)) {
        let all = Shape::Rect(rect(-1.0e5, -1.0e5, 2.0e5, 2.0e5));
        let hole = Path::build(&self.gfx.d2d, true, |sink| {
            add_shape(sink, &all);
            add_shape(sink, shape);
        });
        self.layer(hole.geometry.clone(), None, 1.0, f);
    }

    fn layer(&mut self, mask: Option<ID2D1Geometry>, brush: Option<ID2D1Brush>, opacity: f32, f: impl FnOnce(&mut Self)) {
        let mut params = D2D1_LAYER_PARAMETERS1 {
            contentBounds: EVERYTHING,
            geometricMask: ManuallyDrop::new(mask),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix::IDENTITY.raw(),
            opacity,
            opacityBrush: ManuallyDrop::new(brush),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        // SAFETY: push and pop are paired; the two references are dropped once, after the push has taken its own.
        unsafe {
            self.ctx.PushLayer(&params, None);
            ManuallyDrop::drop(&mut params.geometricMask);
            ManuallyDrop::drop(&mut params.opacityBrush);
            f(self);
            self.ctx.PopLayer();
        }
    }

    /// Draws a group as one picture, then fades it.
    pub fn group(&mut self, opacity: f32, f: impl FnOnce(&mut Self)) {
        if opacity >= 0.999 {
            f(self);
        } else if opacity > 0.001 {
            self.layer(None, None, opacity, f);
        }
    }

    /// Lets a gradient's alpha show or hide what is drawn.
    pub fn masked(&mut self, mask: &Gradient, within: Rect, f: impl FnOnce(&mut Self)) {
        let old = std::mem::replace(&mut self.alpha, 1.0);
        let b = self.brush(&Paint::Gradient(mask, within));
        self.alpha = old;
        // A mask also cuts at the box it belongs to.
        let edge = self.geometry(&Shape::Rect(within));
        self.layer(edge, b, 1.0, f);
    }

    /// Records drawing to use as an image; it stays in the coordinates it was drawn in.
    fn record(&mut self, f: impl FnOnce(&mut Self)) -> Option<ID2D1CommandList> {
        let ctx = self.device.context().ok()?;
        // SAFETY: begin and end are paired on a context nothing else is using.
        unsafe {
            let list = ctx.CreateCommandList().ok()?;
            ctx.SetTarget(&list);
            ctx.BeginDraw();
            let old = std::mem::replace(&mut self.ctx, ctx);
            self.sync();
            f(self);
            let ctx = std::mem::replace(&mut self.ctx, old);
            ctx.SetTransform(&Matrix::IDENTITY.raw());
            let ok = ctx.EndDraw(None, None).is_ok();
            ctx.SetTarget(None);
            self.device.give_back(ctx);
            (ok && list.Close().is_ok()).then_some(list)
        }
    }

    fn blur(&self, input: &ID2D1Image, sigma: f32) -> Option<ID2D1Image> {
        // SAFETY: property values are passed as the byte sizes their types need.
        unsafe {
            let e = self.ctx.CreateEffect(&CLSID_D2D1GaussianBlur).ok()?;
            e.SetInput(0, input, true);
            e.SetValue(D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32, D2D1_PROPERTY_TYPE_FLOAT, &sigma.min(250.0).to_ne_bytes()).ok()?;
            e.GetOutput().ok()
        }
    }

    fn draw_image(&mut self, image: &ID2D1Image) {
        // SAFETY: the image was recorded in device coordinates, so it is drawn with no transform.
        unsafe {
            self.ctx.SetTransform(&Matrix::IDENTITY.raw());
            self.ctx.DrawImage(image, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER);
        }
        self.sync();
    }

    /// Draws a group through a CSS filter.
    pub fn filtered(&mut self, filter: &Filter, f: impl FnOnce(&mut Self)) {
        if filter.is_none() {
            return f(self);
        }
        let k = self.m.factor();
        let Some(list) = self.record(f) else { return };
        let Ok(mut image) = list.cast::<ID2D1Image>() else { return };
        if filter.blur > 0.02 {
            image = self.blur(&image, filter.blur * k).unwrap_or(image);
        }
        if filter.saturate != 1.0 || filter.brightness != 1.0 || filter.hue != 0.0 || filter.contrast != 1.0 {
            image = self.tone(&image, filter).unwrap_or(image);
        }
        if let Some(s) = filter.shadow {
            image = self.once(&image).unwrap_or(image);
            if let Some(under) = self.tint(&image, s.color).and_then(|i| self.blur(&i, s.blur * k)) {
                let old = self.m;
                // SAFETY: as in draw_image, moved by the shadow's offset.
                unsafe {
                    self.ctx.SetTransform(&Matrix::translate(s.x * k, s.y * k).raw());
                    self.ctx.DrawImage(&under, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER);
                }
                self.m = old;
            }
        }
        self.draw_image(&image);
    }

    /// The same picture, drawn only once however often it is used. Direct2D cannot play a recording
    /// that fades or clips a group twice in one go.
    fn once(&self, image: &ID2D1Image) -> Option<ID2D1Image> {
        // SAFETY: the property is a BOOL, four bytes.
        unsafe {
            let e = self.ctx.CreateEffect(&CLSID_D2D1ColorMatrix).ok()?;
            e.SetInput(0, image, true);
            e.SetValue(D2D1_PROPERTY_CACHED.0 as u32, D2D1_PROPERTY_TYPE_BOOL, &1u32.to_ne_bytes()).ok()?;
            e.GetOutput().ok()
        }
    }

    fn matrix_effect(&self, image: &ID2D1Image, m: [f32; 20]) -> Option<ID2D1Image> {
        let bytes: Vec<u8> = m.iter().flat_map(|v| v.to_ne_bytes()).collect();
        // SAFETY: the property is a 5 x 4 float matrix, 80 bytes.
        unsafe {
            let e = self.ctx.CreateEffect(&CLSID_D2D1ColorMatrix).ok()?;
            e.SetInput(0, image, true);
            e.SetValue(D2D1_COLORMATRIX_PROP_COLOR_MATRIX.0 as u32, D2D1_PROPERTY_TYPE_MATRIX_5X4, &bytes).ok()?;
            e.GetOutput().ok()
        }
    }

    /// Everything in one colour, keeping its shape.
    fn tint(&self, image: &ID2D1Image, c: Color) -> Option<ID2D1Image> {
        let mut m = [0.0; 20];
        m[15] = c.a;
        (m[16], m[17], m[18]) = (0.0, 0.0, 0.0);
        // Straight-alpha matrix: colour comes from the constant row, alpha from the source's alpha.
        (m[16], m[17], m[18], m[19]) = (c.r, c.g, c.b, 0.0);
        self.matrix_effect(image, m)
    }

    /// `saturate`, `brightness`, `hue-rotate` and `contrast`, with the matrices the filter spec gives.
    fn tone(&self, image: &ID2D1Image, f: &Filter) -> Option<ID2D1Image> {
        let mul = |a: [f32; 9], b: [f32; 9]| -> [f32; 9] { std::array::from_fn(|i| (0..3).map(|k| a[i / 3 * 3 + k] * b[k * 3 + i % 3]).sum()) };
        let s = f.saturate;
        let sat = [0.213 + 0.787 * s, 0.715 - 0.715 * s, 0.072 - 0.072 * s, 0.213 - 0.213 * s, 0.715 + 0.285 * s, 0.072 - 0.072 * s, 0.213 - 0.213 * s, 0.715 - 0.715 * s, 0.072 + 0.928 * s];
        let (n, c) = f.hue.to_radians().sin_cos();
        let hue = [
            0.213 + c * 0.787 - n * 0.213,
            0.715 - c * 0.715 - n * 0.715,
            0.072 - c * 0.072 + n * 0.928,
            0.213 - c * 0.213 + n * 0.143,
            0.715 + c * 0.285 + n * 0.140,
            0.072 - c * 0.072 - n * 0.283,
            0.213 - c * 0.213 - n * 0.787,
            0.715 - c * 0.715 + n * 0.715,
            0.072 + c * 0.928 + n * 0.072,
        ];
        // Rows of the CSS matrix are the columns of Direct2D's.
        let t = mul(sat, hue).map(|v| v * f.brightness * f.contrast);
        let mut m = [0.0; 20];
        for row in 0..3 {
            for col in 0..3 {
                m[col * 4 + row] = t[row * 3 + col];
            }
        }
        m[15] = 1.0;
        m[16..19].fill(0.5 - 0.5 * f.contrast);
        self.matrix_effect(image, m)
    }

    /// A `box-shadow` under (or, inset, inside) `shape`. The shadow never shows through the box itself.
    pub fn shadow(&mut self, shape: &Shape, s: &Shadow) {
        if s.color.a * self.alpha <= 0.0 {
            return;
        }
        if s.inset {
            let hole = shape.grow(-s.spread, s.x, s.y);
            if s.blur <= 0.0 {
                // Usually a hairline: exactly the part of the box the hole leaves.
                if s.x == 0.0 && s.y == 0.0 {
                    return self.fill_between(shape, &hole, s.color);
                }
                return self.clip(shape, |c| c.clip_out(&hole, |c| c.fill(shape, s.color)));
            }
            let far = shape.grow(s.blur * 2.0 + s.spread.abs() + s.x.abs() + s.y.abs(), 0.0, 0.0);
            let sigma = s.blur / 2.0 * self.m.factor();
            self.clip(shape, |c| {
                let list = c.record(|c| c.fill_between(&far, &hole, s.color));
                if let Some(image) = list.and_then(|l| l.cast::<ID2D1Image>().ok()).and_then(|i| c.blur(&i, sigma)) {
                    c.draw_image(&image);
                }
            });
            return;
        }
        let cast = shape.grow(s.spread, s.x, s.y);
        if cast.bounds().is_empty() {
            return;
        }
        if s.blur <= 0.0 {
            if s.x == 0.0 && s.y == 0.0 && s.spread > 0.0 {
                return self.fill_between(&cast, shape, s.color);
            }
            return self.clip_out(shape, |c| c.fill(&cast, s.color));
        }
        let sigma = s.blur / 2.0 * self.m.factor();
        self.clip_out(shape, |c| {
            let list = c.record(|c| c.fill(&cast, s.color));
            if let Some(image) = list.and_then(|l| l.cast::<ID2D1Image>().ok()).and_then(|i| c.blur(&i, sigma)) {
                c.draw_image(&image);
            }
        });
    }

    /// One of every kind of drawing: see `Device::rehearse`.
    pub(crate) fn rehearse(&mut self) {
        let (at, white) = (rect(100.0, 60.0, 200.0, 90.0), Color::WHITE);
        let of = |css| Gradient::parse(css, &Env::default());
        let (Some(across), Some(around)) = (of("linear-gradient(90deg, #000, #fff)"), of("radial-gradient(circle at 50% 50%, #fff, transparent)")) else { return };
        let card = Shape::rounded(at, [18.0; 4], true);
        for blur in [4.0, 16.0, 40.0, 80.0] {
            self.shadow(&card, &Shadow { y: 8.0, blur, color: Color::BLACK, ..Default::default() });
            self.shadow(&card, &Shadow { inset: true, y: 1.0, blur, color: white.fade(0.2), ..Default::default() });
        }
        self.fill(&card, white.fade(0.5));
        self.fill(&Shape::rounded(at, [9.0; 4], false), Paint::Gradient(&across, at));
        self.fill(&Shape::Ellipse(at), white);
        self.fill(&card, Paint::Gradient(&around, at));
        self.stroke(&card, &Stroke::round(2.0), white);
        self.stroke(&Shape::Ellipse(at), &Stroke { dash: vec![4.0, 4.0], ..Stroke::round(2.0) }, white);
        self.fill_between(&card, &card.grow(-1.0, 0.0, 0.0), white);
        let dot = Image::new(super::Pixels { width: 1, height: 1, data: vec![255; 4] });
        self.clip(&card, |c| {
            c.image(&dot, at, None);
            c.group(0.5, |c| c.fill(&Shape::Rect(at), white));
            c.masked(&across, at, |c| c.fill(&Shape::Rect(at), Paint::Image(&dot, at)));
        });
        for blur in [2.0, 12.0] {
            let filter = Filter { blur, saturate: 1.4, shadow: Some(Shadow { blur, color: Color::BLACK, ..Default::default() }), ..Default::default() };
            self.filtered(&filter, |c| c.group(0.5, |c| c.fill(&card, white)));
        }
    }

    /// A dot, for the many-dotted globes and rings.
    pub fn dot(&mut self, x: f32, y: f32, radius: f32, color: Color) {
        self.fill(&Shape::Ellipse(rect(x - radius, y - radius, radius * 2.0, radius * 2.0)), color);
    }
}

/// The gradient line through a box in direction (dx, dy), as CSS sizes it.
fn line(r: Rect, dx: f32, dy: f32) -> (f32, (Vector2, Vector2)) {
    let length = (r.w * dx).abs() + (r.h * dy).abs();
    let c = r.center();
    let (hx, hy) = (dx * length / 2.0, dy * length / 2.0);
    (length, (vec(c.x - hx, c.y - hy), vec(c.x + hx, c.y + hy)))
}

fn ellipse(r: Rect) -> D2D1_ELLIPSE {
    D2D1_ELLIPSE { point: vec(r.x + r.w / 2.0, r.y + r.h / 2.0), radiusX: r.w / 2.0, radiusY: r.h / 2.0 }
}

#[cfg(test)]
mod tests {
    use super::super::{Driver, Offscreen};
    use super::*;
    use crate::geom::pt;

    fn paint(w: u32, h: u32, f: impl FnOnce(&mut Canvas)) -> super::super::Pixels {
        let gfx = Gfx::new().unwrap();
        let device = Device::new(&gfx, Driver::Software).unwrap();
        Offscreen::render(&device, &gfx, w, h, 1.0, f).unwrap()
    }
    fn at(p: &super::super::Pixels, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * p.width + x) * 4) as usize;
        p.data[i..i + 4].try_into().unwrap()
    }

    #[test]
    fn matrices_undo_themselves() {
        let m = Matrix::rotate(30.0).then(Matrix::scale(2.0, 3.0)).then(Matrix::translate(5.0, -7.0));
        let p = m.invert().unwrap().apply(m.apply(pt(3.0, 4.0)));
        assert!((p.x - 3.0).abs() < 1e-4 && (p.y - 4.0).abs() < 1e-4);
    }

    #[test]
    fn fills_shadows_and_layers_land_where_they_should() {
        let p = paint(60, 40, |c| {
            c.fill(&Shape::Rect(rect(10.0, 10.0, 20.0, 20.0)), Color::hex(0xff0000));
            c.shadow(&Shape::Rect(rect(40.0, 10.0, 10.0, 10.0)), &Shadow { spread: 2.0, color: Color::WHITE, ..Default::default() });
            c.group(0.5, |c| c.fill(&Shape::Rect(rect(0.0, 0.0, 5.0, 5.0)), Color::WHITE));
        });
        assert_eq!(at(&p, 15, 15), [0, 0, 255, 255]);
        assert_eq!(at(&p, 9, 15), [0; 4]);
        // The ring is outside the box and never inside it.
        assert_eq!(at(&p, 39, 15), [255; 4]);
        assert_eq!(at(&p, 45, 15), [0; 4]);
        assert!((at(&p, 2, 2)[3] as i32 - 128).abs() <= 1);
    }

    #[test]
    fn a_thin_round_bar_is_even_from_end_to_end() {
        let p = paint(10, 40, |c| c.fill(&Shape::rounded(rect(3.4, 5.0, 2.0, 26.0), [9.0; 4], false), Color::WHITE));
        let row = |y| [3, 4, 5].map(|x| at(&p, x, y)[3]);
        assert_eq!(row(10), row(25));
        assert!(row(10)[0] > 130 && row(10)[1] == 255 && row(10)[2] < 125, "{:?}", row(10));
    }

    #[test]
    fn a_shadow_falls_behind_a_faded_group() {
        let shadow = Shadow { inset: false, x: 20.0, y: 0.0, blur: 0.0, spread: 0.0, color: Color::WHITE };
        let filter = Filter { shadow: Some(shadow), ..Default::default() };
        let p = paint(40, 20, |c| c.filtered(&filter, |c| c.group(0.5, |c| c.fill(&Shape::Rect(rect(4.0, 4.0, 8.0, 8.0)), Color::WHITE))));
        assert_eq!([at(&p, 8, 8)[3], at(&p, 28, 8)[3]].map(|a| (120..136).contains(&a)), [true, true]);
    }

    #[test]
    fn dashes_on_a_circle_start_at_the_right() {
        let p = paint(40, 40, |c| {
            let quarter = std::f32::consts::PI * 15.0 / 2.0;
            c.stroke(&Shape::Ellipse(rect(5.0, 5.0, 30.0, 30.0)), &Stroke { dash: vec![quarter, 200.0], ..Stroke::new(4.0) }, Color::WHITE);
        });
        assert_eq!([at(&p, 30, 30)[3], at(&p, 9, 30)[3], at(&p, 9, 9)[3], at(&p, 30, 9)[3]].map(|a| a > 128), [true, false, false, false]);
    }

    #[test]
    fn a_blurred_shadow_is_soft_and_a_gradient_runs() {
        let g = Gradient::parse("linear-gradient(90deg, #000, #fff)", &Env::default()).unwrap();
        let p = paint(100, 100, |c| {
            c.fill(&Shape::Rect(rect(0.0, 0.0, 100.0, 10.0)), Paint::Gradient(&g, rect(0.0, 0.0, 100.0, 10.0)));
            c.shadow(&Shape::Rect(rect(30.0, 40.0, 40.0, 20.0)), &Shadow { blur: 20.0, color: Color::BLACK, ..Default::default() });
        });
        assert!(at(&p, 5, 5)[0] < 30 && at(&p, 95, 5)[0] > 225);
        let (near, far) = (at(&p, 50, 63)[3], at(&p, 50, 78)[3]);
        assert!(near > far && near > 60 && far < 40, "near {near}, far {far}");
    }

    #[test]
    fn a_picture_fills_a_shape() {
        let two = Image::new(super::super::Pixels { width: 2, height: 1, data: vec![0, 0, 255, 255, 255, 0, 0, 255] });
        let p = paint(40, 20, |c| c.fill(&Shape::Ellipse(rect(0.0, 0.0, 40.0, 20.0)), Paint::Image(&two, rect(0.0, 0.0, 40.0, 20.0))));
        assert_eq!((at(&p, 5, 10), at(&p, 35, 10), at(&p, 0, 0)), ([0, 0, 255, 255], [255, 0, 0, 255], [0; 4]));
    }
}
