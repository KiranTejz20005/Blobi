//! The app: its windows, and the loop that keeps them going. Everything here runs on one thread,
//! which sleeps until something happens, an animation needs its next frame, or a page asked to be
//! woken.
use crate::bridge::{Aside, Bridge};
use crate::films::Films;
use crate::hwnd::{self, Class, Input};
use crate::post::{Mailbox, Post};
use crate::script::{Script, Tally};
use crate::stage::Stage;
use crate::tip::Tips;
use crate::win::{Kind, Win};
use crate::{clip, drag, keys, pages};
use blobi_shell::{NotchPlace, Options, Shell, ShellEvent, COMPANION_COMPACT, COMPANION_EXPANDED, STRIP_HEIGHT};
use blobi_ui::css::Vars;
use blobi_ui::geom::pt;
use blobi_ui::gfx::Offscreen;
use blobi_ui::theme::Theme;
use blobi_ui::ui::{Clip, Page, SystemClock};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;
use windows::core::{w, BOOL};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::System::Power::{RegisterPowerSettingNotification, POWERBROADCAST_SETTING};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows::Win32::UI::WindowsAndMessaging::*;

/// How often the pointer is looked at after it left the notch, until it has clearly gone.
const FOLLOW: f64 = 0.06;
/// Far enough away, and for this long without news, and nobody is waiting for it any more.
const GONE: (f32, f64) = (240.0, 0.8);
/// What a turn of the wheel scrolls, as in Chrome.
const TURN: f32 = 100.0;

/// The pointer, followed while the notch wonders whether it has left.
struct Follow {
    window: isize,
    last: (i32, i32),
    moved: f64,
    next: f64,
}

pub enum Drag<'a> {
    Over(i32, i32, &'a [PathBuf], &'a str),
    Left,
    Dropped(i32, i32, Vec<PathBuf>, String),
}

pub struct App {
    wins: Vec<Win>,
    stage: Stage,
    shell: Rc<Shell>,
    mail: Mailbox,
    asides: Rc<RefCell<Vec<Aside>>>,
    main: HWND,
    start: Instant,
    vars: Vars,
    theme: String,
    calm: bool,
    /// "Transparency effects" are on in Windows.
    clear: bool,
    /// The display is on.
    awake: bool,
    follow: Option<Follow>,
    tips: Tips,
    films: Films,
    quit: bool,
    script: Option<Script>,
    /// Where a script says the pointer is, on the screen.
    pretended: Option<(i32, i32)>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    /// Kept apart, so that a window procedure can wake the app while it is busy.
    static MAIL: Mailbox = Mailbox::default();
    static NOTES: Cell<(bool, Option<bool>)> = const { Cell::new((false, None)) };
}

pub fn wake() {
    MAIL.with(|m| m.wake());
}

/// Windows changed something about itself.
pub fn note(msg: u32, wp: WPARAM, lp: LPARAM) {
    let (mut settings, mut display) = NOTES.get();
    if msg == WM_SETTINGCHANGE {
        settings = true;
    } else if wp.0 as u32 == PBT_POWERSETTINGCHANGE && lp.0 != 0 {
        // SAFETY: Windows passes a live struct with this message; the state is its first byte.
        let s = unsafe { &*(lp.0 as *const POWERBROADCAST_SETTING) };
        if s.PowerSetting == GUID_CONSOLE_DISPLAY_STATE {
            display = Some(s.Data[0] != 0);
        }
    }
    NOTES.set((settings, display));
    wake();
}

/// One turn from inside another loop: a window being dragged, a menu. True while something moves.
pub fn turn_within() -> bool {
    APP.with(|a| {
        let Ok(mut a) = a.try_borrow_mut() else { return false };
        a.as_mut().is_some_and(|a| {
            let (at, handles) = a.turn();
            // A handle: the last frame is on its way to the screen, and another is due after it.
            !handles.is_empty() || at.is_some_and(|t| t < a.now() + 0.1)
        })
    })
}

/// Something is dragged over a window. Whether it wants it.
pub fn dragged(h: HWND, what: Drag) -> bool {
    APP.with(|a| {
        let Ok(mut a) = a.try_borrow_mut() else { return false };
        a.as_mut().is_some_and(|a| a.dragged(h, what))
    })
}

fn calm() -> bool {
    let mut on = BOOL(1);
    // SAFETY: a live out pointer of the size this setting has.
    let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    !on.as_bool()
}

fn clear() -> bool {
    let (mut on, mut size) = (1u32, 4u32);
    // SAFETY: a live out pointer and its size. Without the value, on is what Windows takes it for.
    let _ = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), w!("EnableTransparency"), RRF_RT_REG_DWORD, None, Some(&mut on as *mut _ as *mut _), Some(&mut size))
    };
    on != 0
}

/// Starts everything, and stays until Blobi is asked to end.
pub fn run(options: Options, script: Option<Script>) -> Result<(), String> {
    // Frames are due at fixed times, however busy other programs are. This thread sleeps in between.
    // SAFETY: this thread's own pseudo handle.
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL) };
    let mail = MAIL.with(Clone::clone);
    let main = hwnd::create(Class::Main, w!("Blobi UI"), RECT::default()).map_err(|e| e.to_string())?;
    mail.attach(main);
    // SAFETY: this thread's own window. It is told at once whether the display is on.
    let _ = unsafe { RegisterPowerSettingNotification(HANDLE(main.0), &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE) };
    let stage = Stage::new(mail.clone()).map_err(|e| format!("Windows' drawing could not be started: {e}"))?;
    let post = mail.clone();
    let shell = Rc::new(Shell::start(options, Arc::new(move |e| post.put(Post::Shell(e))))?);
    let mut app = App {
        wins: vec![],
        stage,
        shell: shell.clone(),
        mail,
        asides: Rc::default(),
        main,
        start: Instant::now(),
        vars: Vars::root(),
        theme: String::new(),
        calm: calm(),
        clear: clear(),
        awake: true,
        follow: None,
        tips: Tips::new(),
        films: Default::default(),
        quit: false,
        script,
        pretended: None,
    };
    app.dress(&shell.store().get("settings"));
    APP.set(Some(app));
    // SAFETY: no name, no attributes.
    let timer = unsafe { CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0) }.ok();
    while hwnd::pump() {
        let Some((at, mut handles, now)) = APP.with_borrow_mut(|a| {
            let a = a.as_mut()?;
            let (at, handles) = a.turn();
            (!a.quit).then(|| (at, handles, a.now()))
        }) else {
            break;
        };
        if let Some(h) = sleep(at.map(|t| (t - now).max(0.0)), timer, &mut handles) {
            APP.with_borrow_mut(|a| a.iter_mut().for_each(|a| a.wins.iter_mut().for_each(|w| w.came(h))));
        }
    }
    if let Some(App { wins, .. }) = APP.take() {
        wins.into_iter().for_each(|w| {
            drag::refuse(w.hand);
            w.close()
        });
    }
    // The pages are gone, and with them their hold on the shell.
    match Rc::try_unwrap(shell) {
        Ok(s) => s.shutdown(),
        Err(_) => eprintln!("[app] something still holds the shell"),
    }
    hwnd::destroy(main);
    Ok(())
}

/// Until a message comes, one of these is signalled, or so many seconds have gone by. Answers which
/// was signalled; waiting for it has used that signal up.
fn sleep(secs: Option<f64>, timer: Option<HANDLE>, handles: &mut Vec<HANDLE>) -> Option<HANDLE> {
    if secs == Some(0.0) && handles.is_empty() {
        return None;
    }
    let mut ms = secs.map_or(INFINITE, |s| (s * 1000.0).ceil().min(1.0e8) as u32);
    // Windows' ordinary timeouts are a 64th of a second long; frames need better.
    if let (Some(t), Some(s)) = (timer, secs.filter(|s| *s < 0.1)) {
        let due = -((s * 1.0e7) as i64).max(1);
        // SAFETY: the timer is ours, and the time is read during the call.
        if unsafe { SetWaitableTimer(t, &due, 0, None, None, false) }.is_ok() {
            handles.push(t);
            ms = ms.saturating_add(20);
        }
    }
    // SAFETY: the handles are alive: they belong to windows only this thread closes.
    let woke = unsafe { MsgWaitForMultipleObjectsEx(Some(handles), ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
    handles.get(woke.0.wrapping_sub(WAIT_OBJECT_0.0) as usize).copied()
}

impl App {
    fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }
    fn index(&self, h: isize) -> Option<usize> {
        self.wins.iter().position(|w| w.hand.0 as isize == h || w.show.0 as isize == h)
    }

    /// Everything there is to do now. Answers when there will be more, and what to wait for.
    fn turn(&mut self) -> (Option<f64>, Vec<HANDLE>) {
        self.notes();
        let now = self.now();
        self.wins.iter_mut().for_each(|w| w.rouse(now));
        // Before anything that could move a window: they carry places in their window as it was.
        for (h, input) in hwnd::inputs() {
            self.input(h, input);
        }
        for post in self.mail.take() {
            self.post(post);
        }
        let asides: Vec<_> = self.asides.borrow_mut().drain(..).collect();
        for aside in asides {
            match aside {
                Aside::Settings(s) => self.dress(&s),
                Aside::Window(label, what) => self.command(&label, &what),
                Aside::LetGo(label) => {
                    // SAFETY: no preconditions; only this thread's own capture is let go.
                    let _ = unsafe { ReleaseCapture() };
                    if let Some(w) = self.wins.iter_mut().find(|w| w.label == label) {
                        w.page.cancel();
                        w.dirty = true;
                    }
                }
            }
        }
        let now = self.now();
        let mut next = self.follow(now);
        if let Some(mut s) = self.script.take() {
            next.extend(s.turn(self, now));
            self.script = Some(s);
        }
        let (mut handles, mut failed) = (Vec::new(), false);
        for w in &mut self.wins {
            failed |= !w.turn(&mut self.stage, now, self.awake);
            if let Some(text) = w.page.copied() {
                clip::write(self.main, &text);
            }
            w.mind_keys(false);
            let (cursor, tip) = (w.page.cursor(), w.page.tip().filter(|_| w.visible));
            let mut changed = false;
            hwnd::hint(w.hand, |h| changed = std::mem::replace(&mut h.cursor, cursor) != cursor);
            if changed && self.follow.as_ref().is_none_or(|f| f.window == w.hand.0 as isize) {
                hwnd::cursor(cursor);
            }
            self.tips.set(w.hand, tip, now);
        }
        if failed {
            self.stage.check();
        }
        next.extend(self.films.turn(&mut self.wins, &self.mail, self.awake, self.clear, now));
        for (label, on) in self.films.news.drain(..) {
            self.shell.invoke(&label, "glass:protect", vec![json!(on)], Box::new(|_| {}));
        }
        let large = self.wins.iter().any(Win::is_large);
        next.extend(self.stage.rest(large, now));
        next.extend(self.tips.turn(now));
        for w in &self.wins {
            let (at, handle) = w.next(self.awake);
            next.extend(at);
            handles.extend(handle);
        }
        if !self.asides.borrow().is_empty() {
            next.push(now);
            handles.clear();
        }
        // Windows can wait for 63 things and messages; there are never that many notches.
        handles.truncate(60);
        (next.into_iter().min_by(f64::total_cmp), handles)
    }

    fn notes(&mut self) {
        let (settings, display) = NOTES.take();
        if settings {
            self.clear = clear();
        }
        if settings && calm() != self.calm {
            self.calm = !self.calm;
            for w in &mut self.wins {
                w.page.calm(self.calm);
                w.dirty = true;
            }
        }
        if let Some(on) = display {
            // A script goes on without anyone looking.
            self.awake = on || self.script.is_some();
            if self.script.is_some() {
                println!("the display is {}", if on { "on" } else { "off" });
            }
            self.wins.iter_mut().for_each(|w| w.dirty = true);
        }
    }

    /// A press of one of a window's own buttons.
    fn command(&mut self, label: &str, what: &str) {
        let Some(w) = self.wins.iter().find(|w| w.label == label) else { return };
        // SAFETY: a window of this thread.
        unsafe {
            match what {
                pages::MINIMIZE => drop(ShowWindow(w.show, SW_MINIMIZE)),
                pages::MAXIMIZE => drop(ShowWindow(w.show, if IsZoomed(w.show).as_bool() { SW_RESTORE } else { SW_MAXIMIZE })),
                pages::CLOSE => self.close(label, true),
                _ => {}
            }
        }
    }

    /// The colours of the theme these settings name.
    fn dress(&mut self, settings: &Value) {
        let theme = settings["theme"].as_str().unwrap_or_default();
        if theme != self.theme || self.theme.is_empty() {
            self.theme = theme.into();
            self.vars = Theme::by_key(theme).vars();
            for w in &mut self.wins {
                w.page.vars(self.vars.clone());
                w.dirty = true;
            }
        }
    }

    fn post(&mut self, post: Post) {
        match post {
            Post::Shell(e) => self.shell_event(e),
            Post::Reply { window, ticket, mut value } => {
                if let Some(w) = self.wins.iter_mut().find(|w| w.label == window) {
                    if let Some([x, y]) = value["screen"].as_array().map(Vec::as_slice) {
                        let p = w.from_screen(x.as_i64().unwrap_or(0) as i32, y.as_i64().unwrap_or(0) as i32);
                        value["at"] = json!({ "x": p.x, "y": p.y });
                    }
                    w.page.reply(ticket, value);
                    w.dirty = true;
                }
            }
            Post::Card(made) => {
                let waiting = self.wins.iter().any(Win::is_large);
                self.stage.card_came(made, waiting);
                // The next frame of what is large comes from the card.
                self.wins.iter_mut().filter(|w| w.is_large()).for_each(Win::redraw);
            }
            Post::Behind { window, picture } => self.films.behind(&mut self.wins, &window, picture),
            Post::Glow(picture) => self.films.glow(&mut self.wins, picture),
        }
    }

    fn emit(&mut self, to: Option<&str>, except: Option<&str>, channel: &str, args: Vec<Value>) {
        if channel == "store:changed" && args.first().is_some_and(|k| k == "settings") {
            self.dress(&args[1]);
        }
        let args = Value::Array(args);
        for w in &mut self.wins {
            if to.is_none_or(|t| t == w.label) && except.is_none_or(|e| e != w.label) {
                w.page.emit(channel, &args);
                w.dirty = true;
            }
        }
    }

    fn shell_event(&mut self, e: ShellEvent) {
        match e {
            ShellEvent::Emit { window, except, channel, args } => self.emit(window.as_deref(), except.as_deref(), &channel, args),
            ShellEvent::Notches(places) => self.notches(places),
            ShellEvent::NotchVisible { id, visible } => {
                if let Some(w) = self.wins.iter_mut().find(|w| matches!(&w.kind, Kind::Notch(p) if p.id == id)) {
                    w.set_visible(visible);
                }
            }
            // Each notch is told its own with its place.
            ShellEvent::Zoom(_) => {}
            ShellEvent::CaptureExcluded(on) => self.wins.iter().for_each(|w| w.exclude(on)),
            ShellEvent::WindowCaptureExcluded { window, excluded } => {
                if let Some(w) = self.wins.iter().find(|w| w.label == window) {
                    w.exclude(excluded);
                }
            }
            // The page remembers by itself which section was open.
            ShellEvent::OpenSettings { .. } => self.open_settings(),
            ShellEvent::CloseSettings => self.close("settings", false),
            ShellEvent::CompanionOpen(v) => self.open_companion(&v),
            ShellEvent::CompanionClose(id) => self.close(&format!("companion-{id}"), false),
            ShellEvent::CompanionResize { id, expanded } => {
                if let Some(w) = self.wins.iter_mut().find(|w| w.kind == Kind::Companion(id.clone())) {
                    let (cw, ch) = if expanded { COMPANION_EXPANDED } else { COMPANION_COMPACT };
                    let s = w.scale as f64;
                    w.place(w.at, ((cw * s).round() as i32, (ch * s).round() as i32), w.scale);
                    // Nothing is left behind under what is smaller or larger now.
                    w.redraw();
                }
            }
            ShellEvent::CompanionMove { id, x, y } => {
                if let Some(w) = self.wins.iter_mut().find(|w| w.kind == Kind::Companion(id.clone())) {
                    let (scale, size) = (scale_at(x, y), w.size);
                    let by = scale / w.scale;
                    w.place((x, y), ((size.0 as f32 * by).round() as i32, (size.1 as f32 * by).round() as i32), scale);
                    tell_place(&self.shell, w);
                }
            }
            ShellEvent::TakeFocus { window, focus } => {
                if let Some(w) = self.wins.iter_mut().find(|w| w.label == window) {
                    w.keys_asked = focus;
                    w.mind_keys(focus);
                }
            }
            // The windows only take the mouse where the page has something.
            ShellEvent::IgnoreMouse { .. } => {}
            ShellEvent::Quit => self.quit = true,
        }
    }

    fn add(&mut self, label: String, kind: Kind, at: (i32, i32), size: (i32, i32), scale: f32) -> Option<&mut Win> {
        let bridge = Bridge { window: label.clone(), shell: Rc::downgrade(&self.shell), mail: self.mail.clone(), asides: self.asides.clone() };
        let mut page = Page::new(self.stage.gfx.clone(), Rc::new(bridge), Rc::new(SystemClock), pages::view(&kind));
        page.vars(self.vars.clone());
        page.calm(self.calm);
        match Win::new(&self.stage, label, kind, at, size, scale, page) {
            Ok(mut w) => {
                w.tally = self.script.is_some().then(Tally::default);
                w.exclude(self.shell.capture_excluded(&w.label));
                tell_place(&self.shell, &mut w);
                drag::accept(w.hand);
                self.wins.push(w);
                self.wins.last_mut()
            }
            Err(e) => {
                eprintln!("[app] a window could not be made: {e}");
                None
            }
        }
    }
    /// `by_user`: closed here, which the shell has yet to hear.
    fn close(&mut self, label: &str, by_user: bool) {
        let Some(i) = self.wins.iter().position(|w| w.label == label) else { return };
        let w = self.wins.remove(i);
        drag::refuse(w.hand);
        w.close();
        if by_user {
            self.shell.window_closed(label);
        }
    }

    /// One strip for each place. One whose display went is moved to a new one, so that it keeps
    /// its state.
    fn notches(&mut self, places: Vec<NotchPlace>) {
        let mut spare: Vec<String> = self.wins.iter().filter(|w| matches!(&w.kind, Kind::Notch(p) if !places.iter().any(|q| q.id == p.id))).map(|w| w.label.clone()).collect();
        for p in places {
            let scale = (p.scale * p.zoom) as f32;
            let (at, size) = ((p.work_area.x, p.work_area.y), (p.work_area.width, (STRIP_HEIGHT * p.scale).round() as i32));
            let old = self.wins.iter().position(|w| matches!(&w.kind, Kind::Notch(q) if q.id == p.id));
            let old = old.or_else(|| spare.pop().and_then(|l| self.wins.iter().position(|w| w.label == l)));
            match old {
                // Its calls carry the label it was made with, which the shell no longer knows: made anew.
                Some(i) if self.wins[i].label != p.window => {
                    let label = self.wins[i].label.clone();
                    self.close(&label, true);
                    self.add(p.window.clone(), Kind::Notch(p), at, size, scale);
                }
                Some(i) => {
                    let w = &mut self.wins[i];
                    w.kind = Kind::Notch(p);
                    w.place(at, size, scale);
                    tell_place(&self.shell, w);
                }
                None => {
                    self.add(p.window.clone(), Kind::Notch(p), at, size, scale);
                }
            }
        }
        for l in spare {
            self.close(&l, true);
        }
    }

    fn open_settings(&mut self) {
        if let Some(w) = self.wins.iter().find(|w| w.kind == Kind::Settings) {
            // SAFETY: a window of this thread.
            unsafe {
                if IsIconic(w.show).as_bool() {
                    let _ = ShowWindow(w.show, SW_RESTORE);
                }
                let _ = SetForegroundWindow(w.show);
            }
        } else {
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            // SAFETY: a live out pointer.
            let _ = unsafe { GetMonitorInfoW(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY), &mut m) };
            let (r, s) = (m.rcWork, scale_at(0, 0));
            let (w, h) = ((940.0 * s) as i32, (700.0 * s) as i32);
            let at = (r.left + (r.right - r.left - w) / 2, r.top + (r.bottom - r.top - h) / 2);
            if let Some(w) = self.add("settings".into(), Kind::Settings, at, (w, h), s) {
                w.set_visible(true);
            }
        }
    }

    fn open_companion(&mut self, v: &Value) {
        let n = |k: &str| v[k].as_i64().unwrap_or(0) as i32;
        let id = v["id"].as_str().unwrap_or_default().to_string();
        let (at, size, scale) = ((n("x"), n("y")), (n("width"), n("height")), v["scale"].as_f64().unwrap_or(1.0) as f32);
        match self.wins.iter().position(|w| w.kind == Kind::Companion(id.clone())) {
            Some(i) => {
                let size = self.wins[i].size;
                self.wins[i].place(at, size, scale);
                tell_place(&self.shell, &mut self.wins[i]);
            }
            None => {
                let label = v["window"].as_str().unwrap_or_default().to_string();
                if let Some(w) = self.add(label, Kind::Companion(id), at, size, scale) {
                    w.set_visible(true);
                }
            }
        }
    }

    fn input(&mut self, h: isize, input: Input) {
        let Some(i) = self.index(h) else { return };
        let now = self.now();
        let mods = keys::mods();
        let w = &mut self.wins[i];
        w.dirty = true;
        match input {
            Input::Move(x, y) => {
                w.page.pointer(Some(w.point(x, y)), mods);
                if w.is_notch() {
                    self.stage.call_card();
                    self.start_following(h, now);
                }
            }
            Input::Leave => w.page.pointer(None, mods),
            Input::Down(x, y, b) => {
                w.page.down(w.point(x, y), b, mods);
                w.mind_keys(true);
            }
            Input::Up(x, y, b) => w.page.up(w.point(x, y), b, mods),
            Input::Wheel(x, y, dx, dy) => w.page.wheel(w.point(x, y), dx * TURN, dy * TURN, mods),
            // The button coming up lets go of the mouse too: nothing is held by then.
            Input::Lost => w.page.cancel(),
            Input::Key(key, repeat) => match w.page.key(&key, repeat, mods) {
                Clip::Copy(s) => clip::write(self.main, &s),
                Clip::Paste => w.page.text(&clip::read(self.main)),
                Clip::None => {}
            },
            Input::Text(s) => w.page.text(&s),
            Input::Compose(s) => w.page.compose(&s),
            Input::Active(on) => w.page.active(on),
            Input::Size(cx, cy) => {
                if w.kind == Kind::Settings {
                    w.resized((cx, cy), w.scale);
                    // SAFETY: a window of this thread.
                    let full = unsafe { IsZoomed(w.show) }.as_bool();
                    w.page.emit(pages::MAXIMIZED, &json!([full]));
                }
            }
            Input::Scale(s) => {
                if w.kind == Kind::Settings {
                    w.resized(w.size, s);
                } else {
                    self.shell.displays_changed();
                }
            }
            Input::Moved => {
                if w.kind != Kind::Settings {
                    w.stay();
                }
            }
            Input::Close => {
                let label = w.label.clone();
                if !w.is_notch() {
                    return self.close(&label, true);
                }
            }
        }
        let w = &mut self.wins[i];
        if let Some(r) = w.page.typing().then(|| w.page.caret()).flatten() {
            let s = w.scale;
            let r = RECT { left: (r.x * s) as i32, top: (r.y * s) as i32, right: (r.right() * s) as i32, bottom: (r.bottom() * s) as i32 };
            hwnd::hint(w.hand, |h| h.caret = Some(r));
        }
    }

    // ---- for scripts

    pub fn end(&mut self) {
        self.quit = true;
    }
    pub fn windows(&mut self) -> impl Iterator<Item = &mut Win> {
        self.wins.iter_mut()
    }
    pub fn scripted(&mut self, window: &str, channel: &str, args: Vec<Value>, call: bool) {
        let labels: Vec<String> = self.wins.iter().map(|w| w.label.clone()).filter(|l| l.starts_with(window)).collect();
        for l in labels {
            if call {
                self.shell.invoke(
                    &l,
                    channel,
                    args.clone(),
                    Box::new(|r| {
                        if let Err(e) = r {
                            println!("{e}")
                        }
                    }),
                );
            } else {
                self.emit(Some(&l), None, channel, args.clone());
            }
        }
    }
    /// Something reaches a window as if Windows had reported it.
    pub fn report(&mut self, window: &str, what: impl FnOnce(&Win) -> Input) {
        if let Some(w) = self.wins.iter().find(|w| w.label.starts_with(window)) {
            let (h, input) = (w.hand.0 as isize, what(w));
            self.input(h, input);
        } else {
            println!("no window called {window}");
        }
    }
    pub fn pretend_drop(&mut self, window: &str, x: f32, y: f32, file: PathBuf) -> bool {
        let Some(w) = self.wins.iter().find(|w| w.label.starts_with(window)) else { return false };
        let (h, x, y) = (w.hand, w.at.0 + (x * w.scale) as i32, w.at.1 + (y * w.scale) as i32);
        let wanted = self.dragged(h, Drag::Over(x, y, std::slice::from_ref(&file), ""));
        self.dragged(h, Drag::Dropped(x, y, vec![file], String::new()));
        wanted
    }
    pub fn picture(&mut self, window: &str, file: &std::path::Path) -> windows::core::Result<()> {
        let Some(w) = self.wins.iter().find(|w| w.label.starts_with(window)) else { return Ok(()) };
        let device = self.stage.device(true)?;
        Offscreen::render(&device, &self.stage.gfx, w.size.0 as u32, w.size.1 as u32, w.scale, |c| w.page.paint(c))?.save_png(file)
    }
    /// The pointer goes to a point of a window's page, or away from all of them.
    pub fn pretend(&mut self, window: &str, at: Option<(f32, f32)>) {
        let now = self.now();
        let mut held = None;
        for w in &mut self.wins {
            let at = at.filter(|_| w.label.starts_with(window));
            w.dirty = true;
            w.page.pointer(at.map(|(x, y)| pt(x, y)), Default::default());
            if let Some((x, y)) = at {
                self.pretended = Some((w.at.0 + (x * w.scale) as i32, w.at.1 + (y * w.scale) as i32));
                held = Some(w.hand.0 as isize);
            }
        }
        match held {
            Some(h) => {
                self.stage.call_card();
                self.start_following(h, now);
            }
            None => self.pretended = Some((-10_000, 10_000)),
        }
    }

    fn start_following(&mut self, window: isize, now: f64) {
        if self.follow.as_ref().is_none_or(|f| f.window != window) {
            self.follow = Some(Follow { window, last: (i32::MIN, 0), moved: now, next: now });
        } else if let Some(f) = &mut self.follow {
            f.next = f.next.min(now + FOLLOW);
        }
    }
    /// Tells a notch where the pointer is, which its window does not hear once it is outside.
    fn follow(&mut self, now: f64) -> Vec<f64> {
        let Some(f) = &mut self.follow else { return vec![] };
        if now < f.next {
            return vec![f.next];
        }
        if !self.awake {
            // Nobody is there to move it. This goes on when the display comes back.
            return vec![];
        }
        // Less often once it rests. Should it move on the window again, that is heard at once.
        f.next = now + if now - f.moved > 2.0 { 0.25 } else { FOLLOW };
        let next = f.next;
        let mut p = POINT::default();
        // SAFETY: a live out pointer. It fails while the screen is locked.
        let mut there = unsafe { GetCursorPos(&mut p) }.is_ok();
        if let Some((x, y)) = self.pretended {
            (p, there) = (POINT { x, y }, true);
        }
        let (window, moved) = (f.window, there && f.last != (p.x, p.y));
        if moved {
            (f.last, f.moved) = ((p.x, p.y), now);
        }
        let still = now - f.moved;
        let Some(i) = self.index(window) else {
            self.follow = None;
            return vec![];
        };
        let w = &mut self.wins[i];
        let at = w.from_screen(p.x, p.y);
        let away = w.page.away(at.x, at.y);
        if moved {
            let args = json!([{ "x": at.x, "y": at.y, "away": away.is_finite().then_some(away) }]);
            w.page.emit("notch:cursor", &args);
            w.dirty = true;
        } else if still > GONE.1 && (away > GONE.0 || (away > 0.0 && !w.is_large())) {
            self.follow = None;
            return vec![];
        }
        vec![next]
    }

    fn dragged(&mut self, h: HWND, what: Drag) -> bool {
        let now = self.now();
        let Some(i) = self.index(h.0 as isize) else { return false };
        self.start_following(h.0 as isize, now);
        let w = &mut self.wins[i];
        w.rouse(now);
        w.dirty = true;
        let wanted = match what {
            Drag::Over(x, y, files, text) => w.page.drag_over(w.from_screen(x, y), files, text),
            Drag::Left => {
                w.page.drag_leave();
                false
            }
            Drag::Dropped(x, y, files, text) => {
                w.page.drop(w.from_screen(x, y), files, text);
                true
            }
        };
        wake();
        wanted
    }
}

/// A page is told where it is, for what is carried across the desktop. Settings has nothing to carry.
fn tell_place(shell: &Shell, w: &mut Win) {
    if w.kind != Kind::Settings {
        let (x, y) = shell.to_dips(w.at.0, w.at.1);
        w.page.moved(x as f32, y as f32);
    }
}

fn scale_at(x: i32, y: i32) -> f32 {
    let (mut dx, mut dy) = (96, 96);
    // SAFETY: live out pointers.
    let _ = unsafe { GetDpiForMonitor(MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTOPRIMARY), MDT_EFFECTIVE_DPI, &mut dx, &mut dy) };
    dx as f32 / 96.0
}
