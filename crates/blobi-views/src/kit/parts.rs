//! Small parts the widgets share (`renderer/components/ui/widgetParts.tsx`).
use super::motion::{calm_tween, glide, press, text_swap};
use blobi_ui::ui::*;
use blobi_ui::Curve;
use serde_json::json;
use std::f32::consts::{PI, TAU};

/// The widget's name, in the colour of the app it belongs to.
pub fn title(color: &str, name: impl Into<String>) -> Node {
    let name = name.into();
    title_of(color, name.clone()).title(name)
}
/// The same for a name in several pieces, which has no hint.
pub fn title_of(color: &str, name: impl IntoNodes) -> Node {
    span("t-body block min-w-0 truncate text-balance !font-semibold !leading-none").css(format!("color:{color}")).child(name)
}

pub struct Ring {
    pub size: f32,
    /// How much of it is filled, 0 to 1.
    pub share: f32,
    pub color: String,
    /// None: a tenth of the size, at least 4.
    pub stroke: Option<f32>,
}

/// A ring that fills on arrival and glides between readings, `middle` inside it.
pub fn ring(r: Ring, middle: impl IntoNodes) -> Node {
    let Ring { size, share, color, stroke } = r;
    let stroke = stroke.unwrap_or((size * 0.1).max(4.0));
    let r = (size - stroke) / 2.0;
    let length = TAU * r;
    let circle = |color: &str| shape::circle().attr("cx", size / 2.0).attr("cy", size / 2.0).attr("r", r).attr("fill", "none").attr("stroke", color).attr("stroke-width", stroke);
    span("relative grid shrink-0 place-items-center")
        .css(format!("width:{size}px;height:{size}px"))
        .child(svg("absolute inset-0 -rotate-90").view(0.0, 0.0, size, size).size(size, size).child(circle("rgba(255,255,255,0.14)")).child(
            circle(&color).attr("stroke-linecap", "round").attr("stroke-dasharray", length).initial(pose().dash_offset(length)).animate(pose().dash_offset(length * (1.0 - share.clamp(0.0, 1.0)))).transition(glide()),
        ))
        .child(middle)
}

/// A number that rolls when it changes, one digit at a time: only the digits that changed move.
pub fn rolling(cx: &Cx, value: &str, class: &str, css: &str) -> Node {
    let cx = &cx.scope("Rolling");
    let calm = cx.calm();
    let mounted = cx.state(|| false);
    let first = !mounted.get();
    cx.effect((), {
        let mounted = mounted.clone();
        move || mounted.quiet(|m| *m = true)
    });
    let letters: Vec<char> = value.chars().collect();
    let n = letters.len();
    span(format!("inline-flex overflow-hidden tabular-nums {class}")).css(css).label(value.to_string()).children(letters.into_iter().enumerate().map(|(i, c)| {
        // Slots are counted from the right, so 9:59 to 10:00 keeps its columns.
        let from_right = n - 1 - i;
        let mut letter = span("inline-block")
            .key(format!("{from_right}-{c}"))
            .animate(pose().y(0).opacity(1))
            .exit(if calm { pose().opacity(0) } else { pose().y("-72%").opacity(0) })
            .transition(if calm { calm_tween() } else { text_swap() })
            .child(c.to_string());
        letter = if first || calm { letter.no_initial() } else { letter.initial(pose().y("72%").opacity(0)) };
        presence(Leave::Pop).skip_first().key(from_right).child(letter)
    }))
}

const HEART: &str = "M12 21s-7.5-4.7-10-9.3C.4 8.6 2 5 5.5 5c2.2 0 3.7 1.2 4.5 2.6l2 2.4 2-2.4C14.8 6.2 16.3 5 18.5 5 22 5 23.6 8.6 22 11.7 19.5 16.3 12 21 12 21z";
const CONFETTI: [&str; 6] = ["#FF453A", "#FF9F0A", "#FFD60A", "#30D158", "#40C8E0", "#BF5AF2"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shot {
    Hearts,
    Confetti,
}

/// A short burst from the middle of its parent: hearts for a pet, confetti for everything being
/// done. Fire it by changing `shot`; it cleans up after itself.
pub fn burst(cx: &Cx, shot: u32, kind: Shot, color: &str) -> Node {
    let cx = &cx.scope("Burst");
    let live = cx.state(|| 0u32);
    let app = cx.app();
    cx.effect(shot, {
        let live = live.clone();
        move || {
            let done = (shot != 0).then(|| {
                live.set(shot);
                app.after(1.4, move || live.set(0))
            });
            move || {
                if let Some(t) = done {
                    t.cancel()
                }
            }
        }
    });
    let live = live.get();
    if live == 0 {
        return nothing();
    }
    let hearts = kind == Shot::Hearts;
    let count = if hearts { 6 } else { 18 };
    span("pointer-events-none absolute left-1/2 top-1/2 z-30").key(live).children((0..count).map(|i| {
        let k = i as f32;
        // Fixed by index, so building again mid-flight cannot make a piece jump.
        let angle = if hearts { -PI / 2.0 + ((k - (count - 1) as f32 / 2.0) / count as f32) * 1.9 } else { (k / count as f32) * TAU + (i % 3) as f32 * 0.2 };
        let reach = if hearts { 34.0 + (i % 3) as f32 * 8.0 } else { 42.0 + (i % 4) as f32 * 12.0 };
        let turn = if hearts {
            0.0
        } else if i % 2 == 1 {
            220.0
        } else {
            -220.0
        };
        span("absolute")
            .key(i)
            .initial(pose().x(0).y(0).scale(0.3).opacity(1).rotate(0))
            .animate(pose().x(angle.cos() * reach).y(angle.sin() * reach + if hearts { -4.0 } else { 22.0 }).scale(1).opacity(0).rotate(turn))
            .transition(tween(1.1 + (i % 3) as f32 * 0.1).ease(Curve(0.16, 0.8, 0.4, 1.0)))
            .child(if hearts {
                svg("").view(0.0, 0.0, 24.0, 24.0).size(11.0, 11.0).attr("fill", color).child(shape::path().attr("d", HEART))
            } else {
                span("block h-[6px] w-[4px] rounded-[1px]").css(format!("background:{}", CONFETTI[i % CONFETTI.len()]))
            })
    }))
}

/// The system media keys.
pub fn media_key(app: &App, id: &str) {
    app.invoke("media:key", vec![json!(id)]);
}
/// The few Windows actions the widgets may ask for.
pub fn control(app: &App, id: &str) {
    app.invoke("system:control", vec![json!(id)]);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Plain,
    Blue,
    Green,
    Orange,
    Purple,
    Red,
    Dark,
}

pub struct Round {
    pub label: Str,
    pub size: f32,
    pub tone: Tone,
    pub disabled: bool,
}
impl Round {
    pub fn new(label: impl Into<Str>) -> Round {
        Round { label: label.into(), size: 34.0, tone: Tone::Plain, disabled: false }
    }
    pub fn size(self, size: f32) -> Round {
        Round { size, ..self }
    }
    pub fn tone(self, tone: Tone) -> Round {
        Round { tone, ..self }
    }
    pub fn disabled(self, disabled: bool) -> Round {
        Round { disabled, ..self }
    }
}

/// A round button that gives under the finger, as the Control Center's do.
pub fn round(r: Round, on_press: impl Fn() + 'static, children: impl IntoNodes) -> Node {
    let tone = match r.tone {
        Tone::Plain => "bg-[#3a3a3c] [@media(hover:hover)]:hover:bg-[#48484a]",
        Tone::Dark => "bg-[#2c2c2e] [@media(hover:hover)]:hover:bg-[#3a3a3c]",
        Tone::Blue => "bg-ios-blue",
        Tone::Green => "bg-ios-green text-black",
        Tone::Orange => "bg-ios-orange",
        Tone::Purple => "bg-ios-purple text-white",
        Tone::Red => "bg-ios-red",
    };
    button(format!("grid shrink-0 place-items-center rounded-full text-white transition-[background-color,transform,opacity] duration-150 ease-out disabled:opacity-40 {tone}"))
        .label(r.label.clone())
        .title(r.label)
        .disabled(r.disabled)
        .while_tap(pose().scale(0.96))
        .transition(press())
        .on_click(move |ev| {
            ev.stop();
            on_press();
        })
        .css(format!("width:{0}px;height:{0}px", r.size))
        .child(children)
}
