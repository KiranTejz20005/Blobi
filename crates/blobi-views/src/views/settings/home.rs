//! What shows on Home and on the closed notch (`sections/GlanceSection.tsx`, `ClosedSection.tsx`).
use super::controls::{card, chips, row, segmented, switch, Chip};
use super::{toggled, Ctx};
use crate::data::settings::{Settings, MAX_CARDS};
use crate::kit::widgets::WIDGETS;
use blobi_ui::ui::*;

pub fn glance(cx: &Cx, c: &Ctx) -> Node {
    let cx = &cx.scope("GlanceSection");
    let s = &c.s;
    // A card's switch, which cannot go on when that would be one card too many.
    let on_home = |cx: &Cx, label: &'static str, is: fn(&mut Settings) -> &mut bool| {
        let on = *is(&mut (**s).clone());
        switch(cx, label, on, !on && c.full_with(|s| *is(s) = true), c.switch(move |s, v| *is(s) = v))
    };
    let full = format!("Only {MAX_CARDS} cards fit. Turn one off.");
    // Every widget can go on Home.
    let widgets = WIDGETS.iter().map(|w| Chip {
        disabled: !s.home_widgets.iter().any(|h| h == w.id) && c.full_with(|s| s.home_widgets.push(w.id.into())),
        title: "Home holds four cards. Turn one off first",
        ..Chip::new(w.id, w.label)
    });
    let mut usage = row("AI usage").id("ai-usage").icon("Sparkles", "bg-ios-purple").detail("Claude, Codex and Cursor limits");
    if s.show_ai_usage && !c.choices.is_empty() {
        let limits = c.choices.iter().map(|(key, name)| {
            let blocked = c.limit_blocked(key);
            Chip { disabled: blocked, title: if blocked { "Up to 2 AI tools" } else { "" }, ..Chip::new(key, name) }
        });
        usage = usage.below(chips(limits, &c.picked_limits(), c.pick(|s, key| s.hidden_limits = toggled(&s.hidden_limits, key))));
    }
    card(
        c.full_with(|_| {}).then_some(&*full),
        vec![
            row("Companion").id("card-companion").icon("Bot", "bg-ios-green").view(cx, on_home(cx, "Companion", |s| &mut s.show_avatar)),
            row("Now playing").id("card-music").icon("Music", "bg-ios-pink").view(cx, on_home(cx, "Now playing", |s| &mut s.show_music)),
            row("Tasks").id("card-tasks").icon("ListTodo", "bg-ios-blue").view(cx, on_home(cx, "Tasks", |s| &mut s.show_tasks)),
            row("Status").id("card-status").detail("Mic, camera, battery and PC usage").icon("Activity", "bg-ios-red").view(cx, on_home(cx, "Status", |s| &mut s.show_status)),
            row("Widgets on Home").id("home-widgets").detail("Pick the ones to show as cards").below(chips(widgets, &s.home_widgets, c.pick(|s, id| s.home_widgets = toggled(&s.home_widgets, id)))).view(cx, nothing()),
            row("Claude sessions")
                .id("claude-sessions")
                .detail("Show running sessions in the closed notch, and offer the Agents widget")
                .icon("Terminal", "bg-ios-orange")
                .view(cx, switch(cx, "Claude sessions", s.show_agents, false, c.switch(|s, v| s.show_agents = v))),
            row("Smart Stack").id("smart-stack").detail("Your small widgets in one card; scroll to flip").icon("Layers", "bg-ios-indigo").view(cx, on_home(cx, "Smart Stack", |s| &mut s.show_stack)),
            usage.view(cx, on_home(cx, "AI usage", |s| &mut s.show_ai_usage)),
        ],
    )
}

pub fn closed(cx: &Cx, c: &Ctx) -> Node {
    let cx = &cx.scope("ClosedSection");
    let s = &c.s;
    card(
        None,
        vec![
            row("Right side").id("closed-right").view(cx, segmented("right", &[("time", "Time"), ("ai", "AI usage"), ("screen", "Screen time")], &s.collapsed_right, c.pick(|s, v| s.collapsed_right = v.into()))),
            row("Open on screenshot").id("catch-screenshots").view(cx, switch(cx, "Catch screenshots", s.catch_screenshots, false, c.switch(|s, v| s.catch_screenshots = v))),
            row("Clipboard history")
                .id("clipboard-history")
                .detail("Stored in memory only while Blobi runs")
                .view(cx, switch(cx, "Remember copies", s.clipboard_history_enabled, false, c.switch(|s, v| s.clipboard_history_enabled = v))),
            if s.clipboard_history_enabled {
                let sizes = [("10", "10"), ("15", "15"), ("25", "25"), ("40", "40")];
                row("History size").id("clipboard-retention").view(cx, segmented("clipboard-max", &sizes, &s.clipboard_history_max.to_string(), c.pick(|s, v| s.clipboard_history_max = v.parse().unwrap_or(15))))
            } else {
                nothing()
            },
        ],
    )
}
