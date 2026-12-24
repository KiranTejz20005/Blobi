//! What makes the closed notch speak up for a beat, and what keeps it busy: headphones, a network,
//! the battery, a volume key, a download, a recording (the top half of `pages/home.tsx`).
use super::live::{Activity, Download, Kind, Moment, Since};
use crate::data::agents::Completion;
use crate::data::planner::Timer;
use crate::data::system::{headphones, Battery, Privacy};
use crate::data::{now_ms, on_event};
use crate::kit::js::fixed;
use blobi_ui::ui::*;
use serde::Deserialize;
use serde_json::Value;

/// What is already so when Blobi starts is not news: changes count only after this.
const WARM_UP: f64 = 12.0;
/// The battery levels that each get a warning on the way down, lowest first.
const LOW_STEPS: [f64; 2] = [0.1, 0.2];
const BEAT: f64 = 1.6;

#[derive(Clone)]
struct Stage {
    now: State<Option<Moment>>,
    leaves: State<Option<Timeout>>,
    /// Finished agents waiting for the banner in front to go, each to get its own time.
    queue: State<Vec<(Moment, f64)>>,
    warm: State<bool>,
    app: App,
}
/// Banners kept waiting at most; older ones give way.
const QUEUED: usize = 6;
impl Stage {
    fn show(&self, m: Moment, secs: f64) {
        self.now.set(Some(m));
        let me = self.clone();
        let t = self.app.after(secs, move || me.next());
        if let Some(old) = self.leaves.quiet(|l| l.replace(t)) {
            old.cancel();
        }
    }
    /// The next waiting banner, or nothing.
    fn next(&self) {
        let waiting = self.queue.quiet(|q| (!q.is_empty()).then(|| q.remove(0)));
        match waiting {
            Some((m, secs)) => self.show(m, secs),
            None => self.now.set(None),
        }
    }
    /// A finished agent. The same banner coming again (a group of subagents counting up) is shown
    /// in place; another agent's banner waits its turn instead of cutting this one short.
    fn show_agent(&self, m: Moment, secs: f64) {
        let id = m.agent.as_ref().map(|c| c.id.clone());
        let other = self.now.with(|n| n.as_ref().and_then(|n| n.agent.as_ref()).is_some_and(|c| Some(&c.id) != id.as_ref()));
        if !other {
            return self.show(m, secs);
        }
        self.queue.quiet(|q| match q.iter_mut().find(|(w, _)| w.agent.as_ref().map(|c| &c.id) == id.as_ref()) {
            Some(w) => *w = (m, secs),
            None => {
                if q.len() >= QUEUED {
                    q.remove(0);
                }
                q.push((m, secs));
            }
        });
    }
    /// Only what is news.
    fn tell(&self, m: Moment) {
        if self.warm.get() {
            self.show(m, BEAT);
        }
    }
}

/// Calls `tell` with a name that was not there before.
#[track_caller]
fn arrivals(cx: &Cx, names: &[String], tell: impl Fn(String) + 'static) {
    let last = cx.state(Vec::<String>::new);
    let names = names.to_vec();
    cx.effect(names.clone(), move || {
        let new = names.iter().find(|n| last.with(|l| !l.contains(n))).cloned();
        last.quiet(|l| *l = names);
        if let Some(n) = new {
            tell(n);
        }
    });
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Event {
    Brightness {
        level: f64,
    },
    Recording {
        app: Option<String>,
    },
    Build {
        name: Option<String>,
    },
    Notification {
        #[serde(default)]
        app: String,
        #[serde(default)]
        title: String,
        #[serde(default)]
        body: String,
    },
    Download {
        name: String,
        state: String,
        #[serde(default)]
        bytes: f64,
    },
}

/// `closed`: the notch is shut, so there is a bar to say it on. `agents`: sessions are shown at all.
pub fn moments(cx: &Cx, privacy: &Privacy, battery: Battery, timer: &Timer, closed: bool, agents: bool) -> (Option<Moment>, Activity) {
    let cx = &cx.scope("moments");
    let stage = Stage { now: cx.state(|| None), leaves: cx.state(|| None), queue: cx.state(Vec::new), warm: cx.state(|| false), app: cx.app() };
    cx.effect((), {
        let (app, warm) = (cx.app(), stage.warm.clone());
        move || {
            let t = app.after(WARM_UP, move || warm.quiet(|w| *w = true));
            move || t.cancel()
        }
    });

    // Things that last own the bar until they end.
    let activity = cx.state(Activity::default);
    on_event::<Event>(cx, "activity:event", {
        let (stage, activity) = (stage.clone(), activity.clone());
        move |event| {
            let Some(event) = event else { return };
            let news = closed && stage.warm.get();
            let since = |old: &Option<Since>, name: Option<String>| {
                let start = old.as_ref().map_or_else(|| now_ms(&stage.app), |s| s.since);
                name.filter(|n| !n.is_empty()).map(|name| Since { name, since: start })
            };
            match event {
                Event::Brightness { level } if news => stage.show(Moment::new(Kind::Brightness, "Brightness").level(level), BEAT),
                Event::Brightness { .. } => {}
                Event::Recording { app } => activity.update(|a| a.recording = since(&a.recording, app)),
                Event::Build { name } => activity.update(|a| a.build = since(&a.build, name)),
                Event::Notification { app, title, body } => {
                    if news && !(title.is_empty() && body.is_empty()) {
                        let name = if title.is_empty() { app.clone() } else { title };
                        stage.show(Moment { app: Some(app), body: Some(body), ..Moment::new(Kind::Notification, name) }, 4.5);
                    }
                }
                Event::Download { name, state, bytes } if state == "active" => activity.update(|a| a.download = Some(Download { name, bytes })),
                Event::Download { name, .. } => {
                    activity.update(|a| a.download = None);
                    if news {
                        stage.show(Moment::new(Kind::DownloadDone, name), BEAT);
                    }
                }
            }
        }
    });

    // Just connected: headphones, a network, a Bluetooth device.
    let charge = |name: &str| privacy.bluetooth.iter().find(|d| d.name == name).and_then(|d| d.battery).map(|b| b / 100.0);
    let pair = headphones(cx);
    let told = cx.state(|| f64::NEG_INFINITY);
    cx.effect(pair.clone(), {
        let (stage, told) = (stage.clone(), told.clone());
        let level = pair.as_deref().and_then(charge);
        move || {
            if let Some(name) = pair {
                told.quiet(|t| *t = stage.app.seconds());
                stage.show(Moment::new(Kind::Headphones, name).level(level), BEAT);
            }
        }
    });
    let wifi: Vec<String> = privacy.wifi.iter().map(|w| w.name.clone()).filter(|n| !n.is_empty()).collect();
    arrivals(&cx.scope("wifi"), &wifi, {
        let stage = stage.clone();
        move |name| stage.tell(Moment::new(Kind::Wifi, name))
    });
    let devices: Vec<String> = privacy.bluetooth.iter().map(|d| d.name.clone()).collect();
    arrivals(&cx.scope("bluetooth"), &devices, {
        let stage = stage.clone();
        let levels: Vec<(String, Option<f64>)> = devices.iter().map(|n| (n.clone(), charge(n))).collect();
        move |name| {
            let level = levels.iter().find(|l| l.0 == name).and_then(|l| l.1);
            // Headphones had their moment just now: one is enough, unless this one brings the
            // charge, which that one could not know.
            if level.is_some() || stage.app.seconds() - told.get() >= 30.0 {
                stage.tell(Moment::new(Kind::Bluetooth, name).level(level));
            }
        }
    });
    // An app taking the microphone or camera: its name, in the dot's colour.
    for (what, kind, apps) in [("Microphone", Kind::Mic, &privacy.mic_apps), ("Camera", Kind::Camera, &privacy.camera_apps)] {
        let stage = stage.clone();
        arrivals(&cx.scope(what), apps, move |name| stage.tell(Moment::new(kind, name).detail(what)));
    }

    // Unplugging and plugging in each get a moment with the charge. A desktop never changes state,
    // so it never says anything.
    let plugged = cx.state(|| None::<bool>);
    cx.effect((battery.supported, battery.charging), {
        let stage = stage.clone();
        move || {
            if battery.supported && plugged.quiet(|p| p.replace(battery.charging)).is_some_and(|was| was != battery.charging) {
                let (kind, name) = if battery.charging { (Kind::Charging, "Charging") } else { (Kind::Battery, "On Battery") };
                stage.show(Moment::new(kind, name).level(battery.level), BEAT);
            }
        }
    });
    // Running low gets one at each step down, and being full gets one for each time it is plugged in.
    let (warned, full) = (cx.state(|| 1.0), cx.state(|| false));
    cx.effect((battery.supported, battery.charging, battery.level.to_bits()), {
        let stage = stage.clone();
        move || {
            if !battery.supported {
                return;
            }
            if battery.charging {
                warned.quiet(|w| *w = 1.0);
                if battery.level >= 0.995 && stage.warm.get() && !full.quiet(|f| std::mem::replace(f, true)) {
                    stage.show(Moment::new(Kind::Full, "Full Battery").level(1.0), BEAT);
                }
                return;
            }
            full.quiet(|f| *f = false);
            if let Some(step) = LOW_STEPS.into_iter().find(|s| battery.level <= *s && warned.get() > *s) {
                warned.quiet(|w| *w = step);
                stage.show(Moment::new(Kind::Battery, "Low Battery").level(battery.level), BEAT);
            }
        }
    });

    // A focus session starting or ending says so, the way a Focus turning on does. A pause does not.
    let (runs, ended) = (timer.running(), timer.finished() || timer.remaining_ms() == 0.0);
    let ran = cx.state(|| false);
    cx.effect((runs, ended), {
        let stage = stage.clone();
        move || {
            let was = ran.quiet(|r| std::mem::replace(r, runs));
            if closed && runs && !was {
                stage.tell(Moment::new(Kind::Focus, "Focus").detail("On"));
            } else if closed && !runs && was && ended {
                stage.tell(Moment::new(Kind::FocusOff, "Focus"));
            }
        }
    });

    // The closed bar answers a volume key or a mute with the level, as the Island does.
    let heard = cx.state(|| None::<(f64, bool)>);
    if closed {
        let cx = &cx.scope("volume");
        let ask = {
            let stage = stage.clone();
            move || {
                let (stage2, heard) = (stage.clone(), heard.clone());
                stage.app.ask("volume:get", Vec::new(), move |v: Value| {
                    let Some(level) = v["level"].as_f64() else { return };
                    let muted = v["muted"] == true;
                    let changed = heard.quiet(|h| h.replace((level, muted))).is_some_and(|(l, m)| (level - l).abs() > 0.004 || muted != m);
                    if changed {
                        let m = Moment::new(Kind::Volume, "Volume").level(level);
                        stage2.tell(if muted { m.detail("muted") } else { m });
                    }
                });
            }
        };
        cx.effect((), {
            let ask = ask.clone();
            move || ask()
        });
        cx.interval((), 1.2, ask);
    }

    // A coding agent, or its subagents, finished. A group of subagents comes again with the same id
    // and a larger count: the banner stays and counts up, and its time starts again.
    on_event::<Completion>(cx, "agents:completed", {
        let stage = stage.clone();
        move |done| {
            if let Some(done) = done.filter(|_| closed && agents) {
                let secs = done.seconds();
                stage.show_agent(Moment::agent(done), secs);
            }
        }
    });

    // An update that has downloaded and is waiting for a restart.
    cx.on("update:state", {
        let stage = stage.clone();
        move |args| {
            if closed && args[0]["status"] == "ready" {
                let next = args[0]["next"].as_str().map_or("Ready".into(), |v| format!("v{v}"));
                stage.show(Moment::new(Kind::Update, "Update").detail(next), BEAT);
            }
        }
    });
    // A file that came from the phone, or reached it.
    cx.on("phone:file-received", {
        let stage = stage.clone();
        move |args| {
            let item = &args[0];
            let Some(name) = item["name"].as_str().filter(|n| !n.is_empty()) else { return };
            let way = if item["sender"] == "laptop" { "sent" } else { "received" };
            let m = Moment::new(Kind::FileReceived, name).detail(transfer_size(item["size"].as_f64().unwrap_or_default()));
            stage.show(Moment { app: Some(way.into()), body: item["filePath"].as_str().map(String::from), ..m }, 5.5);
        }
    });
    (stage.now.get(), activity.get())
}

fn transfer_size(bytes: f64) -> String {
    const K: f64 = 1024.0;
    match bytes {
        b if b <= 0.0 => "0 B".into(),
        b if b < K => format!("{b} B"),
        b if b < K * K => format!("{} KB", fixed(b / K, 1)),
        b if b < K * K * K => format!("{} MB", fixed(b / (K * K), 1)),
        b => format!("{} GB", fixed(b / (K * K * K), 2)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sizes_of_files_from_the_phone() {
        assert_eq!([0.0, 900.0, 2048.0, 3_480_000.0, 1_290_000_000.0].map(transfer_size), ["0 B", "900 B", "2.0 KB", "3.3 MB", "1.20 GB"]);
    }

    #[test]
    fn events_are_read_as_they_are_sent() {
        let read = |v| serde_json::from_value::<Event>(v);
        assert!(matches!(read(json!({ "kind": "recording", "app": null })), Ok(Event::Recording { app: None })));
        assert!(matches!(read(json!({ "kind": "download", "name": "a.zip", "state": "active", "bytes": 5 })), Ok(Event::Download { bytes, .. }) if bytes == 5.0));
        assert!(matches!(read(json!({ "kind": "notification", "app": "Slack", "title": "Maya", "body": "hi" })), Ok(Event::Notification { .. })));
    }
}
