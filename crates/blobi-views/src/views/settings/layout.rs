//! The dock of tabs and the apps bar: what is on them, and on which side (`sections/TabsSection.tsx`,
//! `AppsSection.tsx`).
use super::controls::{card, chips, row, segmented, segments, switch, Chip, Segments};
use super::{toggled, Ctx};
use crate::data::settings::VIEWS;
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
    group()
        .child(card(
            None,
            VIEWS
                .iter()
                .map(|(id, label)| {
                    let on = !s.hidden_views.iter().any(|v| v == id);
                    row(*label).view(cx, switch(cx, &format!("{label} tab"), on, false, c.switch(|s, _| s.hidden_views = toggled(&s.hidden_views, id))))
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
