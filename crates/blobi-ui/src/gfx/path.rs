//! SVG path data as Direct2D geometry.
use windows::core::Interface;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows_numerics::Vector2;

pub struct Path {
    pub(crate) geometry: Option<ID2D1Geometry>,
    pub(crate) length: std::cell::OnceCell<f32>,
}

fn v(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

/// Reads numbers the way SVG packs them: `1.5.5-2` is three numbers.
struct Numbers<'a> {
    s: &'a [u8],
    i: usize,
}

impl Numbers<'_> {
    fn skip(&mut self) {
        while self.s.get(self.i).is_some_and(|c| c.is_ascii_whitespace() || *c == b',') {
            self.i += 1;
        }
    }
    fn command(&mut self) -> Option<u8> {
        self.skip();
        let c = *self.s.get(self.i)?;
        c.is_ascii_alphabetic().then(|| {
            self.i += 1;
            c
        })
    }
    fn more(&mut self) -> bool {
        self.skip();
        self.s.get(self.i).is_some_and(|c| c.is_ascii_digit() || matches!(c, b'.' | b'-' | b'+'))
    }
    fn next(&mut self) -> Option<f32> {
        self.skip();
        let start = self.i;
        let mut dot = false;
        while let Some(&c) = self.s.get(self.i) {
            match c {
                b'0'..=b'9' => {}
                b'-' | b'+' if self.i == start || matches!(self.s[self.i - 1], b'e' | b'E') => {}
                b'.' if !dot => dot = true,
                b'e' | b'E' if self.i > start => dot = true,
                _ => break,
            }
            self.i += 1;
        }
        std::str::from_utf8(&self.s[start..self.i]).ok()?.parse().ok()
    }
    /// An arc's flag is one digit, even with no space after it.
    fn flag(&mut self) -> Option<bool> {
        self.skip();
        let c = *self.s.get(self.i)?;
        self.i += 1;
        Some(c == b'1')
    }
}

impl Path {
    pub fn parse(factory: &ID2D1Factory1, d: &str) -> Path {
        Path::parse_with(factory, d, false)
    }
    pub(crate) fn parse_with(factory: &ID2D1Factory1, d: &str, even_odd: bool) -> Path {
        Path::build(factory, even_odd, |sink| {
            let _ = draw(sink, d);
        })
    }

    pub(crate) fn build(factory: &ID2D1Factory1, even_odd: bool, f: impl FnOnce(&ID2D1GeometrySink)) -> Path {
        // SAFETY: the sink is opened, filled and closed here, on the factory's thread.
        let geometry = unsafe {
            factory.CreatePathGeometry().and_then(|g| {
                let sink = g.Open()?;
                sink.SetFillMode(if even_odd { D2D1_FILL_MODE_ALTERNATE } else { D2D1_FILL_MODE_WINDING });
                f(&sink);
                sink.Close()?;
                g.cast::<ID2D1Geometry>()
            })
        };
        Path { geometry: geometry.ok(), length: Default::default() }
    }

    /// The smallest box around it, without any stroke.
    pub fn bounds(&self) -> crate::geom::Rect {
        // SAFETY: no pointers besides the optional transform, which is absent.
        self.geometry.as_ref().and_then(|g| unsafe { g.GetBounds(None) }.ok()).filter(|b| b.left <= b.right).map_or(Default::default(), |b| crate::geom::rect(b.left, b.top, b.right - b.left, b.bottom - b.top))
    }

    /// Along the outline.
    pub fn length(&self) -> f32 {
        // SAFETY: no pointers besides the optional transform, which is absent.
        *self.length.get_or_init(|| self.geometry.as_ref().and_then(|g| unsafe { g.ComputeLength(None, 0.05) }.ok()).unwrap_or(0.0))
    }
}

fn draw(sink: &ID2D1GeometrySink, d: &str) -> Option<()> {
    let mut n = Numbers { s: d.as_bytes(), i: 0 };
    let (mut x, mut y) = (0.0f32, 0.0f32);
    let (mut sx, mut sy) = (0.0, 0.0);
    // The control point a smooth curve mirrors.
    let (mut cx, mut cy) = (0.0, 0.0);
    let mut open = false;
    let mut last = b' ';
    // SAFETY: figures are begun and ended in pairs, tracked by `open`.
    unsafe {
        let end = |open: &mut bool, how| {
            if *open {
                sink.EndFigure(how);
                *open = false;
            }
        };
        let mut run = || -> Option<()> {
            while let Some(c) = n.command() {
                let mut c = c;
                loop {
                    let rel = c.is_ascii_lowercase();
                    let (ox, oy) = if rel { (x, y) } else { (0.0, 0.0) };
                    let kind = c.to_ascii_uppercase();
                    if !open && !matches!(kind, b'M' | b'Z') {
                        sink.BeginFigure(v(x, y), D2D1_FIGURE_BEGIN_FILLED);
                        open = true;
                    }
                    match kind {
                        b'M' => {
                            end(&mut open, D2D1_FIGURE_END_OPEN);
                            (x, y) = (ox + n.next()?, oy + n.next()?);
                            (sx, sy) = (x, y);
                            sink.BeginFigure(v(x, y), D2D1_FIGURE_BEGIN_FILLED);
                            open = true;
                            // More pairs after a move are lines.
                            c = if rel { b'l' } else { b'L' };
                        }
                        b'L' => {
                            (x, y) = (ox + n.next()?, oy + n.next()?);
                            sink.AddLine(v(x, y));
                        }
                        b'H' => {
                            x = ox + n.next()?;
                            sink.AddLine(v(x, y));
                        }
                        b'V' => {
                            y = oy + n.next()?;
                            sink.AddLine(v(x, y));
                        }
                        b'C' | b'S' => {
                            let (x1, y1) = if kind == b'C' {
                                (ox + n.next()?, oy + n.next()?)
                            } else if matches!(last, b'C' | b'S') {
                                (2.0 * x - cx, 2.0 * y - cy)
                            } else {
                                (x, y)
                            };
                            (cx, cy) = (ox + n.next()?, oy + n.next()?);
                            (x, y) = (ox + n.next()?, oy + n.next()?);
                            sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v(x1, y1), point2: v(cx, cy), point3: v(x, y) });
                        }
                        b'Q' | b'T' => {
                            (cx, cy) = if kind == b'Q' {
                                (ox + n.next()?, oy + n.next()?)
                            } else if matches!(last, b'Q' | b'T') {
                                (2.0 * x - cx, 2.0 * y - cy)
                            } else {
                                (x, y)
                            };
                            (x, y) = (ox + n.next()?, oy + n.next()?);
                            sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: v(cx, cy), point2: v(x, y) });
                        }
                        b'A' => {
                            let (rx, ry, turn) = (n.next()?.abs(), n.next()?.abs(), n.next()?);
                            let (large, sweep) = (n.flag()?, n.flag()?);
                            (x, y) = (ox + n.next()?, oy + n.next()?);
                            sink.AddArc(&D2D1_ARC_SEGMENT {
                                point: v(x, y),
                                size: D2D_SIZE_F { width: rx, height: ry },
                                rotationAngle: turn,
                                sweepDirection: if sweep { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE },
                                arcSize: if large { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
                            });
                        }
                        b'Z' => {
                            end(&mut open, D2D1_FIGURE_END_CLOSED);
                            (x, y) = (sx, sy);
                        }
                        _ => return None,
                    }
                    last = kind;
                    if kind == b'Z' || !n.more() {
                        break;
                    }
                }
            }
            Some(())
        };
        let done = run();
        end(&mut open, D2D1_FIGURE_END_OPEN);
        done
    }
}
