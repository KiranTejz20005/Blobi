//! The building blocks of Settings: rows, switches, segments, chips and what folds away
//! (`renderer/components/settings/controls.tsx`).
use crate::kit::press;
use blobi_ui::ui::*;
use blobi_ui::Curve;
use std::rc::Rc;

pub const EASE: Curve = Curve(0.23, 1.0, 0.32, 1.0);
pub fn glide() -> Trans {
    spring(420.0, 34.0)
}

/// Rows on screen by their search id, and what is folded, for the search to go to.
#[derive(Default)]
pub struct Places {
    pub rows: Vec<(Str, Handle)>,
    pub folds: Vec<(Str, State<bool>)>,
    /// The row to light, and which time this is.
    pub lit: Option<(Str, u32)>,
}
pub fn places(cx: &Cx) -> State<Places> {
    cx.store("settings places", Places::default)
}

/// Lets the search find `node` as `id` (`data-setting`), and lights it when it does.
fn placed(cx: &Cx, id: &Str, node: Node) -> Node {
    let (all, h) = (places(cx), cx.handle());
    cx.effect(id.clone(), {
        let (all, h, id) = (all.clone(), h.clone(), id.clone());
        move || {
            all.quiet(|p| p.rows.push((id, h.clone())));
            move || all.quiet(|p| p.rows.retain(|r| r.1 != h))
        }
    });
    let node = node.handle(&h);
    match all.with(|p| p.lit.as_ref().filter(|l| l.0 == *id).map(|l| l.1)) {
        // Behind what the row holds, over the row's own colour.
        Some(n) => node.css("position:relative;z-index:0").child(
            div("pointer-events-none absolute inset-0")
                .css("z-index:-1")
                .key(format!("lit {n}"))
                .initial(pose().background("rgba(10, 132, 255, 0.3)"))
                .animate(pose().background("rgba(10, 132, 255, 0)"))
                .transition(tween(1.5).ease(EASE)),
        ),
        None => node,
    }
}

/// A switch, iOS-style: green when on, with a white thumb that always stays white.
pub fn switch(cx: &Cx, label: &str, on: bool, disabled: bool, change: impl Fn(bool) + 'static) -> Node {
    let cx = &cx.scope(format!("Switch {label}"));
    let held = cx.state(|| false);
    let (down, up) = (held.clone(), held.clone());
    button("relative h-[24px] w-[40px] shrink-0 rounded-full transition-[background-color,box-shadow] duration-200 ease-out outline-none focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-2 disabled:opacity-35")
        .class(if on { "bg-ios-green shadow-[0_0_12px_rgba(52,199,89,0.35)]" } else { "bg-white/[0.16] hover:bg-white/[0.22]" })
        .label(label.to_string())
        .disabled(disabled)
        .on_click(move |ev| {
            ev.stop();
            change(!on);
        })
        .on_down(move |ev| {
            if !disabled {
                ev.capture();
                down.set(true);
            }
        })
        .on_up(move |_| up.set(false))
        .child(
            span("absolute top-[2px] h-[20px] rounded-full bg-white shadow-[0_2px_5px_rgba(0,0,0,0.4)]")
                .class(if on { "right-[2px]" } else { "left-[2px]" })
                .layout_position()
                .no_initial()
                .animate(pose().width(if held.get() { 24 } else { 20 }))
                .transition(glide()),
        )
}

/// One choice out of a few, as a segmented control with a sliding highlight. `off` cannot be picked
/// right now, for the reason `why`.
pub struct Segments<'a, O> {
    pub id: &'a str,
    pub options: &'a [(O, O)],
    pub value: &'a str,
    pub off: &'a [&'a str],
    pub why: &'static str,
}
pub fn segmented(id: &str, options: &[(&str, &str)], value: &str, change: impl Fn(&str) + 'static) -> Node {
    segments(Segments { id, options, value, off: &[], why: "" }, change)
}
pub fn segments<O: AsRef<str>>(s: Segments<O>, change: impl Fn(&str) + 'static) -> Node {
    let change = Rc::new(change);
    let enabled: Vec<String> = s.options.iter().map(|o| o.0.as_ref().to_string()).filter(|o| !s.off.contains(&&**o)).collect();
    let at = enabled.iter().position(|o| o == s.value);
    div("flex shrink-0 rounded-[9px] bg-white/[0.08] p-[2px] shadow-[inset_0_1px_2px_rgba(0,0,0,0.3)]")
        .on_key({
            let change = change.clone();
            move |ev| {
                let step = match &*ev.key {
                    "ArrowRight" => 1,
                    "ArrowLeft" => enabled.len().wrapping_sub(1),
                    _ => return,
                };
                let Some(at) = at else { return };
                ev.prevent();
                ev.stop();
                change(&enabled[(at + step) % enabled.len()]);
            }
        })
        .children(s.options.iter().map(|(id, label)| {
            let (id, change) = (id.as_ref().to_string(), change.clone());
            let (on, off) = (id == s.value, s.off.contains(&&*id));
            button("relative h-[24px] whitespace-nowrap rounded-[7px] px-2.5 text-[11.5px] font-medium outline-none transition-colors focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] disabled:cursor-default disabled:opacity-30")
                .key(&id)
                .pressed(on)
                .disabled(off)
                .title(if off { s.why } else { "" })
                .on_click(move |ev| {
                    ev.stop();
                    change(&id);
                })
                .child(on.then(|| span("absolute inset-0 rounded-[7px] bg-[#5a5a5e] shadow-[0_1px_3px_rgba(0,0,0,0.35)]").shared(format!("seg-{}", s.id)).transition(glide())))
                .child(span("relative block transition-colors").class(if on { "font-semibold text-white" } else { "text-white/60 hover:text-white/85" }).child(label.as_ref()))
        }))
}

pub struct Chip {
    pub id: String,
    pub label: String,
    pub disabled: bool,
    pub title: &'static str,
}
impl Chip {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Chip {
        Chip { id: id.into(), label: label.into(), disabled: false, title: "" }
    }
}
/// Several of a few, as chips.
pub fn chips<S: AsRef<str>>(options: impl IntoIterator<Item = Chip>, value: &[S], toggle: impl Fn(&str) + 'static) -> Node {
    let toggle = Rc::new(toggle);
    div("flex flex-wrap gap-1.5").children(options.into_iter().map(|c| {
        let (on, toggle, id) = (value.iter().any(|v| v.as_ref() == c.id), toggle.clone(), c.id.clone());
        button("h-[24px] rounded-full px-3 text-[11px] font-medium transition-all outline-none focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-1 disabled:opacity-30")
            .class(if on { "bg-white font-semibold text-black shadow-[0_1px_4px_rgba(0,0,0,0.3)]" } else { "bg-white/[0.08] text-white/65 hover:bg-white/[0.14] hover:text-white" })
            .key(&c.id)
            .pressed(on)
            .disabled(c.disabled)
            .title(c.title)
            .on_click(move |ev| {
                ev.stop();
                toggle(&id);
            })
            .child(c.label)
    }))
}

/// One setting: what it is, a line on what it does, and its control.
#[derive(Default)]
pub struct Row {
    id: Option<Str>,
    title: Str,
    detail: Option<Str>,
    icon: Option<(Node, &'static str)>,
    below: Option<Node>,
}
pub fn row(title: impl Into<Str>) -> Row {
    Row { title: title.into(), ..Default::default() }
}
impl Row {
    /// What the search calls it.
    pub fn id(self, id: &'static str) -> Row {
        Row { id: Some(id.into()), ..self }
    }
    pub fn detail(self, d: impl Into<Str>) -> Row {
        Row { detail: Some(d.into()), ..self }
    }
    /// A tinted tile, as in Settings on iOS.
    pub fn icon(self, name: &str, tint: &'static str) -> Row {
        self.tile(icon_stroke(name, 14.0, 2.2), tint)
    }
    pub fn tile(self, node: Node, tint: &'static str) -> Row {
        Row { icon: Some((node, tint)), ..self }
    }
    pub fn below(self, n: Node) -> Row {
        Row { below: Some(n), ..self }
    }
    pub fn view(self, cx: &Cx, control: impl IntoNodes) -> Node {
        let cx = &cx.scope(format!("row {}", self.title));
        let node = div("px-4 py-3.5 transition-colors hover:bg-white/[0.015]")
            .key(format!("row {}", self.title))
            .child(
                div("flex min-h-[26px] items-center justify-between gap-4")
                    .child(
                        div("flex min-w-0 items-center gap-3")
                            .child(self.icon.map(|(icon, tint)| {
                                span("squircle grid h-[26px] w-[26px] shrink-0 place-items-center rounded-[8px] text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.25),0_1px_3px_rgba(0,0,0,0.3)]").class(tint).child(icon)
                            }))
                            .child(div("min-w-0").child(div("t-body !font-medium text-white/95").child(&*self.title)).child(self.detail.map(|d| div("mt-0.5 text-[12px] leading-snug text-white/65").child(&*d)))),
                    )
                    .child(control),
            )
            .child(self.below.map(|b| div("mt-3").child(b)));
        match &self.id {
            Some(id) => placed(cx, id, node),
            None => node,
        }
    }
}

/// Rows grouped on one card, hairlines between them, the way iOS groups settings.
pub fn card(note: Option<&str>, rows: impl IntoNodes) -> Node {
    div("mb-4")
        .child(div("squircle divide-y divide-white/[0.06] overflow-hidden rounded-[16px] bg-[#141417]/85 border border-white/[0.08] shadow-[0_4px_20px_-8px_rgba(0,0,0,0.6)] backdrop-blur-md").child(rows))
        .child(note.map(|n| p("t-caption mt-2 px-3.5 !text-[11.5px] leading-snug").child(n)))
}

/// Whether something is folded open, known to the search under `name`.
fn fold(cx: &Cx, name: &Str) -> State<bool> {
    let (open, all) = (cx.state(|| false), places(cx));
    cx.effect(name.clone(), {
        let (open, name) = (open.clone(), name.clone());
        move || {
            all.quiet(|p| p.folds.push((name.clone(), open)));
            move || all.quiet(|p| p.folds.retain(|f| f.0 != name))
        }
    });
    open
}
/// `flat` only fades.
fn unfolding(open: bool, flat: bool, ease: Trans, inner: &'static str, content: impl FnOnce() -> Node) -> Node {
    let (shut, wide) = if flat { (pose().opacity(0), pose().opacity(1)) } else { (pose().opacity(0).height(0), pose().opacity(1).height("auto")) };
    presence(Leave::Sync).skip_first().child(open.then(|| div("overflow-hidden").key("open").initial(shut.clone()).animate(wide).exit(shut).transition(ease).child(div(inner).child(content()))))
}
fn toggles(open: &State<bool>) -> impl Fn(&mut Ev) + 'static {
    let open = open.clone();
    move |ev| {
        ev.stop();
        open.toggle();
    }
}

/// The rarely-needed settings, folded away until asked for.
pub fn more(cx: &Cx, label: &'static str, content: impl FnOnce(&Cx) -> Node) -> Node {
    let cx = &cx.scope(format!("More {label}"));
    let open = fold(cx, &label.into());
    let on = open.get();
    div("mb-3")
        .child(
            button("squircle flex h-[34px] w-full items-center justify-between rounded-[14px] bg-white/[0.08] px-3.5 text-[12.5px] font-medium text-white/90 transition-all hover:bg-white/[0.12] focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-1")
                .on_click(toggles(&open))
                .child(span("").child(label))
                .child(icon_stroke("ChevronDown", 14.0, 2.2).class("text-white/60 transition-transform duration-200").class_if(on, "rotate-180 text-white")),
        )
        .child(unfolding(on, false, tween(0.2), "mt-2.5", || content(&cx.scope("inside"))))
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Plain,
    Danger,
}
/// A small pill button, the way a row offers an action (Export, Clear, Check for updates).
pub fn pill(label: impl Into<String>, tone: Tone, disabled: bool, click: impl Fn() + 'static) -> Node {
    button("t-callout h-[26px] shrink-0 rounded-full px-3.5 transition-colors outline-none focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-1 disabled:opacity-35")
        .class(if tone == Tone::Danger { "bg-ios-red/15 text-ios-red hover:bg-ios-red/25" } else { "bg-white/[0.08] text-white/80 hover:bg-white/[0.14] hover:text-white" })
        .disabled(disabled)
        .while_tap(pose().scale(0.96))
        .transition(press())
        .on_click(move |ev| {
            ev.stop();
            click();
        })
        .child(label.into())
}

/// A number with a minus and a plus either side, held between `min` and `max`.
pub fn stepper(label: &str, value: f64, min: f64, max: f64, change: impl Fn(f64) + 'static) -> Node {
    let change = Rc::new(change);
    let step = |by: f64, text: &str, name: &str| {
        let change = change.clone();
        button("grid h-[26px] w-[26px] place-items-center rounded-full bg-white/[0.12] text-[15px] leading-none text-white outline-none transition-opacity hover:bg-white/[0.2] focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] disabled:opacity-30")
            .label(format!("{name} {label}"))
            .disabled(if by < 0.0 { value <= min } else { value >= max })
            .while_tap(pose().scale(0.9))
            .transition(press())
            .on_click(move |ev| {
                ev.stop();
                change((value + by).max(min).min(max));
            })
            .child(text)
    };
    div("flex items-center gap-2")
        .label(label.to_string())
        .child(step(-1.0, "−", "Decrease"))
        .child(span("min-w-[30px] text-center text-[13px] font-semibold tabular-nums text-white").child(crate::kit::js::num(value)))
        .child(step(1.0, "+", "Increase"))
}

/// A note that says something the user should not miss.
pub fn callout(text: &str) -> Node {
    p("t-caption squircle mb-4 rounded-[12px] px-3.5 py-2.5 !text-[11.5px] leading-snug bg-white/[0.05] !text-white/65").child(text)
}
/// A small heading above a block of rows.
pub fn sub_heading(text: &str) -> Node {
    h3("t-eyebrow mb-2 mt-2 px-1").child(text)
}

/// One widget's options, folded into a card: its name, whether it has what it needs (a city, a
/// link) at a glance, and the rows when opened. One that still needs setting up says so in orange.
pub struct Disclosure {
    pub id: &'static str,
    pub title: &'static str,
    pub icon: Node,
    pub tint: &'static str,
    pub status: String,
    pub todo: bool,
}
impl Disclosure {
    pub fn view(self, cx: &Cx, content: impl FnOnce(&Cx) -> Node) -> Node {
        let cx = &cx.scope(self.id);
        let id: Str = self.id.into();
        let open = fold(cx, &id);
        let (on, todo) = (open.get(), self.todo);
        let node = div("mb-2.5")
            .key(self.id)
            .child(
                button("squircle flex min-h-[44px] w-full items-center gap-3 rounded-[14px] border border-white/[0.08] bg-[#141417]/85 px-3.5 py-2 text-left outline-none transition-colors hover:bg-[#1a1a1e] focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-1")
                    .on_click(toggles(&open))
                    .child(span("squircle grid h-[26px] w-[26px] shrink-0 place-items-center rounded-[8px] text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.25)]").class(self.tint).child(self.icon))
                    .child(span("t-body min-w-0 flex-1 truncate !font-medium text-white/95").child(self.title))
                    .child((!self.status.is_empty()).then(|| {
                        span("t-caption flex shrink-0 items-center gap-1.5")
                            .class_if(todo, "!text-ios-orange")
                            .child(todo.then(|| span("h-[6px] w-[6px] rounded-full bg-ios-orange")))
                            .child(&self.status)
                    }))
                    .child(icon_stroke("ChevronDown", 14.0, 2.2).class("shrink-0 text-white/55 transition-transform duration-200 ease-out").class_if(on, "rotate-180 text-white")),
            )
            .child(unfolding(on, cx.calm(), tween(0.2).ease(EASE), "pt-2.5", || content(&cx.scope("inside"))));
        placed(cx, &id, node)
    }
}
