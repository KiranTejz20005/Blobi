//! The machine: battery, radios, load, screen time, apps, the user's photo, the clipboard.
use super::{on_event, on_store_change, poll, read, watched};
use blobi_ui::ui::{App, Cx, State};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(default)]
pub struct Battery {
    /// 0 to 1.
    pub level: f64,
    pub charging: bool,
    pub supported: bool,
}
impl Default for Battery {
    fn default() -> Battery {
        Battery { level: 1.0, charging: false, supported: false }
    }
}
/// `useBattery`
pub fn battery(cx: &Cx) -> Battery {
    watched::<Battery>(cx, "battery:get", "battery:state").get().unwrap_or_default()
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct BluetoothDevice {
    pub name: String,
    /// Percent, for devices that report it.
    pub battery: Option<f64>,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Wifi {
    pub name: String,
    pub signal: f64,
}
/// Microphone and camera in use, Wi-Fi and Bluetooth: the edge of the closed bar.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Privacy {
    pub mic: bool,
    pub camera: bool,
    pub mic_apps: Vec<String>,
    pub camera_apps: Vec<String>,
    pub wifi: Option<Wifi>,
    pub bluetooth: Vec<BluetoothDevice>,
}
/// `usePrivacy`
pub fn privacy(cx: &Cx) -> Privacy {
    watched::<Privacy>(cx, "privacy:get", "privacy:state").get().unwrap_or_default()
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Usage {
    /// Shares, 0 to 1.
    pub cpu: f64,
    pub memory: f64,
    /// Percent, once the counter has answered.
    pub gpu: Option<f64>,
    /// CPU over the last minute, oldest first.
    pub cpu_history: Vec<f64>,
}
/// `useUsage`: asked every two seconds while shown. Asking is what keeps the sampler running.
pub fn usage(cx: &Cx, enabled: bool) -> Option<Usage> {
    let cx = &cx.scope("usage");
    let kept = cx.state(|| None::<Usage>);
    if enabled {
        if let Some(u) = poll::<Usage>(cx, "usage:get", Some(2.0)).get() {
            kept.quiet(|k| *k = Some(u));
        }
    }
    kept.get()
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct ScreenTime {
    /// Always true: Blobi counts it itself.
    pub installed: bool,
    /// Today's screen time.
    pub ms: Option<f64>,
}
/// `useScreenTime`: read once, and every minute while `live`.
pub fn screen_time(cx: &Cx, live: bool) -> ScreenTime {
    let cx = &cx.scope("screen time");
    let state = cx.state(|| ScreenTime { installed: true, ms: None });
    let ask = {
        let (state, app) = (state.clone(), cx.app());
        move || {
            let state = state.clone();
            app.ask("screentime:get", Vec::new(), move |v| {
                if let Some(v) = read(&v) {
                    state.set(v);
                }
            });
        }
    };
    cx.effect(live, {
        let ask = ask.clone();
        move || ask()
    });
    if live {
        cx.scope("again").interval((), 60.0, ask);
    }
    state.get()
}
/// "3h 44m", or "12m" under an hour.
pub fn format_screen_time(ms: f64) -> String {
    let minutes = (ms / 60_000.0).floor() as i64;
    let h = minutes.div_euclid(60);
    if h != 0 {
        format!("{h}h {}m", minutes % 60)
    } else {
        format!("{minutes}m")
    }
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct DayTime {
    pub date: String,
    pub ms: f64,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppTime {
    pub name: String,
    pub ms: f64,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct ScreenReport {
    /// The last seven days, oldest first.
    pub week: Vec<DayTime>,
    /// Today's busiest apps.
    pub apps: Vec<AppTime>,
    pub tracking: bool,
    /// The app used most in those days.
    #[serde(rename = "weekTop")]
    pub week_top: Option<AppTime>,
}
/// `useScreenReport`
pub fn screen_report(cx: &Cx) -> Option<ScreenReport> {
    poll::<ScreenReport>(cx, "screentime:report", Some(30.0)).get()
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct TopApp {
    pub id: String,
    pub name: String,
    /// A data URL.
    pub icon: Option<String>,
}
/// `useTopApps`: the apps used most, asked for once while enabled.
pub fn top_apps(cx: &Cx, enabled: bool) -> Option<Vec<TopApp>> {
    let cx = &cx.scope("top apps");
    let state = cx.state(|| None::<Vec<TopApp>>);
    cx.effect(enabled, {
        let (state, app) = (state.clone(), cx.app());
        move || {
            if enabled {
                app.ask("apps:top", Vec::new(), move |v| state.put(Some(read(&v).unwrap_or_default())));
            }
        }
    });
    state.get()
}
/// `useAllApps`: every installed app by name.
pub fn all_apps(cx: &Cx) -> Option<Vec<TopApp>> {
    poll::<Vec<TopApp>>(cx, "apps:all", None).get()
}
/// `useAppInfo`: names and icons for these ids.
pub fn app_info(cx: &Cx, ids: &[String]) -> Vec<TopApp> {
    let cx = &cx.scope("app info");
    let state = cx.state(Vec::<TopApp>::new);
    let turn = cx.state(|| 0u32);
    let ids = ids.to_vec();
    cx.effect(ids.clone(), {
        let (state, app) = (state.clone(), cx.app());
        move || {
            turn.quiet(|t| *t += 1);
            let now = turn.get();
            let wait = if ids.is_empty() {
                state.put(Vec::new());
                None
            } else {
                // A short wait, so typing in the picker does not ask on every key.
                let ask = app.clone();
                Some(app.after(0.12, move || {
                    ask.ask("apps:describe", vec![json!(ids)], move |v| {
                        if let Some(v) = read(&v).filter(|_| turn.get() == now) {
                            state.put(v);
                        }
                    })
                }))
            };
            move || {
                if let Some(w) = wait {
                    w.cancel()
                }
            }
        }
    });
    state.get()
}
pub fn launch_app(app: &App, id: &str) {
    app.invoke("apps:launch", vec![json!(id)]);
}

/// `usePhoto`: the user's own photo as a data URL.
#[derive(Clone)]
pub struct Photo {
    url: State<Option<String>>,
    app: App,
}
impl Photo {
    pub fn get(&self) -> Option<String> {
        self.url.get()
    }
    /// Asks for a new one; `then` hears whether one was picked.
    pub fn pick(&self, then: impl FnOnce(bool) + 'static) {
        let url = self.url.clone();
        self.app.ask("photo:pick", Vec::new(), move |v| {
            let picked = read::<String>(&v).filter(|p| !p.is_empty());
            let any = picked.is_some();
            if any {
                url.put(picked);
            }
            then(any);
        });
    }
}
pub fn photo(cx: &Cx) -> Photo {
    let cx = &cx.scope("photo");
    let url = cx.state(|| None::<String>);
    cx.effect((), {
        let (url, app) = (url.clone(), cx.app());
        move || app.ask("store:get", vec![json!("photo")], move |v| url.put(read(&v)))
    });
    on_store_change(cx, "photo", {
        let url = url.clone();
        move |v| url.put(read(v))
    });
    Photo { url, app: cx.app() }
}

/// `useHeadphones`: the name of a pair that just connected, for a moment. The app says when.
pub fn headphones(cx: &Cx) -> Option<String> {
    const SHOW: f64 = 1.4;
    let cx = &cx.scope("headphones");
    let state = cx.state(|| None::<String>);
    let turn = cx.state(|| 0u32);
    let app = cx.app();
    on_event::<String>(cx, "headphones:connected", {
        let state = state.clone();
        move |name| {
            let Some(name) = name else { return };
            state.put(Some(name));
            turn.quiet(|t| *t += 1);
            let (now, turn, state) = (turn.get(), turn.clone(), state.clone());
            app.after(SHOW, move || {
                if turn.get() == now {
                    state.put(None);
                }
            });
        }
    });
    state.get()
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct ClipboardEntry {
    pub id: String,
    pub text: String,
    pub pinned: bool,
    pub at: i64,
}
/// `useClipboardHistory`
#[derive(Clone)]
pub struct Clipboard {
    items: State<Vec<ClipboardEntry>>,
    app: App,
}
impl Clipboard {
    pub fn items(&self) -> Vec<ClipboardEntry> {
        self.items.get()
    }
    pub fn refresh(&self) {
        let items = self.items.clone();
        self.app.ask("clipboard:list", Vec::new(), move |v| {
            if let Some(v) = read(&v) {
                items.set(v);
            }
        });
    }
    fn act(&self, channel: &str, id: Option<&str>) {
        let me = self.clone();
        self.app.ask(channel, id.map(|i| json!(i)).into_iter().collect(), move |_| me.refresh());
    }
    pub fn copy(&self, id: &str) {
        self.act("clipboard:copy", Some(id));
    }
    pub fn pin(&self, id: &str) {
        self.act("clipboard:pin", Some(id));
    }
    pub fn remove(&self, id: &str) {
        self.act("clipboard:delete", Some(id));
    }
    pub fn clear(&self) {
        self.act("clipboard:clear", None);
    }
}
pub fn clipboard(cx: &Cx) -> Clipboard {
    let cx = &cx.scope("clipboard");
    let c = Clipboard { items: cx.state(Vec::new), app: cx.app() };
    cx.effect((), {
        let c = c.clone();
        move || c.refresh()
    });
    cx.on("clipboard:updated", {
        let c = c.clone();
        move |_| c.refresh()
    });
    c
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Limit {
    pub label: String,
    /// Percent.
    pub used: f64,
    pub resets_at: Option<String>,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct ProviderLimits {
    pub name: String,
    pub limits: Vec<Limit>,
    /// `expired` or `unavailable`.
    pub error: Option<String>,
    /// When the reading was taken, in ms.
    pub at: Option<f64>,
    /// An older reading, shown because the last check failed or was held back.
    pub stale: bool,
}
impl ProviderLimits {
    /// "as of 12m ago" for an older reading; None for a fresh one.
    pub fn age(&self, now_ms: i64) -> Option<String> {
        let at = self.at.filter(|_| self.stale)?;
        let minutes = ((now_ms as f64 - at) / 60_000.0).floor().max(1.0) as i64;
        Some(match minutes {
            m if m < 60 => format!("as of {m}m ago"),
            m if m < 48 * 60 => format!("as of {}h ago", m / 60),
            m => format!("as of {}d ago", m / (24 * 60)),
        })
    }
}
/// How many AI tools the glance can show at once: pick any two.
pub const MAX_AI_PROVIDERS: usize = 2;
/// `limitKey`: a stable key for each limit, for the setting that hides it: "Claude-SESSION".
pub fn limit_key(provider: &str, label: &str) -> String {
    if label.is_empty() {
        provider.into()
    } else {
        format!("{provider}-{label}")
    }
}
/// `limitProvider`: the tool a limit's key belongs to.
pub fn limit_provider(key: &str) -> &str {
    ["-SESSION", "-WEEK", "-MONTH"].iter().find_map(|end| key.strip_suffix(end)).unwrap_or(key)
}
/// `limitChoices`: every limit that can be switched on or off, as its key and a short name.
pub fn limit_choices(providers: &[ProviderLimits]) -> Vec<(String, String)> {
    let short = |label: &str| match label {
        "SESSION" => "5H".to_string(),
        "WEEK" => "7D".into(),
        "MONTH" => "30D".into(),
        l => l.into(),
    };
    let each = |p: &ProviderLimits| match p.error {
        Some(_) => vec![(p.name.clone(), p.name.clone())],
        None => p.limits.iter().map(|l| (limit_key(&p.name, &l.label), format!("{} {}", p.name, short(&l.label)))).collect(),
    };
    providers.iter().flat_map(each).collect()
}
/// `visibleLimits`: the tools with hidden limits taken out, and emptied tools dropped.
pub fn visible_limits(providers: &[ProviderLimits], hidden: &[String]) -> Vec<ProviderLimits> {
    let shown = |provider: &str, label: &str| !hidden.contains(&limit_key(provider, label));
    let each = |p: &ProviderLimits| {
        let mut p = p.clone();
        p.limits.retain(|l| shown(&p.name, &l.label));
        let any = if p.error.is_some() { shown(&p.name, "") } else { !p.limits.is_empty() };
        any.then_some(p)
    };
    providers.iter().filter_map(each).collect()
}
/// Bumped to have every poller of the AI limits check again at once.
fn limit_checks(cx: &Cx) -> State<u32> {
    cx.store("ai limits: check now", || 0)
}
/// The last of those checks that was answered.
fn limit_answers(cx: &Cx) -> State<u32> {
    cx.store("ai limits: checked", || 0)
}
/// Whether an answer to `refresh_ai_limits` is still awaited.
pub fn checking_ai_limits(cx: &Cx) -> bool {
    limit_answers(cx).get() < limit_checks(cx).get()
}
/// `refreshAiLimits`: a function that checks the limits again right away, past any back-off.
pub fn refresh_ai_limits(cx: &Cx) -> impl Fn() + Clone + 'static {
    let checks = limit_checks(cx);
    move || checks.update(|c| *c += 1)
}
/// `useAiLimits`: plan limits for every signed-in AI tool. Disabled, it makes no requests at all.
pub fn ai_limits(cx: &Cx, enabled: bool) -> Option<Vec<ProviderLimits>> {
    let checks = limit_checks(cx).get();
    let answered = limit_answers(cx);
    let cx = &cx.scope("ai limits");
    let state = cx.state(|| None::<Vec<ProviderLimits>>);
    let first = cx.state(|| checks);
    let ask = {
        let (state, app, answered) = (state.clone(), cx.app(), answered.clone());
        move |force: bool| {
            let (state, answered) = (state.clone(), answered.clone());
            app.ask("ai:limits", vec![json!(force)], move |v| {
                state.put(Some(read(&v).unwrap_or_default()));
                if force {
                    answered.set(checks);
                }
            });
        }
    };
    cx.effect((enabled, checks), {
        let ask = ask.clone();
        move || {
            if enabled {
                ask(first.quiet(|f| std::mem::replace(f, checks)) != checks);
            } else {
                answered.set(checks);
            }
        }
    });
    if enabled {
        // Limits move over minutes, and these are the providers' servers: the app reuses a reading
        // under 20 s old and backs off a tool that fails.
        cx.scope("again").interval((), 60.0, move || ask(false));
    }
    state.get()
}
/// "resets in 2h 14m", "resets in 26d 1h".
pub fn format_reset(resets_at: Option<&str>, now_ms: i64) -> String {
    let Some(at) = resets_at.and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok()) else { return String::new() };
    let minutes = crate::kit::js::round((at.timestamp_millis() - now_ms) as f64 / 60_000.0).max(0.0) as i64;
    let hours = minutes / 60;
    if minutes < 60 {
        format!("resets in {minutes}m")
    } else if hours < 24 {
        format!("resets in {hours}h {}m", minutes % 60)
    } else {
        format!("resets in {}d {}h", hours / 24, hours % 24)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_older_reading_says_how_old() {
        let p = |stale: bool| ProviderLimits { at: Some(0.0), stale, ..Default::default() };
        assert_eq!(p(false).age(3_600_000), None);
        assert_eq!(p(true).age(10_000).as_deref(), Some("as of 1m ago"));
        assert_eq!(p(true).age(12 * 60_000).as_deref(), Some("as of 12m ago"));
        assert_eq!(p(true).age(3 * 3_600_000).as_deref(), Some("as of 3h ago"));
        assert_eq!(p(true).age(72 * 3_600_000).as_deref(), Some("as of 3d ago"));
    }

    #[test]
    fn hidden_limits_go_and_a_failed_tool_counts_as_one() {
        let limit = |label: &str| Limit { label: label.into(), ..Default::default() };
        let all = [
            ProviderLimits { name: "Claude".into(), limits: vec![limit("SESSION"), limit("WEEK")], error: None, ..Default::default() },
            ProviderLimits { name: "Codex".into(), limits: vec![limit("DAY")], error: None, ..Default::default() },
            ProviderLimits { name: "Cursor".into(), limits: vec![], error: Some("expired".into()), ..Default::default() },
        ];
        let names: Vec<_> = limit_choices(&all).into_iter().map(|c| c.1).collect();
        assert_eq!(names, ["Claude 5H", "Claude 7D", "Codex DAY", "Cursor"]);
        let seen = visible_limits(&all, &["Claude-WEEK".into(), "Codex-DAY".into()]);
        assert_eq!((seen.len(), seen[0].limits.len(), &*seen[1].name), (2, 1, "Cursor"));
        assert_eq!([limit_provider("Claude-SESSION"), limit_provider("Cursor")], ["Claude", "Cursor"]);
    }

    #[test]
    fn times_read_as_before() {
        assert_eq!([format_screen_time(720_000.0), format_screen_time(13_440_000.0)], ["12m", "3h 44m"]);
        let now = chrono::DateTime::parse_from_rfc3339("2026-11-17T04:00:00Z").unwrap().timestamp_millis();
        assert_eq!(format_reset(Some("2026-11-17T06:14:00Z"), now), "resets in 2h 14m");
        assert_eq!(format_reset(Some("2026-12-13T05:00:00.000Z"), now), "resets in 26d 1h");
        assert_eq!(format_reset(None, now), "");
    }
}
