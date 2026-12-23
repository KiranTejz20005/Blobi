//! The companion that lives on the desktop, in a small window of its own
//! (`renderer/pages/desktop-companion.tsx`): its pal, its tasks, its notes.
use super::companion::{companion, companion_color};
use super::pal::{chance, PalState};
use crate::data::agents::{agents, Doing};
use crate::data::read;
use crate::data::settings::PALS;
use crate::kit::js;
use crate::kit::time::{local, say, Fmt};
use blobi_ui::geom::Point;
use blobi_ui::ui::*;
use serde::Deserialize;
use serde_json::{json, Value};
use std::cell::Cell;
use std::rc::Rc;

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
struct Task {
    id: String,
    title: String,
    done: bool,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
struct Note {
    id: String,
    text: String,
    created_at: f64,
    pinned: Option<bool>,
}
impl Note {
    fn is_pinned(&self) -> bool {
        self.pinned == Some(true)
    }
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
struct Item {
    name: String,
    avatar: String,
    x: f64,
    y: f64,
    tasks: Vec<Task>,
    comments: Vec<Note>,
    active_bubble: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Tasks,
    Notes,
    Pal,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Filter {
    All,
    Active,
    Done,
}

/// The way most of its buttons ease between their looks.
const EASES: &str = "transition-[background-color,border-color,color,opacity,transform,box-shadow]";

/// Everything a part of the page needs to ask the app for changes.
#[derive(Clone)]
struct Here {
    app: App,
    id: Rc<str>,
    item: State<Option<Item>>,
    /// The name as it is being typed.
    name: State<String>,
    open: State<bool>,
    flying: State<bool>,
    // Kept here, so that folding the sheet away or changing tabs loses nothing.
    tab: State<Tab>,
    filter: State<Filter>,
    new_task: State<String>,
    new_note: State<String>,
}
impl Here {
    fn load(&self) {
        let me = self.clone();
        self.app.ask("companion:get", vec![json!(&*self.id)], move |v| me.take(&v));
    }
    fn take(&self, v: &Value) {
        if let Some(item) = read::<Item>(v) {
            self.name.set(item.name.clone());
            self.item.set(Some(item));
        }
    }
    /// Has something changed, then looks at what came of it.
    fn change(&self, channel: &str, more: Vec<Value>) {
        let me = self.clone();
        let args = std::iter::once(json!(&*self.id)).chain(more).collect();
        self.app.ask(channel, args, move |_| me.load());
    }
    fn show(&self, open: bool) {
        self.open.set(open);
        self.app.invoke("companion:resize", vec![json!(&*self.id), json!(if open { "expanded" } else { "compact" })]);
        if open {
            self.app.send("companion:set-ignore-mouse-events", json!(false));
        }
    }
    fn fly_home(&self) {
        self.flying.set(true);
        let me = self.clone();
        self.app.after(0.38, move || me.app.invoke("companion:fly-home", vec![json!(&*me.id)]));
    }
    fn close(&self) {
        self.app.invoke("companion:close", vec![json!(&*self.id)]);
    }
}

/// Where a drag has taken the window: its corner then, plus how far the pointer has come since.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Grip {
    corner: Point,
    from: Point,
    moved: bool,
}
impl Grip {
    /// None while the hand has only trembled.
    fn to(&mut self, p: Point) -> Option<Point> {
        let (dx, dy) = (p.x - self.from.x, p.y - self.from.y);
        self.moved |= dx.hypot(dy) > 4.0;
        self.moved.then(|| Point { x: (self.corner.x + dx).round(), y: (self.corner.y + dy).round() })
    }
}

/// Lets the window be carried by this element. A press that does not move stays a click, so the pal
/// can still be poked and double-clicked. Buttons in it call `no_drag`.
fn carries(cx: &Cx, here: &Here, n: Node) -> Node {
    let grip = cx.state(|| None::<Grip>);
    let dragged = cx.state(|| false);
    let sent = cx.state(|| None::<Point>);
    let (app, id) = (cx.app(), here.id.clone());
    let (g, d, a) = (grip.clone(), dragged.clone(), app.clone());
    let n = n.on_down(move |ev| {
        d.quiet(|d| *d = false);
        let (Some(corner), Some(from), Button::Left) = (a.on_desktop(0.0, 0.0), a.on_desktop(ev.x, ev.y), ev.button) else { return };
        g.quiet(|g| *g = Some(Grip { corner, from, moved: false }));
        ev.capture();
    });
    let (g, d) = (grip.clone(), dragged.clone());
    let n = n.on_move(move |ev| {
        let Some(at) = app.on_desktop(ev.x, ev.y) else { return };
        if let Some(to) = g.quiet(|g| g.as_mut().and_then(|g| g.to(at))) {
            d.quiet(|d| *d = true);
            if sent.quiet(|s| s.replace(to)) != Some(to) {
                app.invoke("companion:update-position", vec![json!(&*id), json!(to.x), json!(to.y)]);
            }
        }
    });
    n.on_up(move |_| grip.quiet(|g| *g = None)).on_click_capture(move |ev| {
        // Letting go after a drag is not a poke.
        if dragged.quiet(std::mem::take) {
            ev.stop();
        }
    })
}
fn no_drag(n: Node) -> Node {
    n.on_down(|ev| ev.stop())
}

/// The page of the companion called `id`. It tells its window how large to be through `companion:resize`
/// and where to go through `companion:update-position`. For that the window has to say where it is, with
/// `Page::moved`, every time it moves: a drag is counted from there. What takes the mouse is a `Part`.
pub fn desktop(cx: &Cx, id: &str) -> Node {
    let cx = &cx.scope(format!("desktop companion {id}"));
    let here = Here {
        app: cx.app(),
        id: id.into(),
        item: cx.state(|| None),
        name: cx.state(String::new),
        open: cx.state(|| false),
        flying: cx.state(|| false),
        tab: cx.state(|| Tab::Tasks),
        filter: cx.state(|| Filter::All),
        new_task: cx.state(String::new),
        new_note: cx.state(String::new),
    };
    cx.effect((), {
        let here = here.clone();
        move || here.load()
    });
    cx.on(format!("companion:updated:{id}"), {
        let here = here.clone();
        move |args| here.take(&args[0])
    });
    let view = if here.open.get() { sheet(cx, &here) } else { compact(cx, &here) };
    div("w-screen h-screen overflow-hidden flex items-center justify-center bg-transparent select-none").child(view)
}

fn compact(cx: &Cx, here: &Here) -> Node {
    let cx = &cx.scope("compact");
    let item = here.item.get().unwrap_or_default();
    let avatar = if item.avatar.is_empty() { "mochi" } else { &item.avatar };
    let waiting = agents(cx).sessions().into_iter().find_map(|s| s.pending.filter(|_| s.state == Doing::Waiting));
    let asked = waiting.map(|p| if p.summary.is_empty() { "Agent needs your approval".to_string() } else { p.summary });
    // The pal hears of it once it is there, so what it was doing goes on in its own time.
    let heard = cx.state(|| None::<String>);
    cx.effect(asked.clone(), {
        let heard = heard.clone();
        move || heard.set(asked)
    });
    let alert = heard.get();
    let pinned = item.comments.iter().find(|c| c.is_pinned()).map(|c| c.text.clone()).filter(|t| !t.is_empty()).or(item.active_bubble.clone()).filter(|t| !t.is_empty());

    // Around the companion the window is only glass: clicks there go to what is behind.
    let all = cx.handle();
    let through = Rc::new(Cell::new(None::<bool>));
    let through = cx.memo((), move |_| through.clone());
    cx.on_pointer({
        let (all, app) = (all.clone(), cx.app());
        move |at| {
            let (Some(p), Some(r)) = (at, all.peek()) else { return };
            let pass = !r.contains(p);
            if through.replace(Some(pass)) != Some(pass) {
                app.send("companion:set-ignore-mouse-events", json!(pass));
            }
        }
    });

    let open = |n: Node| {
        let here = here.clone();
        no_drag(n).on_click(move |_| here.show(true))
    };
    let bubble = pinned.map(|text| {
        open(div(format!(
            "mb-1.5 max-w-[150px] px-2.5 py-1 rounded-2xl bg-black/85 backdrop-blur-md border border-white/15 text-white shadow-xl text-center cursor-pointer pointer-events-auto hover:border-white/30 {EASES}"
        )))
        .key("note")
        .whole_pixels()
        .title("Click to view tasks and notes")
        .initial(pose().opacity(0).y(6).scale(0.9))
        .animate(pose().opacity(1).y(0).scale(1))
        .exit(pose().opacity(0).y(4).scale(0.9))
        .child(p("text-[11px] font-medium leading-snug line-clamp-2 text-white/95").child(text))
        .child(div("w-2 h-2 bg-black/85 border-r border-b border-white/15 rotate-45 mx-auto -mb-2 mt-0.5"))
    });
    let orb = alert.as_ref().map(|why| {
        div("absolute top-2 right-2 z-30 flex items-center justify-center w-6 h-6 rounded-full bg-amber-500 text-black shadow-lg border-2 border-black")
            .key("alert")
            .title(why.clone())
            .initial(pose().scale(0).y(10))
            .animate(pose().scale([1.0, 1.25, 1.0]).y(0))
            // Its own way out: with the pulse's, which never ends, it would never go.
            .exit(pose().scale(0).with(tween(0.3)))
            .transition(tween(0.6).forever().repeat_delay(1.2))
            .child(icon("AlertCircle", 14.0))
    });
    let done = item.tasks.iter().filter(|t| t.done).count();
    let count = if item.tasks.is_empty() { "Assign task".to_string() } else { format!("{done}/{} tasks", item.tasks.len()) };
    let pill = open(div(format!("mt-1 px-2.5 py-0.5 rounded-full bg-black/80 backdrop-blur-md border border-white/15 text-white/80 text-[10px] font-semibold flex items-center gap-1.5 shadow-md cursor-pointer pointer-events-auto hover:bg-white/10 hover:text-white {EASES}")))
        .title("Click to open tasks & comments")
        .whole_pixels()
        .while_hover(pose().scale(1.05))
        .while_tap(pose().scale(0.95))
        .child(icon("CheckCircle2", 12.0).class("text-emerald-400"))
        .child(span("").child(count));
    let act = |name: &str, title: &'static str, hover: &str, f: fn(&Here)| {
        let here = here.clone();
        button(format!("p-1 rounded-full text-white/70 {hover} {EASES}")).title(title).on_click(move |_| f(&here)).child(icon(name, 12.0))
    };
    let split = || div("w-px h-2.5 bg-white/20");
    let controls = no_drag(div("absolute -bottom-2.5 flex items-center gap-1 px-2 py-0.5 rounded-full bg-black/90 backdrop-blur-md border border-white/15 opacity-0 group-hover:opacity-100 transition-opacity duration-200 pointer-events-auto shadow-2xl"))
        .child(act("Maximize2", "Open Tasks & Comments", "hover:text-white hover:bg-white/15", |h| h.show(true)))
        .child(split())
        .child(act("Home", "Return to Notch", "hover:text-white hover:bg-white/15", Here::fly_home))
        .child(split())
        .child(act("X", "Hide Companion", "hover:text-rose-400 hover:bg-rose-500/20", Here::close));

    let home = here.clone();
    let name = if item.name.is_empty() { "Blobi" } else { &item.name };
    let n = div("relative flex flex-col items-center justify-center p-2 cursor-grab active:cursor-grabbing group")
        .key("compact")
        .handle(&all)
        .part(true, true)
        .title(format!("{name} - Drag anywhere on screen. Double-click to send back."))
        .initial(pose().scale(0.8).opacity(0))
        .animate(if here.flying.get() { pose().scale(0.1).opacity(0).y(-250) } else { pose().scale(1).opacity(1).y(0) })
        .transition(spring(350.0, 25.0))
        .on_double(move |_| home.fly_home())
        .child(div("absolute inset-2 rounded-full blur-xl pointer-events-none -z-10 opacity-30").css(format!("background-color:{}", companion_color(avatar))))
        .child(presence(Leave::Sync).key("notes").child(bubble))
        .child(presence(Leave::Sync).key("alerts").child(orb))
        .child(div("relative pointer-events-auto").child(companion(cx, avatar, 84.0, if alert.is_some() { PalState::Working } else { PalState::Default }, true, false)))
        .child(pill)
        .child(controls);
    carries(cx, here, n)
}

fn sheet(cx: &Cx, here: &Here) -> Node {
    let cx = &cx.scope("sheet");
    let item = here.item.get().unwrap_or_default();
    let avatar = if item.avatar.is_empty() { "mochi" } else { &item.avatar };
    let tab = here.tab.clone();
    let editing = cx.state(|| false);
    let done = item.tasks.iter().filter(|t| t.done).count();
    let total = item.tasks.len();

    let save = {
        let (here, editing, avatar) = (here.clone(), editing.clone(), avatar.to_string());
        move || {
            let name = here.name.with(|n| n.trim().to_string());
            if !name.is_empty() && editing.get() {
                editing.set(false);
                here.change("companion:update-avatar", vec![json!(avatar), json!(name)]);
            }
        }
    };
    let title = if editing.get() {
        let (typed, enter) = (here.name.clone(), save.clone());
        no_drag(div("flex items-center gap-1")).child(
            input(here.name.get(), "px-1.5 py-0.5 rounded bg-black/60 border border-white/20 text-xs font-semibold text-white focus:outline-none focus:border-blue-400 w-24")
                .autofocus()
                .on_change(move |v| typed.set(v))
                .on_key(move |ev| {
                    if ev.is("Enter") {
                        enter();
                    }
                })
                .on_blur(move |_| save()),
        )
    } else {
        let editing = editing.clone();
        no_drag(button("text-xs font-bold tracking-tight hover:text-blue-400 transition-colors flex items-center gap-1"))
            .title("Click to rename")
            .on_click(move |_| editing.set(true))
            .child(span("").child(if item.name.is_empty() { "Blobi".to_string() } else { item.name.clone() }))
            .child(span("text-[10px] text-white/40").child("✎"))
    };
    let act = |name: &str, title: &'static str, hover: &str, f: fn(&Here)| {
        let here = here.clone();
        button(format!("p-1 rounded-full text-white/60 {hover} {EASES}")).title(title).on_click(move |_| f(&here)).child(icon(name, 14.0))
    };
    let top = div("px-4 py-3 flex items-center justify-between border-b border-white/10 bg-white/[0.03] cursor-grab active:cursor-grabbing select-none")
        .child(
            div("flex items-center gap-2.5")
                .child(div("w-7 h-7 rounded-full bg-black/40 border border-white/10 flex items-center justify-center overflow-hidden").child(companion(cx, avatar, 30.0, PalState::Default, true, false)))
                .child(title)
                .child(span("text-[10px] px-2 py-0.5 rounded-full bg-white/10 text-white/70 font-medium").child(done.to_string()).child("/").child(total.to_string())),
        )
        .child(
            no_drag(div("flex items-center gap-1.5"))
                .child(act("Home", "Return to Notch", "hover:text-white hover:bg-white/10", Here::fly_home))
                .child(act("Minimize2", "Collapse to Pal", "hover:text-white hover:bg-white/10", |h| h.show(false)))
                .child(act("X", "Close Companion", "hover:text-rose-400 hover:bg-rose-500/20", Here::close)),
        );
    let pick = |to: Tab, name: &str, label: &'static str, count: usize| {
        let look = if tab.get() == to { "bg-white/15 text-white shadow-sm" } else { "text-white/50 hover:text-white/80 hover:bg-white/5" };
        let tab = tab.clone();
        button(format!("flex-1 py-1.5 rounded-xl text-xs font-semibold flex items-center justify-center gap-1.5 {EASES} {look}"))
            .on_click(move |_| tab.set(to))
            .child(icon(name, 14.0))
            .child(span("").child(label))
            .child((count > 0).then(|| span("text-[10px] px-1.5 py-0.2 rounded-full bg-white/10 text-white/80").child(count.to_string())))
    };
    let tabs = div("p-2 flex gap-1 bg-black/30 border-b border-white/5").child(pick(Tab::Tasks, "ListTodo", "Tasks", total)).child(pick(Tab::Notes, "MessageSquare", "Notes", item.comments.len())).child(pick(
        Tab::Pal,
        "Smile",
        "Pal",
        0,
    ));
    let inside = match tab.get() {
        Tab::Tasks => tasks(cx, here, &item),
        Tab::Notes => notes(here, &item),
        Tab::Pal => pals(cx, here, &item, avatar),
    };
    div("w-[330px] h-[480px] rounded-3xl bg-neutral-900/90 backdrop-blur-2xl border border-white/15 shadow-2xl flex flex-col overflow-hidden text-white")
        .key("sheet")
        .part(true, true)
        .initial(pose().scale(0.9).opacity(0).y(15))
        .animate(pose().scale(1).opacity(1).y(0))
        .transition(spring(380.0, 28.0))
        .child(carries(cx, here, top))
        .child(tabs)
        .child(div("flex-1 overflow-y-auto p-3 text-xs [scrollbar-color:rgba(255,255,255,0.2)_transparent] [scrollbar-width:thin]").child(inside))
}

/// A line to write in and the button that adds it, with Enter doing the same.
fn adder(text: &State<String>, placeholder: &'static str, color: &str, add: impl Fn(String) + 'static) -> Node {
    let blank = text.with(|t| t.trim().is_empty());
    let (typed, sent) = (text.clone(), text.clone());
    let send = Rc::new(move || {
        let t = sent.with(|t| t.trim().to_string());
        if !t.is_empty() {
            add(t);
            sent.set(String::new());
        }
    });
    let enter = send.clone();
    form("flex gap-1.5 mb-2.5")
        .child(
            input(text.get(), format!("flex-1 px-3 py-1.5 rounded-xl bg-white/10 border border-white/15 text-xs text-white placeholder-white/40 focus:outline-none focus:border-blue-400 focus:bg-white/15 {EASES}"))
                .placeholder(placeholder)
                .on_change(move |v| typed.set(v))
                .on_key(move |ev| {
                    if ev.is("Enter") {
                        enter();
                    }
                }),
        )
        .child(
            button(format!("px-3 py-1.5 rounded-xl {color} disabled:opacity-40 text-white text-xs font-semibold {EASES} flex items-center justify-center shadow-md"))
                .disabled(blank)
                .on_click(move |_| send())
                .child(icon("Plus", 14.0)),
        )
}

fn empty(name: &str, title: &'static str, hint: &'static str) -> Node {
    div("h-44 flex flex-col items-center justify-center text-center text-white/40 px-4")
        .child(icon(name, 32.0).class("mb-2 opacity-30"))
        .child(p("text-xs font-medium").child(title))
        .child(p("text-[10px] mt-0.5 text-white/30").child(hint))
}

fn tasks(cx: &Cx, here: &Here, item: &Item) -> Node {
    let cx = &cx.scope("tasks");
    let filter = here.filter.clone();
    let fresh = cx.state(String::new);
    let total = item.tasks.len();
    let done = item.tasks.iter().filter(|t| t.done).count();
    let add = here.clone();
    let choice = |to: Filter, label: &'static str, n: usize| {
        let on = filter.get() == to;
        let filter = filter.clone();
        button("hover:text-white transition-colors").class_if(on, "text-blue-400 font-semibold").on_click(move |_| filter.set(to)).child(label).child(n.to_string()).child(")")
    };
    let filters = || {
        div("flex items-center justify-between pb-2 mb-2 border-b border-white/5 text-[11px] text-white/50")
            .child(div("flex gap-2").child(choice(Filter::All, "All (", total)).child(span("").child("·")).child(choice(Filter::Active, "Active (", total - done)).child(span("").child("·")).child(choice(
                Filter::Done,
                "Done (",
                done,
            )))
            .child(span("text-[10px] font-medium text-emerald-400/90").child(js::round(done as f64 / total as f64 * 100.0).to_string()).child("%"))
    };
    let shown: Vec<&Task> = item.tasks.iter().filter(|t| filter.get() == Filter::All || t.done == (filter.get() == Filter::Done)).collect();
    let row = |t: &Task| {
        let look = if t.done { "bg-emerald-950/20 border border-emerald-500/20 text-white/60" } else { "bg-white/[0.04] border border-white/10 hover:bg-white/[0.08] text-white/90" };
        let (toggle, remove) = (here.clone(), here.clone());
        let (id, id2, was, fresh2) = (t.id.clone(), t.id.clone(), t.done, fresh.clone());
        div(format!("group flex items-center justify-between p-2 rounded-xl {EASES} {look}"))
            .key(t.id.clone())
            .initial(pose().opacity(0).y(3))
            .animate(pose().opacity(1).y(0))
            .child(
                button("flex items-center gap-2.5 flex-1 text-left min-w-0")
                    .on_click(move |_| {
                        if !was {
                            fresh2.set(id.clone());
                            let fresh = fresh2.clone();
                            toggle.app.after(1.2, move || fresh.set(String::new()));
                        }
                        toggle.change("companion:toggle-task", vec![json!(id)]);
                    })
                    .child(if t.done { icon("CheckCircle2", 16.0).class("text-emerald-400 shrink-0") } else { icon("Circle", 16.0).class("text-white/40 group-hover:text-white/70 transition-colors shrink-0") })
                    .child(span(format!("text-xs break-words line-clamp-2 {}", if t.done { "line-through text-white/40" } else { "text-white/90" })).child(t.title.clone()))
                    .child((fresh.with(|f| *f == t.id)).then(|| span("text-[10px] text-amber-300 ml-1").initial(pose().scale(0)).animate(pose().scale(1.2)).child("✨"))),
            )
            .child(
                button(format!("p-1 rounded-lg text-white/30 hover:text-rose-400 hover:bg-rose-500/10 opacity-0 group-hover:opacity-100 {EASES} shrink-0 ml-1.5"))
                    .title("Delete task")
                    .on_click(move |_| remove.change("companion:delete-task", vec![json!(id2)]))
                    .child(icon("Trash2", 14.0)),
            )
    };
    div("flex flex-col h-full")
        .key("tasks")
        .child(adder(&here.new_task, "Add a new task...", "bg-blue-600 hover:bg-blue-500 disabled:hover:bg-blue-600", move |t| add.change("companion:add-task", vec![json!(t)])))
        .child((total > 0).then(filters))
        .child(if shown.is_empty() {
            div("flex-1 overflow-y-auto space-y-1.5").child(empty("ListTodo", "No tasks found", "Type above to assign this companion a task!"))
        } else {
            div("flex-1 overflow-y-auto space-y-1.5").children(shown.into_iter().map(row))
        })
}

fn notes(here: &Here, item: &Item) -> Node {
    let add = here.clone();
    let row = |c: &Note| {
        let pinned = c.is_pinned();
        let (pin, remove) = (here.clone(), here.clone());
        let (id, id2) = (c.id.clone(), c.id.clone());
        div(format!("group p-2.5 rounded-xl border {EASES} {}", if pinned { "bg-purple-950/25 border-purple-500/30" } else { "bg-white/[0.04] border-white/10 hover:bg-white/[0.08]" }))
            .key(c.id.clone())
            .child(
                div("flex items-start justify-between gap-2").child(p("text-xs text-white/90 leading-snug flex-1 break-words").child(c.text.clone())).child(
                    div("flex items-center gap-1 shrink-0")
                        .child(
                            button(format!(
                                "p-1 rounded-lg {EASES} {}",
                                if pinned { "text-purple-400 bg-purple-500/20" } else { "text-white/30 hover:text-purple-300 hover:bg-purple-500/10 opacity-0 group-hover:opacity-100" }
                            ))
                            .title(if pinned { "Unpin speech bubble" } else { "Pin as active speech bubble" })
                            .on_click(move |_| pin.change("companion:pin-comment", vec![if pinned { Value::Null } else { json!(id) }]))
                            .child(icon("Pin", 14.0)),
                        )
                        .child(
                            button(format!("p-1 rounded-lg text-white/30 hover:text-rose-400 hover:bg-rose-500/10 opacity-0 group-hover:opacity-100 {EASES}"))
                                .title("Delete comment")
                                .on_click(move |_| remove.change("companion:delete-comment", vec![json!(id2)]))
                                .child(icon("Trash2", 14.0)),
                        ),
                ),
            )
            .child(span("block mt-1 text-[9px] text-white/30").child(say(&local(c.created_at as i64), Fmt::Time2)))
    };
    div("flex flex-col h-full")
        .key("notes")
        .child(adder(&here.new_note, "Add a comment or remark...", "bg-purple-600 hover:bg-purple-500 disabled:hover:bg-purple-600", move |t| add.change("companion:add-comment", vec![json!(t), json!(true)])))
        .child(p("text-[10px] text-white/40 mb-2").child("💡 Pinned notes float as a speech bubble over your desktop pal!"))
        .child(if item.comments.is_empty() {
            div("flex-1 overflow-y-auto space-y-1.5").child(empty("MessageSquare", "No notes yet", "Add a note or remark to display as a speech bubble."))
        } else {
            div("flex-1 overflow-y-auto space-y-1.5").children(item.comments.iter().map(row))
        })
}

fn pals(cx: &Cx, here: &Here, item: &Item, avatar: &str) -> Node {
    let cx = &cx.scope("pals");
    let choice = |(kind, name, _): &(&'static str, &'static str, &str)| {
        let (here, kind) = (here.clone(), *kind);
        let look = if avatar == kind { "bg-blue-600/20 border-blue-500 shadow-md shadow-blue-500/10" } else { "bg-white/[0.04] border-white/10 hover:bg-white/[0.08]" };
        button(format!("p-2 rounded-2xl flex flex-col items-center gap-1 border {EASES} {look}"))
            .on_click(move |_| here.change("companion:update-avatar", vec![json!(kind)]))
            .child(companion(cx, kind, 42.0, PalState::Default, true, false))
            .child(span("text-[10px] font-medium text-white/80").child(*name))
    };
    let app = cx.app();
    let (x, y) = (if item.x == 0.0 { 200.0 } else { item.x }, if item.y == 0.0 { 200.0 } else { item.y });
    let another = move |_: &mut Ev| {
        // Any but the one everybody starts with.
        let (kind, name, _) = PALS[1 + (chance() * (PALS.len() - 1) as f64) as usize % (PALS.len() - 1)];
        app.invoke("companion:spawn", vec![json!({ "avatar": kind, "name": name, "x": x + 120.0, "y": y + 40.0 })]);
    };
    div("flex flex-col h-full space-y-4")
        .key("pals")
        .child(div("").child(label("block text-[11px] font-semibold text-white/70 mb-2").child("Choose Avatar")).child(div("grid grid-cols-3 gap-2").children(PALS.iter().map(choice))))
        .child(
            div("pt-2 border-t border-white/10")
                .child(label("block text-[11px] font-semibold text-white/70 mb-2").child("Multiple Companions"))
                .child(
                    button(format!("w-full py-2 px-3 rounded-xl bg-gradient-to-r from-blue-600 to-indigo-600 hover:from-blue-500 hover:to-indigo-500 text-white text-xs font-semibold flex items-center justify-center gap-2 shadow-lg {EASES}"))
                        .on_click(another)
                        .child(icon("Sparkles", 14.0))
                        .child(span("").child("Spawn Another Companion on Screen")),
                )
                .child(p("mt-1 text-[10px] text-white/40 text-center").child("Run multiple companions simultaneously for different projects!")),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::desk::Desk;

    #[test]
    fn a_window_follows_the_hand_once_it_really_moves() {
        let at = |x: f32, y: f32| Point { x, y };
        let mut g = Grip { corner: at(200.0, 100.0), from: at(260.0, 160.0), moved: false };
        assert_eq!(g.to(at(262.0, 161.0)), None);
        assert_eq!(g.to(at(290.4, 150.0)), Some(at(230.0, 90.0)));
        // Once it moves it follows all the way back.
        assert_eq!(g.to(at(261.0, 160.0)), Some(at(201.0, 100.0)));
    }

    #[test]
    fn folding_it_away_keeps_the_tab_and_what_was_being_written() {
        let me = json!({ "id": "one", "name": "Mochi", "avatar": "mochi", "x": 200, "y": 100, "tasks": [], "comments": [] });
        let mut d = Desk::new((340.0, 500.0), json!({ "companion:get": me }), |cx| desktop(cx, "one"));
        d.wait(1.0);
        d.press("Click to open tasks & comments");
        d.wait(1.0);
        d.press("Notes");
        let into = |d: &mut Desk| {
            // Beside the button that adds it.
            let field = Point { x: 100.0, y: 128.0 };
            d.page.down(field, Button::Left, Mods::default());
            d.page.up(field, Button::Left, Mods::default());
        };
        into(&mut d);
        d.page.text("half a thought");
        d.wait(0.2);
        d.press("Collapse to Pal");
        d.wait(1.0);
        d.press("Click to open tasks & comments");
        d.wait(1.0);
        into(&mut d);
        d.page.key("Enter", false, Mods::default());
        assert_eq!(d.calls("companion:add-comment"), [json!(["one", "half a thought", true])]);
    }

    #[test]
    fn dragging_it_moves_its_window_and_a_press_does_not() {
        let me = json!({ "id": "one", "name": "Mochi", "avatar": "mochi", "x": 200, "y": 100, "tasks": [], "comments": [] });
        let mut d = Desk::new((170.0, 190.0), json!({ "companion:get": me }), |cx| desktop(cx, "one"));
        d.page.moved(200.0, 100.0);
        d.wait(1.0);
        let at = |x: f32, y: f32| Point { x, y };
        let parts = d.page.parts();
        assert!(parts.len() == 1 && parts[0].1.hit && parts[0].0.contains(at(85.0, 80.0)) && !parts[0].0.contains(at(5.0, 5.0)), "{parts:?}");
        d.page.down(at(85.0, 80.0), Button::Left, Mods::default());
        d.page.up(at(86.0, 80.0), Button::Left, Mods::default());
        assert!(d.calls("companion:update-position").is_empty());

        d.page.down(at(85.0, 80.0), Button::Left, Mods::default());
        d.page.pointer(Some(at(115.0, 90.0)), Mods::default());
        assert_eq!(d.calls("companion:update-position"), [json!(["one", 230.0, 110.0])]);
        // The window came along, so the pointer is over the same spot of it again.
        d.page.moved(230.0, 110.0);
        d.page.pointer(Some(at(85.0, 80.0)), Mods::default());
        assert!(d.calls("companion:update-position").is_empty());
        d.page.pointer(Some(at(80.0, 80.0)), Mods::default());
        assert_eq!(d.calls("companion:update-position"), [json!(["one", 225.0, 110.0])]);
        d.page.up(at(80.0, 80.0), Button::Left, Mods::default());
        d.page.pointer(Some(at(20.0, 20.0)), Mods::default());
        assert!(d.calls("companion:update-position").is_empty());

        d.page.resize(340.0, 500.0);
        d.press("Click to open tasks & comments");
        assert_eq!(d.calls("companion:resize"), [json!(["one", "expanded"])]);
        let parts = d.page.parts();
        assert!(parts.len() == 1 && parts[0].1.hit, "{parts:?}");
    }
}
