//! Claude Code tasks started from here: pick a folder, say what to do, watch it, stop it, follow up.
use super::{empty, folder_name, list, row_spring, state_dot, WidgetData};
use crate::data::{on_event, read};
use crate::kit::widgets::MEDIUM;
use crate::kit::{round, tile, title, Round, Tone};
use blobi_ui::ui::*;
use serde::Deserialize;
use serde_json::json;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Stage {
    Running,
    Done,
    Failed,
    #[default]
    #[serde(other)]
    Stopped,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
struct Run {
    id: String,
    name: String,
    state: Stage,
    session_id: Option<String>,
    activity: String,
    answer: String,
}

/// The tasks, and whether Claude Code is installed: None until the app has said.
fn runs(cx: &Cx) -> (Vec<Run>, Option<bool>) {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Now {
        runs: Vec<Run>,
        installed: bool,
    }
    let runs = cx.state(Vec::<Run>::new);
    let installed = cx.state(|| None);
    cx.effect((), {
        let (runs, installed, app) = (runs.clone(), installed.clone(), cx.app());
        move || {
            app.ask("runner:get", Vec::new(), move |v| {
                if let Some(now) = read::<Now>(&v) {
                    runs.set(now.runs);
                    installed.set(Some(now.installed));
                }
            })
        }
    });
    on_event::<Vec<Run>>(cx, "runner:update", {
        let runs = runs.clone();
        move |next| {
            if let Some(next) = next {
                runs.set(next);
            }
        }
    });
    (runs.get(), installed.get())
}

/// A row's way in and out.
fn moves(n: Node) -> Node {
    n.layout_position().initial(pose().opacity(0).y(6)).animate(pose().opacity(1).y(0)).exit(pose().opacity(0)).transition(row_spring())
}

/// A pill to write in, with a button at its end. Enter sends too.
struct Entry {
    label: String,
    placeholder: &'static str,
    max: usize,
    send: &'static str,
    /// Of the button, and of the arrow in it.
    size: (f32, f32),
    ready: bool,
}
fn entry(e: Entry, text: &State<String>, send: impl Fn() + Clone + 'static) -> Node {
    let (typed, enter) = (text.clone(), send.clone());
    div("flex items-center gap-1.5 rounded-full bg-white/[0.08] py-[3px] pl-2.5 pr-[3px]")
        .child(
            input(text.get(), "min-w-0 flex-1 bg-transparent text-[12.5px] text-white outline-none placeholder:text-white/45")
                .label(e.label)
                .placeholder(e.placeholder)
                .max_length(e.max)
                .on_change(move |v| typed.set(v))
                .on_key(move |ev| {
                    if ev.is("Enter") {
                        enter();
                    }
                }),
        )
        .child(round(Round::new(e.send).size(e.size.0).tone(Tone::Dark).disabled(!e.ready), send, icon_stroke("ArrowUp", e.size.1, 2.6)))
}

/// One task: what it is doing or answered, with Stop while it runs and a follow-up once it has finished.
fn row(cx: &Cx, run: &Run) -> Node {
    let cx = &cx.scope(format!("run {}", run.id));
    let follow = cx.state(String::new);
    let running = run.state == Stage::Running;
    let dot = match run.state {
        Stage::Running => "bg-ios-blue",
        Stage::Done => "bg-ios-green",
        Stage::Failed => "bg-ios-red",
        Stage::Stopped => "bg-white/35",
    };
    let act = |label: &str, channel: &'static str, class: &'static str| {
        let (app, id) = (cx.app(), run.id.clone());
        button(class).label(format!("{label} {}", run.name)).on_click(move |_| app.invoke(channel, vec![json!(id)]))
    };
    let text = if running || run.answer.is_empty() { &run.activity } else { &run.answer };
    let can_follow = !running && run.session_id.as_ref().is_some_and(|s| !s.is_empty());
    moves(div("shrink-0 rounded-[10px] bg-white/[0.07] px-2.5 py-1.5"))
        .key(&run.id)
        .child(div("flex items-center gap-1.5").child(state_dot(dot, running)).child(span("min-w-0 flex-1 truncate text-[12.5px] font-medium leading-none text-white").child(&run.name)).child(if running {
            act("Stop", "runner:stop", "grid h-[20px] w-[20px] place-items-center rounded-full bg-white/[0.14] text-white transition-transform active:scale-90")
                .child(icon_stroke("Square", 9.0, 0.0).attr("fill", "currentColor"))
        } else {
            act("Dismiss", "runner:dismiss", "grid h-[20px] w-[20px] place-items-center rounded-full text-white/45 transition-colors hover:bg-white/10 hover:text-white").child(icon_stroke("X", 11.0, 2.4))
        }))
        .child((!text.is_empty()).then(|| div("mt-1 line-clamp-3 text-[11px] leading-snug text-white/65").child(text)))
        .child(can_follow.then(|| {
            let e = Entry { label: format!("Follow up with {}", run.name), placeholder: "Follow up…", max: 2000, send: "Send follow-up", size: (20.0, 11.0), ready: follow.with(|f| !f.trim().is_empty()) };
            let (app, id, written) = (cx.app(), run.id.clone(), follow.clone());
            let send = move || {
                let text = written.get();
                if !text.trim().is_empty() {
                    app.invoke("runner:send", vec![json!(id), json!(text)]);
                    written.set(String::new());
                }
            };
            entry(e, &follow, send).class("mt-1.5").stop_clicks()
        }))
}

/// A folder and what to do in it.
fn form(cx: &Cx, composing: &State<bool>) -> Node {
    let cwd = cx.state(|| None::<String>);
    let prompt = cx.state(String::new);
    let folder = cwd.get();
    let pick = {
        let (app, cwd) = (cx.app(), cwd.clone());
        move |_: &mut Ev| {
            let cwd = cwd.clone();
            app.ask("runner:pick", Vec::new(), move |v| {
                if let Some(path) = v.as_str().filter(|p| !p.is_empty()) {
                    cwd.set(Some(path.to_string()));
                }
            });
        }
    };
    let start = {
        let (app, cwd, prompt, composing) = (cx.app(), cwd.clone(), prompt.clone(), composing.clone());
        move || {
            let (Some(folder), text) = (cwd.get(), prompt.get()) else { return };
            if text.trim().is_empty() {
                return;
            }
            app.invoke("runner:start", vec![json!(folder), json!(text)]);
            prompt.set(String::new());
            composing.set(false);
        }
    };
    let e = Entry { label: "What should Claude do?".into(), placeholder: "What should Claude do?", max: 4000, send: "Start task", size: (22.0, 12.0), ready: folder.is_some() && prompt.with(|p| !p.trim().is_empty()) };
    moves(div("flex shrink-0 flex-col gap-1.5"))
        .key("form")
        .stop_clicks()
        .child(
            button("flex h-[26px] items-center gap-1.5 rounded-full bg-white/[0.08] px-2.5 text-left text-[12px] text-white/80 transition-colors hover:bg-white/[0.14]")
                .on_click(pick)
                .child(icon_stroke("FolderOpen", 12.0, 2.2).class("shrink-0 text-white/55"))
                .child(span("min-w-0 truncate").child(folder.as_deref().map_or("Choose a folder", folder_name))),
        )
        .child(entry(e, &prompt, start))
}

pub fn claude_tasks(cx: &Cx, _: &WidgetData) -> Node {
    let cx = &cx.scope("ClaudeTasksWidget");
    let (runs, installed) = runs(cx);
    let composing = cx.state(|| false);
    let open = composing.get();
    let missing = installed == Some(false);
    let add = (!runs.is_empty() && !missing).then(|| {
        let c = composing.clone();
        button("grid h-[20px] w-[20px] place-items-center rounded-full bg-white/[0.1] text-white transition-transform active:scale-90")
            .label(if open { "Cancel new task" } else { "New task" })
            .on_click(move |_| c.toggle())
            .child(if open { icon_stroke("X", 11.0, 2.6) } else { icon_stroke("Plus", 12.0, 2.6) })
    });
    // Built even while it is hidden, so what was chosen and typed is there when it comes back.
    let form = form(cx, &composing);
    let body = if missing {
        empty("Claude Code isn’t installed.")
    } else {
        list("gap-1.5").child(presence(Leave::Sync).skip_first().child((open || runs.is_empty()).then_some(form)).children(runs.iter().map(|r| row(cx, r))))
    };
    tile(MEDIUM).view(cx, div("flex h-full flex-col").child(div("flex items-center justify-between").child(title("var(--color-ios-orange)", "Claude tasks")).child(add)).child(body))
}
