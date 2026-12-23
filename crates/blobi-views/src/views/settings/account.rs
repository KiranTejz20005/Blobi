//! About the app: open source, local-first, no account required (`AccountPanel.tsx`).
use super::Ctx;
use blobi_ui::ui::*;

fn note(icon_name: &str, color: &'static str, title: &str, text: &str) -> Node {
    div("flex items-start gap-3 rounded-xl border border-white/[0.06] bg-white/[0.02] px-4 py-3")
        .child(icon(icon_name, 18.0).class("mt-0.5 shrink-0").class(color))
        .child(div("").child(p("text-[13px] font-medium text-white/85").child(title)).child(p("mt-0.5 text-[12px] leading-relaxed text-white/45").child(text)))
}

pub fn account(cx: &Cx, c: &Ctx) -> Node {
    let _cx = &cx.scope("AccountPanel");
    let c = c.clone();
    div("flex flex-col gap-5 px-1")
        .child(
            div("rounded-2xl border border-white/[0.08] bg-white/[0.04] p-5").initial(pose().opacity(0).y(6)).animate(pose().opacity(1).y(0)).child(
                div("flex items-start gap-4")
                    .child(
                        div("grid h-12 w-12 shrink-0 place-items-center rounded-2xl bg-gradient-to-br from-[#0A84FF] to-[#5E5CE6] text-white shadow-lg shadow-[#0A84FF]/25")
                            .child(span("text-lg font-bold tracking-tight").child("B")),
                    )
                    .child(
                        div("min-w-0 flex-1")
                            .child(h2("text-[17px] font-semibold text-white").child("Blobi"))
                            .child(p("mt-1 text-[13px] leading-relaxed text-white/55").child("Dynamic Island for Windows — 100% free and open source. Everything runs on your PC; no account required.")),
                    ),
            ),
        )
        .child(
            div("grid gap-2")
                .child(
                    button("flex items-center justify-between rounded-xl border border-white/[0.08] bg-white/[0.03] px-4 py-3 text-left transition-colors hover:bg-white/[0.06]")
                        .on_click(move |_| c.ask("app:open-repo"))
                        .child(span("flex items-center gap-3 text-[13px] font-medium text-white").child(icon("Code2", 18.0).class("text-white/70")).child("Source on GitHub"))
                        .child(icon("ExternalLink", 14.0).class("text-white/35")),
                )
                .child(note("Shield", "text-[#34C759]", "Local-first", "Clipboard history, notifications, and settings stay on this device. Nothing is sold or synced to a cloud account for Pro."))
                .child(note("Heart", "text-[#FF375F]", "Contributors welcome", "Issues and pull requests help shape the notch. Star the repo if Blobi earns a place on your taskbar.")),
        )
}
