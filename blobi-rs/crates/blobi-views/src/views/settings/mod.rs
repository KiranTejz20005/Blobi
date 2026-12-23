//! The settings window: `renderer/pages/settings.tsx` and `components/settings`.
mod account;
mod companion;
mod controls;
mod fields;
mod general;
mod github;
mod home;
mod layout;
mod look;
mod nav;
mod panel;
mod phone;
mod preview;
mod screen_time;
mod search;
mod widgets;
#[cfg(test)]
#[path = "tests.rs"]
mod window_tests;

use crate::data::settings::{settings, Chosen, Settings, LAYOUT_KEYS, MAX_CARDS};
use crate::data::system::{ai_limits, limit_choices, limit_provider, photo, visible_limits, Photo, MAX_AI_PROVIDERS};
use crate::data::{on_event, read};
use blobi_ui::gfx::Image;
use blobi_ui::ui::*;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::rc::Rc;

/// The height of the strip at the top that the window is dragged by, wherever no button is in the
/// way. Windows' own buttons sit at its right, over 142 pixels left free for them.
pub const TITLE_BAR: f32 = 46.0;

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
struct Display {
    id: String,
    is_primary: bool,
}
/// The keyboard shortcuts, and whether another app has taken them.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
struct Shortcuts {
    active: bool,
    hide_notch_active: bool,
}
impl Default for Shortcuts {
    fn default() -> Shortcuts {
        Shortcuts { active: true, hide_notch_active: true }
    }
}

/// Everything the pages share, worked out once: the settings and how to change them, what the PC
/// has, and the few derived values more than one page needs (`SettingsCtx`).
#[derive(Clone)]
struct Ctx {
    s: Rc<Settings>,
    chosen: Chosen,
    app: App,
    photo: Photo,
    /// A Microsoft Store build: it starts with Windows through Windows' own page.
    store: bool,
    displays: Rc<Vec<Display>>,
    shortcuts: Shortcuts,
    /// The AI limits on offer: key and name.
    choices: Rc<Vec<(String, String)>>,
    /// The tools with a limit picked. Each takes a card.
    ai_tools: Vec<String>,
}
impl Ctx {
    fn new(cx: &Cx) -> Ctx {
        let cx = &cx.scope("SettingsCtx");
        let chosen = settings(cx, true);
        let s = chosen.get();
        let (store, displays, shortcuts) = (cx.state(|| false), cx.state(Rc::<Vec<Display>>::default), cx.state(Shortcuts::default));
        cx.effect((), {
            let (app, store, displays) = (cx.app(), store.clone(), displays.clone());
            move || {
                app.ask("app:is-store", vec![], move |v| store.set(v == true));
                app.ask("display:get-all", vec![], move |v| displays.set(Rc::new(read(&v).unwrap_or_default())));
            }
        });
        on_event::<Vec<Display>>(cx, "display:changed", {
            let displays = displays.clone();
            move |list| {
                if let Some(list) = list {
                    displays.set(Rc::new(list));
                }
            }
        });
        cx.effect((s.keyboard_shortcut, s.notch_hide_shortcut), {
            let (app, shortcuts) = (cx.app(), shortcuts.clone());
            move || app.ask("shortcut:state", vec![], move |v| shortcuts.set(read(&v).unwrap_or_default()))
        });
        let limits = ai_limits(cx, true).unwrap_or_default();
        Ctx {
            ai_tools: visible_limits(&limits, &s.hidden_limits).into_iter().map(|p| p.name).collect(),
            choices: Rc::new(limit_choices(&limits)),
            s: Rc::new(s),
            chosen,
            app: cx.app(),
            photo: photo(cx),
            store: store.get(),
            displays: displays.get(),
            shortcuts: shortcuts.get(),
        }
    }
    /// What a switch does: it is told whether to be on.
    fn switch(&self, f: impl Fn(&mut Settings, bool) + 'static) -> impl Fn(bool) + 'static {
        let chosen = self.chosen.clone();
        move |on| chosen.change(|s| f(s, on))
    }
    /// What picking one of a few does.
    fn pick(&self, f: impl Fn(&mut Settings, &str) + 'static) -> impl Fn(&str) + 'static {
        let chosen = self.chosen.clone();
        move |id| chosen.change(|s| f(s, id))
    }
    fn count_with(&self, f: impl FnOnce(&mut Settings)) -> usize {
        let mut s = (*self.s).clone();
        f(&mut s);
        s.card_count(self.ai_tools.len())
    }
    fn full_with(&self, f: impl FnOnce(&mut Settings)) -> bool {
        self.count_with(f) > MAX_CARDS
    }
    fn ask(&self, channel: &str) {
        self.app.invoke(channel, vec![]);
    }

    /// The limits picked.
    fn picked_limits(&self) -> Vec<&str> {
        self.choices.iter().map(|c| &*c.0).filter(|k| !self.s.hidden_limits.iter().any(|h| h == k)).collect()
    }
    /// A hidden limit can come on when its tool is picked already, or a tool more still fits.
    fn limit_blocked(&self, key: &str) -> bool {
        blocked(&self.picked_limits(), key)
    }

    /// Where the notch sits; against an edge, that side has no room for the dock or the apps bar.
    fn edge(&self) -> &str {
        &self.s.notch_align
    }
    fn dock_now(&self) -> &str {
        dock_now(&self.s)
    }
    fn apps_shown(&self) -> &str {
        apps_shown(&self.s)
    }
    /// One for each display connected, numbered, the main one marked, then All.
    fn display_options(&self) -> Vec<(String, String)> {
        let each = self.displays.iter().enumerate().map(|(i, d)| (d.id.clone(), if d.is_primary { format!("{} (main)", i + 1) } else { (i + 1).to_string() }));
        each.chain([("all".into(), "All".into())]).collect()
    }
    /// Unset, or a display since unplugged, means the main one.
    fn display_value(&self) -> &str {
        let id = &*self.s.selected_display_id;
        if id == "all" || self.displays.iter().any(|d| d.id == id) {
            return id;
        }
        self.displays.iter().find(|d| d.is_primary).map_or("all", |d| &d.id)
    }
}
fn blocked(picked: &[&str], key: &str) -> bool {
    let mut tools: Vec<&str> = picked.iter().map(|k| limit_provider(k)).collect();
    tools.sort();
    tools.dedup();
    !picked.contains(&key) && !tools.contains(&limit_provider(key)) && tools.len() >= MAX_AI_PROVIDERS
}
fn dock_now(s: &Settings) -> &str {
    if s.dock_side == s.notch_align {
        "bottom"
    } else {
        &s.dock_side
    }
}
/// Where the apps bar really is: `auto` when its pick is a side the dock or the edge has taken.
fn apps_shown(s: &Settings) -> &str {
    if s.apps_side == dock_now(s) || s.apps_side == s.notch_align {
        "auto"
    } else {
        &s.apps_side
    }
}

/// `list` with `id` put in or taken out.
fn toggled(list: &[String], id: &str) -> Vec<String> {
    if list.iter().any(|x| x == id) {
        list.iter().filter(|x| *x != id).cloned().collect()
    } else {
        list.iter().cloned().chain([id.to_string()]).collect()
    }
}

/// What a layout file holds of these settings.
fn layout_of(s: &Settings) -> Value {
    let all = json!(s);
    Value::Object(LAYOUT_KEYS.iter().filter_map(|k| Some((k.to_string(), all.get(k)?.clone()))).collect::<Map<_, _>>())
}
/// The settings with a layout file's laid over them, and nothing else the file may hold.
fn with_layout(s: &Settings, file: &Value) -> Settings {
    let mut all = json!(s);
    for k in LAYOUT_KEYS {
        if let Some(v) = file.get(k) {
            all[k] = v.clone();
        }
    }
    Settings::read(&all)
}
impl Ctx {
    /// `what` of the settings goes to a file.
    fn export(&self, what: fn(&Settings) -> Value) -> impl Fn() + 'static {
        let (app, chosen) = (self.app.clone(), self.chosen.clone());
        move || {
            let text = serde_json::to_string_pretty(&what(&chosen.get())).unwrap_or_default();
            app.invoke("settings:export", vec![json!(text)]);
        }
    }
    /// `with` answers the settings there are, as a file changes them.
    fn import(&self, with: fn(&Settings, &Value) -> Settings) -> impl Fn() + 'static {
        let (app, chosen) = (self.app.clone(), self.chosen.clone());
        move || {
            let chosen = chosen.clone();
            app.ask("settings:import", vec![], move |file| {
                if file.is_object() {
                    chosen.change(|s| *s = with(s, &file));
                }
            });
        }
    }
}

/// `/images/logo.png`
fn logo(cx: &Cx) -> Option<Rc<Image>> {
    cx.store("logo", || Image::decode(include_bytes!("../../../assets/logo.png"))).get()
}

/// The settings window, its title bar included.
pub fn page(cx: &Cx) -> Node {
    let cx = &cx.scope("SettingsPage");
    let c = Ctx::new(cx);
    let popup = fields::popup(cx);
    cx.on_key({
        let (app, popup) = (cx.app(), popup.clone());
        move |ev| {
            if ev.is("Escape") {
                ev.prevent();
                if popup.with(Option::is_some) {
                    return popup.put(None);
                }
                app.invoke("settings:close", vec![]);
            }
        }
    });
    let action = |name: &'static str, icon: &str, label: &'static str, title: &'static str, run: Box<dyn Fn()>| {
        button("flex h-[28px] items-center gap-1.5 rounded-full border border-white/[0.1] bg-white/[0.06] px-3 text-[11.5px] font-medium text-white/75 shadow-sm transition-[background-color,border-color,color,transform] duration-150 ease-out hover:bg-white/[0.12] hover:text-white hover:border-white/20 focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] active:scale-[0.96]")
            .label(label)
            .title(title)
            .on_click(move |_| run())
            .child(icon_stroke(icon, 11.0, 2.4))
            .child(span("").child(name))
    };
    div("flex h-screen w-screen flex-col overflow-hidden bg-[#0d0d11] text-white select-none antialiased")
        .child(
            header("flex h-[46px] shrink-0 items-center justify-between border-b border-white/[0.08] bg-[#141418]/90 px-4 backdrop-blur-2xl")
                .child(
                    div("flex items-center gap-2.5")
                        .child(
                            div("squircle grid h-[26px] w-[26px] place-items-center rounded-[8px] bg-gradient-to-tr from-white/15 to-white/5 border border-white/10 shadow-[inset_0_1px_0_rgba(255,255,255,0.25)]")
                                .child(img(logo(cx), "rounded-[7px] object-cover").css("width:24px;height:24px")),
                        )
                        .child(span("text-[13px] font-semibold tracking-tight text-white/95").child("Blobi"))
                        .child(span("text-[11.5px] font-medium text-white/40").child("· System Settings")),
                )
                .child(div("flex items-center gap-2 mr-[142px]").child(action("Export", "Download", "Export layout", "Export layout to JSON", Box::new(c.export(|s| json!(s))))).child(action(
                    "Import",
                    "Upload",
                    "Import layout",
                    "Import layout from JSON",
                    Box::new(c.import(|_, file| Settings::read(file))),
                ))),
        )
        .child(main_("flex-1 min-h-0 overflow-hidden p-6 bg-gradient-to-b from-[#0f0f14] via-[#0c0c10] to-[#09090c]").child(panel::panel(cx, &c)))
        .child(fields::popup_layer(cx))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layout_file_carries_nothing_personal_and_changes_nothing_else() {
        let mut s = Settings { ics_url: Some("https://example.com/private.ics".into()), theme: "nord".into(), ..Default::default() };
        s.extra.insert("fromTheFuture".into(), json!(1));
        let file = layout_of(&s);
        assert_eq!(file["theme"], "nord");
        assert!(file.get("icsUrl").is_none() && file.get("fromTheFuture").is_none() && file.get("cardOrder").is_none());
        let back = with_layout(&s, &json!({ "theme": "dracula", "icsUrl": "https://elsewhere.example", "keyboardShortcut": false }));
        assert_eq!((&*back.theme, back.ics_url.as_deref(), back.keyboard_shortcut), ("dracula", Some("https://example.com/private.ics"), true));
    }

    #[test]
    fn a_side_that_is_taken_is_not_shown_as_picked() {
        let s = Settings { notch_align: "left".into(), dock_side: "left".into(), apps_side: "bottom".into(), ..Default::default() };
        assert_eq!((dock_now(&s), apps_shown(&s)), ("bottom", "auto"));
    }

    #[test]
    fn a_third_tool_has_to_wait() {
        let picked = ["Claude-SESSION", "Codex-WEEK"];
        assert!(blocked(&picked, "Cursor-MONTH"));
        assert!(!blocked(&picked, "Claude-WEEK") && !blocked(&picked, "Codex-WEEK") && !blocked(&picked[..1], "Cursor-MONTH"));
    }
}
