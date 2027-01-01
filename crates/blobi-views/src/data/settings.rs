//! What the user has chosen, as the web app stores it: same names, same defaults, and anything
//! this version does not know is kept as it was.
use super::feeds::Place;
use super::{on_store_change, save};
use crate::kit::widgets::{ordered_widgets, WidgetSizes, DEFAULT_CITIES};
use blobi_ui::ui::{App, Cx, State};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

/// The settings page's content height; the notch's Settings size follows it.
pub const SETTINGS_PANE: f32 = 312.0;
/// What a layout file carries: what is on Home and in what order. Nothing personal.
pub const LAYOUT_KEYS: [&str; 14] =
    ["theme", "homeWidgets", "cardOrder", "widgetOrder", "widgetSizes", "showAvatar", "showMusic", "showTasks", "showStatus", "showStack", "showFocus", "showAiUsage", "worldClocks", "collapsedRight"];
pub const PALS: [(&str, &str, &str); 9] = [
    ("mochi", "Mochi", "#F4B6C8"),
    ("bun", "Bun", "#B9A7F2"),
    ("pip", "Pip", "#FFD84D"),
    ("toasty", "Toasty", "#E8A956"),
    ("jelly", "Jelly", "#A9D8FF"),
    ("cloudy", "Cloudy", "#CFE1F7"),
    ("boba", "Boba", "#E9C9A0"),
    ("pengu", "Pengu", "#7C93C9"),
    ("waffle", "Waffle", "#E5B25D"),
];
/// The pals, and one of the bots.
pub const BOTS: [&str; 10] = ["mochi", "bun", "pip", "toasty", "jelly", "cloudy", "boba", "pengu", "waffle", "mech"];
pub const VIEWS: [(&str, &str); 4] = [("glance", "Home"), ("widgets", "Widgets"), ("desk", "Focus & tasks"), ("files", "Files")];
pub const COMPANION_MODES: [(&str, &str); 4] = [("focus", "Timer"), ("reminder", "Reminder"), ("time", "Clock"), ("screen", "Screen time")];
pub const COMPANION_SLEEPS: [(&str, &str); 3] = [("time", "11 PM – 6 AM"), ("idle", "When idle"), ("never", "Never")];
/// The glance holds this many cards at most.
pub const MAX_CARDS: usize = 4;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub theme: String,
    pub show_music: bool,
    pub show_tasks: bool,
    pub show_avatar: bool,
    pub show_focus: bool,
    pub show_ai_usage: bool,
    /// The Right now card: apps on the mic or camera, and the battery, while there are any.
    pub show_status: bool,
    pub ambient_video: bool,
    pub start_on_boot: bool,
    /// "black", a soft charcoal, or "glass", a live blur of what is behind.
    pub notch_style: String,
    /// "left", "center" or "right" along the top edge.
    pub notch_align: String,
    /// Where the dock of views and controls sits: "left", "right" or "bottom".
    pub dock_side: String,
    pub hidden_views: Vec<String>,
    /// What the closed notch shows on its right: "time", "ai" or "screen".
    pub collapsed_right: String,
    /// The closed notch names the calendar's next event from an hour before it.
    pub show_next_event: bool,
    pub catch_screenshots: bool,
    /// The Screenshots row under the shelf on the Files page.
    pub show_screenshots: bool,
    /// How many captures that row keeps, pinned ones aside; 0 keeps every one.
    pub screenshot_history_limit: u32,
    /// Files that are not pinned leave the shelf after this many days; 0 never. The files stay.
    pub shelf_cleanup_days: u32,
    /// The apps bar: "most", "favorites" or "off".
    pub desk_apps: String,
    pub favorite_apps: Vec<String>,
    /// The views it floats under.
    pub apps_on: Vec<String>,
    /// "left", "right", "bottom" or "auto".
    pub apps_side: String,
    /// One of `BOTS`, or "photo".
    pub avatar: String,
    pub companion_mode: String,
    pub companion_sleeps: String,
    /// How long a focus session runs, in minutes (fractions for seconds).
    pub focus_minutes: f64,
    /// AI limits switched off, by key ("Claude-SESSION").
    pub hidden_limits: Vec<String>,
    /// "primary", "all", or a display's id.
    pub selected_display_id: String,
    pub hide_on_fullscreen: bool,
    pub tuck_for_browsers: bool,
    pub hide_in_screenshots: bool,
    /// "default", "large" or "larger".
    pub dock_size: String,
    pub widgets: Vec<String>,
    pub show_stack: bool,
    pub show_agents: bool,
    pub home_widgets: Vec<String>,
    pub world_clocks: Vec<String>,
    pub weather_place: Option<Place>,
    /// "c" or "f".
    pub temp_unit: String,
    pub countdown_label: String,
    /// The day, "2030-01-05".
    pub countdown_date: String,
    /// "auto" follows Windows' text size; "default", "large", "larger", "largest".
    pub text_size: String,
    pub keyboard_shortcut: bool,
    pub clipboard_history_enabled: bool,
    pub clipboard_history_max: u32,
    pub notch_hide_shortcut: bool,
    // What follows is not written until it is chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track_screen_time: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notch_hidden: Option<bool>,
    /// Home cards, left to right, by key: the built-in ones and widgets alike.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_order: Option<Vec<String>>,
    /// The notch's pages, in the order of the dock, by id (`VIEWS`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_order: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widget_order: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widget_sizes: Option<WidgetSizes>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ics_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crypto_coins: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crypto_currency: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub news_feed: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub water_goal: Option<f64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for Settings {
    fn default() -> Settings {
        let s = |v: &str| v.to_string();
        Settings {
            theme: s("apple-dark"),
            show_music: true,
            show_tasks: true,
            show_avatar: true,
            show_focus: false,
            show_ai_usage: true,
            show_status: false,
            ambient_video: true,
            start_on_boot: true,
            notch_style: s("black"),
            notch_align: s("center"),
            dock_side: s("bottom"),
            hidden_views: vec![],
            collapsed_right: s("time"),
            show_next_event: true,
            catch_screenshots: true,
            show_screenshots: true,
            screenshot_history_limit: crate::data::screenshots::HISTORY_LIMIT,
            shelf_cleanup_days: 0,
            desk_apps: s("most"),
            favorite_apps: vec![],
            apps_on: vec![s("files")],
            apps_side: s("auto"),
            avatar: s("mochi"),
            companion_mode: s("time"),
            companion_sleeps: s("time"),
            focus_minutes: 25.0,
            hidden_limits: vec![],
            selected_display_id: s("primary"),
            hide_on_fullscreen: true,
            tuck_for_browsers: false,
            hide_in_screenshots: false,
            dock_size: s("default"),
            widgets: ordered_widgets::<&str>(&[]),
            show_stack: false,
            show_agents: false,
            home_widgets: vec![],
            world_clocks: DEFAULT_CITIES.map(s).to_vec(),
            weather_place: None,
            temp_unit: s("c"),
            countdown_label: String::new(),
            countdown_date: String::new(),
            text_size: s("auto"),
            keyboard_shortcut: true,
            clipboard_history_enabled: true,
            clipboard_history_max: 15,
            notch_hide_shortcut: true,
            track_screen_time: None,
            notch_hidden: None,
            card_order: None,
            page_order: None,
            widget_order: None,
            widget_sizes: None,
            ics_url: None,
            crypto_coins: None,
            crypto_currency: None,
            news_feed: None,
            water_goal: None,
            extra: Map::new(),
        }
    }
}

/// The pages in the order chosen: those not named keep their place after the named ones, so a page
/// added later still shows.
pub fn ordered_pages(order: Option<&[String]>) -> Vec<(&'static str, &'static str)> {
    let mut pages: Vec<(&str, &str)> = Vec::new();
    for id in order.unwrap_or_default() {
        if let Some(v) = VIEWS.iter().find(|v| v.0 == id) {
            if !pages.contains(v) {
                pages.push(*v);
            }
        }
    }
    let rest: Vec<(&str, &str)> = VIEWS.iter().filter(|v| !pages.contains(v)).copied().collect();
    pages.extend(rest);
    pages
}

/// The order after moving page `id` one place earlier (`by` -1) or later (1).
pub fn moved_page(order: Option<&[String]>, id: &str, by: i32) -> Vec<String> {
    let mut ids: Vec<String> = ordered_pages(order).into_iter().map(|v| v.0.to_string()).collect();
    if let Some(i) = ids.iter().position(|v| v == id) {
        let j = i as i32 + by;
        if (0..ids.len() as i32).contains(&j) {
            ids.swap(i, j as usize);
        }
    }
    ids
}

impl Settings {
    /// What is stored, over the defaults. A value of the wrong kind counts as not stored.
    pub fn read(stored: &Value) -> Settings {
        let base = json!(Settings::default());
        let Some(stored) = stored.as_object() else { return Settings::default() };
        let with = |pairs: &mut dyn Iterator<Item = (&String, &Value)>, onto: &Value| {
            let mut v = onto.clone();
            pairs.for_each(|(k, x)| v[k] = x.clone());
            v
        };
        let mut s = Settings::deserialize(&with(&mut stored.iter(), &base)).unwrap_or_else(|_| {
            let good = stored.iter().filter(|pair| Settings::deserialize(&with(&mut std::iter::once(*pair), &base)).is_ok());
            Settings::deserialize(&with(&mut good.into_iter(), &base)).unwrap_or_default()
        });
        // Translucent became Glass, now a real blur; Mica is gone, so it is Default.
        match &*s.notch_style {
            "translucent" => s.notch_style = "glass".into(),
            "mica" => s.notch_style = "black".into(),
            _ => {}
        }
        // Focus lives in the companion now; the glance card is retired.
        s.show_focus = false;
        // Older settings kept a list of topics under another name; the first one becomes the mode.
        // The AI mode became Screen time, and Tasks became Reminder.
        let mode = stored.get("companionMode").and_then(Value::as_str).or_else(|| stored.get("companionSays")?.get(0)?.as_str());
        let mode = match mode {
            Some("ai") => "screen",
            Some("tasks") => "reminder",
            m => COMPANION_MODES.iter().map(|m| m.0).find(|id| Some(*id) == m).unwrap_or("time"),
        };
        s.companion_mode = mode.into();
        // A companion that has since been retired falls back to Mochi.
        if s.avatar != "photo" && !BOTS.contains(&&*s.avatar) {
            s.avatar = "mochi".into();
        }
        s
    }
    /// `DOCK_SCALE`
    pub fn dock_scale(&self) -> f32 {
        match &*self.dock_size {
            "large" => 1.25,
            "larger" => 1.5,
            _ => 1.0,
        }
    }
    /// `cardCount`: how many cards these put in the glance.
    pub fn card_count(&self, ai_cards: usize) -> usize {
        let on = [self.show_avatar, self.show_music, self.show_tasks && !self.show_focus, self.show_focus, self.show_status, self.show_stack];
        on.into_iter().filter(|v| *v).count() + crate::kit::widgets::home_card_count(&self.home_widgets) + if self.show_ai_usage { ai_cards } else { 0 }
    }
}

/// The settings, shared by every window and saved whole.
#[derive(Clone)]
pub struct Chosen {
    value: State<Settings>,
    loaded: State<bool>,
    /// Whether Blobi starts with Windows, by Windows' own account.
    boots: State<Option<bool>>,
    app: App,
}
impl Chosen {
    pub fn get(&self) -> Settings {
        let mut s = self.value.get();
        s.start_on_boot = self.boots.get().unwrap_or(s.start_on_boot);
        s
    }
    pub fn loaded(&self) -> bool {
        self.loaded.get()
    }
    /// Changes them here and on disk. Nothing is written over before it has been read.
    pub fn change(&self, f: impl FnOnce(&mut Settings)) {
        let shown = self.get();
        let mut s = shown.clone();
        f(&mut s);
        if s.start_on_boot == shown.start_on_boot {
            // What was asked for stays asked for, whatever Windows makes of it.
            s.start_on_boot = self.value.with(|v| v.start_on_boot);
        } else if self.boots.with(Option::is_some) {
            self.boots.put(Some(s.start_on_boot));
            self.ask_boots(vec![json!(s.start_on_boot)]);
        }
        if self.loaded.get() {
            save(&self.app, "settings", &s);
        }
        self.value.set(s);
    }
    fn ask_boots(&self, args: Vec<Value>) {
        let boots = self.boots.clone();
        self.app.ask("settings:start-on-boot", args, move |v| boots.set(v.as_bool()));
    }
}
/// Everyone in a window shares one copy. `boots` shows for `start_on_boot` what Windows says, and
/// changing it asks Windows; otherwise it is what was last asked for.
pub fn settings(cx: &Cx, boots: bool) -> Chosen {
    let cx = &cx.scope("settings");
    let c = Chosen { value: cx.store("settings", Settings::default), loaded: cx.store("settings loaded", || false), boots: cx.store("settings boots", || None), app: cx.app() };
    cx.effect((), {
        let c = c.clone();
        move || {
            if boots {
                c.ask_boots(Vec::new());
            }
            let app = c.app.clone();
            app.ask("store:get", vec![json!("settings")], move |v| {
                c.value.set(Settings::read(&v));
                c.loaded.set(true);
            });
        }
    });
    on_store_change(cx, "settings", {
        let v = c.value.clone();
        move |s| v.set(Settings::read(s))
    });
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_settings_lie_over_the_defaults() {
        let s = Settings::read(
            &json!({ "theme": "nord", "focusMinutes": "soon", "fromTheFuture": { "a": 1 }, "avatar": "retired", "notchStyle": "mica", "showFocus": true, "companionSays": ["ai"], "weatherPlace": { "name": "Pune", "lat": 18.5, "lon": 73.9 } }),
        );
        assert_eq!((&*s.theme, s.focus_minutes, &*s.avatar, &*s.notch_style, s.show_focus, &*s.companion_mode), ("nord", 25.0, "mochi", "black", false, "screen"));
        assert_eq!(s.weather_place.as_ref().unwrap().name, "Pune");
        let out = json!(s);
        assert_eq!(out["fromTheFuture"]["a"], 1);
        assert_eq!(out["homeWidgets"], json!([]));
        assert!(out.get("icsUrl").is_none());
    }

    #[test]
    fn pages_keep_their_chosen_order_and_new_ones_still_show() {
        let ids = |v: Vec<(&'static str, &'static str)>| v.into_iter().map(|p| p.0).collect::<Vec<_>>();
        assert_eq!(ids(ordered_pages(None)), ["glance", "widgets", "desk", "files"]);
        let order: Vec<String> = ["files", "nope", "glance", "files"].map(String::from).to_vec();
        assert_eq!(ids(ordered_pages(Some(&order))), ["files", "glance", "widgets", "desk"]);
        assert_eq!(moved_page(None, "files", -1), ["glance", "widgets", "files", "desk"]);
        assert_eq!(moved_page(None, "glance", -1), ["glance", "widgets", "desk", "files"]);
        assert_eq!(moved_page(None, "files", 1), ["glance", "widgets", "desk", "files"]);
        // Older settings have none of the new choices: they read as the defaults.
        let s = Settings::read(&json!({ "theme": "nord" }));
        assert_eq!((s.show_screenshots, s.screenshot_history_limit, s.shelf_cleanup_days, s.page_order.is_none()), (true, 30, 0, true));
    }

    #[test]
    fn nonsense_is_the_defaults() {
        assert_eq!(Settings::read(&json!("broken")), Settings::default());
        assert_eq!(Settings::read(&Value::Null), Settings::default());
        assert_eq!(Settings::read(&json!({ "companionMode": "dance" })), Settings::default());
    }
}
