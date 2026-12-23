//! The dotted orb, from the thinking-orbs package (MIT licence): a globe that fills like a tank and
//! a breathing ring that fills clockwise, with the reading that sits under them
//! (`renderer/components/ui/complication.tsx`).
use super::js;
use blobi_ui::css::Filter;
use blobi_ui::geom::Color;
use blobi_ui::gfx::Canvas;
use blobi_ui::ui::*;
use std::f64::consts::{PI, TAU};
use std::rc::Rc;

#[derive(Clone, Copy, Debug)]
pub struct Dot {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub r: f64,
    /// How far from full ink, 0 to 1.
    pub white: f64,
    pub a: f64,
}

/// Turns a point on the unit sphere by `yaw`, tips it by `tilt`, and puts it on screen.
fn projector(yaw: f64, tilt: f64, centre: f64, scale: f64) -> impl Fn(f64, f64, f64) -> (f64, f64, f64) {
    let (st, ct) = tilt.sin_cos();
    let (sy, cy) = yaw.sin_cos();
    move |x, y, z| {
        let (x1, z1) = (x * cy + z * sy, -x * sy + z * cy);
        let (y1, z2) = (y * ct - z1 * st, y * st + z1 * ct);
        (centre + x1 * scale, centre - y1 * scale, z2)
    }
}

/// Drops what cannot be seen and puts the nearest last.
fn finish(mut dots: Vec<Dot>, least: f64) -> Vec<Dot> {
    dots.retain(|d| d.a >= 0.02);
    dots.iter_mut().for_each(|d| d.r = d.r.max(least));
    dots.sort_by(|a, b| a.z.total_cmp(&b.z));
    dots
}

/// A dotted globe turning left to right, filled like a tank from the bottom. The line ripples, so
/// a full or an empty globe still reads as liquid.
pub fn tank(fill: f64, size: f64, t: f64) -> Vec<Dot> {
    let project = projector(t * 0.55, 0.35, size / 2.0, size * 0.44);
    let unit = size / 64.0;
    let mut dots = Vec::with_capacity(160);
    for ring in 0..9 {
        let lat = ((ring as f64 + 0.5) / 9.0 - 0.5) * PI;
        let count = js::round(24.0 * lat.cos()).max(4.0) as usize;
        for i in 0..count {
            let lon = i as f64 / count as f64 * TAU;
            let wy = lat.sin();
            let (x, y, z) = project(lat.cos() * lon.cos(), wy, lat.cos() * lon.sin());
            let near = (z + 1.0) / 2.0;
            let level = -1.0 + 2.0 * fill + (lon * 3.0 + t * 2.2).sin() * 0.05;
            dots.push(if wy > level { Dot { x, y, z, r: (0.25 + 0.4 * near) * unit, white: 0.7 - 0.3 * near, a: 0.22 } } else { Dot { x, y, z, r: (0.4 + 0.75 * near) * unit, white: 0.5 - 0.48 * near, a: 1.0 } });
        }
    }
    finish(dots, 0.25 * unit)
}

/// The package's "breathing" orb at its 64 px preset: eleven lanes of dots around a face-on ring.
fn breathing(size: f64, t: f64) -> Vec<Dot> {
    const LANES: usize = 11;
    const SEGS: usize = 44;
    const WOBBLE: f64 = 0.368;
    const DOT: f64 = 0.956;
    const TILT: f64 = 0.3;
    let r0 = size / 2.0 * 0.78;
    let project = projector(0.0, TILT, size / 2.0, 1.0);
    let rs = (size / 300.0).powf(0.6);
    // The ring is tipped back by as much as the camera is tipped forward, so it is seen face on.
    let (sta, cta) = (-TILT).sin_cos();
    let (u, v) = ((1.0, 0.0, 0.0), (0.0, cta, sta));
    let n = (u.1 * v.2 - u.2 * v.1, u.2 * v.0 - u.0 * v.2, u.0 * v.1 - u.1 * v.0);
    let base = r0 / (1.0 + 0.85 * 0.23 * WOBBLE);
    let mid = (LANES - 1) as f64 / 2.0;
    let mut dots = Vec::with_capacity(LANES * SEGS);
    for w in 0..LANES {
        let off = (w as f64 - mid) * 0.075;
        let edge = (w as f64 - mid).abs() / mid;
        for k in 0..SEGS {
            let a = k as f64 / SEGS as f64 * TAU;
            let wob = (0.16 * (a * 3.0 - t * 1.7 + w as f64 * 0.22).sin() + 0.07 * (a * 5.0 + t * 1.1).sin()) * WOBBLE;
            let (sa, ca) = a.sin_cos();
            let p = (u.0 * ca + v.0 * sa + n.0 * off, u.1 * ca + v.1 * sa + n.1 * off, u.2 * ca + v.2 * sa + n.2 * off);
            let l = (p.0 * p.0 + p.1 * p.1 + p.2 * p.2).sqrt();
            let rr = base * (1.0 + wob);
            let (x, y, z) = project(p.0 / l * rr, p.1 / l * rr, p.2 / l * rr);
            let depth = (z / r0 + 1.0) / 2.0;
            dots.push(Dot { x, y, z, r: (1.1 * DOT + 1.7 * DOT * depth) * (1.0 - 0.25 * edge) * rs, white: 0.52 - 0.44 * depth + 0.18 * edge, a: 0.4 + 0.6 * depth });
        }
    }
    finish(dots, 0.3)
}

/// The breathing ring, filled clockwise from the top: dots up to `fill` keep their full ink, the
/// rest fade to an outline.
pub fn ring_frame(fill: f64, size: f64, t: f64) -> Vec<Dot> {
    let mut dots = breathing(size, t);
    let centre = size / 2.0;
    for d in &mut dots {
        let turn = ((d.x - centre).atan2(centre - d.y) / TAU + 1.0) % 1.0;
        if turn <= fill {
            d.white = d.white.min(0.12);
            d.r *= 1.2;
        } else {
            d.a *= 0.16;
        }
    }
    dots
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// Fills like a tank, for an amount.
    Globe,
    /// Fills clockwise, for time passing.
    Ring,
}

/// The orb at 64 px. `fill` is read afresh for every frame, so progress does not restart it.
/// Paused it holds the frame it stopped at.
pub fn orb(cx: &Cx, form: Form, color: Color, paused: bool, fill: impl Fn() -> f64 + 'static) -> Node {
    let cx = &cx.scope("Orb");
    let still = paused || cx.calm();
    let held = cx.state(|| None::<f64>);
    let app = cx.app();
    // The package's own pace for these two.
    let speed = if form == Form::Globe { 1.82 } else { 3.24 };
    let calm = cx.calm();
    let since = app.seconds() * speed;
    let hold = held.quiet(|h| {
        *h = still.then(|| h.unwrap_or(since));
        *h
    });
    canvas("block", !still, move |c, b, _| {
        let t = if calm { 0.6 } else { hold.unwrap_or_else(|| app.seconds() * speed) };
        let size = b.w as f64;
        let dots = match form {
            Form::Globe => tank(fill(), size, t),
            Form::Ring => ring_frame(fill(), size, t),
        };
        let draw = |c: &mut Canvas| {
            for d in &dots {
                // On a dark ground ink is light: `white` takes it back towards black.
                let k = 1.0 - d.white.clamp(0.0, 1.0) as f32;
                let ink = Color { r: color.r * k, g: color.g * k, b: color.b * k, a: color.a * d.a.min(1.0) as f32 };
                c.dot(b.x + d.x as f32, b.y + d.y as f32, d.r as f32, ink);
            }
        };
        // The original is a picture of 64 px: enlarged, it goes soft by about half of one of its dots.
        if c.matrix().factor() > c.scale() * 1.5 {
            c.filtered(&Filter { blur: 0.5 / c.scale(), ..Default::default() }, draw);
        } else {
            draw(c);
        }
    })
    .size(64.0, 64.0)
}

pub struct Complication {
    /// How full it is, 0 to 1.
    pub fill: f64,
    pub form: Form,
    /// A plain colour, no alpha.
    pub color: Color,
    pub value: String,
    pub label: String,
    /// Replaces the label while hovered.
    pub hint: Option<String>,
    /// Frozen and grey: nothing to report.
    pub idle: bool,
    /// The orb alone, for a card that puts its own words beside it.
    pub compact: bool,
    pub click: Option<Rc<dyn Fn()>>,
}

/// One reading in the glance row, in the shape every reading shares: an orb, its value, and a
/// label that turns into detail on hover.
pub fn complication(cx: &Cx, p: Complication) -> Node {
    let cx = &cx.scope("Complication");
    let hovered = cx.state(|| false);
    let hex = |c: Color| format!("rgb({},{},{})", (c.r * 255.0).round(), (c.g * 255.0).round(), (c.b * 255.0).round());
    let color = hex(p.color);
    let (over, out) = (hovered.clone(), hovered.clone());
    let fill = p.fill;
    let live = cx.state(|| fill);
    live.quiet(|f| *f = fill);
    let grey = Color::hex(0xaaaab2);
    let mut n = div(format!(
        "group/c flex shrink-0 flex-col items-center outline-none focus-visible:outline-2 focus-visible:outline-ios-blue {} {}",
        if p.compact { "w-[64px]" } else { "w-[72px]" },
        if p.click.is_some() { "cursor-pointer" } else { "cursor-default" }
    ))
    .on_enter(move |_| over.set(true))
    .on_leave(move |_| out.set(false))
    .child(
        div("relative -mt-2 mb-0")
            .animate(pose().scale(if hovered.get() { 1.04 } else { 1.0 }))
            .transition(spring(400.0, 26.0))
            // Light from the filled part, stronger the fuller the globe.
            .child(div("pointer-events-none absolute inset-2 rounded-full blur-lg transition-opacity duration-500").css(format!("background:{color};opacity:{}", if p.idle { 0.0 } else { 0.06 + 0.22 * fill })))
            .child(orb(cx, p.form, if p.idle { grey } else { p.color }, p.idle, move || live.get())),
    );
    if let Some(click) = p.click {
        let keyed = click.clone();
        n = n
            .focusable(true)
            .on_click(move |ev| {
                ev.stop();
                click();
            })
            .on_key(move |ev| {
                if ev.is("Enter") || ev.is(" ") {
                    keyed();
                }
            });
    }
    if p.compact {
        return n;
    }
    // The reading: the number leads, its unit sits small beside it.
    let reading = span("mt-3 flex items-baseline gap-[1px] text-[17px] font-semibold tabular-nums leading-none tracking-[-0.03em]").css(format!("color:{}", if p.idle { "rgba(255,255,255,0.4)" } else { &color }));
    n = n.child(match p.value.strip_suffix('%') {
        Some(number) => reading.child(number).child(span("text-[11px] font-medium text-white/50").child("%")),
        None => reading.child(&p.value),
    });
    // The label at rest; on hover the detail fades in over it.
    n.child(
        span("relative mt-2 grid h-[11px] place-items-center whitespace-nowrap text-[11px] font-medium leading-none tabular-nums")
            .child(span(format!("col-start-1 row-start-1 text-white/50 transition-opacity duration-150 {}", if p.hint.is_some() { "group-hover/c:opacity-0" } else { "" })).child(&p.label))
            .child(p.hint.map(|h| span("col-start-1 row-start-1 text-white/80 opacity-0 transition-opacity duration-150 group-hover/c:opacity-100").child(h))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tank_fills_from_the_bottom() {
        let lit = |fill| tank(fill, 64.0, 0.0).iter().filter(|d| d.a == 1.0).count();
        assert!(lit(0.0) < lit(0.5) && lit(0.5) < lit(1.0));
        let half = tank(0.5, 64.0, 0.0);
        let mean = |on: bool| {
            let y: Vec<f64> = half.iter().filter(|d| (d.a == 1.0) == on).map(|d| d.y).collect();
            y.iter().sum::<f64>() / y.len() as f64
        };
        assert!(mean(true) > mean(false), "the full part is the lower one");
    }

    #[test]
    fn a_ring_fills_clockwise_from_the_top() {
        let quarter = ring_frame(0.25, 64.0, 0.0);
        assert_eq!(quarter.len(), 11 * 44);
        assert!(quarter.iter().filter(|d| d.a > 0.3).all(|d| d.x >= 31.9 && d.y <= 32.1));
    }
}
