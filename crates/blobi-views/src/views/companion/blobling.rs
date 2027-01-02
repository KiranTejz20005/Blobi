//! The bloblings: every coding agent is a small creature, and the same one wherever it is met, in
//! the pill beside the notch, its card, its chat and the notch when it asks for something. Each tool
//! has a colour and a shape of its own, so they are told apart without reading and without colour.
use super::claude_glyph::ASKING;
use super::gaze::{on_gaze, Look};
use crate::data::agents::{Doing, Session, Source};
use crate::kit::{calm_tween, pop};
use blobi_ui::ui::*;
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

/// The ground of a bubble that asks for something, under [`ASKING`].
pub const ASKING_DIM: &str = "#33280A";
const INK: &str = "#1E1620";

/// Each coding tool has its own colour.
pub fn tint_of(s: Source) -> &'static str {
    shades(s).1
}
/// Where the light falls, its colour, and its shade.
fn shades(s: Source) -> (&'static str, &'static str, &'static str) {
    match s {
        Source::Claude => ("#FFBFA6", "#FF8A65", "#D65A36"),
        Source::Antigravity => ("#A3CDFF", "#4C9AFF", "#1F5FC4"),
        Source::Codex => ("#98F2D5", "#30D5A0", "#138C66"),
        Source::Cursor => ("#E3B4FF", "#BF5AF2", "#7F2CAD"),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mood {
    /// Only there: it blinks, and watches the pointer.
    #[default]
    Awake,
    /// Head down, its eyes going over the lines.
    Working,
    /// Hops and waves for you.
    Asking,
    Happy,
    Asleep,
}
impl Mood {
    pub fn of(a: &Session) -> Mood {
        match a.state {
            _ if a.pending.is_some() => Mood::Asking,
            Doing::Waiting => Mood::Asking,
            Doing::Working => Mood::Working,
            Doing::Done => Mood::Happy,
            Doing::Idle => Mood::Asleep,
        }
    }
}

/// A closed curve through these points.
fn smooth(points: &[(f32, f32)]) -> String {
    let n = points.len();
    let at = |i: usize| points[i % n];
    let mut d = format!("M{:.1} {:.1}", points[0].0, points[0].1);
    for i in 0..n {
        let (a, b, c, e) = (at(i + n - 1), at(i), at(i + 1), at(i + 2));
        let (c1, c2) = ((b.0 + (c.0 - a.0) / 6.0, b.1 + (c.1 - a.1) / 6.0), (c.0 - (e.0 - b.0) / 6.0, c.1 - (e.1 - b.1) / 6.0));
        d += &format!("C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1}", c1.0, c1.1, c2.0, c2.1, c.0, c.1);
    }
    d + "Z"
}
/// The outline, in a box of 100 by 100, standing on 88.
fn outline(s: Source) -> &'static str {
    static ALL: OnceLock<[String; 4]> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let round = |f: &dyn Fn(f32) -> (f32, f32)| smooth(&(0..54).map(|i| f(i as f32 / 54.0 * TAU)).collect::<Vec<_>>());
        // A rounded box at high powers, a rounded diamond at low ones.
        let boxy = |t: f32, power: f32| (t.cos().signum() * t.cos().abs().powf(2.0 / power), t.sin().signum() * t.sin().abs().powf(2.0 / power));
        [
            // Claude: a soft burst.
            round(&|t| {
                let r = 37.0 * (1.0 + 0.09 * (9.0 * t + PI / 2.0).cos());
                (50.0 + r * t.cos(), 51.0 + r * t.sin())
            }),
            // Cursor: a diamond.
            round(&|t| {
                let (x, y) = boxy(t, 1.45);
                (50.0 + 43.0 * x, 49.0 + 40.0 * y)
            }),
            // Codex: a screen.
            round(&|t| {
                let (x, y) = boxy(t, 4.2);
                (50.0 + 39.0 * x, 55.0 + 33.0 * y)
            }),
            // Antigravity: a drop that falls upward.
            round(&|t| {
                let wide = (t / 2.0).sin().abs().powf(1.1);
                (50.0 + 41.0 * t.sin() * wide, 46.0 - 38.0 * t.cos())
            }),
        ]
    });
    &all[match s {
        Source::Claude => 0,
        Source::Cursor => 1,
        Source::Codex => 2,
        Source::Antigravity => 3,
    }]
}
/// Where its eyes are.
fn eye_line(s: Source) -> f32 {
    match s {
        Source::Antigravity => 56.0,
        Source::Codex => 53.0,
        _ => 49.0,
    }
}

fn oval(x: f32, y: f32, rx: f32, ry: f32, fill: &str) -> Node {
    shape::ellipse().attr("cx", x).attr("cy", y).attr("rx", rx).attr("ry", ry).attr("fill", fill)
}
fn stroke(d: &str, color: &str, width: f32) -> Node {
    shape::path().attr("d", d).attr("fill", "none").attr("stroke", color).attr("stroke-width", width).attr("stroke-linecap", "round").attr("stroke-linejoin", "round")
}

/// What one is like just now.
#[derive(Clone, Copy, Debug)]
pub struct Blobling {
    pub source: Source,
    pub mood: Mood,
    pub size: f32,
    /// Off for the small ones that only say whose something is: nothing in them moves.
    pub alive: bool,
}

/// One blobling. From 32 pixels up it has arms, cheeks and a mouth as well; below that they would
/// only blur it.
pub fn blobling(cx: &Cx, b: Blobling) -> Node {
    let cx = &cx.scope("Blobling");
    let Blobling { source, mood, size, .. } = b;
    let still = !b.alive || cx.calm();
    let large = size >= 32.0;
    let (light, tint, shade) = shades(source);
    let floats = source == Source::Antigravity;
    let forever = |n: Node, p: Pose, t: Trans| if still { n } else { n.animate(p).transition(t.forever()) };

    // Its eyes go to the pointer when nothing else holds them.
    let (app, me) = (cx.app(), cx.handle());
    let (look_x, look_y) = (cx.motion(0.0), cx.motion(0.0));
    let free = !still && matches!(mood, Mood::Awake | Mood::Asking);
    on_gaze(cx, {
        let (app, me, x, y) = (app.clone(), me.clone(), look_x.clone(), look_y.clone());
        move |to| {
            let (dx, dy) = match (to, me.peek()) {
                (Look::At(p), Some(r)) if free => (((p.x - r.x - r.w / 2.0) / 90.0).clamp(-1.0, 1.0), ((p.y - r.y - r.h / 2.0) / 90.0).clamp(-1.0, 1.0)),
                _ => (0.0, 0.0),
            };
            let soft = spring(140.0, 18.0);
            app.glide(&x, dx * 7.0, &soft);
            app.glide(&y, dy * 5.0, &soft);
        }
    });

    // ---- the face
    let line = eye_line(source);
    let gap = if source == Source::Codex { 15.0 } else { 13.5 };
    let eyes = [50.0 - gap, 50.0 + gap];
    let face = match mood {
        Mood::Happy => shape::g().children(eyes.map(|x| stroke(&format!("M{} {} Q{x} {} {} {}", x - 7.5, line + 4.0, line - 10.0, x + 7.5, line + 4.0), INK, 5.5))),
        Mood::Asleep => shape::g().children(eyes.map(|x| stroke(&format!("M{} {line} Q{x} {} {} {line}", x - 7.0, line + 7.0, x + 7.0), INK, 4.5))),
        _ => {
            let (wide, tall) = if mood == Mood::Asking { (7.4, 10.4) } else { (6.6, 8.8) };
            // Every one blinks at its own pace.
            let pace = 3.4 + cx.memo((), |_| super::pal::chance()) as f32 * 2.2;
            let pair = shape::g().children(eyes.map(|x| {
                let eye = shape::g().child(oval(x, line, wide, tall, INK)).child(oval(x + 2.2, line - tall * 0.38, 2.5, 3.0, "#fff"));
                forever(eye, pose().scale_y([1.0, 1.0, 0.08, 1.0, 1.0]), tween(pace).times(&[0.0, 0.9, 0.935, 0.97, 1.0]))
            }));
            let pair = if mood == Mood::Working {
                // Along the line, and back to the start of the next.
                forever(pair, pose().x([-6.0, 6.0, 6.0, -6.0, -6.0]).y([4.0, 4.0, 5.5, 5.5, 4.0]), tween(2.4).times(&[0.0, 0.55, 0.62, 0.8, 1.0]).ease(EASE_IN_OUT))
            } else {
                pair
            };
            shape::g().bind(Prop::X, &look_x).bind(Prop::Y, &look_y).child(pair)
        }
    };
    let mouth = large.then(|| {
        let y = line + 14.0;
        match mood {
            Mood::Happy => shape::path().attr("d", format!("M42 {y} Q50 {} 58 {y} Z", y + 13.0)).attr("fill", INK),
            Mood::Asking => oval(50.0, y + 3.0, 3.8, 4.6, INK),
            Mood::Asleep => oval(50.0, y + 1.0, 2.4, 1.8, INK),
            _ => stroke(&format!("M45.5 {y} Q50 {} 54.5 {y}", y + 5.0), INK, 3.0),
        }
    });
    let cheeks = large.then(|| shape::g().attr("opacity", if mood == Mood::Happy { 0.75 } else { 0.42 }).children([-1.0, 1.0].map(|side| oval(50.0 + side * (gap + 9.0), line + 11.0, 5.4, 3.6, "#FF5C7A"))));

    // ---- the body
    let id = format!("blobling-{source:?}");
    let stop = |at: f32, color: &str| shape::stop().attr("offset", at).attr("stop-color", color);
    let fill = shape::linear_gradient().attr("id", id.clone()).attr("x1", 0.2).attr("y1", 0).attr("x2", 0.75).attr("y2", 1).child(stop(0.0, light)).child(stop(0.48, tint)).child(stop(1.0, shade));
    let arm = |side: f32, up: bool| {
        let (x, y) = (50.0 + side * 35.0, line + 14.0);
        let hand = if up { (x + side * 14.0, y - 23.0) } else { (x + side * 9.0, y + 9.0) };
        let arm = stroke(&format!("M{x} {y} Q{} {} {} {}", x + side * 11.0, y - if up { 2.0 } else { -1.0 }, hand.0, hand.1), tint, 8.5);
        if up && !(mood == Mood::Happy) {
            forever(arm, pose().rotate([0.0, side * 20.0, 0.0, side * 20.0, 0.0, 0.0]), tween(2.6).times(&[0.0, 0.1, 0.2, 0.3, 0.42, 1.0]).ease(EASE_IN_OUT))
        } else {
            arm
        }
    };
    let arms = large.then(|| shape::g().child(arm(-1.0, mood == Mood::Happy)).child(arm(1.0, matches!(mood, Mood::Asking | Mood::Happy))));
    let body = shape::g()
        .child((!floats).then(|| shape::g().children([40.0, 60.0].map(|x| oval(x, 88.0, 8.0, 5.0, shade)))))
        .child(arms)
        .child(shape::path().attr("d", outline(source)).attr("fill", format!("url(#{id})")))
        .child(oval(36.0, line - 20.0, 8.0, 4.4, "#fff").attr("opacity", 0.5).attr("transform", format!("rotate(-28 36 {})", line - 20.0)))
        .child(cheeks)
        .child(mouth)
        .child(face);
    // What it stands on does not move, so a squash of the body also sinks it by half of what it lost.
    let body = match mood {
        Mood::Working => forever(body, pose().scale_y([1.0, 0.94, 1.0]).scale_x([1.0, 1.035, 1.0]).y([0.0, 2.6, 0.0]), tween(0.9).ease(EASE_IN_OUT)),
        Mood::Asking => {
            let t = tween(2.6).times(&[0.0, 0.07, 0.2, 0.31, 0.38, 0.46, 1.0]).ease(EASE_IN_OUT);
            forever(body, pose().y([0.0, 5.0, -15.0, 4.0, -3.0, 0.0, 0.0]).scale_y([1.0, 0.86, 1.07, 0.9, 1.03, 1.0, 1.0]).scale_x([1.0, 1.1, 0.95, 1.08, 0.98, 1.0, 1.0]), t)
        }
        Mood::Happy if !still => {
            let t = tween(1.1).times(&[0.0, 0.1, 0.34, 0.52, 0.7, 0.86, 1.0]).ease(EASE_IN_OUT);
            body.animate(pose().y([0.0, 6.0, -20.0, 5.0, -8.0, 2.0, 0.0]).scale_y([1.0, 0.82, 1.08, 0.86, 1.04, 0.97, 1.0]).scale_x([1.0, 1.14, 0.94, 1.1, 0.98, 1.02, 1.0])).transition(t)
        }
        _ => forever(body, pose().scale_y([1.0, 0.965, 1.0]).scale_x([1.0, 1.015, 1.0]).y([0.0, 1.5, 0.0]), tween(3.4).ease(EASE_IN_OUT)),
    };
    let body = if floats { forever(shape::g().child(body), pose().y([-3.0, 2.0, -3.0]), tween(2.8).ease(EASE_IN_OUT)) } else { body };

    let sparks = (mood == Mood::Happy && !still).then(|| {
        shape::g().children((0..8).map(|i| {
            let a = TAU * (i as f32 + 0.5) / 8.0;
            let (x, y) = (50.0 + 30.0 * a.cos(), 44.0 + 30.0 * a.sin());
            oval(0.0, 0.0, 4.2, 4.2, [light, ASKING, "#fff", tint][i % 4])
                .key(i)
                .initial(pose().opacity(0).x(x).y(y).scale(0.4))
                .animate(pose().opacity([0, 1, 0]).x(50.0 + 66.0 * a.cos()).y(44.0 + 62.0 * a.sin()).scale([0.4, 1.0, 0.3]))
                .transition(tween(0.75).delay(0.3).ease(EASE_OUT))
        }))
    });
    let snore = (mood == Mood::Asleep && large).then(|| {
        let z = |x: f32, y: f32, k: f32| stroke(&format!("M{x} {y} h{k} l-{k} {k} h{k}"), "rgba(255,255,255,0.6)", 3.0);
        let z = shape::g().child(z(78.0, 18.0, 8.0)).child(z(91.0, 4.0, 6.0));
        forever(z, pose().opacity([0.0, 1.0, 1.0, 0.0]).y([6.0, 0.0, -4.0, -8.0]), tween(3.4).times(&[0.0, 0.3, 0.6, 1.0]))
    });
    let drawn = svg("pointer-events-none block shrink-0 select-none")
        .css("overflow:visible")
        .view(0.0, 0.0, 100.0, 100.0)
        .size(size, size)
        .handle(&me)
        .child(fill)
        .child(oval(50.0, 94.0, if floats { 15.0 } else { 25.0 }, 3.4, "#000").attr("opacity", 0.35))
        // Another mood starts from rest, and so does one that is told to keep still.
        .child(shape::g().key(format!("{mood:?} {still}")).child(body).child(sparks).child(snore));
    awake(drawn)
}

/// A `presence` that skips its first entrance puts all within it where it comes to rest, and what goes
/// round for ever would stand still there. One of its own in between keeps this moving.
fn awake(n: Node) -> Node {
    presence(Leave::Sync).child(n)
}

/// What a blobling says: a bubble whose tail points at it, on its left and `tail` pixels down.
pub fn bubble(class: &str, fill: &str, tail: f32) -> Node {
    div(format!("relative {class}"))
        .css(format!("background:{fill}"))
        .child(svg("absolute").css(format!("left:-7px;top:{tail}px")).view(0.0, 0.0, 8.0, 12.0).size(8.0, 12.0).child(shape::path().attr("d", "M8 0 C7.4 4 4.6 6.6 0.6 7.4 C3.4 9.6 6 10.6 8 11.4 Z").attr("fill", fill)))
}
/// Three dots that take turns: it is still busy.
pub fn busy(color: &str, calm: bool) -> Node {
    awake(span("inline-flex shrink-0 items-center gap-[3px]").children((0..3).map(|i| {
        let dot = span("block rounded-full").key(i).css(format!("width:3.5px;height:3.5px;background:{color}"));
        if calm {
            dot
        } else {
            dot.animate(pose().y([0.0, -3.0, 0.0, 0.0]).opacity([0.45, 1.0, 0.45, 0.45])).transition(tween(1.2).times(&[0.0, 0.2, 0.4, 1.0]).delay(i as f32 * 0.14).ease(EASE_IN_OUT).forever())
        }
    })))
}
/// One comes in with a bounce, and leaves by shrinking away.
pub fn arrives(n: Node, calm: bool, delay: f32) -> Node {
    if calm {
        return n.initial(pose().opacity(0)).animate(pose().opacity(1)).exit(pose().opacity(0)).transition(calm_tween());
    }
    n.initial(pose().opacity(0).scale(0.4).y(8)).animate(pose().opacity(1).scale(1).y(0)).exit(pose().opacity(0).scale(0.4).with(tween(0.14))).transition(pop().delay(delay))
}

/// What a tool asks for, in the words of the one asking.
pub fn request(tool: &str) -> String {
    match tool {
        "Bash" | "PowerShell" | "Shell" => "Can I run this?".into(),
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => "Can I change this file?".into(),
        "Read" => "Can I read this?".into(),
        "WebFetch" => "Can I open this page?".into(),
        "WebSearch" => "Can I search the web?".into(),
        "" => "Can I go on?".into(),
        other => format!("Can I use {other}?"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::desk::Desk;
    use blobi_ui::gfx::{Device, Driver, Gfx, Offscreen};

    #[test]
    fn every_tool_has_a_shape_of_its_own() {
        let all = [Source::Claude, Source::Cursor, Source::Codex, Source::Antigravity];
        for (i, a) in all.iter().enumerate() {
            assert!(!outline(*a).contains("NaN"), "{a:?}");
            assert!(all[i + 1..].iter().all(|b| outline(*a) != outline(*b) && tint_of(*a) != tint_of(*b)), "{a:?}");
        }
    }

    /// How many different pictures one makes in a little over a hop.
    fn looks(mood: Mood, alive: bool, calm: bool) -> usize {
        let gfx = Gfx::new().unwrap();
        let mut d =
            Desk::new((96.0, 96.0), serde_json::json!({}), move |cx| div("p-5").child(presence(Leave::Pop).skip_first().child(div("").child(blobling(cx, Blobling { source: Source::Claude, mood, size: 48.0, alive })))));
        d.page.calm(calm);
        // Past its arrival and its celebration.
        d.wait(3.0);
        let device = Device::new(&gfx, Driver::Software).unwrap();
        let shots: std::collections::HashSet<Vec<u8>> = (0..10)
            .map(|_| {
                d.wait(0.28);
                Offscreen::render(&device, &gfx, 96, 96, 1.0, |c| d.page.paint(c)).unwrap().data
            })
            .collect();
        shots.len()
    }

    #[test]
    fn they_move_unless_less_movement_is_asked_for() {
        for mood in [Mood::Awake, Mood::Working, Mood::Asking, Mood::Asleep] {
            assert!(looks(mood, true, false) > 3, "{mood:?} stands still");
            assert_eq!(looks(mood, true, true), 1, "{mood:?} moves all the same");
            assert_eq!(looks(mood, false, false), 1, "{mood:?} is only a picture");
        }
    }

    #[test]
    fn a_request_is_put_as_a_question() {
        assert_eq!(request("Bash"), "Can I run this?");
        assert_eq!(request("mcp__github"), "Can I use mcp__github?");
        assert_eq!(request(""), "Can I go on?");
    }

    #[test]
    fn what_is_asked_comes_before_what_it_was_doing() {
        let asks = Session { state: Doing::Working, pending: Some(Default::default()), ..Default::default() };
        assert_eq!(Mood::of(&asks), Mood::Asking);
        assert_eq!(Mood::of(&Session { pending: None, ..asks }), Mood::Working);
    }
}
