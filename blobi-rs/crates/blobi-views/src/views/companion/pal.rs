//! The nine pals drawn by Blobi itself (`renderer/components/ui/Pal.tsx`).
use super::gaze::{on_gaze, Look};
use blobi_ui::ui::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PalState {
    #[default]
    Default,
    Working,
    Sleeping,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reaction {
    Hop,
    Wiggle,
    Spin,
    Squish,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Mood {
    #[default]
    Calm,
    Love,
    Dizzy,
}

const INK: &str = "#2B2530";

thread_local! {
    static DICE: Cell<u64> = const { Cell::new(0) };
}
/// From 0 up to 1. Good enough to keep pals from blinking together.
pub(super) fn chance() -> f64 {
    let mut n = DICE.get();
    if n == 0 {
        n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) | 1;
    }
    n ^= n << 13;
    n ^= n >> 7;
    n ^= n << 17;
    DICE.set(n);
    (n >> 11) as f64 / (1u64 << 53) as f64
}

/// What a poke does, from when the last ones were.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Poke {
    One,
    /// Three within two seconds.
    Love,
    /// Six within four seconds.
    Dizzy,
}
fn poked(taps: &mut Vec<f64>, now: f64) -> Poke {
    taps.retain(|t| now - t < 4.0);
    taps.push(now);
    if taps.len() >= 6 {
        taps.clear();
        Poke::Dizzy
    } else if taps.iter().filter(|t| now - **t < 2.0).count() >= 3 {
        Poke::Love
    } else {
        Poke::One
    }
}

/// The whole body, moved by reactions: up and down, wide, tall, turned.
#[derive(Clone)]
struct Body {
    app: App,
    calm: bool,
    y: Mv,
    wide: Mv,
    tall: Mv,
    turn: Mv,
}
impl Body {
    fn play(&self, v: &Mv, frames: &[f32], trans: &Trans) {
        // With less movement asked for, it is at once where it would end.
        if self.calm {
            v.set(frames.last().copied().unwrap_or_default())
        } else {
            self.app.play(v, frames, trans)
        }
    }
    fn react(&self, r: Reaction) {
        match r {
            Reaction::Hop => {
                let t = tween(0.7).times(&[0.0, 0.35, 0.6, 0.8, 1.0]).ease(EASE_OUT);
                self.play(&self.y, &[0.0, -22.0, 0.0, -7.0, 0.0], &t);
                self.play(&self.tall, &[1.0, 1.08, 0.86, 1.03, 1.0], &t);
                self.play(&self.wide, &[1.0, 0.94, 1.1, 0.99, 1.0], &t);
            }
            Reaction::Wiggle => self.play(&self.turn, &[0.0, -9.0, 9.0, -6.0, 6.0, 0.0], &tween(0.6).ease(EASE_IN_OUT)),
            Reaction::Spin => {
                let t = tween(0.7).ease(EASE_IN_OUT);
                self.play(&self.turn, &[0.0, 360.0], &t);
                self.play(&self.y, &[0.0, -14.0, 0.0], &t);
            }
            Reaction::Squish => {
                let t = tween(0.55).ease(EASE_OUT);
                self.play(&self.wide, &[1.0, 1.22, 0.94, 1.04, 1.0], &t);
                self.play(&self.tall, &[1.0, 0.78, 1.08, 0.98, 1.0], &t);
            }
        }
    }
}

/// Everything a pal's drawing depends on.
struct Life {
    state: PalState,
    calm: bool,
    blink: bool,
    mood: Mood,
    pokes: u32,
    /// It was another pal before.
    changed: bool,
    look: (Mv, Mv),
}

/// Shuts the eyes for a moment, at irregular gaps, with nothing running in between.
fn blink_later(app: App, shut: State<bool>, next: Rc<RefCell<Option<Timeout>>>) {
    let (a, s, n) = (app.clone(), shut.clone(), next.clone());
    let wait = app.after(2.2 + chance() * 3.4, move || {
        s.set(true);
        let (a2, s2, n2) = (a.clone(), s.clone(), n.clone());
        let open = a.after(0.13, move || {
            s2.set(false);
            blink_later(a2, s2, n2);
        });
        *n.borrow_mut() = Some(open);
    });
    *next.borrow_mut() = Some(wait);
}

/// A pal of `size` pixels, alive: it blinks now and then, its eyes follow the pointer, a poke makes
/// it react (a hop, a wiggle, a spin, a squish), three quick pokes make it fall in love, and six
/// make it dizzy. Asleep it only breathes; working, it hunches and focuses.
pub fn pal(cx: &Cx, kind: &str, size: f32, state: PalState, interactive: bool, paused: bool) -> Node {
    let cx = &cx.scope("Pal");
    let app = cx.app();
    let calm = cx.calm();
    let still = paused || calm;
    let asleep = state == PalState::Sleeping;
    let blink = cx.state(|| false);
    let mood = cx.state(Mood::default);
    let (hearts, pokes) = (cx.state(|| 0u32), cx.state(|| 0u32));
    let taps = cx.state(Vec::new);
    let first = cx.state(|| kind.to_string());
    let look = (cx.motion(0.0), cx.motion(0.0));
    let body = Body { app: app.clone(), calm, y: cx.motion(0.0), wide: cx.motion(1.0), tall: cx.motion(1.0), turn: cx.motion(0.0) };

    let blinks = !still && !asleep;
    cx.effect(blinks, {
        let (app, blink) = (app.clone(), blink.clone());
        move || {
            let next = Rc::new(RefCell::new(None::<Timeout>));
            if blinks {
                blink_later(app, blink, next.clone());
            }
            move || {
                if let Some(t) = next.take() {
                    t.cancel();
                }
            }
        }
    });

    // The eyes follow the pointer, a little: toward it, never far.
    let attentive = interactive && blinks;
    let aim = {
        let (app, look) = (app.clone(), look.clone());
        move |x: f32, y: f32| {
            let soft = spring(140.0, 18.0);
            app.glide(&look.0, x * 2.2, &soft);
            app.glide(&look.1, y * 1.6, &soft);
        }
    };
    cx.effect(attentive, {
        let aim = aim.clone();
        move || {
            if !attentive {
                aim(0.0, 0.0);
            }
        }
    });
    let width = cx.viewport().0;
    on_gaze(cx, move |to| {
        if let (true, Look::At(p)) = (attentive, to) {
            aim(((p.x - width / 2.0) / 400.0).clamp(-1.0, 1.0), ((p.y - 60.0) / 160.0).clamp(-1.0, 1.0));
        }
    });

    // Now and then, with nobody poking it, a pal does its own little thing.
    if !still && state == PalState::Default {
        let cx = cx.scope(kind);
        let every = cx.memo((), |_| 7.0 + chance() * 5.0);
        let own = match kind {
            "bun" | "pip" | "pengu" => Reaction::Hop,
            "toasty" | "cloudy" | "boba" => Reaction::Wiggle,
            _ => Reaction::Squish,
        };
        let body = body.clone();
        cx.interval((), every, move || body.react(own));
    }

    let poke = {
        let (body, mood, hearts, pokes) = (body.clone(), mood.clone(), hearts.clone(), pokes.clone());
        move |_: &mut Ev| {
            if asleep {
                return body.react(Reaction::Squish);
            }
            pokes.update(|n| *n += 1);
            let calm_down = |secs: f64| {
                let mood = mood.clone();
                app.after(secs, move || mood.set(Mood::Calm));
            };
            match taps.quiet(|t| poked(t, app.seconds())) {
                Poke::Dizzy => {
                    mood.set(Mood::Dizzy);
                    body.play(&body.turn, &[0.0, -14.0, 14.0, -10.0, 10.0, -4.0, 4.0, 0.0], &tween(1.3).ease(EASE_IN_OUT));
                    calm_down(1.5);
                }
                Poke::Love => {
                    mood.set(Mood::Love);
                    hearts.update(|n| *n += 1);
                    body.react(Reaction::Hop);
                    calm_down(1.6);
                }
                Poke::One => body.react([Reaction::Hop, Reaction::Wiggle, Reaction::Spin, Reaction::Squish][(chance() * 4.0) as usize % 4]),
            }
        }
    };

    let life = Life { state, calm, blink: blink.get(), mood: mood.get(), pokes: pokes.get(), changed: first.with(|f| f != kind), look };
    let drawn = match kind {
        "bun" => bun(&life),
        "pip" => pip(&life),
        "toasty" => toasty(&life),
        "jelly" => jelly(&life),
        "cloudy" => cloudy(&life),
        "boba" => boba(&life),
        "pengu" => pengu(&life),
        "waffle" => waffle(&life),
        _ => mochi(&life),
    };
    let n = svg(if interactive { "pointer-events-auto cursor-pointer select-none" } else { "select-none" })
        .css("overflow:visible")
        .view(0.0, 0.0, 100.0, 100.0)
        .size(size, size)
        .label(format!("{kind} companion"))
        .child(ellipse(50.0, 93.0, 26.0, 4.0, "#000").attr("opacity", 0.28))
        .child(
            shape::g()
                .bind(Prop::Y, &body.y)
                .bind(Prop::ScaleX, &body.wide)
                .bind(Prop::ScaleY, &body.tall)
                .bind(Prop::Rotate, &body.turn)
                .children(drawn.into_iter().enumerate().map(|(i, n)| n.key(format!("{kind}{i}")))),
        )
        .child(asleep.then(|| cap(kind, calm)))
        .child((life.mood == Mood::Love).then(|| shape::g().key(format!("hearts{}", hearts.get())).child(heart(38.0, 0.0, "#FF6B8B")).child(heart(52.0, 0.18, "#FF8FA8")).child(heart(64.0, 0.36, "#FF6B8B"))));
    if interactive {
        n.on_click(poke)
    } else {
        n
    }
}

// ---- pieces
// The original asks for its shapes to scale and turn about their feet or their shoulders, but Motion
// puts every SVG shape's origin back to the middle of its box, which is what is seen.

fn path(d: &str, fill: &str) -> Node {
    shape::path().attr("d", d).attr("fill", fill)
}
fn ellipse(x: f32, y: f32, rx: f32, ry: f32, fill: &str) -> Node {
    shape::ellipse().attr("cx", x).attr("cy", y).attr("rx", rx).attr("ry", ry).attr("fill", fill)
}
fn circle(x: f32, y: f32, r: f32, fill: &str) -> Node {
    shape::circle().attr("cx", x).attr("cy", y).attr("r", r).attr("fill", fill)
}
fn block(x: f32, y: f32, w: f32, h: f32, rx: f32, fill: &str) -> Node {
    shape::rect().attr("x", x).attr("y", y).attr("width", w).attr("height", h).attr("rx", rx).attr("fill", fill)
}
fn lines(stroke: &str, width: f32) -> Node {
    shape::g().attr("stroke", stroke).attr("stroke-width", width).attr("stroke-linecap", "round").attr("fill", "none")
}
fn line(d: &str) -> Node {
    shape::path().attr("d", d)
}
fn turned(n: Node, deg: f32, x: f32, y: f32) -> Node {
    n.attr("transform", format!("rotate({deg} {x} {y})"))
}
fn down(id: &str, from: &str, to: &str) -> Node {
    let stop = |at: u8, color: &str| shape::stop().attr("offset", at).attr("stop-color", color);
    shape::g().child(shape::linear_gradient().attr("id", id).attr("x1", 0).attr("y1", 0).attr("x2", 0).attr("y2", 1).child(stop(0, from)).child(stop(1, to)))
}

impl Life {
    /// Moves for ever, unless less movement is asked for.
    fn forever(&self, n: Node, p: Pose, secs: f32) -> Node {
        self.forever_as(n, p, tween(secs).ease(EASE_IN_OUT))
    }
    fn forever_as(&self, n: Node, p: Pose, t: Trans) -> Node {
        if self.calm {
            n
        } else {
            n.animate(p).transition(t.forever())
        }
    }
    fn asleep(&self) -> bool {
        self.state == PalState::Sleeping
    }
    fn working(&self) -> bool {
        self.state == PalState::Working
    }
    fn loved(&self) -> bool {
        self.mood == Mood::Love
    }

    /// Open, shut asleep, a smile when in love, crossed when dizzy; they look where the pointer is.
    fn eyes(&self, y: f32, gap: f32, r: f32, mood: Mood) -> Node {
        let xs = [50.0 - gap, 50.0 + gap];
        if self.asleep() {
            return lines(INK, 2.4).children(xs.map(|x| line(&format!("M{} {y} Q{x} {} {} {y}", x - r, y + r * 1.3, x + r))));
        }
        match mood {
            Mood::Love => lines(INK, 2.6).children(xs.map(|x| line(&format!("M{} {} Q{x} {} {} {}", x - r, y + r * 0.5, y - r * 1.2, x + r, y + r * 0.5)))),
            Mood::Dizzy => {
                let k = r * 0.8;
                lines(INK, 2.4).children(xs.map(|x| line(&format!("M{} {} L{} {} M{} {} L{} {}", x - k, y - k, x + k, y + k, x + k, y - k, x - k, y + k))))
            }
            Mood::Calm => {
                let squint = self.working();
                let tall = if self.blink { 0.7 } else { r * if squint { 0.8 } else { 1.15 } };
                let eyes = shape::g()
                    .bind(Prop::X, &self.look.0)
                    .bind(Prop::Y, &self.look.1)
                    .children(xs.map(|x| shape::g().child(ellipse(x, y, r, tall, INK)).child((!self.blink).then(|| circle(x + r * 0.32, y - r * 0.4, r * 0.34, "#fff")))));
                shape::g().attr("transform", format!("translate(0 {})", if squint { 1.5 } else { 0.0 })).child(eyes)
            }
        }
    }
    fn cheeks(&self, y: f32, gap: f32, color: &str, strong: bool) -> Node {
        shape::g().attr("opacity", if strong { 0.85 } else { 0.55 }).child(ellipse(50.0 - gap, y, 5.0, 3.2, color)).child(ellipse(50.0 + gap, y, 5.0, 3.2, color))
    }
    /// A smile that opens when something good happens, and an "o" when dizzy.
    fn mouth(&self, y: f32) -> Node {
        match self.mood {
            Mood::Dizzy => ellipse(50.0, y + 1.0, 2.6, 3.0, INK),
            Mood::Love => path(&format!("M44 {} Q50 {} 56 {} Z", y - 1.0, y + 8.0, y - 1.0), INK),
            Mood::Calm if self.asleep() => ellipse(50.0, y + 1.0, 1.8, 1.4, INK).attr("opacity", 0.7),
            Mood::Calm => lines(INK, 1.9).child(line(&format!("M45.5 {y} Q48 {} 50 {y} Q52 {} 54.5 {y}", y + 3.2, y + 3.2))),
        }
    }
}

const PINK: &str = "#F59CB4";

fn heart(x: f32, delay: f32, color: &str) -> Node {
    path("M0 3 C0 -1.5 6 -1.5 6 3 C6 6.5 0 10 0 10 C0 10 -6 6.5 -6 3 C-6 -1.5 0 -1.5 0 3 Z", color)
        .initial(pose().opacity(0).x(x).y(28).scale(0.4))
        .animate(pose().opacity([0, 1, 1, 0]).x(x + if x > 50.0 { 6.0 } else { -6.0 }).y(-6).scale([0.4, 1.0, 1.1, 0.9]))
        .transition(tween(1.3).delay(delay).ease(EASE_OUT))
}

/// The night cap, on the top of its head.
fn cap(kind: &str, calm: bool) -> Node {
    let (x, y) = match kind {
        "bun" => (56, 44),
        "pip" => (54, 29),
        "toasty" => (52, 15),
        "jelly" => (56, 18),
        "cloudy" => (54, 27),
        "boba" | "waffle" => (54, 22),
        "pengu" => (56, 28),
        _ => (56, 27),
    };
    let hat = shape::g()
        .child(path("M-13 0 Q-6 -24 12 -17 Q9 -8 14 0 Z", "#6B7BFF"))
        .child(block(-14.0, -2.5, 28.0, 6.0, 3.0, "#fff"))
        .child(circle(12.5, -18.0, 4.2, "#fff"))
        .initial(pose().opacity(0).y(if calm { 0 } else { -8 }))
        .animate(pose().opacity(1).y(0));
    shape::g().key("cap").attr("transform", format!("translate({x} {y}) rotate(14)")).child(hat)
}

// ---- the nine

/// Mochi: a squishy rice cake with a leaf on its head. It squishes, wobbles and blushes.
fn mochi(l: &Life) -> Vec<Node> {
    let (p, secs) = match l.state {
        PalState::Sleeping => (pose().scale_y([1.0, 1.04, 1.0]).scale_x([1.0, 0.98, 1.0]), 3.4),
        PalState::Working => (pose().y([0.0, 1.5, 0.0]), 0.5),
        PalState::Default => (pose().scale_y([1.0, 1.025, 1.0]).scale_x([1.0, 0.99, 1.0]), 2.6),
    };
    let g = shape::g()
        .child(path("M14 62 C14 36 30 28 50 28 C70 28 86 36 86 62 C86 80 72 86 50 86 C28 86 14 80 14 62 Z", "url(#mochi-body)"))
        .child(turned(ellipse(38.0, 40.0, 9.0, 4.5, "#fff").attr("opacity", 0.55), -18.0, 38.0, 40.0))
        .child(path("M50 29 C46 20 38 18 34 21 C38 26 44 28 50 29 Z", "#8FD19E"))
        .child(path("M50 29 C52 22 58 19 63 21 C60 26 55 28 50 29 Z", "#6FBE86"))
        .child(l.cheeks(64.0, 21.0, PINK, l.loved()))
        .child(l.eyes(58.0, 13.0, 3.4, l.mood))
        .child(l.mouth(67.0));
    vec![down("mochi-body", "#FFF6F8", "#F6CBD8"), l.forever(g, p, secs)]
}

/// Bun: a bunny whose ears flop on their own and fly up when it hops.
fn bun(l: &Life) -> Vec<Node> {
    let ear = |x: f32, phase: f32, tilt: f32| {
        let g = shape::g().child(ellipse(x, 25.0, 8.5, 21.0, "#F1ECFF")).child(ellipse(x, 27.0, 4.2, 15.0, "#F7B6CB"));
        // Ears that came with the pal hang still until it has slept; they flop on one that turned into a bunny.
        let g = if l.changed { g } else { g.no_initial() };
        if l.asleep() {
            g.animate(pose().rotate(tilt * 2.2)).transition(tween(if l.calm { 0.0 } else { 0.6 }))
        } else if l.calm {
            g.animate(pose().rotate(tilt)).transition(instant())
        } else {
            g.animate(pose().rotate([tilt, tilt + 5.0, tilt, tilt - 3.0, tilt])).transition(tween(3.6).ease(EASE_IN_OUT).forever().delay(phase))
        }
    };
    let (p, secs) = match l.state {
        PalState::Sleeping => (pose().scale_y([1.0, 1.03, 1.0]), 2.8),
        PalState::Working => (pose().y([0.0, 1.2, 0.0]), 0.5),
        PalState::Default => (pose().scale_y([1.0, 1.02, 1.0]), 2.8),
    };
    let g = shape::g()
        .child(ellipse(50.0, 66.0, 31.0, 27.0, "#F1ECFF"))
        .child(ellipse(50.0, 78.0, 19.0, 11.0, "#FFFFFF").attr("opacity", 0.7))
        .child(l.cheeks(68.0, 21.0, PINK, l.loved()))
        .child(l.eyes(61.0, 13.0, 3.3, l.mood))
        .child(path("M47.5 66 L52.5 66 L50 69 Z", "#F08FAE"))
        .child(l.mouth(71.0))
        .child(l.loved().then(|| block(47.5, 75.0, 5.0, 4.5, 1.0, "#fff")));
    vec![ear(36.0, 0.0, -6.0), ear(64.0, 0.7, 6.0), l.forever(g, p, secs)]
}

/// A wing or a flipper, which beats once for every poke.
fn wing(l: &Life, side: &str, beat: [f32; 2], secs: f32, drawn: Node) -> Node {
    let g = shape::g().key(format!("{side}{}", l.pokes)).child(drawn);
    if l.pokes == 0 || l.calm {
        return g;
    }
    g.initial(pose().rotate(0)).animate(pose().rotate([0.0, beat[0], 0.0, beat[1], 0.0])).transition(tween(secs))
}

/// Pip: a round little chick. It flaps when it hops and tilts its head, curious.
fn pip(l: &Life) -> Vec<Node> {
    let feet = lines("#F59A2B", 3.0).child(line("M42 86 L40 93 M42 86 L45 92")).child(line("M58 86 L56 92 M58 86 L61 93"));
    let (p, secs) = match l.state {
        PalState::Sleeping => (pose().scale_y([1.0, 1.03, 1.0]), 3.2),
        PalState::Working => (pose().y([0.0, 1.2, 0.0]), 0.45),
        PalState::Default => (pose().rotate([0.0, 2.5, 0.0, -2.5, 0.0]), 4.0),
    };
    let g = shape::g()
        .child(wing(l, "wl", [-35.0, -25.0], 0.5, turned(ellipse(17.0, 62.0, 7.0, 12.0, "#FFC929"), 12.0, 17.0, 62.0)))
        .child(wing(l, "wr", [35.0, 25.0], 0.5, turned(ellipse(83.0, 62.0, 7.0, 12.0, "#FFC929"), -12.0, 83.0, 62.0)))
        .child(circle(50.0, 58.0, 31.0, "#FFD84D"))
        .child(ellipse(50.0, 73.0, 18.0, 12.0, "#FFEA94").attr("opacity", 0.8))
        .child(lines("#F5B81E", 3.2).child(line("M44 28 Q42 19 46 17 M50 27 Q50 16 54 15 M56 28 Q60 20 63 21")))
        .child(l.cheeks(62.0, 21.0, "#FF9F7A", l.loved()))
        .child(l.eyes(53.0, 13.0, 3.4, l.mood))
        .child(path("M45 60 Q50 57.5 55 60 Q52.5 67 50 67 Q47.5 67 45 60 Z", "#FF9433"));
    vec![feet, l.forever(g, p, secs)]
}

/// Toasty: a slice of toast with a pat of butter. Poke it enough and it browns.
fn toasty(l: &Life) -> Vec<Node> {
    let toast = (l.pokes as f32 / 8.0).min(1.0);
    let (crust, crumb) = if toast > 0.7 {
        ("#9C5E2E", "#D9A55F")
    } else if toast > 0.35 {
        ("#C98641", "#EDC27A")
    } else {
        ("#DDA05A", "#F8DC9A")
    };
    let burnt = toast > 0.7;
    let (p, secs) = match l.state {
        PalState::Sleeping => (pose().scale_y([1.0, 1.03, 1.0]), 3.4),
        PalState::Working => (pose().y([0.0, 1.2, 0.0]), 0.5),
        PalState::Default => (pose().rotate([-2.0, 2.0, -2.0]), 3.6),
    };
    let bread = |d: &str, fill: &str| shape::path().attr("d", d).css(format!("fill:{fill};transition:fill 0.8s"));
    let g = shape::g()
        .child(bread("M20 88 V50 C8 46 8 22 32 21 C38 11 62 11 68 21 C92 22 92 46 80 50 V88 Q50 93 20 88 Z", crust))
        .child(bread("M26 84 V48 C17 45 17 27 34 26.5 C40 18 60 18 66 26.5 C83 27 83 45 74 48 V84 Q50 88 26 84 Z", crumb))
        .child(turned(block(55.0, 30.0, 14.0, 11.0, 2.5, "#FFE680"), 8.0, 62.0, 35.0))
        .child(turned(block(56.5, 31.5, 5.0, 3.0, 1.0, "#fff").attr("opacity", 0.6), 8.0, 62.0, 35.0))
        .child(l.cheeks(62.0, 19.0, "#F28F73", l.loved() || burnt))
        .child(l.eyes(54.0, 12.0, 3.3, if burnt && l.mood == Mood::Calm { Mood::Dizzy } else { l.mood }))
        .child(l.mouth(67.0));
    let smoke = || {
        shape::g().key("smoke").initial(pose().opacity(0)).animate(pose().opacity(1)).exit(pose().opacity(0)).children((0..3).map(|i| {
            circle(38.0 + i as f32 * 12.0, 22.0, 3.0, "#B8B2BC").initial(pose().cy(22).opacity(0.7)).animate(pose().cy([22, 6]).opacity([0.7, 0.0]).r([2.5, 5.0])).transition(tween(1.6).forever().delay(i as f32 * 0.5))
        }))
    };
    vec![l.forever(g, p, secs), presence(Leave::Sync).child(burnt.then(smoke))]
}

/// Jelly: a jellyfish that floats, pulses and trails four tentacles.
fn jelly(l: &Life) -> Vec<Node> {
    // In the original they are told to wave but skip their entrance, so they never start.
    let arm = |x: f32| lines("#BFA9FF", 4.2).child(line(&format!("M{x} 60 Q{} 70 {x} 78 T{x} 94", x - 5.0)));
    let p = pose().y([0.0, -4.0, 0.0]);
    let (p, secs) = match l.state {
        PalState::Working => (p.scale_y([1.0, 0.94, 1.0]).scale_x([1.0, 1.05, 1.0]), 0.9),
        s => (p.scale_y([1.0, 0.97, 1.0]).scale_x([1.0, 1.02, 1.0]), if s == PalState::Sleeping { 4.0 } else { 2.6 }),
    };
    let g = shape::g()
        .children([34.0, 44.0, 56.0, 66.0].map(arm))
        .child(path("M16 58 C16 30 32 16 50 16 C68 16 84 30 84 58 Q84 64 77 64 L23 64 Q16 64 16 58 Z", "url(#jelly-bell)"))
        .child(turned(ellipse(36.0, 30.0, 10.0, 5.0, "#fff").attr("opacity", 0.55), -24.0, 36.0, 30.0))
        .child(l.cheeks(52.0, 21.0, "#F59CC8", l.loved()))
        .child(l.eyes(44.0, 13.0, 3.4, l.mood))
        .child(l.mouth(55.0));
    vec![down("jelly-bell", "#CDE9FF", "#C9B5FF"), l.forever(g, p, secs)]
}

/// Cloudy: a fluffy cloud. It rains tiny drops while you work.
fn cloudy(l: &Life) -> Vec<Node> {
    let rain = shape::g().children(
        [38.0, 50.0, 62.0]
            .into_iter()
            .enumerate()
            .filter(|_| l.working())
            .map(|(i, x)| ellipse(x, 76.0, 1.6, 3.0, "#7FB4F0").initial(pose().cy(76).opacity(0)).animate(pose().cy([76, 92]).opacity([0, 1, 0])).transition(tween(0.9).forever().delay(i as f32 * 0.3).ease(EASE_IN))),
    );
    let p = pose().scale_y([1.0, 1.03, 1.0]).scale_x([1.0, 0.985, 1.0]);
    let (p, secs) = if l.asleep() { (p.x(0), 3.6) } else { (p.x([-2.0, 2.0, -2.0]), 3.2) };
    // A gradient on a group is laid out over each shape in it by itself.
    let g = shape::g()
        .child(shape::g().child(circle(30.0, 60.0, 19.0, "url(#cloudy-body)")).child(circle(50.0, 46.0, 25.0, "url(#cloudy-body)")).child(circle(72.0, 58.0, 21.0, "url(#cloudy-body)")).child(block(
            28.0,
            56.0,
            46.0,
            23.0,
            11.0,
            "url(#cloudy-body)",
        )))
        .child(turned(ellipse(42.0, 36.0, 9.0, 4.0, "#fff").attr("opacity", 0.7), -18.0, 42.0, 36.0))
        .child(l.cheeks(62.0, 21.0, "#F5A3C0", l.loved()))
        .child(l.eyes(55.0, 13.0, 3.3, l.mood))
        .child(l.mouth(65.0));
    vec![down("cloudy-body", "#FFFFFF", "#CFE1F7"), rain, l.forever(g, p, secs)]
}

/// Boba: a cup of milk tea whose pearls bounce, with a straw that sways.
fn boba(l: &Life) -> Vec<Node> {
    const PEARLS: [(f32, f32); 7] = [(39.0, 82.0), (48.0, 85.0), (57.0, 82.0), (66.0, 85.0), (44.0, 77.0), (54.0, 77.0), (62.0, 77.0)];
    let p = if l.asleep() { pose().scale_y([1.0, 1.02, 1.0]) } else { pose().rotate([-1.5, 1.5, -1.5]) };
    let straw = l.forever(block(55.0, 4.0, 6.0, 34.0, 3.0, "#F48FB1"), pose().rotate([-6.0, 4.0, -6.0]), 3.0);
    let pearls = PEARLS.iter().enumerate().map(|(i, &(x, y))| {
        let c = circle(x, y, 4.6, "#3A2A2A").initial(pose().cy(y));
        // Asleep it is only sent back to where it lies, and stays there.
        let (p, t) = if l.asleep() { (pose().cy(y), tween(1.6)) } else { (pose().cy([y, y - 2.5, y]), tween(1.6).forever().delay(i as f32 * 0.18)) };
        c.animate(p).transition(t.ease(EASE_IN_OUT))
    });
    let g = shape::g()
        .child(straw)
        .child(path("M27 32 L73 32 L67 88 Q50 93 33 88 Z", "#EBCDA3"))
        .child(path("M30 56 L70 56 L67 88 Q50 93 33 88 Z", "#D9B07F").attr("opacity", 0.7))
        .child(path("M24 32 Q24 20 50 20 Q76 20 76 32 Z", "#fff").attr("opacity", 0.92))
        .child(block(24.0, 30.0, 52.0, 5.0, 2.5, "#F3EFF7"))
        .child(shape::g().children(pearls))
        .child(l.cheeks(58.0, 17.0, PINK, l.loved()))
        .child(l.eyes(50.0, 11.0, 3.2, l.mood))
        .child(l.mouth(61.0));
    vec![l.forever(g, p, if l.working() { 0.6 } else { 3.4 })]
}

/// Pengu: a chubby penguin that waddles side to side and flaps its flippers.
fn pengu(l: &Life) -> Vec<Node> {
    let feet = shape::g().child(ellipse(40.0, 90.0, 8.0, 3.4, "#FF9F43")).child(ellipse(60.0, 90.0, 8.0, 3.4, "#FF9F43"));
    let g = shape::g()
        .child(wing(l, "fl", [-40.0, -30.0], 0.55, turned(ellipse(17.0, 62.0, 6.5, 15.0, "#27324D"), 14.0, 17.0, 62.0)))
        .child(wing(l, "fr", [40.0, 30.0], 0.55, turned(ellipse(83.0, 62.0, 6.5, 15.0, "#27324D"), -14.0, 83.0, 62.0)))
        .child(ellipse(50.0, 58.0, 31.0, 33.0, "#2E3A59"))
        .child(ellipse(50.0, 66.0, 21.0, 25.0, "#F7F9FC"))
        .child(circle(38.0, 47.0, 9.0, "#F7F9FC"))
        .child(circle(62.0, 47.0, 9.0, "#F7F9FC"))
        .child(l.cheeks(60.0, 18.0, PINK, l.loved()))
        .child(l.eyes(47.0, 12.0, 3.2, l.mood))
        .child(path("M44.5 54 Q50 51 55.5 54 Q52.5 60.5 50 60.5 Q47.5 60.5 44.5 54 Z", "#FF9F43"));
    vec![
        feet,
        match l.state {
            PalState::Sleeping => l.forever(g, pose().scale_y([1.0, 1.025, 1.0]), 3.4),
            // Working, it stands still, at once.
            PalState::Working if !l.calm => g.animate(pose().rotate([0.0, 0.0])).transition(tween(2.4)),
            PalState::Working => g,
            PalState::Default => l.forever(g, pose().rotate([-4.0, 4.0, -4.0]), 2.4),
        },
    ]
}

/// Waffle: a square waffle with butter on top and syrup that drips now and then.
fn waffle(l: &Life) -> Vec<Node> {
    let (p, secs) = match l.state {
        PalState::Sleeping => (pose().scale_y([1.0, 1.025, 1.0]), 2.8),
        PalState::Working => (pose().y([0.0, 1.2, 0.0]), 0.5),
        PalState::Default => (pose().scale_y([1.0, 1.02, 1.0]).scale_x([1.0, 0.99, 1.0]), 2.8),
    };
    let drip = ellipse(46.0, 44.0, 2.6, 3.6, "#B8651E").initial(pose().cy(44).opacity(0)).animate(pose().cy([44, 72]).opacity([0, 1, 0])).transition(tween(2.4).forever().repeat_delay(2.5).ease(EASE_IN));
    let g = shape::g()
        .child(block(14.0, 22.0, 72.0, 66.0, 14.0, "#E5B25D"))
        .child(lines("#C98B33", 2.2).attr("opacity", 0.8).child(line("M38 24 V86 M62 24 V86 M16 44 H84 M16 66 H84")))
        .child(path("M14 36 Q14 22 28 22 H72 Q86 22 86 36 Q80 40 76 36 Q72 46 66 38 Q62 34 56 38 Q52 48 46 38 Q40 34 34 38 Q28 46 24 36 Q18 40 14 36 Z", "#B8651E"))
        .child(drip)
        .child(turned(block(55.0, 23.0, 15.0, 11.0, 2.5, "#FFE680"), 6.0, 62.0, 28.0))
        .child(l.cheeks(64.0, 20.0, PINK, l.loved()))
        .child(l.eyes(55.0, 13.0, 3.4, l.mood))
        .child(l.mouth(68.0));
    vec![l.forever(g, p, secs)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_pokes_add_up_and_slow_ones_do_not() {
        let mut taps = Vec::new();
        assert_eq!([0.0, 0.5, 1.0, 1.5, 2.0, 2.4].map(|t| poked(&mut taps, t)), [Poke::One, Poke::One, Poke::Love, Poke::Love, Poke::Love, Poke::Dizzy]);
        // It starts over after that, and forgets what is long ago.
        assert_eq!([3.0, 5.5, 8.0, 10.5].map(|t| poked(&mut taps, t)), [Poke::One; 4]);
    }

    #[test]
    fn chance_stays_in_range() {
        assert!((0..1000).map(|_| chance()).all(|v| (0.0..1.0).contains(&v)));
    }
}
