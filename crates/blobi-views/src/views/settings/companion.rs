//! Who the companion is and what it does (`sections/CompanionSection.tsx`).
use super::controls::{card, glide, row, segmented};
use super::Ctx;
use crate::data::settings::{BOTS, COMPANION_MODES, COMPANION_SLEEPS};
use crate::kit::picture;
use crate::views::companion::{companion as figure, PalState};
use blobi_ui::ui::*;

pub fn companion(cx: &Cx, c: &Ctx) -> Node {
    let cx = &cx.scope("CompanionSection");
    let s = &c.s;
    let ring = |on: bool| on.then(|| span("absolute inset-0 rounded-full bg-white/[0.14]").shared("avatar-choice").transition(glide()));
    let photo = c.photo.get();
    let own = s.avatar == "photo";
    let hint = if photo.is_some() { "Your photo. Click again to change it" } else { "Use your own photo" };
    let picture = photo.as_deref().and_then(|p| picture(cx, p));
    let who = div("-ml-1 flex items-center gap-0.5")
        .children(BOTS.iter().map(|bot| {
            let (on, set) = (s.avatar == *bot, c.pick(|s, v| s.avatar = v.into()));
            button("relative grid h-[32px] w-[32px] place-items-center rounded-full")
                .key(*bot)
                .label(*bot)
                .pressed(on)
                .on_click(move |ev| {
                    ev.stop();
                    set(bot);
                })
                .child(ring(on))
                .child(span("relative transition-opacity").class_if(!on, "opacity-55 hover:opacity-100").child(figure(&cx.scope(*bot), bot, 22.0, PalState::Default, false, !on)))
        }))
        .child(
            button("relative grid h-[32px] w-[32px] place-items-center rounded-full")
                .label(hint)
                .title(hint)
                .on_click({
                    let (chosen, photo, have) = (c.chosen.clone(), c.photo.clone(), photo.is_some());
                    move |ev| {
                        ev.stop();
                        let chosen = chosen.clone();
                        let choose = move || chosen.change(|s| s.avatar = "photo".into());
                        if have && !own {
                            return choose();
                        }
                        photo.pick(move |any| {
                            if any {
                                choose();
                            }
                        });
                    }
                })
                .child(ring(own))
                .child(match picture {
                    Some(p) => img(Some(p), "relative h-[22px] w-[22px] rounded-full object-cover"),
                    None => icon_stroke("ImagePlus", 15.0, 1.8).class("relative text-white/70"),
                }),
        );
    card(
        None,
        vec![
            row("Character").id("companion-character").below(who).view(cx, nothing()),
            row("Mode").id("companion-mode").view(cx, segmented("mode", &COMPANION_MODES, &s.companion_mode, c.pick(|s, v| s.companion_mode = v.into()))),
            row("Sleep").id("companion-sleep").view(cx, segmented("sleeps", &COMPANION_SLEEPS, &s.companion_sleeps, c.pick(|s, v| s.companion_sleeps = v.into()))),
        ],
    )
}
