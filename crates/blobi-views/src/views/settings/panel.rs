//! The list of sections on the left, one section at a time on the right as grouped rows, and the
//! search that finds a setting by name or by what it does (`SettingsPanel.tsx`).
use super::controls::{glide, more, places, sub_heading, EASE};
use super::nav::{section, Part, SECTIONS};
use super::search::{search, Entry};
use super::{account, companion, general, home, layout, look, phone, preview, screen_time, widgets, Ctx};
use crate::kit::dock_icons::{dock_icon, Glyph};
use blobi_ui::ui::*;
use serde_json::json;
use std::rc::Rc;

/// Where the section Settings was last left on is kept.
const SECTION_KEY: &str = "settings-section";

/// Brings a row into view and lights it. A folded card is opened first; a row inside a folded
/// block, by opening what is folded.
fn reveal(app: &App, all: &State<super::controls::Places>, content: &Handle, id: &'static str, again: bool, calm: bool) {
    let Some(row) = all.with(|p| p.rows.iter().find(|r| r.0 == id).map(|r| r.1.clone())) else {
        if !again {
            let folds: Vec<_> = all.with(|p| p.folds.iter().map(|f| f.1.clone()).collect());
            folds.iter().for_each(|f| f.set(true));
            let (at, all, content) = (app.clone(), all.clone(), content.clone());
            app.after(0.28, move || reveal(&at, &all, &content, id, true, calm));
        }
        return;
    };
    if let Some(fold) = all.with(|p| p.folds.iter().find(|f| f.0 == id).map(|f| f.1.clone())) {
        fold.set(true);
    }
    if let (Some(is), Some(within)) = (row.peek(), content.peek()) {
        content.scroll_to(content.scroll().0, content.scroll().1 + is.center().y - within.center().y, !calm);
    }
    let turn = all.update(|p| {
        let n = p.lit.as_ref().map_or(0, |l| l.1) + 1;
        p.lit = Some((id.into(), n));
        n
    });
    let all = all.clone();
    app.after(1.5, move || {
        if all.with(|p| p.lit.as_ref().is_some_and(|l| l.1 == turn)) {
            all.update(|p| p.lit = None);
        }
    });
}

pub fn panel(cx: &Cx, c: &Ctx) -> Node {
    let cx = &cx.scope("SettingsPanel");
    let (app, calm) = (cx.app(), cx.calm());
    let at = cx.state(|| "notch");
    let (query, active) = (cx.state(String::new), cx.state(|| 0usize));
    let (field, content) = (cx.handle(), cx.handle());

    // Back where you were: Settings opens on the section it was last left on.
    cx.effect((), {
        let (app, at) = (app.clone(), at.clone());
        move || {
            app.ask("store:get", vec![json!(SECTION_KEY)], move |v| {
                if let Some(s) = SECTIONS.iter().find(|s| v == s.id) {
                    at.set(s.id);
                }
            })
        }
    });
    let choose = {
        let (app, at) = (app.clone(), at.clone());
        move |id: &'static str| {
            if at.get() != id {
                at.set(id);
                app.invoke("store:set", vec![json!(SECTION_KEY), json!(id)]);
            }
        }
    };
    let open: Rc<dyn Fn(&'static Entry)> = Rc::new({
        let (app, all, content, choose, query) = (app.clone(), places(cx), content.clone(), choose.clone(), query.clone());
        move |e| {
            query.set(String::new());
            choose(e.section);
            if let Some(id) = e.id {
                // After the section has swapped in.
                let (at, all, content) = (app.clone(), all.clone(), content.clone());
                app.after(if calm { 0.06 } else { 0.34 }, move || reveal(&at, &all, &content, id, false, calm));
            }
        }
    });

    let searching = query.with(|q| !q.trim().is_empty());
    let results = cx.memo(query.get(), |q| Rc::new(search(q)));
    cx.effect(query.get(), {
        let active = active.clone();
        move || active.set(0)
    });
    // Ctrl+K (or Ctrl+F) goes to the search, as in most settings windows.
    cx.on_key({
        let field = field.clone();
        move |ev| {
            if (ev.mods.ctrl || ev.mods.meta) && matches!(&*ev.key, "k" | "K" | "f" | "F") {
                ev.prevent();
                field.focus();
                field.select_all();
            }
        }
    });

    let id = at.get();
    let here = section(id);
    let sections = div("flex w-[210px] gap-1 pr-4 py-1 shrink-0 flex-col border-r border-white/[0.08]")
        .label("Settings")
        .on_key({
            let choose = choose.clone();
            move |ev| {
                let step = match &*ev.key {
                    "ArrowDown" => 1,
                    "ArrowUp" => SECTIONS.len() - 1,
                    _ => return,
                };
                ev.prevent();
                let i = SECTIONS.iter().position(|s| s.id == id).unwrap_or(0);
                choose(SECTIONS[(i + step) % SECTIONS.len()].id);
            }
        })
        .child(search_box(&query, &active, &field, results.clone(), open.clone()))
        .children(SECTIONS.iter().flat_map(|s| {
            let on = s.id == id && !searching;
            let (query, choose) = (query.clone(), choose.clone());
            let line = (s.id == "usage").then(|| div("mx-2.5 my-1.5 h-px bg-white/[0.08]").key("line"));
            let item = button("relative flex h-[40px] px-3 gap-3 rounded-[11px] items-center text-left outline-none transition-colors hover:bg-white/[0.06] focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-1")
                .key(s.id)
                .on_click(move |ev| {
                    ev.stop();
                    query.set(String::new());
                    choose(s.id);
                })
                .child(on.then(|| span("absolute inset-0 rounded-[10px] bg-white/[0.12] shadow-[inset_0_1px_0_rgba(255,255,255,0.18),0_1px_3px_rgba(0,0,0,0.3)]").shared("settings-section").transition(glide())))
                .child(span("squircle relative grid h-[26px] w-[26px] shrink-0 place-items-center rounded-[8px] text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.35),0_1px_3px_rgba(0,0,0,0.4)]").class(s.tint).child(s.icon(14.0)))
                .child(span("t-body relative transition-colors").class(if on { "!font-semibold text-white" } else { "!font-medium text-white/70" }).child(s.label));
            line.into_iter().chain([item])
        }))
        // Sponsoring: not in the Store build, which keeps to the Store's own payment rules.
        .child((!c.store).then(|| {
            let app = app.clone();
            button("t-callout mt-auto flex h-[34px] items-center gap-2.5 rounded-[10px] px-2.5 !font-medium text-white/55 transition-colors hover:bg-white/[0.06] hover:text-white outline-none focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)]")
                .on_click(move |ev| {
                    ev.stop();
                    app.invoke("app:open-support", vec![]);
                })
                .child(span("grid h-[24px] w-[24px] place-items-center text-pink-400").child(dock_icon(Glyph::Heart, 14.0, true)))
                .child("Support")
        }));

    let enter = |n: Node| if calm { n.no_initial() } else { n.initial(pose().opacity(0).y(6)) }.animate(pose().opacity(1).y(0));
    let shown = if searching {
        enter(found(&results, &active, &open).key("search")).exit(pose().opacity(0)).transition(tween(0.14).ease(EASE))
    } else {
        let cx = &cx.scope(id);
        let page = div("max-w-[780px] pb-8")
            .key(id)
            .child((id != "account").then(|| {
                header("flex items-center gap-3.5 px-1 mb-5 pb-4 border-b border-white/[0.06]")
                    .child(span("squircle grid h-[38px] w-[38px] rounded-[11px] shrink-0 place-items-center text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.28)]").class(here.tint).child(here.icon(19.0)))
                    .child(div("min-w-0").child(h2("t-headline !text-[21px] text-white").child(here.label)).child(p("t-caption mt-1 !text-[12.5px] leading-snug !text-white/65").child(here.blurb)))
            }))
            .child((id == "notch").then(|| preview::home(cx, c)))
            .child((id == "companion").then(|| preview::companion(cx, c)))
            .children(here.parts.iter().flat_map(|(part, title, folded)| {
                if *folded {
                    return vec![more(cx, title, |cx| show(cx, c, *part))];
                }
                let title = (!title.is_empty()).then(|| sub_heading(title));
                title.into_iter().chain([show(cx, c, *part)]).collect()
            }));
        enter(page).exit(pose().opacity(0).y(-4)).transition(tween(0.16).ease(EASE))
    };
    div("flex h-full gap-7").stop_clicks().child(sections).child(div("min-w-0 flex-1 overflow-y-auto px-3 py-1 [scrollbar-gutter:stable]").handle(&content).child(presence(Leave::Wait).skip_first().child(shown)))
}

fn show(cx: &Cx, c: &Ctx, part: Part) -> Node {
    match part {
        Part::Account => account::account(cx, c),
        Part::Usage => screen_time::screen_time(cx),
        Part::Glance => home::glance(cx, c),
        Part::Closed => home::closed(cx, c),
        Part::Files => home::files(cx, c),
        Part::Widgets => widgets::widgets(cx, c),
        Part::Companion => companion::companion(cx, c),
        Part::Phone => phone::phone(cx),
        Part::Look => look::look(cx, c),
        Part::Tabs => layout::tabs(cx, c),
        Part::Apps => layout::apps(cx, c),
        Part::General => general::general(cx, c),
    }
}

fn search_box(query: &State<String>, active: &State<usize>, field: &Handle, results: Rc<Vec<&'static Entry>>, open: Rc<dyn Fn(&'static Entry)>) -> Node {
    div("relative mb-2")
        .child(icon_stroke("Search", 13.0, 2.4).class("pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-white/45"))
        .child(
            input(query.get(), "block t-callout h-[30px] w-full appearance-none rounded-[9px] bg-white/[0.08] pl-8 pr-7 !font-normal text-white outline-none placeholder:text-white/45 focus:bg-white/[0.12] focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)]")
                .handle(field)
                .label("Search settings")
                .placeholder("Search")
                .stop_clicks()
                .on_change({
                    let query = query.clone();
                    move |s| query.set(s)
                })
                .on_key({
                    let (query, active, field, n) = (query.clone(), active.clone(), field.clone(), results.len());
                    move |ev| {
                        ev.stop();
                        match &*ev.key {
                            "Escape" => {
                                query.set(String::new());
                                field.blur();
                            }
                            "ArrowDown" if n > 0 => {
                                ev.prevent();
                                active.set((active.get() + 1) % n);
                            }
                            "ArrowUp" if n > 0 => {
                                ev.prevent();
                                active.set((active.get() + n - 1) % n);
                            }
                            "Enter" => {
                                if let Some(e) = results.get(active.get()) {
                                    open(e);
                                }
                            }
                            _ => {}
                        }
                    }
                }),
        )
        .child(query.with(|q| !q.is_empty()).then(|| {
            let (query, field) = (query.clone(), field.clone());
            button("absolute right-1.5 top-1/2 grid h-[18px] w-[18px] -translate-y-1/2 place-items-center rounded-full bg-white/[0.18] text-white/80 hover:bg-white/[0.3]").label("Clear search").child(icon_stroke("X", 10.0, 3.0)).on_click(move |ev| {
                ev.stop();
                query.set(String::new());
                field.focus();
            })
        }))
}

fn found(results: &[&'static Entry], active: &State<usize>, open: &Rc<dyn Fn(&'static Entry)>) -> Node {
    let title = match results.len() {
        0 => "No settings match".to_string(),
        1 => "1 result".into(),
        n => format!("{n} results"),
    };
    div("max-w-[780px] pb-8")
        .child(h2("t-headline mb-4 px-1 !text-[20px]").child(title))
        .child(results.is_empty().then(|| p("t-body px-1 text-white/60").child("Try a different word, like “theme”, “startup” or “calendar”.")))
        .child(ul("flex flex-col gap-1.5").children(results.iter().enumerate().map(|(i, &e)| {
            let s = section(e.section);
            let (active, open, on) = (active.clone(), open.clone(), active.get() == i);
            li("").key(format!("{}-{}", e.section, e.id.unwrap_or(e.title))).child(
                button("squircle flex min-h-[46px] w-full items-center gap-3 rounded-[13px] border px-3.5 py-2 text-left outline-none transition-colors")
                    .class(if on { "border-white/[0.18] bg-white/[0.1]" } else { "border-white/[0.06] bg-white/[0.04] hover:bg-white/[0.08]" })
                    .on_enter(move |_| active.set(i))
                    .on_click(move |ev| {
                        ev.stop();
                        open(e);
                    })
                    .child(span("squircle grid h-[26px] w-[26px] shrink-0 place-items-center rounded-[8px] text-white").class(s.tint).child(s.icon(14.0)))
                    .child(span("min-w-0 flex-1").child(span("t-body block truncate !font-medium text-white").child(e.title)).child(span("t-caption block truncate").child(s.label)))
                    .child(icon_stroke("ChevronRight", 14.0, 2.2).class("shrink-0 text-white/40")),
            )
        })))
}
