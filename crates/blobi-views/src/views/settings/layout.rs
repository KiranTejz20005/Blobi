//! The dock of tabs and the apps bar: what is on them, and on which side (`sections/TabsSection.tsx`,
//! `AppsSection.tsx`).
use super::controls::{card, chips, row, segmented, segments, switch, Chip, Segments};
use super::{toggled, Ctx};
use crate::data::settings::{moved_page, ordered_pages, VIEWS};
use blobi_ui::ui::*;

pub fn tabs(cx: &Cx, c: &Ctx) -> Node {
    let cx = &cx.scope("TabsSection");
    let s = &c.s;
    // One side, one thing: a side the apps bar was put on, or the screen's edge, is taken.
    let mut taken = vec![c.edge()];
    if s.apps_side != "auto" && s.desk_apps != "off" {
        taken.push(&s.apps_side);
    }
    let sides = Segments { id: "dock", options: &[("left", "Left"), ("bottom", "Bottom"), ("right", "Right")], value: c.dock_now(), off: &taken, why: "Not available here" };
    let pages = ordered_pages(s.page_order.as_deref());
    let last = pages.len().saturating_sub(1);
    // The arrows move a tab along the dock: the notch shows the new order at once, and back here.
    let arrow = |id: &'static str, label: &str, by: i32, off: bool| {
        let chosen = c.chosen.clone();
        button("grid h-[24px] w-[24px] shrink-0 place-items-center rounded-full text-white/55 transition-colors hover:bg-white/[0.1] hover:text-white disabled:opacity-25 disabled:hover:bg-transparent")
            .label(format!("Move {label} {}", if by < 0 { "earlier" } else { "later" }))
            .title(if by < 0 { "Earlier in the dock" } else { "Later in the dock" })
            .disabled(off)
            .on_click(move |_| chosen.change(|s| s.page_order = Some(moved_page(s.page_order.as_deref(), id, by))))
            .child(icon_stroke(if by < 0 { "ArrowUp" } else { "ArrowDown" }, 12.0, 2.4))
    };
    group()
        .child(card(
            Some("The arrows set the order of the tabs in the dock."),
            pages
                .iter()
                .enumerate()
                .map(|(i, (id, label))| {
                    let on = !s.hidden_views.iter().any(|v| v == id);
                    let r = row(*label);
                    let r = if i == 0 { r.id("tabs-order") } else { r };
                    r.view(
                        cx,
                        div("flex items-center gap-1").child(arrow(id, label, -1, i == 0)).child(arrow(id, label, 1, i == last)).child(div("w-1")).child(switch(
                            cx,
                            &format!("{label} tab"),
                            on,
                            false,
                            c.switch(|s, _| s.hidden_views = toggled(&s.hidden_views, id)),
                        )),
                    )
                })
                .collect::<Vec<_>>(),
        ))
        .child(card(
            None,
            vec![
                row("Size").id("tabs-size").view(cx, segmented("dock-size", &[("default", "Default"), ("large", "Large"), ("larger", "Larger")], &s.dock_size, c.pick(|s, v| s.dock_size = v.into()))),
                row("Position").id("tabs-position").view(cx, segments(sides, c.pick(|s, v| s.dock_side = v.into()))),
            ],
        ))
}

pub fn apps(cx: &Cx, c: &Ctx) -> Node {
    let cx = &cx.scope("AppsSection");
    let s = &c.s;
    let taken = [c.dock_now(), c.edge()];
    // A side the dock has (older settings) is really auto: show that.
    let sides = Segments { id: "apps-side", options: &[("auto", "Auto"), ("left", "Left"), ("bottom", "Bottom"), ("right", "Right")], value: c.apps_shown(), off: &taken, why: "Not available here" };
    let views = chips(
        VIEWS.iter().map(|v| Chip::new(v.0, v.1)),
        &s.apps_on,
        c.pick(|s, id| {
            let next = toggled(&s.apps_on, id);
            if !next.is_empty() {
                s.apps_on = next;
            }
        }),
    );
    let mut rows = vec![row("Show").id("apps-show").view(cx, segmented("apps", &[("most", "Most used"), ("favorites", "Favourites"), ("off", "Off")], &s.desk_apps, c.pick(|s, v| s.desk_apps = v.into())))];
    if s.desk_apps != "off" {
        rows.push(row("Position").id("apps-position").view(cx, segments(sides, c.pick(|s, v| s.apps_side = v.into()))));
        rows.push(row("Show on").id("apps-on").below(views).view(cx, nothing()));
    }
    group().child(card(None, rows)).child((s.desk_apps == "favorites").then(|| p("px-3 text-[11px] leading-snug text-white/50").child("Add favourites with + on the apps bar.")))
}
