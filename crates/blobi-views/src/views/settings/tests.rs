//! The whole window against a stand-in for the app: what each control asks of it.
use super::page;
use blobi_ui::geom::{pt, Point};
use blobi_ui::gfx::Gfx;
use blobi_ui::ui::{Bridge, Button, Clock, Mods, Page};
use chrono::{DateTime, FixedOffset, TimeZone};
use serde_json::{json, Map, Value};
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Default)]
struct App {
    store: RefCell<Map<String, Value>>,
    answers: RefCell<Map<String, Value>>,
    asked: RefCell<Vec<(String, Vec<Value>)>>,
    waiting: RefCell<Vec<(u64, Value)>>,
}
impl Bridge for App {
    fn invoke(&self, channel: &str, args: Vec<Value>, ticket: u64) {
        let answer = match channel {
            "store:get" => self.store.borrow().get(args[0].as_str().unwrap()).cloned().unwrap_or_default(),
            "store:set" => self.store.borrow_mut().insert(args[0].as_str().unwrap().into(), args[1].clone()).unwrap_or_default(),
            _ => self.answers.borrow().get(channel).cloned().unwrap_or_default(),
        };
        self.asked.borrow_mut().push((channel.into(), args));
        self.waiting.borrow_mut().push((ticket, answer));
    }
    fn send(&self, _: &str, _: Value) {}
}
struct Noon;
impl Clock for Noon {
    fn wall(&self) -> DateTime<FixedOffset> {
        FixedOffset::east_opt(0).unwrap().with_ymd_and_hms(2026, 11, 17, 12, 0, 0).unwrap()
    }
}
struct Window {
    page: Page,
    app: Rc<App>,
    now: f64,
}
/// The window open at a section, with these settings stored and these answers from the app.
fn window(section: &str, settings: Value, answers: Value) -> Window {
    let app = Rc::new(App::default());
    app.store.borrow_mut().extend([("settings".into(), settings), ("settings-section".into(), json!(section))]);
    *app.answers.borrow_mut() = answers.as_object().cloned().unwrap();
    let mut w = Window { page: Page::new(Gfx::new().unwrap(), app.clone(), Rc::new(Noon), page), app, now: 0.0 };
    w.page.resize(980.0, 4800.0);
    w.wait(1.5);
    w.app.asked.take();
    w
}
impl Window {
    fn wait(&mut self, secs: f64) {
        for _ in 0..(secs * 60.0).ceil() as usize {
            for (ticket, answer) in self.app.waiting.take() {
                self.page.reply(ticket, answer);
            }
            self.now += 1.0 / 60.0;
            self.page.step(self.now);
        }
    }
    fn click_at(&mut self, at: Point) {
        self.page.down(at, Button::Left, Mods::default());
        self.page.up(at, Button::Left, Mods::default());
        self.wait(0.6);
    }
    fn click(&mut self, name: &str) {
        let at = self.page.find(name).unwrap_or_else(|| panic!("nothing called {name}")).center();
        self.click_at(at);
    }
    /// Where these words are.
    fn words(&self, text: &str) -> Point {
        self.page.lines().iter().find(|l| l.0.trim() == text).unwrap_or_else(|| panic!("nothing says {text}")).1.center()
    }
    /// Clicks these words on the row that has this title.
    fn press_beside(&mut self, title: &str, text: &str) {
        let row = self.words(title).y;
        let near = |at: &Point| (at.y - row).abs() < 24.0;
        let at = self.page.lines().iter().filter(|l| l.0.trim() == text).map(|l| l.1.center()).find(near);
        self.click_at(at.unwrap_or_else(|| panic!("no {text} beside {title}")));
    }
    fn write(&mut self, field: &str, text: &str) {
        self.click(field);
        self.page.text(text);
        self.wait(0.6);
    }
    fn key(&mut self, key: &str) {
        self.page.key(key, false, Mods::default());
        self.wait(0.6);
    }
    /// The arguments of each call on `channel` so far.
    fn asked(&self, channel: &str) -> Vec<Value> {
        self.app.asked.borrow().iter().filter(|a| a.0 == channel).map(|a| json!(a.1)).collect()
    }
    fn saved(&self, key: &str) -> Value {
        self.app.store.borrow()["settings"][key].clone()
    }
}

#[test]
fn a_switch_saves_and_leaves_the_rest_as_it_was() {
    let mut w = window("notch", json!({ "icsUrl": "https://example.com/a.ics", "later": 1 }), json!({ "settings:start-on-boot": false }));
    w.click("Tasks");
    assert_eq!((w.saved("showTasks"), w.saved("icsUrl"), w.saved("later")), (json!(false), json!("https://example.com/a.ics"), json!(1)));
    // Sent along with every change, it would undo what was chosen in Task Manager.
    assert!(w.asked("settings:start-on-boot").is_empty());
}

#[test]
fn the_next_event_needs_a_calendar() {
    let mut w = window("notch", json!({}), json!({}));
    w.click("Next event");
    assert_eq!(w.saved("showNextEvent"), Value::Null);
    let mut w = window("notch", json!({ "icsUrl": "https://example.com/a.ics" }), json!({}));
    w.click("Next event");
    assert_eq!(w.saved("showNextEvent"), false);
}

#[test]
fn start_on_boot_shows_what_windows_does() {
    let mut w = window("general", json!({ "startOnBoot": true }), json!({ "settings:start-on-boot": false }));
    w.click("Start with Windows");
    assert_eq!(w.asked("settings:start-on-boot"), [json!([true])]);
}

#[test]
fn cards_change_places_by_hand_and_by_key() {
    let mut w = window("notch", json!({}), json!({}));
    let name = |n: &str| format!("{n}. Drag, or press the left or right arrow, to move it.");
    let from = w.page.find(&name("Tasks")).unwrap().center();
    let to = w.page.find(&name("Companion")).unwrap().center();
    w.page.down(from, Button::Left, Mods::default());
    for i in 1..=40 {
        w.page.pointer(Some(pt(from.x + (to.x - 40.0 - from.x) * i as f32 / 40.0, from.y)), Mods::default());
        w.wait(0.02);
    }
    assert_eq!(w.saved("cardOrder"), Value::Null);
    w.page.up(pt(to.x - 40.0, from.y), Button::Left, Mods::default());
    w.wait(1.5);
    assert_eq!(w.saved("cardOrder"), json!(["tasks", "companion", "media"]));
    assert!((w.page.find(&name("Tasks")).unwrap().x - 284.0).abs() < 0.5);
    w.click(&name("Tasks"));
    w.key("ArrowRight");
    assert_eq!(w.saved("cardOrder"), json!(["companion", "tasks", "media"]));
}

#[test]
fn the_phone_is_reached_only_from_its_own_page() {
    let info = json!({ "url": "http://10.0.0.2:4000/?t=x", "ip": "10.0.0.2", "port": 4000, "globalSharing": false });
    let mut w = window("notch", json!({}), json!({ "phone:get-info": info, "phone:toggle-global-sharing": info, "phone:get-transfers": [] }));
    w.wait(6.0);
    assert!(w.asked("phone:get-info").is_empty());
    w.click("Phone Remote");
    w.wait(6.0);
    assert_eq!(w.asked("phone:get-info").len(), 3);
    let target = w.words("AirDrop Photos, 4K Videos & Files");
    assert!(w.page.drag_over(target, &["C:\\a.png".into()], ""));
    w.page.drop(target, vec!["C:\\a.png".into()], String::new());
    w.wait(0.6);
    w.click("Browse & Send Files");
    assert_eq!(w.asked("phone:send-file"), [json!([["C:\\a.png"]]), json!([])]);
    w.click("Pairing & QR");
    w.click("Global AirDrop & Public Tunnel");
    assert_eq!(w.asked("phone:toggle-global-sharing"), [json!([true])]);
    let copy = w.words("http://10.0.0.2:4000/?t=x");
    w.click_at(pt(889.0, copy.y));
    assert_eq!(w.page.copied().as_deref(), Some("http://10.0.0.2:4000/?t=x"));
    w.click("Home");
    w.app.asked.take();
    w.wait(6.0);
    assert!(w.asked("phone:get-info").is_empty());
}

#[test]
fn what_widgets_need_is_typed_or_picked() {
    let place = json!({ "name": "Pune, India", "lat": 18.5, "lon": 73.9 });
    let mut w = window("widgets", json!({}), json!({ "weather:search": [place], "github:has-token": false }));
    w.click("WeatherChoose a city");
    w.write("Search for a city", "Pu");
    assert_eq!(w.asked("weather:search"), [json!(["Pu"])]);
    w.click("Pune, India");
    assert_eq!(w.saved("weatherPlace")["lat"], 18.5);

    w.click("EventsAdd a link");
    w.write("Calendar link", "http://no.example");
    w.key("Enter");
    assert_eq!(w.saved("icsUrl"), Value::Null);
    w.page.key("a", false, Mods { ctrl: true, ..Default::default() });
    w.write("Calendar link", "");
    w.page.key("a", false, Mods { ctrl: true, ..Default::default() });
    w.page.text("webcal://ok.example/a.ics");
    w.wait(0.1);
    w.key("Enter");
    assert_eq!(w.saved("icsUrl"), "webcal://ok.example/a.ics");

    w.click("GitHubAdd a token");
    w.write("GitHub token", " secret ");
    w.key("Enter");
    assert_eq!(w.asked("github:set-token"), [json!(["secret"])]);
    assert!(!json!(*w.app.store.borrow()).to_string().contains("secret"));

    w.click("CountdownSet a date");
    let field = w.page.find("Countdown date").unwrap();
    w.click_at(pt(field.x + field.w - 16.0, field.center().y));
    w.click("Today");
    assert_eq!(w.saved("countdownDate"), "2026-11-17");
}

#[test]
fn many_displays_come_as_a_menu() {
    let all: Vec<Value> = (1..=4).map(|i| json!({ "id": i.to_string(), "isPrimary": i == 1 })).collect();
    let mut w = window("general", json!({}), json!({ "display:get-all": all }));
    let at = w.words("1 (main)");
    w.click_at(at);
    let third = w.words("3");
    w.click_at(third);
    assert_eq!(w.saved("selectedDisplayId"), "3");
}

#[test]
fn a_layout_goes_out_and_comes_in_without_private_things() {
    let mut w = window("general", json!({ "icsUrl": "https://example.com/a.ics", "theme": "nord" }), json!({ "settings:import": { "theme": "dracula", "icsUrl": "https://other.example" } }));
    w.press_beside("Layout", "Export");
    let sent = w.asked("settings:export");
    assert!(sent[0][0].as_str().unwrap().contains("nord") && !sent[0].to_string().contains("icsUrl"));
    w.press_beside("Layout", "Import");
    assert_eq!((w.saved("theme"), w.saved("icsUrl")), (json!("dracula"), json!("https://example.com/a.ics")));
}

#[test]
fn the_title_bar_takes_every_setting_out_and_in() {
    let mut w = window("notch", json!({ "icsUrl": "https://example.com/a.ics", "theme": "nord" }), json!({ "settings:import": { "theme": "dracula" } }));
    w.click("Export layout");
    let sent: Value = serde_json::from_str(w.asked("settings:export")[0][0].as_str().unwrap()).unwrap();
    assert_eq!((&sent["theme"], &sent["icsUrl"]), (&json!("nord"), &json!("https://example.com/a.ics")));
    // What the file does not say goes back to how it comes.
    w.click("Import layout");
    assert_eq!((w.saved("theme"), w.saved("icsUrl")), (json!("dracula"), Value::Null));
}

#[test]
fn search_goes_to_the_row_and_escape_closes_the_window() {
    let mut w = window("notch", json!({}), json!({}));
    w.write("Search settings", "world clock");
    w.key("Enter");
    w.wait(1.0);
    assert_eq!(w.app.store.borrow()["settings-section"], "widgets");
    // Its folded card has been opened.
    w.words("Up to 4 cities.");
    // The first leaves the search field.
    w.key("Escape");
    assert!(w.asked("settings:close").is_empty());
    w.key("Escape");
    assert_eq!(w.asked("settings:close").len(), 1);
}
