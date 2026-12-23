//! How the notch looks and where it sits (`sections/LookSection.tsx`).
use super::controls::{card, row, segmented, switch};
use super::Ctx;
use blobi_ui::theme::THEMES;
use blobi_ui::ui::*;

/// Four colours that stand for each theme, in the order of `THEMES`.
const SWATCHES: [[&str; 4]; 8] = [
    ["#000000", "#0a84ff", "#bf5af2", "#34c759"],
    ["#1e1e2e", "#89b4fa", "#cba6f7", "#a6e3a1"],
    ["#24273a", "#8aadf4", "#c6a0f6", "#a6da95"],
    ["#eff1f5", "#1e66f5", "#8839ef", "#40a02b"],
    ["#1a1b26", "#7aa2f7", "#bb9af7", "#9ece6a"],
    ["#2e3440", "#88c0d0", "#81a1c1", "#a3be8c"],
    ["#282a36", "#bd93f9", "#50fa7b", "#ff79c6"],
    ["#191724", "#ebbcba", "#c4a7e7", "#31748f"],
];

pub fn look(cx: &Cx, c: &Ctx) -> Node {
    let cx = &cx.scope("LookSection");
    let s = &c.s;
    let themes = div("grid grid-cols-2 gap-2 pt-1 sm:grid-cols-4").children(THEMES.iter().zip(SWATCHES).map(|(t, swatch)| {
        let (on, set) = (s.theme == t.key, c.pick(|s, v| s.theme = v.into()));
        button("group relative flex flex-col items-start gap-1.5 rounded-[12px] p-2.5 text-left transition-all outline-none")
            .class(if on { "bg-white/[0.14] ring-1 ring-white/40 shadow-[0_2px_12px_rgba(0,0,0,0.5)]" } else { "bg-white/[0.04] hover:bg-white/[0.09] ring-1 ring-white/[0.06]" })
            .key(t.key)
            .pressed(on)
            .on_click(move |ev| {
                ev.stop();
                set(t.key);
            })
            .child(
                div("flex w-full items-center justify-between")
                    .child(span("text-[12px] font-semibold leading-none text-white").child(t.name))
                    .child(div("flex items-center gap-1").children(swatch.iter().map(|hex| span("h-[8px] w-[8px] rounded-full border border-black/20").css(format!("background:{hex}"))))),
            )
            .child(span("line-clamp-1 text-[10.5px] leading-tight text-white/50").child(t.family))
    }));
    let sizes = [("auto", "Auto"), ("default", "100%"), ("large", "115%"), ("larger", "130%"), ("largest", "150%")];
    card(
        None,
        vec![
            row("Theme").id("theme").detail("Catppuccin, Tokyo Night, Nord, Dracula, Rosé Pine & Apple").below(themes).view(cx, nothing()),
            row("Notch position")
                .id("notch-position")
                .detail("Where it sits along the top")
                .view(cx, segmented("align", &[("left", "Left"), ("center", "Center"), ("right", "Right")], c.edge(), c.pick(|s, v| s.notch_align = v.into()))),
            row("Style").id("notch-style").view(cx, segmented("style", &[("black", "Default"), ("glass", "Glass")], &s.notch_style, c.pick(|s, v| s.notch_style = v.into()))),
            row("Text size").id("text-size").detail("Scales the whole notch. Auto follows Windows").view(cx, segmented("text-size", &sizes, &s.text_size, c.pick(|s, v| s.text_size = v.into()))),
            row("Music glow").id("music-glow").view(cx, switch(cx, "Ambient glow", s.ambient_video, false, c.switch(|s, v| s.ambient_video = v))),
        ],
    )
}
