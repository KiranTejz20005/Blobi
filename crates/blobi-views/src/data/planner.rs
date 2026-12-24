//! Things to do and time to do them in: tasks, reminders, notes, habits, the timer, the stopwatch
//! and the log of focus sessions.
use super::{new_id, now_ms, on_store_change, read, save, stored};
use crate::kit::js::pad2;
use crate::kit::time::{at_wall, day_start, local, same_day, time12, When, DAY_MS};
use blobi_ui::ui::{App, Cx, State};
use chrono::{Datelike, Days, NaiveDate, Timelike};
use serde::{Deserialize, Serialize};
use serde_json::json;

// ---- tasks

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Task {
    pub id: String,
    pub label: String,
    pub done: bool,
}
/// `useTasks`: the one copy of the list. It is not saved before it has been read.
#[derive(Clone)]
pub struct Tasks(super::Stored<Vec<Task>>);
impl Tasks {
    pub fn all(&self) -> Vec<Task> {
        self.0.get()
    }
    pub fn change(&self, f: impl FnOnce(&mut Vec<Task>)) {
        if self.0.loaded() {
            self.0.update(f);
        }
    }
    pub fn add(&self, label: &str) {
        let label = label.trim().to_string();
        if !label.is_empty() {
            self.change(|t| t.push(Task { id: new_id(), label, done: false }));
        }
    }
    pub fn toggle(&self, id: &str) {
        self.change(|t| t.iter_mut().filter(|t| t.id == id).for_each(|t| t.done = !t.done));
    }
    pub fn remove(&self, id: &str) {
        self.change(|t| t.retain(|t| t.id != id));
    }
}
pub fn tasks(cx: &Cx) -> Tasks {
    Tasks(stored(cx, "todos", Vec::new))
}

// ---- reminders

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Reminder {
    pub id: String,
    /// Milliseconds.
    pub at: f64,
    pub message: String,
}
/// `useReminders`: one stays in the list until it is dismissed or put off, so one that came due
/// while the app was closed is still waiting when it opens.
#[derive(Clone)]
pub struct Reminders {
    list: super::Stored<Vec<Reminder>>,
    app: App,
}
impl Reminders {
    /// Soonest first.
    pub fn all(&self) -> Vec<Reminder> {
        let mut all = self.list.get();
        all.sort_by(|a, b| a.at.total_cmp(&b.at));
        all
    }
    /// The earliest one whose time has come.
    pub fn due(&self) -> Option<Reminder> {
        let now = now_ms(&self.app) as f64;
        self.all().into_iter().find(|r| r.at <= now)
    }
    fn change(&self, f: impl FnOnce(&mut Vec<Reminder>)) {
        if self.list.loaded() {
            self.list.update(f);
        }
    }
    pub fn add(&self, at: i64, message: &str) {
        self.change(|l| l.push(Reminder { id: new_id(), at: at as f64, message: message.trim().into() }));
    }
    pub fn remove(&self, id: &str) {
        self.change(|l| l.retain(|r| r.id != id));
    }
    pub fn snooze(&self, id: &str, minutes: u32) {
        let at = now_ms(&self.app) as f64 + minutes as f64 * 60_000.0;
        self.change(|l| l.iter_mut().filter(|r| r.id == id).for_each(|r| r.at = at));
    }
}
pub fn reminders(cx: &Cx) -> Reminders {
    let cx = &cx.scope("reminders");
    let r = Reminders { list: stored(cx, "reminders", Vec::new), app: cx.app() };
    let now = now_ms(&r.app) as f64;
    // Wakes when the next one is due rather than looking again and again. The time is looked at
    // afresh now and then too: a timer does not count the time the PC slept.
    let next = r.list.get().iter().map(|r| r.at).filter(|at| *at > now).fold(f64::INFINITY, f64::min);
    let turn = cx.state(|| 0u32);
    cx.effect((next.to_bits(), turn.get()), {
        let app = r.app.clone();
        move || {
            let timer = next.is_finite().then(|| {
                let wait = ((next - now_ms(&app) as f64 + 50.0) / 1000.0).clamp(0.0, 60.0);
                app.after(wait, move || turn.update(|t| *t = t.wrapping_add(1)))
            });
            move || {
                if let Some(t) = timer {
                    t.cancel()
                }
            }
        }
    });
    r
}

/// `nextAt`: "14:30", a time field's value, as the next time the clock shows it.
pub fn next_at(hhmm: &str, from: &When) -> Option<i64> {
    let (h, m) = hhmm.split_once(':')?;
    let wall = |d: NaiveDate| Some(at_wall(d.and_hms_opt(h.parse().ok()?, m.parse().ok()?, 0)?).timestamp_millis());
    let today = wall(from.date_naive())?;
    if today <= from.timestamp_millis() {
        wall(from.date_naive() + Days::new(1))
    } else {
        Some(today)
    }
}
/// `inputTime`: a time field's value for so many milliseconds from now.
pub fn input_time(now: i64, ahead: i64) -> String {
    let t = local(now + ahead);
    format!("{}:{}", pad2(t.hour()), pad2(t.minute()))
}
/// `whenLabel`: "3:30 PM", with "Tomorrow" or "Yesterday" when it is not today.
pub fn when_label(at: f64, now: i64) -> String {
    let t = local(at as i64);
    let (clock, half) = time12(&t);
    let day = if same_day(&t, &local(now)) {
        ""
    } else if at > now as f64 {
        "Tomorrow "
    } else {
        "Yesterday "
    };
    format!("{day}{clock} {half}")
}
/// `untilLabel`: "in 12 min", "in 1 h 5 min", or "now".
pub fn until_label(at: f64, now: f64) -> String {
    let minutes = ((at - now) / 60_000.0).ceil() as i64;
    let (h, m) = (minutes / 60, minutes % 60);
    match (h, m) {
        _ if minutes <= 0 => "now".into(),
        (0, m) => format!("in {m} min"),
        (h, 0) => format!("in {h} h"),
        (h, m) => format!("in {h} h {m} min"),
    }
}

// ---- timer

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Run {
    /// Milliseconds left while it stands still.
    left: f64,
    length: f64,
    deadline: Option<f64>,
    finished: bool,
    /// When a finished run ended: the deadline it reached, the same in every window.
    ended: Option<f64>,
}
/// A finished session no one answered stops asking after this long (a run is kept on disk, so
/// this is what keeps yesterday's "Time's up" from greeting the next start).
const FINISHED_FOR: f64 = 12.0 * 3_600_000.0;

/// `useTimer`. One timer for the whole app: it is kept in the store, so the notch on every
/// display, the companion and the widgets all show and change the same one. It also goes on
/// across a restart.
#[derive(Clone)]
pub struct Timer {
    run: super::Stored<Run>,
    app: App,
}
impl Timer {
    /// The run, with a finish that has waited too long put away.
    fn current(&self) -> Run {
        let r = self.run.get();
        let now = now_ms(&self.app) as f64;
        if r.finished && r.ended.is_some_and(|e| now - e > FINISHED_FOR) {
            Run::default()
        } else {
            r
        }
    }
    pub fn remaining_ms(&self) -> f64 {
        let r = self.current();
        r.deadline.map_or(r.left, |d| (d - now_ms(&self.app) as f64).max(0.0))
    }
    /// Whole seconds, rounded up.
    pub fn remaining(&self) -> i64 {
        (self.remaining_ms() / 1000.0).ceil() as i64
    }
    /// The full length of this run, so that progress can be drawn.
    pub fn duration_ms(&self) -> f64 {
        self.current().length
    }
    pub fn running(&self) -> bool {
        self.current().deadline.is_some()
    }
    pub fn finished(&self) -> bool {
        self.current().finished
    }
    /// When the finished run ended, the same in every window; nothing while none has.
    pub fn ended(&self) -> Option<f64> {
        let r = self.current();
        r.ended.filter(|_| r.finished)
    }
    /// Stopped part of the way, or counting down: the bar shows it.
    pub fn active(&self) -> bool {
        self.running() || (self.remaining_ms() > 0.0 && !self.finished())
    }
    /// `keep` when resuming, so that progress stays right.
    pub fn start(&self, seconds: f64, keep: bool) {
        if seconds <= 0.0 {
            return;
        }
        let now = now_ms(&self.app) as f64;
        let ms = seconds * 1000.0;
        self.run.update(|r| *r = Run { left: ms, length: if keep { r.length } else { ms }, deadline: Some(now + ms), finished: false, ended: None });
    }
    pub fn add(&self, seconds: f64) {
        let now = now_ms(&self.app) as f64;
        self.run.update(|r| {
            r.deadline = Some(r.deadline.unwrap_or(now) + seconds * 1000.0);
            r.length += seconds * 1000.0;
            r.finished = false;
            r.ended = None;
        });
    }
    pub fn stop(&self) {
        let left = self.remaining_ms();
        self.run.update(|r| (r.left, r.deadline) = (left, None));
    }
    pub fn reset(&self) {
        self.run.set(Run::default());
    }
}
/// `fine` while its progress is on show: it then moves thirty times a second, and otherwise once,
/// when the digits change.
pub fn timer(cx: &Cx, fine: bool) -> Timer {
    let cx = &cx.scope("timer");
    let t = Timer { run: super::stored(cx, "focusTimer", Run::default), app: cx.app() };
    let Some(deadline) = t.current().deadline else { return t };
    let cx = &cx.scope("counting");
    let left = t.remaining_ms();
    let step = if fine { 33.0 } else { 1000.0 };
    let tick = (left / step).ceil() as i64;
    // Counted too, so that it goes on when the time of day stood still or was set back meanwhile.
    let turn = cx.state(|| 0u64);
    cx.effect((deadline.to_bits(), tick, fine, turn.get()), {
        let t = t.clone();
        move || {
            // To the next edge, and a hair past it.
            let wait = (left - (tick - 1) as f64 * step).max(0.0) + 1.0;
            let app = t.app.clone();
            let id = app.after(wait / 1000.0, move || {
                // Cancelled or started again since: that run is no longer the one on show.
                if t.run.get().deadline != Some(deadline) {
                    return;
                }
                if t.remaining_ms() <= 0.0 {
                    // Every window reaches this; they all write the same run.
                    t.run.update(|r| *r = Run { left: 0.0, length: r.length, deadline: None, finished: true, ended: Some(deadline) });
                } else {
                    turn.update(|n| *n += 1);
                }
            });
            move || id.cancel()
        }
    });
    t
}

/// Session lengths on offer, in minutes.
pub const LENGTHS: [f64; 10] = [1.0, 2.0, 5.0, 10.0, 15.0, 20.0, 25.0, 30.0, 45.0, 60.0];
/// A length is kept in minutes, fractions and all: 1.5 is 1:30.
pub fn length_seconds(minutes: f64) -> f64 {
    crate::kit::js::round(minutes * 60.0)
}
pub fn format_length(minutes: f64) -> String {
    let s = length_seconds(minutes) as i64;
    format!("{}:{}", s / 60, pad2(s % 60))
}
/// The next length up or down; stays put at either end.
pub fn step_length(minutes: f64, by: i32) -> f64 {
    let last = LENGTHS.len() as i32 - 1;
    // One that is not on the list steps to the nearest sensible stop.
    let from = LENGTHS.iter().position(|m| *m == minutes).or_else(|| LENGTHS.iter().position(|m| *m >= minutes)).map_or(last, |i| i as i32);
    LENGTHS[(from + by).clamp(0, last) as usize]
}

// ---- stopwatch

#[derive(Clone, Debug, Default, PartialEq)]
struct Watch {
    since: Option<f64>,
    banked: f64,
    laps: Vec<f64>,
}
/// `useStopwatch`: held above the views, so that it keeps counting while another one is showing.
#[derive(Clone)]
pub struct Stopwatch {
    watch: State<Watch>,
    app: App,
}
impl Stopwatch {
    pub fn running(&self) -> bool {
        self.watch.with(|w| w.since.is_some())
    }
    /// Milliseconds so far. Whoever shows it running asks for its own frames.
    pub fn elapsed(&self) -> f64 {
        let now = now_ms(&self.app) as f64;
        self.watch.with(|w| w.banked + w.since.map_or(0.0, |s| now - s))
    }
    /// Newest first.
    pub fn laps(&self) -> Vec<f64> {
        self.watch.with(|w| w.laps.clone())
    }
    pub fn toggle(&self) {
        let (total, now) = (self.elapsed(), now_ms(&self.app) as f64);
        self.watch.update(|w| match w.since.take() {
            Some(_) => w.banked = total,
            None => w.since = Some(now),
        });
    }
    pub fn lap(&self) {
        let total = self.elapsed();
        self.watch.update(|w| w.laps.insert(0, total - w.laps.iter().sum::<f64>()));
    }
    pub fn reset(&self) {
        self.watch.put(Watch::default());
    }
}
pub fn stopwatch(cx: &Cx) -> Stopwatch {
    let cx = &cx.scope("stopwatch");
    Stopwatch { watch: cx.state(Watch::default), app: cx.app() }
}
/// `stopwatchFace`: `00:00` or `1:02:03`, and the hundredths, `.45`.
pub fn stopwatch_face(ms: f64) -> (String, String) {
    let ms = ms.max(0.0) as i64;
    let s = ms / 1000;
    let frac = format!(".{}", pad2(ms / 10 % 100));
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    (if h > 0 { format!("{h}:{}:{}", pad2(m), pad2(s)) } else { format!("{}:{}", pad2(m), pad2(s)) }, frac)
}
/// `stopwatchText`
pub fn stopwatch_text(ms: f64) -> String {
    let (a, b) = stopwatch_face(ms);
    a + &b
}

// ---- notes

/// `useNotes`: saved a beat after typing stops, and on the way out.
#[derive(Clone)]
pub struct Notes {
    text: State<String>,
    unsaved: State<Option<String>>,
    turn: State<u32>,
    app: App,
}
impl Notes {
    pub fn text(&self) -> String {
        self.text.get()
    }
    fn flush(&self) {
        if let Some(t) = self.unsaved.quiet(Option::take) {
            save(&self.app, "notes", &t);
        }
    }
    pub fn edit(&self, next: &str) {
        self.text.put(next.into());
        self.unsaved.quiet(|u| *u = Some(next.into()));
        self.turn.quiet(|t| *t += 1);
        let (me, now) = (self.clone(), self.turn.get());
        self.app.after(0.4, move || {
            if me.turn.get() == now {
                me.flush();
            }
        });
    }
}
pub fn notes(cx: &Cx) -> Notes {
    let cx = &cx.scope("notes");
    let n = Notes { text: cx.state(String::new), unsaved: cx.state(|| None), turn: cx.state(|| 0), app: cx.app() };
    cx.effect((), {
        let n = n.clone();
        move || {
            let text = n.text.clone();
            n.app.ask("store:get", vec![json!("notes")], move |v| text.set(read(&v).unwrap_or_default()));
            move || n.flush()
        }
    });
    on_store_change(cx, "notes", {
        let text = n.text.clone();
        move |v| text.set(read(v).unwrap_or_default())
    });
    n
}

// ---- focus

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
struct Session {
    /// When it ended, in milliseconds.
    at: f64,
    minutes: f64,
}
/// `useFocusLog`: what the desk makes of every session that ran to the end.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FocusLog {
    pub sessions: usize,
    pub minutes: f64,
    /// Minutes for each day of this week, Monday first.
    pub week: [f64; 7],
    /// Today's place in it.
    pub weekday: usize,
}
fn tally(log: &[Session], now: &When) -> FocusLog {
    let today = now.date_naive();
    let weekday = now.weekday().num_days_from_monday() as usize;
    let monday = today - Days::new(weekday as u64);
    let on = |d: NaiveDate| log.iter().filter(move |s| local(s.at as i64).date_naive() == d).map(|s| s.minutes);
    FocusLog { sessions: on(today).count(), minutes: on(today).sum(), week: std::array::from_fn(|i| on(monday + Days::new(i as u64)).sum()), weekday }
}
/// Whether the session that ended then is in the log already. A minute either way, for the ones
/// logged when the window saw them finish, before sessions were logged by when they ended.
fn logged(log: &[Session], ended: f64) -> bool {
    log.iter().any(|s| (s.at - ended).abs() < 60_000.0)
}
pub fn focus_log(cx: &Cx, timer: &Timer) -> FocusLog {
    const KEEP_DAYS: i64 = 90;
    let cx = &cx.scope("focus log");
    let log = stored(cx, "focusLog", Vec::<Session>::new);
    // A finished session counts once, by when it ended: that is the same in every window and
    // across a restart, so a second notch or a fresh start doesn't count it again.
    if let Some(ended) = timer.ended().filter(|_| log.loaded()) {
        if !log.value_with(|l| logged(l, ended)) {
            let now = now_ms(&cx.app());
            let minutes = crate::kit::js::round(timer.duration_ms() / 60_000.0);
            log.update(|l| {
                l.retain(|s| s.at > (now - KEEP_DAYS * DAY_MS) as f64);
                if !logged(l, ended) {
                    l.push(Session { at: ended, minutes });
                }
            });
        }
    }
    let now = cx.app().wall();
    log.value_with(|l| tally(l, &now))
}

// ---- habits

/// What the Habits widget keeps. A day is "2030-01-05" in this PC's calendar.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Habit {
    pub id: String,
    pub name: String,
    pub days: Vec<String>,
}
pub const MAX_HABITS: usize = 8;
pub fn day_key(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}
impl Habit {
    fn done(&self, d: NaiveDate) -> bool {
        let key = day_key(d);
        self.days.contains(&key)
    }
    /// Days in a row up to today. Today not done yet does not break it.
    pub fn streak(&self, today: NaiveDate) -> usize {
        let from = if self.done(today) { 0 } else { 1 };
        (from..).take_while(|n| self.done(today - Days::new(*n))).count()
    }
    /// The last `n` days ending today, oldest first, and whether it was done.
    pub fn last_days(&self, today: NaiveDate, n: usize) -> Vec<(NaiveDate, bool)> {
        (0..n as u64).rev().map(|i| today - Days::new(i)).map(|d| (d, self.done(d))).collect()
    }
    /// A day turned on, or off if it was on. Keeps a year of days, no more.
    pub fn toggle(&mut self, day: NaiveDate) {
        let key = day_key(day);
        match self.days.iter().position(|d| *d == key) {
            Some(i) => drop(self.days.remove(i)),
            None => self.days.push(key),
        }
        self.days.sort();
        let extra = self.days.len().saturating_sub(366);
        self.days.drain(..extra);
    }
}

/// Midnight, `days` from the day `now` is in.
pub fn midnight(now: &When, days: i64) -> When {
    let d = now.date_naive();
    day_start(if days < 0 { d - Days::new(days.unsigned_abs()) } else { d + Days::new(days as u64) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::time::pretend;
    use chrono::FixedOffset;

    #[test]
    fn a_finished_session_is_logged_once() {
        let ended = 1_800_000_000_000.0;
        assert!(!logged(&[], ended));
        assert!(logged(&[Session { at: ended, minutes: 25.0 }], ended));
        // Logged by an older Blobi when the window saw it finish, a moment later.
        assert!(logged(&[Session { at: ended + 900.0, minutes: 25.0 }], ended));
        assert!(!logged(&[Session { at: ended - 3_600_000.0, minutes: 25.0 }], ended));
    }

    fn at(h: u32, m: u32) -> When {
        pretend(FixedOffset::east_opt(19800), Some("en-US"));
        at_wall(NaiveDate::from_ymd_opt(2026, 11, 17).unwrap().and_hms_opt(h, m, 0).unwrap())
    }

    #[test]
    fn times_are_said_as_the_app_says_them() {
        let now = at(10, 9);
        let ms = now.timestamp_millis();
        assert_eq!(until_label(ms as f64 + 1.0, ms as f64), "in 1 min");
        assert_eq!(until_label(ms as f64 + 65.0 * 60_000.0, ms as f64), "in 1 h 5 min");
        assert_eq!(until_label(ms as f64 + 120.0 * 60_000.0, ms as f64), "in 2 h");
        assert_eq!(until_label(ms as f64, ms as f64), "now");
        assert_eq!(next_at("14:30", &now), Some(at(14, 30).timestamp_millis()));
        assert_eq!(next_at("10:09", &now), Some(ms + DAY_MS));
        assert_eq!(next_at("nonsense", &now), None);
        assert_eq!(when_label(ms as f64 + 3_600_000.0, ms), "11:09 AM");
        assert_eq!(when_label((ms + DAY_MS) as f64, ms), "Tomorrow 10:09 AM");
        assert_eq!(input_time(ms, 600_000), "10:19");
    }

    #[test]
    fn stopwatch_and_lengths_read_right() {
        assert_eq!(stopwatch_text(65_432.0), "01:05.43");
        assert_eq!(stopwatch_text(3_723_450.0), "1:02:03.45");
        assert_eq!(stopwatch_text(-5.0), "00:00.00");
        assert_eq!(format_length(1.5), "1:30");
        assert_eq!((step_length(25.0, 1), step_length(60.0, 1), step_length(1.0, -1), step_length(12.0, 1)), (30.0, 60.0, 1.0, 20.0));
    }

    #[test]
    fn a_streak_stands_until_the_day_is_over() {
        let today = NaiveDate::from_ymd_opt(2030, 1, 5).unwrap();
        let mut h = Habit { days: vec!["2030-01-03".into(), "2030-01-04".into()], ..Default::default() };
        assert_eq!(h.streak(today), 2);
        h.toggle(today);
        assert_eq!(h.streak(today), 3);
        h.toggle(today);
        assert_eq!(h.streak(today + Days::new(1)), 0);
        assert_eq!(h.last_days(today, 3).iter().map(|d| d.1).collect::<Vec<_>>(), [true, true, false]);
    }

    #[test]
    fn a_week_starts_on_monday() {
        let now = at(10, 0);
        let log = [Session { at: now.timestamp_millis() as f64, minutes: 25.0 }, Session { at: (now.timestamp_millis() - DAY_MS) as f64, minutes: 10.0 }];
        let t = tally(&log, &now);
        assert_eq!((t.sessions, t.minutes, t.weekday), (1, 25.0, 1));
        assert_eq!(t.week, [10.0, 25.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
    }
}
