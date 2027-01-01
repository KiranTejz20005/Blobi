//! What the closed notch can be busy with: moments that pass, things that last, and how they share
//! the bar and the circles beside it.
use crate::data::agents::{active, Completion, Session};
use crate::data::media::NowPlaying;
use crate::data::planner::Timer;
use crate::kit::js::fixed;

/// Something that just happened, for the bar to show for a beat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Headphones,
    Wifi,
    Bluetooth,
    Mic,
    Camera,
    Battery,
    Charging,
    Focus,
    FocusOff,
    Volume,
    Brightness,
    DownloadDone,
    Notification,
    Full,
    Update,
    FileReceived,
    /// A coding agent finished its turn.
    AgentDone,
    /// One or more of an agent's subagents finished.
    SubagentsDone,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    pub kind: Kind,
    pub name: String,
    /// A word for the right edge, where the kind has no gauge.
    pub detail: Option<String>,
    /// The charge, 0 to 1, for a device or the PC: a ring or a battery.
    pub level: Option<f64>,
    /// For a notification: the sending app and the message's second line.
    pub app: Option<String>,
    pub body: Option<String>,
    /// For an agent finishing: who, what, and how many.
    pub agent: Option<Completion>,
}
impl Moment {
    pub fn new(kind: Kind, name: impl Into<String>) -> Moment {
        Moment { kind, name: name.into(), detail: None, level: None, app: None, body: None, agent: None }
    }
    pub fn agent(c: Completion) -> Moment {
        let kind = if c.subagents() { Kind::SubagentsDone } else { Kind::AgentDone };
        Moment { body: c.subtitle.clone(), agent: Some(c.clone()), ..Moment::new(kind, c.title) }
    }
    pub fn level(self, level: impl Into<Option<f64>>) -> Moment {
        Moment { level: level.into(), ..self }
    }
    pub fn detail(self, detail: impl Into<String>) -> Moment {
        Moment { detail: Some(detail.into()), ..self }
    }
}

/// Something under way: its name, and when it was first seen.
#[derive(Clone, Debug, PartialEq)]
pub struct Since {
    pub name: String,
    pub since: i64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Download {
    pub name: String,
    pub bytes: f64,
}
/// Things that stay on the bar for as long as they last, unlike a moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Activity {
    /// The screen recorder that is running.
    pub recording: Option<Since>,
    pub build: Option<Since>,
    pub download: Option<Download>,
}

/// What can be running, most urgent first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Live {
    Recording,
    Build,
    Download,
    Focus,
    Agents,
}

/// The notch splits as the Island does: it keeps one thing, and a second running thing gets its own
/// circle beside it. Agents always have a circle of their own. (main, side)
pub fn split(playing: Option<&NowPlaying>, timer: &Timer, activity: &Activity) -> (Option<Live>, Option<Live>) {
    split_of(playing.is_some_and(|m| m.is_playing), timer.active(), timer.finished() && !timer.running(), activity)
}
fn split_of(music: bool, focus: bool, finished: bool, a: &Activity) -> (Option<Live>, Option<Live>) {
    let on = [(a.recording.is_some(), Live::Recording), (a.build.is_some(), Live::Build), (a.download.is_some(), Live::Download), (focus, Live::Focus)];
    let mut live = on.into_iter().filter(|l| l.0).map(|l| l.1);
    // Music keeps the bar.
    let main = if music { None } else { live.next() };
    let side = live.next();
    // A finished session wants an answer (again, or done): it holds the circle until it gets one.
    (main, if finished { Some(Live::Focus) } else { side })
}

/// What the wheel can bring up on the closed bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Peek {
    Music,
    Focus,
    Recording,
    Build,
    Download,
    /// The calendar's next event.
    Event,
    Agents,
}
/// Which of them there are right now, always in the same order.
pub fn peeks(playing: Option<&NowPlaying>, timer: &Timer, activity: &Activity, event: bool, agents: &[Session]) -> Vec<Peek> {
    peeks_of(playing.is_some_and(|m| m.is_playing), timer.active(), activity, event, active(agents))
}
fn peeks_of(music: bool, focus: bool, activity: &Activity, event: bool, agents: bool) -> Vec<Peek> {
    [
        (music, Peek::Music),
        (focus, Peek::Focus),
        (activity.recording.is_some(), Peek::Recording),
        (activity.build.is_some(), Peek::Build),
        (activity.download.is_some(), Peek::Download),
        // Before the agents, which have a circle of their own.
        (event, Peek::Event),
        (agents, Peek::Agents),
    ]
    .into_iter()
    .filter(|p| p.0)
    .map(|p| p.1)
    .collect()
}

/// What a build is called, from the program that was seen building.
pub fn build_name(raw: &str) -> String {
    let name = raw.trim();
    let low = name.to_lowercase();
    let has = |any: &[&str]| any.iter().any(|w| low.contains(w));
    match () {
        _ if raw.is_empty() => "Project Build",
        _ if low.strip_prefix("node").is_some_and(|rest| matches!(rest.trim_start(), "" | "build")) => "Next.js App",
        _ if has(&["cargo"]) => "Cargo Project",
        _ if has(&["dotnet", "msbuild", "solution"]) => "Solution Build",
        _ if has(&["vite"]) => "Vite App",
        _ if has(&["webpack"]) => "Web Bundle",
        _ if has(&["electron"]) => "Desktop Package",
        _ => name,
    }
    .into()
}

fn minutes(total: i64) -> String {
    format!("{}:{:02}", total / 60, total % 60)
}
/// "4:07" to go, seconds rounded up.
pub fn countdown(ms: f64) -> String {
    minutes((ms / 1000.0).ceil() as i64)
}
/// "4:07" so far.
pub fn elapsed(since: i64, now: i64) -> String {
    minutes(((now - since).div_euclid(1000)).max(0))
}
pub fn megabytes(bytes: f64) -> String {
    if bytes >= 1e9 {
        format!("{} GB", fixed(bytes / 1e9, 1))
    } else {
        small_megabytes(bytes)
    }
}
/// The circle's card never says GB.
pub fn small_megabytes(bytes: f64) -> String {
    format!("{} MB", fixed((bytes / 1e6).max(0.1), 1))
}

/// Up to two letters for a sender with no picture.
pub fn initials(name: &str) -> String {
    let s: String = name.split_whitespace().take(2).filter_map(|w| w.chars().next()).flat_map(char::to_uppercase).collect();
    if s.is_empty() {
        "•".into()
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_things_share_the_bar_and_a_circle() {
        let since = |n: &str| Some(Since { name: n.into(), since: 0 });
        let none = Activity::default();
        let busy = Activity { recording: since("OBS"), build: since("cargo"), download: None };
        assert_eq!(split_of(false, false, false, &none), (None, None));
        assert_eq!(split_of(false, true, false, &none), (Some(Live::Focus), None));
        assert_eq!(split_of(true, true, false, &none), (None, Some(Live::Focus)));
        assert_eq!(split_of(false, true, false, &busy), (Some(Live::Recording), Some(Live::Build)));
        assert_eq!(split_of(false, false, true, &busy), (Some(Live::Recording), Some(Live::Focus)));
    }

    #[test]
    fn the_wheel_finds_the_next_event_after_what_is_running() {
        let busy = Activity { download: Some(Download { name: "a.zip".into(), bytes: 1.0 }), ..Default::default() };
        assert_eq!(peeks_of(false, false, &busy, true, true), [Peek::Download, Peek::Event, Peek::Agents]);
        assert_eq!(peeks_of(false, false, &Activity::default(), false, true), [Peek::Agents]);
    }

    #[test]
    fn names_and_amounts_read_as_before() {
        assert_eq!(["node", "Node build", "nodemon", "cargo test", "MSBuild", " vite ", ""].map(build_name), ["Next.js App", "Next.js App", "nodemon", "Cargo Project", "Solution Build", "Vite App", "Project Build"]);
        assert_eq!([megabytes(1000.0), megabytes(52_340_000.0), megabytes(2.5e9)], ["0.1 MB", "52.3 MB", "2.5 GB"]);
        assert_eq!((countdown(61_001.0), elapsed(0, 61_999), elapsed(5, 0)), ("1:02".into(), "1:01".into(), "0:00".into()));
        assert_eq!([initials("Maya"), initials("ada  king noel"), initials(" ")], ["M", "AK", "•"]);
    }
}
