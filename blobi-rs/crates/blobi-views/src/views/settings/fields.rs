//! Text fields that save once, the city search (`renderer/components/settings/fields.tsx`), and the
//! two controls Chrome brings itself: a date field and a drop-down menu.
use super::controls::EASE;
use crate::data::{self, feeds::Place};
use crate::kit::time::{at_wall, say, weekday, Fmt};
use blobi_ui::geom::Rect;
use blobi_ui::ui::*;
use chrono::{Datelike, Days, Months, NaiveDate, NaiveTime};
use serde_json::json;
use std::rc::Rc;

/// The text as typed so far; what is saved replaces it when that changes.
fn draft(cx: &Cx, value: &str) -> State<String> {
    let draft = cx.state(|| value.to_string());
    cx.effect(value.to_string(), {
        let (draft, value) = (draft.clone(), value.to_string());
        move || draft.set(value)
    });
    draft
}
/// Saves on Enter and on leaving, never per key: nothing half-typed is acted on.
fn saved(node: Node, draft: &State<String>, commit: impl Fn() + 'static) -> Node {
    let (commit, draft) = (Rc::new(commit), draft.clone());
    let enter = commit.clone();
    node.on_change(move |s| draft.set(s))
        .stop_clicks()
        .on_key(move |ev| {
            ev.stop();
            if ev.is("Enter") {
                enter();
            }
        })
        .on_blur(move |_| commit())
}

pub struct TextField<'a> {
    pub label: &'static str,
    pub value: &'a str,
    pub placeholder: &'static str,
    pub password: bool,
    pub max: Option<usize>,
    /// Classes for its width and alignment.
    pub class: &'static str,
}
impl TextField<'_> {
    pub fn view(self, cx: &Cx, commit: impl Fn(String) + 'static) -> Node {
        let cx = &cx.scope(self.label);
        let typed = draft(cx, self.value);
        let mut node = input(typed.get(), "t-callout h-[28px] rounded-[8px] bg-white/[0.08] px-2.5 !font-normal text-white outline-none placeholder:text-white/45 focus:bg-white/[0.12] focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)]")
            .class(self.class)
            .label(self.label)
            .placeholder(self.placeholder)
            .password(self.password);
        if let Some(n) = self.max {
            node = node.max_length(n);
        }
        let (value, now) = (self.value.to_string(), typed.clone());
        saved(node, &typed, move || {
            if now.get() != value {
                commit(now.get());
            }
        })
    }
}

fn starts(text: &str, with: &str) -> bool {
    text.get(..with.len()).is_some_and(|t| t.eq_ignore_ascii_case(with))
}
/// Only links that keep what they fetch private; a calendar's own scheme counts as one.
fn link_ok(text: &str, webcal: bool) -> bool {
    text.is_empty() || starts(text, "https://") || webcal && (starts(text, "webcal://") || starts(text, "webcals://"))
}
/// Clearing it turns the widget off.
pub fn link_field(cx: &Cx, label: &'static str, value: Option<&str>, placeholder: &'static str, webcal: bool, commit: impl Fn(Option<String>) + 'static) -> Node {
    let cx = &cx.scope(label);
    let value = value.unwrap_or_default().to_string();
    let typed = draft(cx, &value);
    let valid = link_ok(typed.get().trim(), webcal);
    let node = input(typed.get(), "block h-[28px] w-full rounded-[8px] bg-white/[0.08] px-2.5 text-[12px] text-white outline-none placeholder:text-white/45 focus:bg-white/[0.12]")
        .class_if(!valid, "shadow-[inset_0_0_0_1.5px_var(--color-ios-red)]")
        .label(label)
        .placeholder(placeholder);
    let now = typed.clone();
    let node = saved(node, &typed, move || {
        let text = now.with(|t| t.trim().to_string());
        if text != value && link_ok(&text, webcal) {
            commit(Some(text).filter(|t| !t.is_empty()));
        }
    });
    div("w-full").child(node).child((!valid).then(|| p("mt-1 px-1 text-[11px] text-ios-red").child("The link has to start with https://")))
}

/// The Weather widget's city: type, then pick. Nothing is sent until there are two letters to look up.
pub fn city_search(cx: &Cx, place: Option<&Place>, pick: impl Fn(Place) + 'static) -> Node {
    let cx = &cx.scope("CitySearch");
    let (query, results) = (cx.state(String::new), cx.state(Vec::<Place>::new));
    cx.effect(query.get(), {
        let (app, results, text) = (cx.app(), results.clone(), query.with(|q| q.trim().to_string()));
        move || {
            let live = Rc::new(std::cell::Cell::new(true));
            let mut wait = None;
            if text.chars().count() < 2 {
                results.set(Vec::new());
            } else {
                let (ask, live) = (app.clone(), live.clone());
                wait = Some(app.after(0.35, move || {
                    ask.ask("weather:search", vec![json!(text)], move |v| {
                        if live.get() {
                            results.set(data::read(&v).unwrap_or_default());
                        }
                    })
                }));
            }
            move || {
                live.set(false);
                if let Some(w) = wait {
                    w.cancel();
                }
            }
        }
    });
    let pick = Rc::new(pick);
    let typed = query.clone();
    group()
        .child(
            input(query.get(), "block h-[26px] w-full rounded-[8px] bg-white/[0.08] px-2.5 text-[12px] text-white outline-none placeholder:text-white/50 focus:bg-white/[0.12]")
                .label("Search for a city")
                .max_length(80)
                .placeholder(place.map_or("Search for a city".to_string(), |p| p.name.clone()))
                .stop_clicks()
                .on_change(move |s| typed.set(s)),
        )
        .child(results.with(|r| !r.is_empty()).then(|| {
            div("mt-1 flex flex-col").children(results.get().into_iter().map(|r| {
                let (pick, query) = (pick.clone(), query.clone());
                button("truncate rounded-[7px] px-2.5 py-1.5 text-left text-[12px] text-white/85 transition-colors hover:bg-white/[0.1]").key(format!("{},{}", r.lat, r.lon)).child(&r.name).on_click(move |ev| {
                    ev.stop();
                    pick(r.clone());
                    query.set(String::new());
                })
            }))
        }))
}

// What opens over the window: Chrome shows these in a small window of their own.

pub struct Popup {
    /// The control it belongs to.
    pub from: Rect,
    pub size: (f32, f32),
    pub view: Rc<dyn Fn(&Cx) -> Node>,
}
pub fn popup(cx: &Cx) -> State<Option<Popup>> {
    cx.store("settings popup", || None)
}
/// To be put over everything else in the window.
pub fn popup_layer(cx: &Cx) -> Node {
    let open = popup(cx);
    let Some((from, (w, h), view)) = open.with(|p| p.as_ref().map(|p| (p.from, p.size, p.view.clone()))) else { return nothing() };
    let cx = &cx.scope("popup");
    let room = cx.viewport();
    // Under the control, or over it when there is no room.
    let top = if from.bottom() + h > room.1 && from.y - h >= 0.0 { from.y - h } else { from.bottom() };
    let left = from.x.min(room.0 - w).max(0.0);
    div("fixed inset-0 z-50")
        .on_down(move |ev| {
            if ev.target_is_self {
                ev.prevent();
                open.put(None);
            }
        })
        .child(
            div("absolute overflow-hidden")
                .css(format!("left:{left}px;top:{top}px;width:{w}px;height:{h}px"))
                .initial(pose().opacity(0))
                .animate(pose().opacity(1))
                .transition(tween(0.1).ease(EASE))
                .on_down(|ev| ev.prevent())
                .child(view(cx)),
        )
}

/// `<select>`
pub fn select(cx: &Cx, options: &[(String, String)], value: &str, change: impl Fn(&str) + 'static) -> Node {
    let cx = &cx.scope("select");
    let (open, h, change) = (popup(cx), cx.handle(), Rc::new(change));
    let at = options.iter().position(|o| o.0 == value).unwrap_or(0);
    let shown = options.get(at).map_or("", |o| &*o.1).to_string();
    let widest = options.iter().map(|o| o.1.clone()).max_by_key(|l| l.chars().count()).unwrap_or_default();
    let all: Rc<[(String, String)]> = options.into();
    const ROW: f32 = 18.0;
    button("relative h-[24px] max-w-[190px] rounded-[7px] bg-white/[0.1] px-2 text-[11px] font-medium text-white outline-none border border-white/10")
        // As wide as its longest choice, with the arrow after it.
        .css("padding-left:12px;padding-right:23px;text-align:left;letter-spacing:0;white-space:nowrap")
        .handle(&h)
        .child(div("overflow-hidden").css("height:0").child(widest))
        .child(div("truncate").child(shown))
        .child(
            svg("absolute").view(0.0, 0.0, 10.0, 6.0).size(10.0, 6.0).css("right:4px;top:8px").attr("fill", "none").attr("stroke", "currentColor").attr("stroke-width", 1.5).child(shape::path().attr("d", "M1 1 5 5 9 1")),
        )
        .on_key({
            let (all, change, open) = (all.clone(), change.clone(), open.clone());
            move |ev| {
                let to = match &*ev.key {
                    "ArrowDown" => at + 1,
                    "ArrowUp" => at.wrapping_sub(1),
                    _ => return,
                };
                if open.with(Option::is_none) {
                    ev.prevent();
                    ev.stop();
                    if let Some(o) = all.get(to) {
                        change(&o.0);
                    }
                }
            }
        })
        .on_click(move |ev| {
            ev.stop();
            let Some(from) = h.peek() else { return };
            let (all, change, shut) = (all.clone(), change.clone(), open.clone());
            let size = (from.w.max(40.0), all.len() as f32 * ROW + 2.0);
            let view = move |cx: &Cx| {
                let cx = &cx.scope("menu");
                let on = cx.state(|| at);
                let pick: Rc<dyn Fn(usize)> = Rc::new({
                    let (all, change, shut) = (all.clone(), change.clone(), shut.clone());
                    move |i| {
                        shut.put(None);
                        change(&all[i].0);
                    }
                });
                cx.on_key({
                    let (on, pick, last) = (on.clone(), pick.clone(), all.len() - 1);
                    move |ev| {
                        match &*ev.key {
                            "ArrowDown" => on.set((on.get() + 1).min(last)),
                            "ArrowUp" => on.set(on.get().saturating_sub(1)),
                            "Enter" | " " => pick(on.get()),
                            _ => return,
                        }
                        ev.prevent();
                    }
                });
                div("h-full w-full border border-white/20 bg-[#141418] text-[11px] font-medium text-white").children(all.iter().enumerate().map(|(i, o)| {
                    let (on, pick, hover) = (on.clone(), pick.clone(), on.get() == i);
                    div("flex items-center truncate")
                        .css(format!("height:{ROW}px;padding:0 11px"))
                        .class_if(hover, "bg-white/20")
                        .key(&o.0)
                        .on_enter(move |_| on.set(i))
                        .on_click(move |ev| {
                            ev.stop();
                            pick(i);
                        })
                        .child(&o.1)
                }))
            };
            open.put(Some(Popup { from, size, view: Rc::new(view) }));
        })
}

/// The parts of a date in the order Windows writes a short one, and what stands between them.
#[derive(Clone, Debug, PartialEq)]
struct Pattern {
    parts: [char; 3],
    between: [String; 2],
}
fn pattern(short_date: &str) -> Pattern {
    let mut parts = Vec::new();
    let mut between: Vec<String> = Vec::new();
    for c in short_date.chars() {
        let part = match c {
            'd' | 'y' => c,
            'M' => 'm',
            // What follows the last part is not shown.
            '\'' => continue,
            c => {
                if let Some(b) = between.last_mut().filter(|_| !parts.is_empty()) {
                    b.push(c);
                }
                continue;
            }
        };
        if parts.last() != Some(&part) {
            parts.push(part);
            between.push(String::new());
        }
    }
    match (<[char; 3]>::try_from(parts), &between[..]) {
        (Ok(parts), [a, b, ..]) if parts.contains(&'d') && parts.contains(&'m') && parts.contains(&'y') => Pattern { parts, between: [a.clone(), b.clone()] },
        _ => Pattern { parts: ['m', 'd', 'y'], between: ["/".into(), "/".into()] },
    }
}
fn system_pattern() -> Pattern {
    use windows::core::PCWSTR;
    use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_SSHORTDATE};
    let mut text = [0u16; 80];
    // SAFETY: a null name means the user's own region, and the buffer's length goes with it.
    let n = unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_SSHORTDATE, Some(&mut text)) };
    pattern(&String::from_utf16_lossy(&text[..(n.max(1) - 1) as usize]))
}

/// A date being typed, part by part.
#[derive(Clone, Debug, Default, PartialEq)]
struct Typing {
    year: Option<u32>,
    month: Option<u32>,
    day: Option<u32>,
    /// Digits typed into the current part since it was entered.
    digits: usize,
}
impl Typing {
    fn of(value: &str) -> Typing {
        let d = NaiveDate::parse_from_str(value, "%Y-%m-%d").ok();
        Typing { year: d.map(|d| d.year() as u32), month: d.map(|d| d.month()), day: d.map(|d| d.day()), digits: 0 }
    }
    /// "2030-01-05", or nothing while it is not a whole date.
    fn value(&self) -> String {
        let date = (|| NaiveDate::from_ymd_opt(self.year.filter(|y| *y > 0)? as i32, self.month?, self.day?))();
        date.map_or(String::new(), |d| d.format("%Y-%m-%d").to_string())
    }
    fn part(&mut self, p: char) -> (&mut Option<u32>, u32) {
        match p {
            'd' => (&mut self.day, 31),
            'm' => (&mut self.month, 12),
            _ => (&mut self.year, 9999),
        }
    }
    fn show(&self, p: char) -> String {
        match p {
            'd' => self.day.map_or("dd".into(), |d| format!("{d:02}")),
            'm' => self.month.map_or("mm".into(), |m| format!("{m:02}")),
            _ => self.year.map_or("yyyy".into(), |y| format!("{y:04}")),
        }
    }
    /// Types a digit. True when the part is full and the next one is due.
    fn digit(&mut self, p: char, n: u32) -> bool {
        let first = self.digits == 0;
        let (v, most) = self.part(p);
        let next = if first { n } else { v.unwrap_or(0) * 10 + n };
        let next = if next > most { n } else { next };
        *v = Some(next);
        let full = if p == 'y' { next > 999 } else { next * 10 > most };
        self.digits += 1;
        full || p != 'y' && self.digits == 2
    }
    fn step(&mut self, p: char, up: bool, this_year: u32) {
        self.digits = 0;
        let (v, most) = self.part(p);
        *v = Some(match (*v, up) {
            (None, _) if p == 'y' => this_year,
            (None, true) => 1,
            (None, false) => most,
            (Some(n), true) => n % most + 1,
            (Some(n), false) => {
                if n <= 1 {
                    most
                } else {
                    n - 1
                }
            }
        });
    }
}

/// `<input type="date">`, as Chrome draws it.
pub fn date_field(cx: &Cx, label: &'static str, value: &str, change: impl Fn(&str) + 'static) -> Node {
    let cx = &cx.scope(label);
    let (typing, on, h, open) = (cx.state(|| Typing::of(value)), cx.state(|| None::<usize>), cx.handle(), popup(cx));
    cx.effect(value.to_string(), {
        let (typing, value) = (typing.clone(), value.to_string());
        move || {
            if typing.with(|t| t.value() != value) {
                typing.set(Typing::of(&value));
            }
        }
    });
    let look = cx.memo((), |_| system_pattern());
    let today = cx.app().wall().date_naive();
    let (now, at) = (typing.get(), on.get());
    let change: Rc<dyn Fn(&str)> = Rc::new({
        let value = value.to_string();
        move |v| {
            if v != value {
                change(v);
            }
        }
    });
    let show_picker = {
        let (typing, change, h) = (typing.clone(), change.clone(), h.clone());
        move || {
            let Some(from) = h.peek() else { return };
            let (typing, change, shut) = (typing.clone(), change.clone(), open.clone());
            let pick: Rc<dyn Fn(Option<NaiveDate>)> = Rc::new(move |d| {
                let v = d.map_or(String::new(), |d| d.format("%Y-%m-%d").to_string());
                typing.set(Typing::of(&v));
                shut.put(None);
                change(&v);
            });
            let chosen = NaiveDate::parse_from_str(&now.value(), "%Y-%m-%d").ok();
            open.put(Some(Popup { from, size: (252.0, 286.0), view: Rc::new(move |cx| calendar(cx, chosen, today, pick.clone())) }));
        }
    };
    let parts = look.parts;
    let shown = typing.get();
    div("t-callout relative flex h-[28px] shrink-0 cursor-default items-center rounded-[8px] bg-white/[0.08] px-2 !font-normal text-white outline-none")
        .css(if at.is_some() { "width:127px;outline:2px solid var(--color-ios-blue)" } else { "width:127px" })
        .class_if(at.is_some(), "bg-white/[0.12]")
        .label(label)
        .handle(&h)
        .focusable(true)
        .stop_clicks()
        .on_focus({
            let on = on.clone();
            move |_| {
                if on.get().is_none() {
                    on.set(Some(0));
                }
            }
        })
        .on_blur({
            let on = on.clone();
            move |_| on.set(None)
        })
        .on_key({
            let (typing, on, picker) = (typing.clone(), on.clone(), show_picker.clone());
            move |ev| {
                let at = on.get().unwrap_or(0);
                let p = parts[at];
                let go = |to: usize| {
                    typing.quiet(|t| t.digits = 0);
                    on.set(Some(to.min(2)));
                };
                let mut next = false;
                match &*ev.key {
                    "ArrowRight" => go(at + 1),
                    "ArrowLeft" => go(at.saturating_sub(1)),
                    "Tab" if !ev.mods.shift && at < 2 => go(at + 1),
                    "Tab" if ev.mods.shift && at > 0 => go(at - 1),
                    "ArrowUp" | "ArrowDown" => typing.update(|t| t.step(p, ev.is("ArrowUp"), today.year() as u32)),
                    "Backspace" | "Delete" => typing.update(|t| {
                        *t.part(p).0 = None;
                        t.digits = 0;
                    }),
                    "F4" => picker(),
                    k => match k.chars().next().filter(|_| k.len() == 1).and_then(|c| c.to_digit(10)) {
                        Some(n) => next = typing.update(|t| t.digit(p, n)),
                        None => return,
                    },
                }
                ev.prevent();
                ev.stop();
                if next {
                    go(at + 1);
                }
                change(&typing.with(Typing::value));
            }
        })
        .children(
            parts
                .iter()
                .enumerate()
                .flat_map(|(i, p)| {
                    let (on, typing) = (on.clone(), typing.clone());
                    let field = span("tabular-nums").css(if at == Some(i) { "padding:0 1px;background:#0078d7" } else { "padding:0 1px" }).key(i).child(shown.show(*p)).on_down(move |_| {
                        typing.quiet(|t| t.digits = 0);
                        on.set(Some(i));
                    });
                    [Some(field), look.between.get(i).map(|b| span("whitespace-pre").key(format!("after {i}")).child(b))]
                })
                .flatten(),
        )
        .child(
            svg("absolute")
                .view(0.0, 0.0, 24.0, 24.0)
                .size(12.0, 12.0)
                .css("right:10px;top:8px")
                .label("Show date picker")
                .attr("fill", "#fff")
                .child(shape::path().attr("d", "M20 3h-1V1h-2v2H7V1H5v2H4c-1.1 0-2 .9-2 2v16c0 1.1.9 2 2 2h16c1.1 0 2-.9 2-2V5c0-1.1-.9-2-2-2zm0 18H4V8h16v13z"))
                .on_click(move |ev| {
                    ev.stop();
                    show_picker();
                }),
        )
}

/// The month Chrome opens under a date field.
fn calendar(cx: &Cx, chosen: Option<NaiveDate>, today: NaiveDate, pick: Rc<dyn Fn(Option<NaiveDate>)>) -> Node {
    let cx = &cx.scope("calendar");
    let month = cx.state(|| chosen.unwrap_or(today).with_day(1).unwrap_or(today));
    let first = month.get();
    let lead = (weekday(&first) + 7 - crate::kit::time::first_weekday()) % 7;
    let start = first - Days::new(lead as u64);
    let noon = |d: NaiveDate| at_wall(d.and_time(NaiveTime::from_hms_opt(12, 0, 0).unwrap_or_default()));
    let turn = |name: &'static str, back: bool| {
        let month = month.clone();
        button("grid h-[24px] w-[24px] place-items-center rounded-full text-white/85 outline-none hover:bg-white/10").label(name).child(icon_stroke(if back { "ArrowUp" } else { "ArrowDown" }, 14.0, 2.0)).on_click(
            move |ev| {
                ev.stop();
                month.update(|m| *m = if back { m.checked_sub_months(Months::new(1)) } else { m.checked_add_months(Months::new(1)) }.unwrap_or(*m));
            },
        )
    };
    let action = |name: &'static str, to: Option<NaiveDate>| {
        let pick = pick.clone();
        button("rounded-[4px] px-2 py-1 text-[12px] outline-none hover:bg-white/10").css("color:#8ab4f8").child(name).on_click(move |ev| {
            ev.stop();
            pick(to);
        })
    };
    div("flex h-full w-full flex-col border border-white/20 p-2 text-[12px] text-white")
        .css("background:#3b3b3b")
        .child(div("flex items-center px-1").child(span("flex-1 font-medium").child(say(&noon(first), Fmt::MonthYear))).child(turn("Show previous month", true)).child(turn("Show next month", false)))
        .child(div("mt-1 grid grid-cols-7 text-center text-white/60").children((0..7).map(|i| div("py-1").key(i).child(say(&noon(start + Days::new(i)), Fmt::WeekdayNarrow)))))
        .child(div("grid flex-1 grid-cols-7").children((0..42).map(|i| {
            let (day, pick) = (start + Days::new(i), pick.clone());
            button("grid h-[30px] place-items-center rounded-[4px] outline-none")
                .key(day.to_string())
                .class(if chosen == Some(day) { "text-black" } else { "hover:bg-white/10" })
                .css(if chosen == Some(day) {
                    "background:#8ab4f8"
                } else if day == today {
                    "border:1px solid #8ab4f8"
                } else {
                    ""
                })
                .class_if(day.month() != first.month(), "text-white/40")
                .label(say(&noon(day), Fmt::WeekdayMonthDay))
                .on_click(move |ev| {
                    ev.stop();
                    pick(Some(day));
                })
                .child(day.day().to_string())
        })))
        .child(div("flex justify-between").child(action("Clear", None)).child(action("Today", Some(today))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_half_typed_link_is_not_one() {
        assert!(link_ok("", false) && link_ok("HTTPS://example.com/a", false) && link_ok("webcal://x", true));
        assert!(!link_ok("http://example.com", true) && !link_ok("webcal://x", false) && !link_ok("httpś", false));
    }

    #[test]
    fn dates_are_written_the_way_windows_does() {
        let p = pattern("dd-MM-yyyy");
        assert_eq!((p.parts, &p.between[..]), (['d', 'm', 'y'], &["-".to_string(), "-".into()][..]));
        let p = pattern("yyyy. MM. dd.");
        assert_eq!((p.parts, &p.between[0][..]), (['y', 'm', 'd'], ". "));
        assert_eq!(pattern("odd").parts, ['m', 'd', 'y']);
    }

    #[test]
    fn a_date_is_typed_digit_by_digit() {
        let mut t = Typing::default();
        assert!(!t.digit('d', 2) && t.digit('d', 4));
        t.digits = 0;
        assert!(t.digit('m', 9), "no month starts with nine, so it is whole");
        t.digits = 0;
        assert_eq!(t.value(), "");
        assert!(!t.digit('y', 2) && !t.digit('y', 0) && !t.digit('y', 3) && t.digit('y', 0));
        assert_eq!(t.value(), "2030-09-24");
        t.step('m', false, 2026);
        assert_eq!(t.value(), "2030-08-24");
        t.day = Some(31);
        t.month = Some(2);
        assert_eq!(t.value(), "", "there is no such day");
        assert_eq!(Typing::of("2030-01-05").value(), "2030-01-05");
    }
}
