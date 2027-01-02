//! The notch's page: which view is open and why, what the closed bar has to say, and the cards on
//! Home (`pages/home.tsx`).
use super::ambient::ambient;
use super::bar::{self, bar, Bar};
use super::cards::{row_width, with_ai, Card, Place};
use super::chassis::{Look, Shell, BAR_CLOSED, CHROME_Y, PAD};
use super::dock::{agent_chat, circle, Circle};
use super::live::{peeks, split, Kind, Live, Moment, Peek};
use super::moments::moments;
use super::pieces;
use super::satellite::{satellite, Desk, Satellite};
use crate::data::agents::{active, agents, finished, Agents, Doing, Session};
use crate::data::files::{drop_on_shelf, File};
use crate::data::flow::flow;
use crate::data::media::{dominant_color, now_playing};
use crate::data::planner::{focus_log, reminders, stopwatch, tasks, timer, Reminder};
use crate::data::settings::{ordered_pages, settings, Settings, MAX_CARDS};
use crate::data::system::{ai_limits, battery, clipboard, photo, privacy, refresh_ai_limits, screen_time, visible_limits};
use crate::data::{feeds, on_event, read, watched};
use crate::kit::dock_icons::{dock_icon, Glyph};
use crate::kit::widgets::{available_widgets, dims_for, home_card_count, is_small, ordered_widgets, size_for, span as units, SizeKey, WidgetSizes, WIDGETS};
use crate::kit::*;
use crate::views::companion::{ai_card, companion_color, companion_width, provider_width, CompanionTile};
use crate::views::glance::apps_row::apps_row;
use crate::views::glance::desk_view::{desk_view, DESK_HEIGHT, DESK_WIDTH};
use crate::views::glance::file_strip::{file_strip, shelf_width, SHELF_HEIGHT};
use crate::views::glance::home_editor::{card_row, home_dock, Cards, HomeStage};
use crate::views::glance::shot_strip::{shot_strip, SHOTS_GAP, SHOTS_HEIGHT, SHOTS_WIDTH};
use crate::views::glance::status_tile::{status_tile, StatusPage};
use crate::views::glance::tiles::{media_tile, task_tile, time_tile};
use crate::views::glance::widgets_view::{smart_stack, widgets_size, widgets_view, STACK_WIDTH};
use crate::views::panels::agent_ask::{agent_ask, agent_ask_height, AGENT_ASK_WIDTH};
use crate::views::panels::agent_chat::{self, AgentChat, Tab, AGENT_CHAT_HEIGHT, AGENT_CHAT_WIDTH};
use crate::views::panels::capture::{capture_view, CAPTURE_HEIGHT, CAPTURE_WIDTH};
use crate::views::panels::clipboard::clipboard_flyout;
use crate::views::panels::done::{done_view, DONE_HEIGHT, DONE_WIDTH};
use crate::views::panels::flow::{flow_capsule, FlowCapsule};
use crate::views::panels::reminder::{reminder_view, REMINDER_HEIGHT, REMINDER_WIDTH};
use crate::views::widgets::{widget, Sources, WidgetData};
use blobi_ui::ui::*;
use serde_json::json;
use std::collections::HashSet;
use std::rc::Rc;

/// How far a notch at the left or right sits from the screen's edge; its curved ears need the room.
const EDGE_MARGIN: f32 = 20.0;
const GLANCE_HEIGHT: f32 = CHROME_Y + TILE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    Home,
    Widgets,
    Desk,
    Files,
    Chat,
    // Moments: these open the notch by themselves, and have no dock.
    Capture,
    Done,
    Reminder,
    Ask,
}
impl View {
    fn id(self) -> &'static str {
        match self {
            View::Home => "glance",
            View::Widgets => "widgets",
            View::Desk => "desk",
            View::Files => "files",
            View::Chat => "agent-chat",
            View::Capture => "capture",
            View::Done => "done",
            View::Reminder => "reminder",
            View::Ask => "agent",
        }
    }
    fn place(id: &str) -> Option<View> {
        [View::Home, View::Widgets, View::Desk, View::Files].into_iter().find(|v| v.id() == id)
    }
    fn is_moment(self) -> bool {
        matches!(self, View::Capture | View::Done | View::Reminder | View::Ask)
    }
}

/// Which view is up, and what holds the notch open on it.
#[derive(Clone)]
struct Stage {
    view: State<View>,
    /// The view to return to once a moment folds away.
    before: State<Option<View>>,
    hold: State<bool>,
    release: State<Option<Timeout>>,
    close: State<u32>,
    /// The notch is open because an agent asked, so answering it folds the notch away again.
    for_agent: State<bool>,
    chat: State<Option<Session>>,
    chat_on_diff: State<bool>,
    app: App,
}
impl Stage {
    fn new(cx: &Cx) -> Stage {
        Stage {
            view: cx.state(|| View::Home),
            before: cx.state(|| None),
            hold: cx.state(|| false),
            release: cx.state(|| None),
            close: cx.state(|| 0),
            for_agent: cx.state(|| false),
            chat: cx.state(|| None),
            chat_on_diff: cx.state(|| false),
            app: cx.app(),
        }
    }
    /// Opens on a moment for a few seconds; hovering keeps it, and folding away brings the view
    /// before it back.
    fn peek(&self, to: View, secs: f64) {
        let was = self.view.get();
        self.before.quiet(|b| {
            b.get_or_insert(was);
        });
        self.view.set(to);
        self.hold.set(true);
        let hold = self.hold.clone();
        let t = self.app.after(secs, move || hold.set(false));
        if let Some(old) = self.release.quiet(|r| r.replace(t)) {
            old.cancel();
        }
    }
    /// The moment is over: folds the notch away, even under the pointer.
    fn fold(&self) {
        self.for_agent.quiet(|f| *f = false);
        self.hold.set(false);
        self.close.update(|k| *k += 1);
    }
    fn ask_again(&self) {
        self.for_agent.quiet(|f| *f = true);
        self.peek(View::Ask, 600.0);
    }
    fn open_chat(&self, s: &Session, on_diff: bool) {
        self.chat.put(Some(s.clone()));
        self.chat_on_diff.set(on_diff);
        self.view.set(View::Chat);
    }
}

struct AgentDesk(Agents, Stage);
impl Desk for AgentDesk {
    fn decide(&self, request: &str, allow: bool) {
        self.0.decide(request, allow, None);
    }
    fn ask(&self) {
        self.1.ask_again();
    }
    fn chat(&self, s: &Session) {
        self.1.open_chat(s, false);
    }
    fn diff(&self, s: &Session) {
        self.1.open_chat(s, true);
    }
}

fn side_of(name: &str) -> Option<Side> {
    match name {
        "left" => Some(Side::Left),
        "right" => Some(Side::Right),
        "bottom" => Some(Side::Bottom),
        _ => None,
    }
}
/// Where the dock and the apps bar sit. They never share a side, and against a screen edge that
/// side has no room; a choice that cannot be had falls back.
fn sides(s: &Settings) -> (Side, Side) {
    let edge = side_of(&s.notch_align);
    let free: Vec<Side> = [Side::Bottom, Side::Right, Side::Left].into_iter().filter(|v| Some(*v) != edge).collect();
    let dock = side_of(&s.dock_side).filter(|v| free.contains(v)).unwrap_or(Side::Bottom);
    let wanted = side_of(&s.apps_side).unwrap_or(if dock == Side::Bottom { Side::Right } else { Side::Bottom });
    let apps = if wanted != dock && free.contains(&wanted) { wanted } else { free.into_iter().find(|v| *v != dock).unwrap_or(Side::Bottom) };
    (dock, apps)
}

/// A widget as a card on Home. A bar is one unit high, and sits in the middle of the card's height.
fn home_widget(cx: &Cx, id: &str, d: &WidgetData, sizes: Option<&WidgetSizes>) -> Node {
    let cx = &cx.scope(id.to_string());
    let (w, h) = dims_for(id, sizes);
    let it = widget(cx, id, d, Some(size_for(id, sizes)));
    if h == 1 {
        div("flex shrink-0 items-center").css(format!("width:{}px;height:{TILE}px", units(w))).child(div("w-full").child(it))
    } else {
        it
    }
}

pub fn page(cx: &Cx) -> Node {
    let cx = &cx.scope("HomePage");
    let app = cx.app();
    let calm = cx.calm();
    let chosen = settings(cx, true);
    let s = chosen.get();
    let stage = Stage::new(cx);
    let view = stage.view.get();
    let tucked = watched::<bool>(cx, "notch:tucked", "notch:tucked").get().unwrap_or(false);

    let shell = Shell::new(cx, stage.hold.get() || view == View::Chat, stage.close.get(), tucked);
    let open = shell.open;

    let media_now = now_playing(cx);
    let tint = dominant_color(cx, media_now.as_ref().and_then(|m| m.thumbnail_url.as_deref()));
    let timer = timer(cx, open);
    let (tasks, reminders, stopwatch) = (tasks(cx), reminders(cx), stopwatch(cx));
    let log = focus_log(cx, &timer);
    let (privacy, battery, photo) = (privacy(cx), battery(cx), photo(cx));
    let screen = screen_time(cx, true);
    let agents = agents(cx);
    let flow = flow(cx);

    let editing_home = cx.state(|| false);
    // The companion's card has two widths, and the player shows the song's words beside it.
    let (hub_open, lyrics_open) = (cx.state(|| false), cx.state(|| false));
    let status_page = cx.state(|| StatusPage::Now);
    let capture = cx.state(|| None::<File>);
    let ringing = cx.state(|| None::<Reminder>);

    // ---- folding away
    cx.effect(open, {
        let (stage, lyrics, capture) = (stage.clone(), lyrics_open.clone(), capture.clone());
        move || {
            // The moment is over; the notch is itself again next time.
            if !open {
                lyrics.set(false);
                if let Some(v) = stage.before.quiet(Option::take) {
                    stage.view.set(v);
                }
                if capture.with(Option::is_some) {
                    capture.put(None);
                }
            }
        }
    });
    // ---- a screenshot
    on_event::<String>(cx, "screenshot:new", {
        let (stage, capture, app, wanted) = (stage.clone(), capture.clone(), app.clone(), s.catch_screenshots);
        move |file| {
            // Open and in use: do not pull the notch out from under the user.
            let Some(file) = file.filter(|_| wanted && !open) else { return };
            let (stage, capture, to) = (stage.clone(), capture.clone(), app.clone());
            // With a notch on several displays, only the one the pointer is on shows it.
            app.ask("notch:is-active", vec![json!(format!("screenshot:{file}"))], move |here| {
                if here == serde_json::Value::Bool(false) {
                    return;
                }
                to.ask("files:describe", vec![json!([file])], move |v| {
                    if let Some(item) = read::<Vec<File>>(&v).and_then(|l| l.into_iter().next()) {
                        capture.put(Some(item));
                        stage.peek(View::Capture, 4.5);
                    }
                });
            });
        }
    });

    // ---- files dragged over the notch: open the shelf, which is waiting to take them
    let dragging = cx.state(|| false);
    let shelf_count = cx.state(|| 0usize);

    // ---- the closed bar
    let (moment, activity) = moments(cx, &privacy, battery, &timer, !open, s.show_agents);
    let nothing_chosen = !s.show_avatar && !s.show_music && !s.show_tasks;
    let bar_wants_ai = s.collapsed_right == "ai";
    // Nothing is asked of Anthropic or OpenAI while the readings are switched off.
    let limits = ai_limits(cx, s.show_ai_usage || nothing_chosen || bar_wants_ai);
    cx.effect((s.show_ai_usage, bar_wants_ai), {
        let (check, on) = (refresh_ai_limits(cx), s.show_ai_usage || bar_wants_ai);
        // Switching them back on after declining is what asks again.
        let first = cx.state(|| true);
        move || {
            if !first.quiet(|f| std::mem::replace(f, false)) && on {
                check();
            }
        }
    });

    // Sessions show nowhere unless the user turned them on.
    let sessions = if s.show_agents { agents.sessions() } else { Vec::new() };
    let just_finished = finished(cx, &sessions);
    let agent_circle = active(&sessions) || just_finished.is_some();
    let (main, side) = split(media_now.as_ref(), &timer, &activity);

    // ---- the calendar's next event, for the closed bar. Nothing is fetched without a link.
    let calendar = feeds::events(cx, s.ics_url.as_deref().filter(|_| s.show_next_event)).data;
    let event = calendar.filter(|c| !c.events.is_empty()).and_then(|c| feeds::next_event(&c.events, cx.now(Every::Minute).timestamp_millis()));

    let choices = peeks(media_now.as_ref(), &timer, &activity, event.is_some(), &sessions);
    let turn = cx.state(|| 0usize);
    cx.effect(choices.iter().map(|p| *p as u8).collect::<Vec<_>>(), {
        let turn = turn.clone();
        move || turn.set(0)
    });
    let peek = (choices.len() > 1).then(|| choices[turn.get() % choices.len()]);

    // ---- a reminder comes due
    // It rings once for each time it is set for, so a snoozed one rings again.
    let rung = cx.state(HashSet::<String>::new);
    let due = reminders.due();
    // With a notch on several displays, only the one the pointer is on rings.
    cx.effect(due.as_ref().map(|d| format!("{}@{}", d.id, d.at)), {
        let (stage, ringing, app) = (stage.clone(), ringing.clone(), cx.app());
        move || {
            if let Some(d) = due.filter(|d| rung.quiet(|r| r.insert(format!("{}@{}", d.id, d.at)))) {
                app.ask("notch:is-active", vec![json!(format!("reminder:{}@{}", d.id, d.at))], move |here| {
                    if here != serde_json::Value::Bool(false) {
                        ringing.put(Some(d));
                        stage.peek(View::Reminder, 60.0);
                    }
                });
            }
        }
    });

    // ---- a focus session ended
    let accent = if s.avatar == "photo" { "#ffffff" } else { companion_color(&s.avatar) };
    let photo_url = photo.get();
    let show_companion = s.show_avatar && (s.avatar != "photo" || photo_url.is_some());
    let mode = if s.companion_mode == "screen" && !screen.installed { "focus" } else { &*s.companion_mode };
    let was_finished = cx.state(|| timer.finished());
    cx.effect(timer.finished(), {
        let (stage, now, app, ended) = (stage.clone(), timer.finished(), cx.app(), timer.ended());
        // A view that shows the timer says so itself.
        let shows_timer = view == View::Desk || (view == View::Home && show_companion && mode == "focus");
        move || {
            if now && !was_finished.quiet(|w| std::mem::replace(w, now)) && !(open && shows_timer) {
                // One timer for every display, and only the display the pointer is on opens.
                let stage = stage.clone();
                let key = format!("done:{}", ended.unwrap_or_default());
                app.ask("notch:is-active", vec![json!(key)], move |here| {
                    if here != serde_json::Value::Bool(false) {
                        stage.peek(View::Done, 6.0);
                    }
                });
            }
            was_finished.quiet(|w| *w = now);
        }
    });

    // ---- an agent needs an answer
    // Answering clears the request at once, but the notch is on its view for a beat more: the view
    // keeps the last request until it has gone.
    let last_asking = cx.state(|| None::<Session>);
    // The newest request comes first in the list, but not in place of one on show: an answer may be
    // half typed in it.
    let on_show = last_asking.get().filter(|_| open && view == View::Ask).and_then(|l| Some(l.pending?.id));
    let asking = sessions.iter().find(|a| a.pending.as_ref().is_some_and(|p| Some(&p.id) == on_show.as_ref())).or_else(|| sessions.iter().find(|a| a.pending.is_some())).cloned();
    if asking.is_some() {
        last_asking.quiet(|l| *l = asking.clone());
    }
    let ask_shown = asking.clone().or_else(|| last_asking.get());
    let asked = cx.state(HashSet::<String>::new);
    cx.effect(asking.as_ref().and_then(|a| Some(a.pending.as_ref()?.id.clone())), {
        let (stage, key) = (stage.clone(), asking.as_ref().and_then(|a| Some(a.pending.as_ref()?.id.clone())));
        move || {
            let mut fold = None;
            match key {
                // Answered: fold away if that is what was open, once "Sent" has been read.
                None if stage.for_agent.get() => {
                    let s = stage.clone();
                    fold = Some(stage.app.after(0.9, move || s.fold()));
                }
                None => {}
                // Each request opens the notch once, and not while it is in use: the circle asks instead.
                Some(k) => {
                    if !open && asked.quiet(|a| a.insert(k)) {
                        stage.ask_again();
                    }
                }
            }
            move || {
                if let Some(t) = fold {
                    t.cancel();
                }
            }
        }
    });

    // ---- tabs taken off the dock: on a hidden one, move to the first still shown
    let views: Vec<(View, &str)> = ordered_pages(s.page_order.as_deref()).into_iter().filter(|v| !s.hidden_views.iter().any(|h| h == v.0)).filter_map(|v| Some((View::place(v.0)?, v.1))).collect();
    let fallback = (View::place(view.id()).is_some() && !views.iter().any(|v| v.0 == view)).then(|| views.first().map_or(View::Home, |v| v.0));
    cx.effect(fallback.map(View::id), {
        let to = stage.view.clone();
        move || {
            if let Some(v) = fallback {
                to.set(v);
            }
        }
    });

    // ---- the cards on Home
    let editing = editing_home.get() && view == View::Home;
    let media = media_now.as_ref().filter(|m| s.show_music && !m.title.is_empty());
    let sizes = s.widget_sizes.as_ref();
    let order = ordered_widgets(s.widget_order.as_deref().unwrap_or_default());
    let widget_ids = available_widgets(&order, screen.installed, s.show_agents);
    // The stack only holds small widgets.
    let stack = s.show_stack && widget_ids.iter().any(|id| is_small(id, sizes));
    let base = [show_companion, media.is_some(), stack, s.show_status].iter().filter(|v| **v).count();
    let on_home = available_widgets(&s.home_widgets, screen.installed, s.show_agents);
    let home_shown: Vec<String> = on_home.iter().enumerate().filter(|(i, _)| home_card_count(&on_home[..=*i]) <= MAX_CARDS.saturating_sub(base)).map(|(_, id)| id.clone()).collect();
    let shown_limits = if s.show_ai_usage || nothing_chosen { visible_limits(limits.as_deref().unwrap_or_default(), &s.hidden_limits) } else { Vec::new() };
    // The task card yields to the AI readings on a full Home; the time is the last resort, only when
    // there is nothing else at all.
    let task_card = s.show_tasks && home_shown.len() + base + shown_limits.len() < MAX_CARDS;
    let time_card = !show_companion && media.is_none() && !task_card && !stack && home_shown.is_empty() && shown_limits.is_empty();
    let card = |key: &str, width: f32| Card { key: key.into(), width };
    let mut cards: Vec<Card> = [
        show_companion.then(|| card("companion", companion_width(mode, hub_open.get()))),
        media.map(|_| card("media", if lyrics_open.get() { 596.0 } else { 328.0 })),
        time_card.then(|| card("time", 160.0)),
        task_card.then(|| card("tasks", 200.0)),
        stack.then(|| card("stack", STACK_WIDTH)),
    ]
    .into_iter()
    .flatten()
    .collect();
    cards.extend(home_shown.iter().map(|id| card(id, units(dims_for(id, sizes).0))));
    cards.extend(s.show_status.then(|| card("status", 186.0)));
    let ai = shown_limits.iter().map(|p| card(&format!("ai:{}", p.name), provider_width(p))).collect();
    let row = with_ai(cards, ai, s.card_order.as_deref().unwrap_or_default(), sizes, editing);
    let row_wide = PAD * 2.0 + row_width(&row);

    let expanded = match view {
        View::Home => (row_wide.max(if editing { 460.0 } else { 320.0 }), GLANCE_HEIGHT + if editing { 64.0 } else { 0.0 }),
        View::Widgets => widgets_size(&widget_ids, sizes),
        View::Files if s.show_screenshots => (shelf_width(shelf_count.get()).max(SHOTS_WIDTH), CHROME_Y + SHELF_HEIGHT + SHOTS_GAP + SHOTS_HEIGHT),
        View::Files => (shelf_width(shelf_count.get()), CHROME_Y + SHELF_HEIGHT),
        View::Desk => (DESK_WIDTH, DESK_HEIGHT),
        View::Chat => (AGENT_CHAT_WIDTH, CHROME_Y + AGENT_CHAT_HEIGHT),
        View::Capture => (CAPTURE_WIDTH, CHROME_Y + CAPTURE_HEIGHT),
        View::Done => (DONE_WIDTH, CHROME_Y + DONE_HEIGHT),
        View::Reminder => (REMINDER_WIDTH, CHROME_Y + REMINDER_HEIGHT),
        View::Ask => (AGENT_ASK_WIDTH, CHROME_Y + ask_shown.as_ref().map_or(152.0, agent_ask_height)),
    };

    let content = open.then(|| {
        let data =
            Sources { settings: &s, battery, privacy: &privacy, reminders: &reminders, tasks: &tasks, timer: &timer, stopwatch: &stopwatch, media: media_now.as_ref(), tint: &tint, screen_ms: screen.ms, focus: log }
                .widgets();
        let friend = |cx: &Cx, mode: &str, open: bool, on_toggle: Rc<dyn Fn()>| {
            let chosen = chosen.clone();
            CompanionTile {
                avatar: &s.avatar,
                photo: photo_url.as_deref(),
                tasks: &tasks,
                reminders: &reminders,
                timer: &timer,
                screen_ms: screen.ms,
                track: media_now.as_ref().map(|m| &*m.title),
                playing: media_now.as_ref().is_some_and(|m| m.is_playing),
                mode,
                sleeps: &s.companion_sleeps,
                minutes: s.focus_minutes,
                on_minutes: Rc::new(move |m| chosen.change(|s| s.focus_minutes = m)),
                open,
                on_toggle,
            }
            .view(cx)
        };
        let one = |cx: &Cx, p: &Place, again: bool| {
            let c = &p[0];
            if let [a, b] = &p[..] {
                let half = |c: &Card| widget(&cx.scope(c.key.clone()), &c.key, &data, Some(size_for(&c.key, sizes)));
                return div("flex shrink-0 flex-col").css(format!("width:{}px;height:{TILE}px;gap:10px", c.width)).child(half(a)).child(half(b));
            }
            match (&*c.key, media) {
                ("media", Some(m)) => media_tile(cx, m, &tint, lyrics_open.get(), {
                    let lyrics = lyrics_open.clone();
                    move |on| lyrics.set(on)
                }),
                ("time", _) => time_tile(cx),
                ("tasks", _) if task_card && !again => task_tile(cx, &tasks, accent),
                ("stack", _) => smart_stack(cx, &widget_ids, &data, sizes),
                ("status", _) => {
                    let page = status_page.clone();
                    status_tile(cx, &privacy, &battery, status_page.get(), move |p| page.set(p))
                }
                (id, _) if kit_has(id) => home_widget(cx, id, &data, sizes),
                ("companion", _) => {
                    let hub = hub_open.clone();
                    friend(cx, mode, hub_open.get(), Rc::new(move || hub.toggle()))
                }
                (id, _) => match id.strip_prefix("ai:").and_then(|name| shown_limits.iter().find(|p| p.name == name)) {
                    Some(p) => ai_card(cx, p, "255, 255, 255"),
                    None => pieces::card(c.width),
                },
            }
        };
        let body = match view {
            View::Home => {
                let alone = row.len() == 1;
                let cx = &cx.give(Alone(alone));
                let holder = HomeStage::new(cx);
                let ids = names(&row);
                let what = Cards {
                    ids: &ids,
                    editing,
                    removable: &|name| home_shown.iter().any(|id| id == name.trim_end_matches(AGAIN)) && !(name == "tasks" && task_card),
                    render: &|cx, name| ids.iter().position(|id| id == name).map_or_else(nothing, |i| one(cx, &row[i], name.ends_with(AGAIN))),
                };
                let (saved, places, names) = (chosen.clone(), row.clone(), ids.clone());
                let reorder = move |order: Vec<String>| {
                    // Two bars on one card move together.
                    let keys: Vec<String> = order.iter().filter_map(|name| places.get(names.iter().position(|id| id == name)?)).flatten().map(|c| c.key.clone()).collect();
                    saved.change(|s| {
                        // Those not on screen right now keep their place after these.
                        let rest: Vec<String> = s.card_order.take().unwrap_or_default().into_iter().filter(|k| !keys.contains(k)).collect();
                        s.card_order = Some(keys.into_iter().chain(rest).collect());
                    });
                };
                let less = chosen.clone();
                let cards = card_row(cx, &holder, what, reorder, move |name| less.change(|s| s.home_widgets.retain(|id| id != name.trim_end_matches(AGAIN))));
                let dock = editing.then(|| {
                    let options: Vec<String> = WIDGETS.iter().map(|w| w.id.to_string()).filter(|id| !s.home_widgets.contains(id) && (id != "screen" || screen.installed)).collect();
                    let full = |id: &str| base + home_card_count(&[&home_shown[..], &[id.to_string()]].concat()) > MAX_CARDS;
                    let (more, keys) = (chosen.clone(), row.iter().flatten().map(|c| c.key.clone()).collect::<Vec<_>>());
                    home_dock(cx, &holder, &options, full, move |id, at| {
                        let mut keys = keys.clone();
                        keys.insert(at.min(keys.len()), id.into());
                        more.change(|s| {
                            s.home_widgets.push(id.into());
                            s.card_order = Some(keys);
                        });
                    })
                });
                div("relative flex h-full items-start").class_if(alone && !editing, "justify-center").css(format!("gap:{TILE_GAP}px")).handle(&holder.holder).child(cards).child(dock)
            }
            View::Chat => {
                let (pick, back, decide, files) = (stage.chat.clone(), stage.view.clone(), agents.clone(), agents.clone());
                let a = AgentChat { session: stage.chat.get().or_else(|| sessions.first().cloned()), sessions: sessions.clone(), initial_tab: if stage.chat_on_diff.get() { Tab::Diff } else { Tab::Chat } };
                agent_chat::agent_chat(cx, a, move |s| pick.put(Some(s.clone())), move || back.set(View::Home), move |id, allow, answers| decide.decide(id, allow, answers), move |path, line| files.open_file(path, line))
            }
            View::Ask => ask_shown.as_ref().map_or_else(nothing, |shown| {
                let others = sessions.iter().filter(|a| a.pending.is_some() && a.id != shown.id).count();
                let (decide, later) = (agents.clone(), stage.clone());
                agent_ask(cx, shown, others, move |id, allow, answers| decide.decide(id, allow, answers), move || later.fold())
            }),
            View::Widgets => {
                let chosen = chosen.clone();
                let resize = move |id: &str, size: SizeKey| chosen.change(|s| drop(s.widget_sizes.get_or_insert_default().insert(id.into(), size.key().into())));
                widgets_view(cx, &widget_ids, &data, sizes, Some(Rc::new(resize)))
            }
            View::Files => {
                let (count, landed) = (shelf_count.clone(), dragging.clone());
                let shelf = div("w-full").css(format!("height:{SHELF_HEIGHT}px")).child(file_strip(cx, accent, dragging.get(), &shell.whole, s.shelf_cleanup_days, move |n| count.set(n), move || landed.set(false)));
                let shots = s.show_screenshots.then(|| shot_strip(cx, accent, s.screenshot_history_limit, &shell.whole));
                div("flex h-full w-full flex-col").css(format!("gap:{SHOTS_GAP}px")).child(shelf).child(shots)
            }
            View::Desk => desk_view(cx, &tasks, accent, |cx, open, toggle| friend(cx, "focus", open, toggle)),
            View::Capture => capture.get().map_or_else(nothing, |item| {
                let stage = stage.clone();
                capture_view(&cx.scope(item.path.clone()), &item, accent, &shell.whole, move || stage.fold())
            }),
            View::Done => {
                let stage = stage.clone();
                done_view(cx, &timer, s.focus_minutes, &s.avatar, photo_url.as_deref(), accent, move || stage.fold())
            }
            View::Reminder => ringing.get().map_or_else(nothing, |r| {
                let (later, gone) = ((reminders.clone(), stage.clone(), r.id.clone()), (reminders.clone(), stage.clone(), r.id.clone()));
                let snooze = move || {
                    later.0.snooze(&later.2, 5);
                    later.1.fold();
                };
                let dismiss = move || {
                    gone.0.remove(&gone.2);
                    gone.1.fold();
                };
                reminder_view(cx, &r, &s.avatar, photo_url.as_deref(), accent, snooze, dismiss)
            }),
        };
        let (from, to) = if calm { (pose().opacity(0), pose().opacity(0)) } else { (pose().opacity(0).y(6), pose().opacity(0).y(-6)) };
        presence(Leave::Wait).child(div("h-full").key(view.id()).initial(from).animate(pose().opacity(1).y(0)).exit(to).transition(if calm { calm_tween() } else { tween(0.16).ease(EASE_STRONG) }).child(body))
    });

    // ---- the dock
    let (dock_side, apps_side) = sides(&s);
    let clipboard_open = cx.state(|| false);
    cx.effect(open, {
        let clipboard = clipboard_open.clone();
        move || {
            if !open {
                clipboard.set(false);
            }
        }
    });
    let clipboard_button = cx.handle();
    let clips = clipboard(cx);
    let rail = (open && !view.is_moment()).then(|| {
        let cx = &cx.scope("rail");
        let icon = |v: View| match v {
            View::Widgets => Glyph::Widgets,
            View::Desk => Glyph::Tasks,
            View::Files => Glyph::Files,
            _ => Glyph::Home,
        };
        let places = views.iter().map(|(v, name)| {
            let (to, v) = (stage.view.clone(), *v);
            circle(cx, dock_side, Circle { label: name, active: Some(v == view), disc_id: "rail-active" }, dock_icon(icon(v), 14.0, false), move || to.set(v)).key(v.id())
        });
        // One that waits on you is shown before one that works, and that before the rest.
        let lead = sessions.iter().find(|a| a.state == Doing::Waiting).or_else(|| sessions.iter().find(|a| a.running())).or(sessions.first());
        let chat = lead.map(|lead| {
            let (stage, first) = (stage.clone(), lead.clone());
            agent_chat(cx, dock_side, view == View::Chat, lead, move || {
                if view == View::Chat {
                    stage.view.set(View::Home)
                } else {
                    // On the tab it was last opened on.
                    stage.chat.put(Some(first.clone()));
                    stage.view.set(View::Chat);
                }
            })
            .key("chat")
        });
        let clipboard = s.clipboard_history_enabled.then(|| {
            let clipboard = clipboard_open.clone();
            let c = Circle { label: "Clipboard history", active: Some(clipboard_open.get()), disc_id: "rail-clipboard" };
            circle(cx, dock_side, c, blobi_ui::ui::icon("ClipboardList", 15.0), move || clipboard.toggle()).handle(&clipboard_button).key("clipboard")
        });
        let edit = (view == View::Home).then(|| {
            let c = Circle { label: if editing { "Done editing Home" } else { "Edit Home" }, active: Some(editing), disc_id: "rail-edit" };
            let flip = editing_home.clone();
            circle(cx, dock_side, c, dock_icon(if editing { Glyph::Check } else { Glyph::Pencil }, 14.0, false), move || flip.toggle()).key("edit")
        });
        let settings = {
            let app = app.clone();
            circle(cx, dock_side, Circle { label: "Settings", active: Some(false), disc_id: "rail-settings" }, dock_icon(Glyph::Settings, 14.0, false), move || app.invoke("settings:open", Vec::new())).key("settings")
        };
        group().children(places).child(chat).child(clipboard).child(edit).child(settings)
    });

    // ---- the circles beside it
    // Each sits on the side with room: with the notch in the middle, the agents go left and the rest
    // right; at an edge, both go inward.
    let room = if s.notch_align == "right" { Side::Left } else { Side::Right };
    let agents_side = if s.notch_align == "center" { Side::Left } else { room };
    let mut satellites = (Vec::new(), Vec::new());
    if !open && !shell.sliver {
        let desk: Rc<dyn Desk> = Rc::new(AgentDesk(agents.clone(), stage.clone()));
        let mut put = |kind: Live, side: Side, key: String| {
            let it = satellite(
                &cx.scope(key.clone()),
                Satellite {
                    kind,
                    side,
                    timer: &timer,
                    minutes: s.focus_minutes,
                    activity: &activity,
                    agents: &sessions,
                    finished: just_finished.as_ref(),
                    accent: (show_companion && s.avatar != "photo").then_some(accent),
                    desk: desk.clone(),
                },
            )
            .key(key);
            if side == Side::Left {
                satellites.0.push(it)
            } else {
                satellites.1.push(it)
            }
        };
        if let Some(kind) = side {
            put(kind, room, format!("live:{kind:?}"));
        }
        if agent_circle {
            put(Live::Agents, agents_side, "agents".into());
        }
    }

    // ---- the closed bar's size and words
    let is = |k: Kind| moment.as_ref().is_some_and(|m: &Moment| m.kind == k);
    let playing = media_now.as_ref().is_some_and(|m| m.is_playing);
    let closed = if flow.active() {
        (380.0, BAR_CLOSED)
    } else if is(Kind::FileReceived) {
        bar::FILE
    } else if is(Kind::Notification) {
        bar::NOTIFICATION
    } else if is(Kind::AgentDone) {
        bar::AGENT
    } else if is(Kind::SubagentsDone) {
        bar::SUBAGENTS
    } else {
        let wide = match () {
            _ if moment.is_some() => bar::MOMENT_WIDTH,
            _ if main.is_some() => bar::BUSY_WIDTH,
            // The event is on the bar: brought up with the wheel, or with nothing playing over it.
            _ if event.is_some() && peek.map_or(!playing, |p| p == Peek::Event) => bar::BUSY_WIDTH,
            _ if playing => bar::PLAYING_WIDTH,
            _ => bar::IDLE_WIDTH,
        };
        (wide, BAR_CLOSED)
    };
    let words = if open {
        nothing()
    } else if flow.active() {
        let (done, cancel) = (flow.clone(), flow.clone());
        let f = FlowCapsule { phase: flow.phase(), transcript: flow.transcript(), audio_level: flow.audio_level(), error: flow.error() };
        flow_capsule(cx, f, move || done.stop_and_paste(), move || cancel.cancel())
    } else {
        bar(
            cx,
            &Bar {
                playing: media_now.as_ref(),
                timer: &timer,
                accent: (show_companion && s.avatar != "photo").then_some(accent),
                right: if s.collapsed_right == "screen" && !screen.installed { "time" } else { &s.collapsed_right },
                screen_ms: screen.ms,
                // The chosen windows, whether or not their cards are on.
                limits: &visible_limits(limits.as_deref().unwrap_or_default(), &s.hidden_limits),
                privacy: &privacy,
                battery,
                moment: moment.as_ref(),
                agents: &sessions,
                activity: &activity,
                event: event.as_ref(),
                peek,
            },
        )
    };

    let look = Look {
        glass: s.notch_style == "glass",
        closed,
        expanded,
        bar: words,
        content,
        // Only behind Home, and only when the music it belongs to is shown.
        ambient: ambient(cx, s.ambient_video && s.show_music && open && playing && view == View::Home, accent),
        dock_side,
        rail,
        below: (s.desk_apps != "off" && s.apps_on.iter().any(|v| v == view.id())).then(|| {
            let chosen = chosen.clone();
            apps_row(cx, s.desk_apps == "most", &s.favorite_apps, apps_side, move |ids| chosen.change(|s| s.favorite_apps = ids))
        }),
        below_side: apps_side,
        satellites,
        dock_scale: s.dock_scale(),
    };
    let notch = shell.view(cx, look, {
        let (turn, n) = (turn.clone(), choices.len());
        move |e| {
            if n > 1 {
                e.prevent();
                e.stop();
                turn.update(|t| *t = (*t + if e.dy > 0.0 { 1 } else { n - 1 }) % n);
            }
        }
    });

    let flyout = {
        let shut = clipboard_open.clone();
        clipboard_flyout(cx, clipboard_open.get(), move || shut.set(false), &clips, &clipboard_button, dock_side)
    };
    let align = match &*s.notch_align {
        "left" => "justify-start",
        "right" => "justify-end",
        _ => "justify-center",
    };
    div(format!("relative w-full h-full flex items-start pointer-events-none {align}"))
        .css(if s.notch_align == "center" { "padding:0".into() } else { format!("padding:0 {EDGE_MARGIN}px") })
        .on_drag_over({
            let (stage, dragging) = (stage.clone(), dragging.clone());
            move |e| {
                if !e.files.is_empty() {
                    e.prevent();
                    if !dragging.get() {
                        dragging.set(true);
                        stage.view.set(View::Files);
                    }
                }
            }
        })
        .on_drag_leave({
            let dragging = dragging.clone();
            move |_| dragging.set(false)
        })
        // A drop anywhere on the notch lands on the shelf, not only on its well, which stops its own.
        .on_drop({
            let (stage, dragging, keep) = (stage.clone(), dragging.clone(), drop_on_shelf(cx));
            move |e| {
                dragging.set(false);
                let paths: Vec<String> = e.files.iter().map(|p| p.to_string_lossy().into_owned()).collect();
                if !paths.is_empty() {
                    stage.view.set(View::Files);
                    keep(paths);
                }
            }
        })
        .child(flyout)
        .child(div("pointer-events-auto").child(notch))
}

/// The task card and the Tasks widget go by the same key: the second of the two is told apart by this.
const AGAIN: &str = ":2";
/// A name for each card in the row, no two the same.
fn names(row: &[Place]) -> Vec<String> {
    let key = |i: usize| &row[i][0].key;
    (0..row.len()).map(|i| if (0..i).any(|j| key(j) == key(i)) { format!("{}{AGAIN}", key(i)) } else { key(i).clone() }).collect()
}

fn kit_has(id: &str) -> bool {
    crate::kit::widgets::def(id).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dock_and_the_apps_never_share_a_side() {
        let of = |align: &str, dock: &str, apps: &str| sides(&Settings { notch_align: align.into(), dock_side: dock.into(), apps_side: apps.into(), ..Default::default() });
        assert_eq!(of("center", "bottom", "auto"), (Side::Bottom, Side::Right));
        assert_eq!(of("center", "left", "auto"), (Side::Left, Side::Bottom));
        assert_eq!(of("center", "right", "right"), (Side::Right, Side::Bottom));
        assert_eq!(of("right", "right", "auto"), (Side::Bottom, Side::Left));
        assert_eq!(of("left", "bottom", "left"), (Side::Bottom, Side::Right));
    }

    fn notch(answers: serde_json::Value) -> crate::data::desk::Desk {
        let mut d = crate::data::desk::Desk::new((1920.0, 640.0), answers, page);
        d.wait(1.5);
        d
    }

    #[test]
    fn the_closed_bar_names_the_next_event_unless_switched_off() {
        let at = chrono::Utc::now().timestamp_millis() as f64 + 8.5 * 60_000.0;
        let events = json!({ "events": [{ "id": "e", "title": "Design sync", "start": at, "end": at + 1_800_000.0 }] });
        let with = |on: bool| notch(json!({ "store:get": { "icsUrl": "https://example.com/a.ics", "showNextEvent": on }, "events:get": events }));
        let d = with(true);
        assert!(d.says("Design sync") && d.says("in 9 min"));
        let d = with(false);
        assert!(!d.says("Design sync") && d.calls("events:get").is_empty());
    }

    #[test]
    fn a_newer_request_waits_for_the_one_on_show() {
        let asks = |id: &str, words: &str| json!({ "id": id, "name": id, "state": "waiting", "pending": { "id": format!("r-{id}"), "tool": "AskUserQuestion", "questions": [{ "question": words, "options": [] }] } });
        let (old, new) = (asks("old", "Which port?"), asks("new", "Which name?"));
        let mut d = notch(json!({ "store:get": { "showAgents": true }, "agents:get": { "sessions": [old], "connected": true } }));
        assert!(d.says("Which port?"));
        d.emit("agents:update", json!([[new, old]]));
        d.wait(1.0);
        assert!(d.says("Which port?") && !d.says("Which name?"));
        d.emit("agents:update", json!([[new]]));
        d.wait(0.5);
        assert!(d.says("Which name?"));
    }

    #[test]
    fn no_two_cards_have_one_name() {
        let row: Vec<Place> = ["tasks", "clock", "tasks"].map(|k| vec![Card { key: k.into(), width: 136.0 }]).to_vec();
        assert_eq!(names(&row), ["tasks", "clock", "tasks:2"]);
    }
}
