//! A window with a make-believe app behind it, for tests: it answers calls from a table and writes
//! down what it was asked.
use blobi_ui::geom::pt;
use blobi_ui::gfx::Gfx;
use blobi_ui::ui::{Bridge, Button, Cx, Mods, Node, Page, SystemClock};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Default)]
struct Told {
    answers: RefCell<HashMap<String, Value>>,
    calls: RefCell<Vec<(String, Value)>>,
    due: RefCell<Vec<(u64, Value)>>,
}
impl Bridge for Told {
    fn invoke(&self, channel: &str, args: Vec<Value>, ticket: u64) {
        let answer = self.answers.borrow().get(channel).cloned().unwrap_or(Value::Null);
        self.calls.borrow_mut().push((channel.into(), Value::Array(args)));
        self.due.borrow_mut().push((ticket, answer));
    }
    fn send(&self, channel: &str, value: Value) {
        self.calls.borrow_mut().push((channel.into(), json!([value])));
    }
}

pub struct Desk {
    pub page: Page,
    told: Rc<Told>,
    now: f64,
}
impl Desk {
    pub fn new(size: (f32, f32), answers: Value, view: impl Fn(&Cx) -> Node + 'static) -> Desk {
        let told = Rc::new(Told::default());
        told.answers.borrow_mut().extend(answers.as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v.clone())));
        let page = Page::new(Gfx::new().unwrap(), told.clone(), Rc::new(SystemClock), view);
        let mut desk = Desk { page, told, now: 0.0 };
        desk.page.resize(size.0, size.1);
        desk.wait(0.1);
        desk
    }
    pub fn wait(&mut self, secs: f64) {
        for _ in 0..(secs * 60.0).ceil() as usize {
            for (ticket, answer) in self.told.due.take() {
                self.page.reply(ticket, answer);
            }
            self.now += 1.0 / 60.0;
            self.page.step(self.now);
        }
    }
    /// Closes the window, and says whether anything of it is still held on to.
    pub fn close(self) -> bool {
        let told = self.told;
        drop(self.page);
        Rc::strong_count(&told) > 1
    }
    pub fn answer(&self, channel: &str, v: Value) {
        self.told.answers.borrow_mut().insert(channel.into(), v);
    }
    /// What `channel` was called with since the last time this was asked.
    pub fn calls(&self, channel: &str) -> Vec<Value> {
        let mut all = self.told.calls.borrow_mut();
        let (found, rest) = all.drain(..).partition(|c| c.0 == channel);
        *all = rest;
        let found: Vec<(String, Value)> = found;
        found.into_iter().map(|c| c.1).collect()
    }
    pub fn emit(&mut self, channel: &str, args: Value) {
        self.page.emit(channel, &args);
        self.wait(0.05);
    }
    /// Presses the element called `name`, or the first line of text that reads so.
    pub fn press(&mut self, name: &str) {
        if !self.page.press(name) {
            let at = self.page.lines().into_iter().find(|l| l.0.trim() == name).unwrap_or_else(|| panic!("nothing says {name:?}")).1.center();
            self.page.pointer(Some(at), Mods::default());
            self.page.down(at, Button::Left, Mods::default());
            self.page.up(at, Button::Left, Mods::default());
            self.page.pointer(Some(pt(-1.0, -1.0)), Mods::default());
        }
        self.wait(0.1);
    }
    /// Clicks the field called `name` where it is, as the pointer would: the keyboard goes to it.
    pub fn focus(&mut self, name: &str) {
        let at = self.page.find(name).unwrap_or_else(|| panic!("nothing called {name:?}")).center();
        self.page.pointer(Some(at), Mods::default());
        self.page.down(at, Button::Left, Mods::default());
        self.page.up(at, Button::Left, Mods::default());
        self.wait(0.1);
    }
    pub fn says(&self, text: &str) -> bool {
        self.page.lines().iter().any(|l| l.0.contains(text))
    }
}
