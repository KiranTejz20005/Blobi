//! The widgets, and the one way in to them.
mod clock;
pub mod developer;
mod everyday;
mod planning;
mod telemetry;

use crate::data::feeds::Place;
use crate::data::media::{dominant_color, now_playing, NowPlaying};
use crate::data::planner::{focus_log, reminders, stopwatch, tasks, timer, FocusLog, Reminders, Stopwatch, Tasks, Timer};
use crate::data::settings::{settings, Settings};
use crate::data::system::{battery, privacy, screen_time, Battery, BluetoothDevice, Privacy, Wifi};
use crate::kit::widgets::{native_size, span, SizeKey, DEFAULT_COINS};
use crate::kit::WidgetBox;
use blobi_ui::ui::*;

/// What the widgets show that is read once for all of them.
#[derive(Clone)]
pub struct WidgetData {
    pub battery: Battery,
    pub bluetooth: Vec<BluetoothDevice>,
    pub wifi: Option<Wifi>,
    pub reminders: Reminders,
    pub tasks: Tasks,
    pub timer: Timer,
    /// The focus length, in minutes, the Timer widget starts.
    pub minutes: f64,
    pub stopwatch: Stopwatch,
    pub media: Option<NowPlaying>,
    /// The cover's colour as "r, g, b".
    pub tint: String,
    pub screen_ms: Option<f64>,
    pub cities: Vec<String>,
    pub place: Option<Place>,
    /// Fahrenheit.
    pub fahrenheit: bool,
    /// What to count down to, and the day, "2030-01-05".
    pub countdown: Option<(String, String)>,
    /// The calendar's private link, if given.
    pub ics_url: Option<String>,
    pub crypto_coins: Vec<String>,
    pub crypto_currency: String,
    pub news_feed: Option<String>,
    /// Today's tally and this week.
    pub focus: FocusLog,
    /// Glasses of water to aim for each day.
    pub water_goal: f64,
}

/// What `WidgetData` is put together from: read above the views, once for the whole notch.
pub struct Sources<'a> {
    pub settings: &'a Settings,
    pub battery: Battery,
    pub privacy: &'a Privacy,
    pub reminders: &'a Reminders,
    pub tasks: &'a Tasks,
    pub timer: &'a Timer,
    pub stopwatch: &'a Stopwatch,
    pub media: Option<&'a NowPlaying>,
    pub tint: &'a str,
    pub screen_ms: Option<f64>,
    pub focus: FocusLog,
}
impl Sources<'_> {
    pub fn widgets(&self) -> WidgetData {
        let s = self.settings;
        let given = |v: &Option<String>| v.clone().filter(|v| !v.is_empty());
        WidgetData {
            battery: self.battery,
            bluetooth: self.privacy.bluetooth.clone(),
            wifi: self.privacy.wifi.clone(),
            reminders: self.reminders.clone(),
            tasks: self.tasks.clone(),
            timer: self.timer.clone(),
            minutes: s.focus_minutes,
            stopwatch: self.stopwatch.clone(),
            media: self.media.filter(|m| !m.title.is_empty()).cloned(),
            tint: self.tint.to_string(),
            screen_ms: self.screen_ms,
            cities: s.world_clocks.clone(),
            place: s.weather_place.clone(),
            fahrenheit: s.temp_unit == "f",
            countdown: (!s.countdown_date.is_empty()).then(|| (s.countdown_label.clone(), s.countdown_date.clone())),
            ics_url: given(&s.ics_url),
            crypto_coins: s.crypto_coins.clone().unwrap_or_else(|| DEFAULT_COINS.map(String::from).into()),
            crypto_currency: s.crypto_currency.clone().unwrap_or_else(|| "usd".into()),
            news_feed: given(&s.news_feed),
            focus: self.focus,
            water_goal: s.water_goal.unwrap_or(8.0),
        }
    }
}

/// Everything the widgets show, read here: for a view of widgets that stands by itself.
pub fn widget_data(cx: &Cx) -> WidgetData {
    let timer = timer(cx, true);
    let media = now_playing(cx);
    Sources {
        settings: &settings(cx, false).get(),
        battery: battery(cx),
        privacy: &privacy(cx),
        reminders: &reminders(cx),
        tasks: &tasks(cx),
        stopwatch: &stopwatch(cx),
        tint: &dominant_color(cx, media.as_ref().and_then(|m| m.thumbnail_url.as_deref())),
        media: media.as_ref(),
        screen_ms: screen_time(cx, false).ms,
        focus: focus_log(cx, &timer),
        timer: &timer,
    }
    .widgets()
}

/// One widget as the Widgets tab shows it: in a cell of its own, filling it. It reads what it needs
/// itself, so it can be drawn by itself.
pub fn alone(cx: &Cx, id: &str, size: Option<SizeKey>) -> Node {
    let size = size.unwrap_or_else(|| native_size(id));
    let (w, h) = size.dims();
    let data = widget_data(cx);
    div("relative min-h-0 min-w-0 overflow-hidden").css(format!("width:{}px;height:{}px", span(w), span(h))).child(widget(cx, id, &data, Some(size)))
}

/// One widget. `size` says which of its sizes to draw and makes its card fill the grid cell of that
/// size (the Widgets tab); without it the widget is drawn at its native size, as a Home card is.
pub fn widget(cx: &Cx, id: &str, d: &WidgetData, size: Option<SizeKey>) -> Node {
    let cx = &cx.give(WidgetBox { size: size.unwrap_or_else(|| native_size(id)), fit: size.is_some() });
    match id {
        "clock" => clock::clock(cx, &d.cities),
        "worldclock" => clock::world_clock(cx, &d.cities),
        "calendar" => planning::calendar(cx, d),
        "agenda" => planning::agenda(cx, d),
        "reminders" => planning::reminders(cx, d),
        "tasks" => planning::tasks(cx, d),
        "timer" => planning::timer(cx, d),
        "stopwatch" => planning::stopwatch(cx, d),
        "progress" => planning::progress(cx, d),
        "countdown" => planning::countdown(cx, d),
        "events" => planning::events(cx, d),
        "nextup" => planning::next_up(cx, d),
        "week" => planning::week(cx, d),
        "weather" => telemetry::weather(cx, d),
        "wind" => telemetry::wind(cx, d),
        "air" => telemetry::air(cx, d),
        "sun" => telemetry::sun(cx, d),
        "batteries" => telemetry::batteries(cx, d),
        "system" => telemetry::system(cx, d),
        "storage" => telemetry::storage(cx, d),
        "screen" => telemetry::screen_time(cx, d),
        "screenweek" => telemetry::screen_week(cx, d),
        "network" => telemetry::network(cx, d),
        "volume" => telemetry::volume(cx, d),
        "brightness" => telemetry::brightness(cx, d),
        "toggles" => telemetry::toggles(cx, d),
        "github" => developer::github_pulse(cx, d),
        "githubgraph" => developer::github_graph(cx, d),
        "gitrepo" => developer::git_repo(cx, d),
        "agents" => developer::agents(cx, d),
        "claudetasks" => developer::claude_tasks(cx, d),
        "cursor" => developer::cursor(cx, d),
        "downloads" => developer::downloads(cx, d),
        "clipboard" => developer::clipboard(cx, d),
        "crypto" => developer::crypto(cx, d),
        "news" => developer::news(cx, d),
        "notes" => everyday::notes(cx, d),
        "calculator" => everyday::calculator(cx, d),
        "converter" => everyday::converter(cx, d),
        "search" => everyday::search(cx, d),
        "nowplaying" => everyday::now_playing(cx, d),
        "focusstats" => everyday::focus_stats(cx, d),
        "habits" => everyday::habits(cx, d),
        "water" => everyday::water(cx, d),
        "tip" => everyday::tip(cx, d),
        "quickapps" => everyday::quick_apps(cx, d),
        _ => nothing(),
    }
}
