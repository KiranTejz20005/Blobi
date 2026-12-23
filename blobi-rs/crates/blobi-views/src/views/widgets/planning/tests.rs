//! What a picture cannot show: drags, presses and the time going by.
use crate::kit::time::pretend;
use crate::views::widgets::alone;
use blobi_ui::geom::pt;
use blobi_ui::gfx::Gfx;
use blobi_ui::ui::*;
use chrono::{DateTime, Duration, FixedOffset, TimeZone};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Default)]
struct App {
    store: Value,
    answers: RefCell<Vec<(u64, Value)>>,
    saved: RefCell<Vec<Value>>,
}
impl Bridge for App {
    fn invoke(&self, channel: &str, args: Vec<Value>, ticket: u64) {
        let answer = if channel == "store:get" { self.store[args[0].as_str().unwrap()].clone() } else { Value::Null };
        if channel == "store:set" {
            self.saved.borrow_mut().push(json!(args));
        }
        self.answers.borrow_mut().push((ticket, answer));
    }
    fn send(&self, _: &str, _: Value) {}
}

#[derive(Clone)]
struct Day(Rc<Cell<DateTime<FixedOffset>>>);
impl Clock for Day {
    fn wall(&self) -> DateTime<FixedOffset> {
        self.0.get()
    }
}

struct Show {
    page: Page,
    app: Rc<App>,
    day: Day,
    now: f64,
}
impl Show {
    fn new(id: &'static str, store: Value) -> Show {
        let zone = FixedOffset::east_opt(19800).unwrap();
        pretend(Some(zone), Some("en-US"));
        let day = Day(Rc::new(Cell::new(zone.with_ymd_and_hms(2026, 11, 17, 10, 9, 30).unwrap())));
        let app = Rc::new(App { store, ..Default::default() });
        let mut page = Page::new(Gfx::new().unwrap(), app.clone(), Rc::new(day.clone()), move |cx| alone(cx, id, None));
        page.resize(282.0, 136.0);
        let mut s = Show { page, app, day, now: 0.0 };
        s.wait(1.0);
        s
    }
    /// Both clocks go on, at 60 frames a second.
    fn wait(&mut self, secs: f64) {
        for _ in 0..(secs * 60.0).round() as usize {
            for (ticket, answer) in self.app.answers.take() {
                self.page.reply(ticket, answer);
            }
            self.now += 1.0 / 60.0;
            self.day.0.set(self.day.0.get() + Duration::microseconds(16_667));
            self.page.step(self.now);
        }
    }
    fn press(&mut self, name: &str) {
        assert!(self.page.press(name), "nothing called {name}");
        self.wait(1.0);
    }
    /// All its words as one reads them, without the spaces.
    fn says(&self) -> String {
        let mut lines = self.page.lines();
        lines.sort_by_key(|(_, r)| ((r.center().y / 4.0).round() as i32, r.x.round() as i32));
        lines.iter().flat_map(|l| l.0.chars()).filter(|c| !c.is_whitespace()).collect()
    }
    fn hears(&self, words: &str) {
        assert!(self.says().contains(words), "{words} is not in {}", self.says());
    }
}

#[test]
fn the_ruler_sets_the_timer_and_the_timer_runs() {
    let mut s = Show::new("timer", json!({}));
    s.hears("25:00");
    let none = Mods::default();
    s.page.down(pt(200.0, 40.0), Button::Left, none);
    for i in 1..=10 {
        s.page.pointer(Some(pt(200.0 - i as f32 * 8.0, 40.0)), none);
        s.wait(1.0 / 60.0);
    }
    // Held there, then let go: it stays.
    for _ in 0..20 {
        s.page.pointer(Some(pt(120.0, 40.0)), none);
        s.wait(1.0 / 60.0);
    }
    s.page.up(pt(120.0, 40.0), Button::Left, none);
    s.wait(1.0);
    s.hears("35:00");

    s.press("Start Timer");
    s.hears("Remaining");
    s.wait(9.5);
    s.hears("34:50");
    s.press("Pause");
    s.hears("Paused");
    let still = s.says();
    s.wait(3.0);
    assert_eq!(s.says(), still);
    s.press("Resume");
    s.wait(2.0);
    s.hears("34:4");
    s.press("Cancel");
    s.hears("25:00");
    s.hears("StartTimer");

    s.press("Start Timer");
    s.day.0.set(s.day.0.get() + Duration::minutes(26));
    s.wait(1.0);
    s.hears("Done");
    s.hears("00:00");
    s.press("Restart");
    s.hears("Remaining");
}

#[test]
fn a_flick_carries_the_ruler_on_and_never_past_its_end() {
    let mut s = Show::new("timer", json!({}));
    let none = Mods::default();
    s.page.down(pt(260.0, 40.0), Button::Left, none);
    for i in 1..=6 {
        s.page.pointer(Some(pt(260.0 - i as f32 * 20.0, 40.0)), none);
        s.wait(1.0 / 60.0);
    }
    s.page.up(pt(140.0, 40.0), Button::Left, none);
    s.wait(1.5);
    s.hears("1:00:00");
}

#[test]
fn the_timer_goes_on_when_the_time_of_day_is_set_back() {
    let mut s = Show::new("timer", json!({}));
    s.press("Start Timer");
    s.day.0.set(s.day.0.get() - Duration::seconds(5));
    s.wait(1.0);
    s.day.0.set(s.day.0.get() + Duration::seconds(5));
    s.wait(8.5);
    s.hears("24:50");
}

#[test]
fn a_ticked_reminder_leaves_after_its_circle_has_filled() {
    let mut s = Show::new("reminders", json!({ "reminders": [{ "id": "a", "at": 1794890370000i64 + 1_260_000, "message": "Stand-up" }], "todos": [{ "id": "t", "label": "Book flights", "done": false }] }));
    s.hears("Stand-up10:30");
    assert!(s.page.press("Complete Stand-up"));
    s.wait(0.2);
    s.page.press("Complete Stand-up");
    s.hears("Stand-up");
    assert!(s.app.saved.borrow().is_empty());
    s.wait(0.5);
    assert!(!s.says().contains("Stand-up"));
    assert_eq!(*s.app.saved.borrow(), [json!(["reminders", []])]);
    s.press("Complete Book flights");
    s.hears("Allclear");
    assert_eq!(s.app.saved.borrow()[1][1][0]["done"], true);
}

#[test]
fn the_stopwatch_counts_laps() {
    let mut s = Show::new("stopwatch", json!({}));
    s.hears("00:00.00");
    s.press("Start");
    s.press("Lap");
    s.hears("1lap");
    s.press("Lap");
    s.hears("2laps");
    s.hears("00:03.");
    s.press("Stop");
    let still = s.says();
    s.wait(2.0);
    assert_eq!(s.says(), still);
    s.press("Reset");
    s.hears("00:00.00");
    assert!(!s.says().contains("2laps"));
}
