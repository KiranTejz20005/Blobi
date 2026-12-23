//! The apps used most, to open with a tap.
use super::super::WidgetData;
use crate::data::system::{launch_app, top_apps, TopApp};
use crate::kit::widgets::{SizeKey, MEDIUM, UNIT};
use crate::kit::*;
use blobi_ui::ui::*;

pub fn quick_apps(cx: &Cx, _: &WidgetData) -> Node {
    let cx = &cx.scope("QuickAppsWidget");
    let size = widget_size(cx, SizeKey::M);
    let calm = cx.calm();
    let (in_bar, small) = (size == SizeKey::B, size == SizeKey::S);
    let (count, side) = match size {
        SizeKey::S => (4, 32),
        SizeKey::B => (5, 28),
        _ => (8, 30),
    };
    let apps = top_apps(cx, true);

    let face = |app: &TopApp| match app.icon.as_deref().filter(|i| !i.is_empty()) {
        Some(url) => img(picture(cx, url), "shrink-0 rounded-[8px] object-contain outline outline-1 outline-black/20 outline-offset-[-1px]").css(format!("width:{side}px;height:{side}px")),
        None => span("grid shrink-0 place-items-center rounded-[8px] bg-white/10 text-[11px] font-semibold text-white/80")
            .css(format!("width:{side}px;height:{side}px"))
            .child(app.name.trim().chars().next().map_or("?".into(), |c| c.to_uppercase().to_string())),
    };
    let key = |i: usize, app: &TopApp, class: &'static str| {
        let (to, id) = (cx.app(), app.id.clone());
        let b = button(class)
            .key(&app.id)
            .label(format!("Open {}", app.name))
            .title(app.name.clone())
            .animate(pose().opacity(1).scale(1))
            .transition(if calm { calm_tween() } else { body() }.delay(stagger(i, 0.028)))
            .on_click(move |ev| {
                ev.stop();
                launch_app(&to, &id);
            })
            .child(face(app));
        if calm {
            b.no_initial()
        } else {
            b.initial(pose().opacity(0).scale(0.92)).while_tap(pose().scale(0.96))
        }
    };

    let content = match apps.as_deref() {
        None => p("mt-auto text-[12px] text-white/55").key("loading").child("Loading apps…"),
        Some([]) => p("mt-auto text-[12px] leading-snug text-white/60 text-pretty").key("none").child("No recent apps yet. Use your PC a bit, then reopen."),
        Some(all) if in_bar => div("flex h-full items-center gap-1.5").key("bar").children(
            all.iter()
                .take(count)
                .enumerate()
                .map(|(i, app)| key(i, app, "grid min-w-0 flex-1 place-items-center rounded-[10px] p-1 transition-[background-color] duration-150 ease-out [@media(hover:hover)]:hover:bg-white/[0.08]")),
        ),
        Some(all) => div("mt-1.5 grid flex-1 content-center gap-1").class(if small { "grid-cols-2" } else { "grid-cols-4" }).key("grid").child(presence(Leave::Sync).skip_first().children(
            all.iter().take(count).enumerate().map(|(i, app)| {
                key(i, app, "flex min-w-0 flex-col items-center gap-0.5 rounded-[10px] p-1 transition-[background-color] duration-150 ease-out [@media(hover:hover)]:hover:bg-white/[0.08]")
                    .child(span("w-full truncate text-center text-[9.5px] font-medium leading-tight text-white/70").child(&app.name))
            }),
        )),
    };
    tile(if small { TILE } else { MEDIUM })
        .height(if in_bar { UNIT } else { TILE })
        .class(if in_bar || small { "!p-2" } else { "!p-2.5" })
        .view(cx, div("flex h-full flex-col").child((!in_bar).then(|| title("var(--color-ios-indigo)", "Quick apps"))).child(content))
}
