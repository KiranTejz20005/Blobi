//! Startup, shortcuts, updates and the layout file (`sections/GeneralSection.tsx`).
use super::controls::{card, more, pill, row, segments, switch, Segments, Tone};
use super::{fields, logo, Ctx};
use crate::data::watched;
use blobi_ui::ui::*;
use serde::Deserialize;

/// The updater's state, as the app reports it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
struct Update {
    status: String,
    version: String,
    next: Option<String>,
    percent: Option<f64>,
    /// How often Blobi looks: hourly, daily, weekly or never.
    every: Option<String>,
    /// When a check last got an answer, in ms.
    last_checked: Option<f64>,
    /// The newer version's notes.
    notes: Option<String>,
}

/// "3h ago".
fn ago(then: f64, now: f64) -> String {
    let m = ((now - then) / 60_000.0).floor().max(0.0) as i64;
    match m {
        0 => "just now".into(),
        m if m < 60 => format!("{m}m ago"),
        m if m < 48 * 60 => format!("{}h ago", m / 60),
        m => format!("{}d ago", m / (24 * 60)),
    }
}
impl Update {
    fn detail(&self) -> Option<String> {
        let next = self.next.as_deref().unwrap_or_default();
        Some(match &*self.status {
            "dev" => "Updates run in the installed app".into(),
            "store" => "Updates come from the Microsoft Store".into(),
            "checking" => "Checking for updates…".into(),
            "none" => "Up to date".into(),
            "error" => "Couldn't check for updates".into(),
            "downloading" => format!("Downloading {next} · {}%", crate::kit::js::num(self.percent.unwrap_or(0.0))),
            // It installs itself once the PC is left alone for a minute; nothing to press.
            "ready" => format!("Version {next} installs when you step away"),
            // Newer, but it could not be checked, so nothing is installed.
            "available" => format!("Version {next} is out"),
            _ => return None,
        })
    }
}

/// Version, update status, and the one thing to do about it.
fn update_row(cx: &Cx) -> Node {
    let cx = &cx.scope("UpdateRow");
    let Some(u) = watched::<Update>(cx, "update:get", "update:state").get() else { return nothing() };
    let busy = matches!(&*u.status, "checking" | "downloading" | "dev");
    let app = cx.app();
    let check = (!matches!(&*u.status, "store" | "ready")).then(|| pill("Check for updates", Tone::Plain, busy, move || app.invoke("update:check", vec![])));
    let mut r = row(format!("Blobi v{}", u.version)).tile(img(logo(cx), "rounded-[8px] object-cover").css("width:26px;height:26px"), "bg-transparent");
    let now = crate::data::now_ms(&cx.app()) as f64;
    let checked = u.last_checked.filter(|_| !matches!(&*u.status, "dev" | "store" | "checking")).map(|t| format!("Last checked {}", ago(t, now)));
    match (u.detail(), checked) {
        (Some(d), Some(c)) => r = r.detail(format!("{d} · {c}")),
        (Some(d), None) | (None, Some(d)) => r = r.detail(d),
        (None, None) => {}
    }
    if let Some(notes) = u.notes.as_deref().filter(|n| !n.is_empty()) {
        r = r.below(
            div("max-h-[160px] overflow-y-auto whitespace-pre-wrap rounded-[10px] bg-white/[0.04] p-3 text-[12px] leading-snug text-white/75")
                .child(span("mb-1 block text-[11px] font-semibold text-white/55").child("What's new"))
                .child(notes.to_string()),
        );
    }
    let auto = (!matches!(&*u.status, "dev" | "store")).then(|| {
        let app = cx.app();
        row("Check automatically").view(
            cx,
            segments(
                Segments { id: "update-every", options: &[("hourly", "Hourly"), ("daily", "Daily"), ("weekly", "Weekly"), ("never", "Never")], value: u.every.as_deref().unwrap_or("daily"), off: &[], why: "" },
                move |v: &str| app.invoke("update:set-frequency", vec![serde_json::json!(v)]),
            ),
        )
    });
    group().child(r.view(cx, check)).child(auto)
}

#[cfg(test)]
mod update_tests {
    use super::*;

    #[test]
    fn last_checked_reads_short() {
        assert_eq!([ago(0.0, 30_000.0), ago(0.0, 300_000.0), ago(0.0, 3.0 * 3_600_000.0), ago(0.0, 72.0 * 3_600_000.0)], ["just now", "5m ago", "3h ago", "3d ago"]);
    }
}

pub fn general(cx: &Cx, c: &Ctx) -> Node {
    let cx = &cx.scope("GeneralSection");
    let s = &c.s;
    // Deleting screen time is for good, so it takes a second tap, which lapses after a few seconds.
    let sure = cx.state(|| false);
    cx.effect(sure.get(), {
        let (app, sure) = (cx.app(), sure.clone());
        move || {
            let wait = sure.get().then(|| app.after(3.5, move || sure.set(false)));
            move || {
                if let Some(w) = wait {
                    w.cancel();
                }
            }
        }
    });
    let clear = pill(if sure.get() { "Tap again to delete" } else { "Clear" }, Tone::Danger, false, {
        let (app, sure) = (cx.app(), sure.clone());
        move || {
            if !sure.get() {
                return sure.set(true);
            }
            sure.set(false);
            app.invoke("screentime:clear", vec![]);
        }
    });
    let shortcut = |free: bool, on: bool, keys: &str, does: &'static str| if on && !free { format!("{keys} is taken by another app") } else { format!("{keys}{does}") };
    let (keys, glass) = (&c.shortcuts, s.notch_style == "glass");
    let startup = if c.store {
        let c = c.clone();
        row("Start with Windows").id("start-with-windows").detail("Managed in Windows Settings").view(cx, pill("Open", Tone::Plain, false, move || c.ask("settings:open-startup")))
    } else {
        row("Start with Windows").id("start-with-windows").view(cx, switch(cx, "Start with Windows", s.start_on_boot, false, c.switch(|s, v| s.start_on_boot = v)))
    };
    let display = (c.displays.len() > 1).then(|| {
        let options = c.display_options();
        let set = c.pick(|s, v| s.selected_display_id = v.into());
        let control = if c.displays.len() <= 3 { segments(Segments { id: "display", options: &options, value: c.display_value(), off: &[], why: "" }, set) } else { fields::select(cx, &options, c.display_value(), set) };
        card(None, row("Display").id("display").view(cx, control))
    });
    group()
        .child(card(None, update_row(cx)))
        .child(card(
            None,
            vec![
                row("Open with keyboard")
                    .id("keyboard-shortcut")
                    .detail(shortcut(keys.active, s.keyboard_shortcut, "Ctrl + Alt + Space", ". Tab moves, Esc closes"))
                    .view(cx, switch(cx, "Open with keyboard", s.keyboard_shortcut, false, c.switch(|s, v| s.keyboard_shortcut = v))),
                row("Hide notch shortcut")
                    .id("hide-notch-shortcut")
                    .detail(shortcut(keys.hide_notch_active, s.notch_hide_shortcut, "Ctrl + Alt + B", " shows or hides the notch. You can also use the Blobi icon in the system tray."))
                    .view(cx, switch(cx, "Hide notch shortcut", s.notch_hide_shortcut, false, c.switch(|s, v| s.notch_hide_shortcut = v))),
            ],
        ))
        .child(card(
            None,
            row("Layout")
                .id("layout-file")
                .detail("Which cards are on Home, and their order")
                .view(cx, span("flex shrink-0 gap-1.5").child(pill("Export", Tone::Plain, false, c.export(super::layout_of))).child(pill("Import", Tone::Plain, false, c.import(super::with_layout)))),
        ))
        .child(card(
            Some("Counts the time you are using this PC, and which app is in front. Kept on this PC only, and kept until you clear it. Window titles are never read."),
            vec![
                row("Screen time")
                    .id("screentime-track")
                    .detail("Count your time on this PC, day by day")
                    .view(cx, switch(cx, "Count screen time", s.track_screen_time.unwrap_or(true), false, c.switch(|s, v| s.track_screen_time = Some(v)))),
                row("Clear screen time").id("screentime-clear").detail("Permanently deletes all screen time counted so far").view(cx, clear),
            ],
        ))
        .child(card(None, startup))
        .child(display)
        .child(more(cx, "More options", |cx| {
            card(
                None,
                vec![
                    row("Hide in fullscreen").id("hide-fullscreen").detail("Videos, games and F11").view(cx, switch(cx, "Hide on Fullscreen", s.hide_on_fullscreen, false, c.switch(|s, v| s.hide_on_fullscreen = v))),
                    // Glass needs the notch out of every capture to see what is behind it, so under
                    // Glass this is on and cannot be turned off.
                    row("Hide in screenshots")
                        .id("hide-screenshots")
                        .detail(if glass { "Always on with Glass" } else { "Also screen recordings and sharing" })
                        .view(cx, switch(cx, "Hide in screenshots", glass || s.hide_in_screenshots, glass, c.switch(|s, v| s.hide_in_screenshots = v))),
                    row("Shrink over browsers")
                        .id("shrink-browsers")
                        .detail("Keeps browser tabs visible")
                        .view(cx, switch(cx, "Tuck behind browsers", s.tuck_for_browsers, false, c.switch(|s, v| s.tuck_for_browsers = v))),
                ],
            )
        }))
}
