//! What shows on Home and on the closed notch (`sections/GlanceSection.tsx`, `ClosedSection.tsx`).
use super::controls::{card, chips, row, segmented, switch, Chip};
use super::{toggled, Ctx};
use crate::data::settings::{Settings, MAX_CARDS};
use crate::kit::widgets::WIDGETS;
use blobi_ui::ui::*;
use serde_json::{json, Value};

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
    let [claude_hooks, cursor_hooks, antigravity_hooks, codex_hooks] = hooks(cx);
    let [finish_mode, finish_sound, finish_quiet] = alerts(cx);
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
            claude_hooks,
            cursor_hooks,
            antigravity_hooks,
            codex_hooks,
            finish_mode,
            finish_sound,
            finish_quiet,
            row("Smart Stack").id("smart-stack").detail("Your small widgets in one card; scroll to flip").icon("Layers", "bg-ios-indigo").view(cx, on_home(cx, "Smart Stack", |s| &mut s.show_stack)),
            usage.view(cx, on_home(cx, "AI usage", |s| &mut s.show_ai_usage)),
        ],
    )
}

/// Which apps Blobi writes its hooks into. Off takes Blobi's entries out of that app's settings
/// file again, and leaves the rest of the file as it was.
fn hooks(cx: &Cx) -> [Node; 4] {
    let cx = &cx.scope("AgentHooks");
    let state = cx.state(|| Value::Null);
    cx.effect((), {
        let (app, state) = (cx.app(), state.clone());
        move || app.ask("agents:hooks", Vec::new(), move |v| state.put(v))
    });
    let now = state.get();
    let on = |app: &str| now["apps"][app].as_bool().unwrap_or(matches!(app, "claude" | "cursor"));
    let set = |app: &'static str| {
        let (a, state) = (cx.app(), state.clone());
        move |v: bool| {
            a.ask("agents:set-hooks", vec![json!(app), json!(v)], {
                let state = state.clone();
                move |r| state.put(r)
            })
        }
    };
    let error = now["error"].as_str().filter(|e| !e.is_empty()).map(String::from);
    let mut claude = row("Claude Code hooks").detail("Let Blobi see Claude Code sessions and answer its requests");
    if let Some(e) = error {
        claude = claude.below(span("text-[12px] leading-snug text-[var(--color-ios-red)]").child(e));
    }
    [
        claude.view(cx, switch(cx, "Claude Code hooks", on("claude"), now.is_null(), set("claude"))),
        row("Cursor hooks").detail("Let Blobi see Cursor's agent").view(cx, switch(cx, "Cursor hooks", on("cursor"), now.is_null(), set("cursor"))),
        row("Antigravity approvals")
            .detail("Approve Antigravity's commands and file changes from the notch. Unanswered after 30 s, Antigravity asks you itself")
            .view(cx, switch(cx, "Antigravity approvals", on("antigravity"), now.is_null(), set("antigravity"))),
        row("Codex approvals").detail("Approve Codex's requests from the notch. Codex asks you once to trust the hook (/hooks)").view(cx, switch(cx, "Codex approvals", on("codex"), now.is_null(), set("codex"))),
    ]
}

/// How an agent finishing is told: which finishes get a banner, a sound, and whether the window
/// that shows the session being in front keeps it quiet.
fn alerts(cx: &Cx) -> [Node; 3] {
    let cx = &cx.scope("AgentAlerts");
    let state = cx.state(|| Value::Null);
    cx.effect((), {
        let (app, state) = (cx.app(), state.clone());
        move || app.ask("agents:alerts", Vec::new(), move |v| state.put(v))
    });
    let now = state.get();
    let set = |key: &'static str| {
        let (a, state) = (cx.app(), state.clone());
        move |v: Value| {
            a.ask("agents:set-alerts", vec![json!({ key: v })], {
                let state = state.clone();
                move |r| state.put(r)
            })
        }
    };
    let mode = now["mode"].as_str().unwrap_or("smart").to_string();
    let (sound, quiet) = (now["sound"].as_bool().unwrap_or(false), now["quietInFront"].as_bool().unwrap_or(false));
    let pick_mode = set("mode");
    let (set_sound, set_quiet) = (set("sound"), set("quietInFront"));
    [
        row("When agents finish")
            .detail(match &*mode {
                "all" => "Every session, and each subagent on its own",
                "main" => "Sessions only, subagents say nothing",
                _ => "Every session; subagents counted together",
            })
            .view(cx, segmented("finish-mode", &[("smart", "Smart"), ("all", "All"), ("main", "Main only")], &mode, move |v: &str| pick_mode(json!(v)))),
        row("Sound when an agent finishes").detail("The Windows notification sound").view(cx, switch(cx, "Sound when an agent finishes", sound, now.is_null(), move |v| set_sound(json!(v)))),
        row("Quiet while its app is in front")
            .detail("No banner while a terminal, or Cursor for Cursor sessions, is the app you are using")
            .view(cx, switch(cx, "Quiet while its app is in front", quiet, now.is_null(), move |v| set_quiet(json!(v)))),
    ]
}

/// The Files page: the shelf's clean-up, and the Screenshots row under it (after CatNotch).
pub fn files(cx: &Cx, c: &Ctx) -> Node {
    let cx = &cx.scope("FilesSection");
    let s = &c.s;
    let days = [("0", "Never"), ("1", "1 day"), ("7", "7 days"), ("30", "30 days")];
    let mut rows = vec![
        row("Clear the shelf after")
            .id("shelf-cleanup")
            .detail("Pinned files stay; the files themselves are never deleted")
            .view(cx, segmented("shelf-cleanup", &days, &s.shelf_cleanup_days.to_string(), c.pick(|s, v| s.shelf_cleanup_days = v.parse().unwrap_or(0)))),
        row("Screenshots on Files")
            .id("files-screenshots")
            .detail("Your newest screenshots and screen recordings, under the shelf")
            .view(cx, switch(cx, "Screenshots on Files", s.show_screenshots, false, c.switch(|s, v| s.show_screenshots = v))),
    ];
    if s.show_screenshots {
        let keep = [("15", "15"), ("30", "30"), ("60", "60"), ("0", "All")];
        rows.push(
            row("Keep")
                .id("screenshot-history")
                .detail("Pinned ones are kept as well")
                .view(cx, segmented("screenshot-history", &keep, &s.screenshot_history_limit.to_string(), c.pick(|s, v| s.screenshot_history_limit = v.parse().unwrap_or(30)))),
        );
    }
    card(None, rows)
}

pub fn closed(cx: &Cx, c: &Ctx) -> Node {
    let cx = &cx.scope("ClosedSection");
    let s = &c.s;
    card(
        None,
        vec![
            row("Right side").id("closed-right").view(cx, segmented("right", &[("time", "Time"), ("ai", "AI usage"), ("screen", "Screen time")], &s.collapsed_right, c.pick(|s, v| s.collapsed_right = v.into()))),
            {
                let linked = s.ics_url.as_deref().is_some_and(|u| !u.is_empty());
                row("Next event")
                    .id("next-event")
                    .detail(if linked { "Names your next calendar event from an hour before it" } else { "Add your calendar link first: Widgets, Events" })
                    .view(cx, switch(cx, "Next event", linked && s.show_next_event, !linked, c.switch(|s, v| s.show_next_event = v)))
            },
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
