//! One window of Blobi's: a page, where it is shown, and what takes its clicks.
use crate::hwnd::{self, Class, Framed};
use crate::script::Tally;
use crate::stage::Stage;
use blobi_shell::NotchPlace;
use blobi_ui::geom::{pt, Point, Rect};
use blobi_ui::gfx::{Mount, Target};
use blobi_ui::ui::{Frame, Page};
use std::rc::Rc;
use windows::core::{w, Result};
use windows::Win32::Foundation::{HWND, RECT, WAIT_OBJECT_0};
use windows::Win32::System::Threading::WaitForSingleObject;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The closed notch, its moments and their shadows fit in this much of the strip's top. While
/// nothing hangs lower, only this much is drawn.
const BAND: f32 = 104.0;
/// It fits in this much of the strip's width too, around the middle, unless something long is told.
const REACH: f32 = 720.0;
/// Room for shadows around what is known to be there.
const SHADOW: f32 = 36.0;
/// How long to stay large after the last thing that needed it.
const LINGER: f64 = 0.8;
/// Things that only go round and round do so at about this many frames a second: as many as divide the
/// screen's own rate evenly, and no fewer than this while something large is open.
const CALM_RATE: f64 = 60.0;
/// How long a screen's rate is believed before asking again.
const RATE_KNOWN: f64 = 5.0;
/// A frame that does not come: the display sleeps, or something else has it.
const PATIENCE: f64 = 0.25;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Notch(NotchPlace),
    Settings,
    Companion(String),
}

pub struct Win {
    pub label: String,
    pub kind: Kind,
    /// What is seen.
    pub show: HWND,
    /// What takes the mouse and the keys; the same window when it has a frame.
    pub hand: HWND,
    pub page: Page,
    mount: Mount,
    target: Option<Target>,
    /// Its top left on the screen, and its size, in pixels.
    pub at: (i32, i32),
    pub size: (i32, i32),
    /// Pixels to one of the page's.
    pub scale: f32,
    pub visible: bool,
    /// It has been put on the screen, which waits for its first picture.
    up: bool,
    /// Something happened: step at the next chance.
    pub dirty: bool,
    moving: bool,
    /// It moves only round and round.
    looping: bool,
    wake: Option<f64>,
    /// What is on show is out of date.
    stale: bool,
    ready: bool,
    asked: Option<f64>,
    last: f64,
    /// The time the page was last told.
    told: f64,
    /// Seconds from one refresh of its screen to the next, and when that was asked.
    beat: f64,
    beat_asked: f64,
    /// Drawing failed: not again before this.
    retry: f64,
    large: bool,
    /// Closed, and nothing reaches out of the middle.
    narrow: bool,
    small_since: Option<f64>,
    shape: Option<Vec<RECT>>,
    /// The shell asked for the keyboard to come here.
    pub keys_asked: bool,
    wants_keys: bool,
    /// Who had the keyboard before.
    before: HWND,
    /// Kept while a script measures.
    pub tally: Option<Tally>,
}

fn same(a: &RECT, b: &RECT) -> bool {
    (a.left, a.top, a.right, a.bottom) == (b.left, b.top, b.right, b.bottom)
}

/// How many refreshes there are from one frame to the next of what only goes round and round.
fn lap(beat: f64, large: bool) -> f64 {
    let turns = 1.0 / (beat * CALM_RATE);
    if large { (turns + 0.05).floor() } else { turns.round() }.max(1.0)
}

/// See `Win::time`. Never goes back, nor far from `now`.
fn steady(last: f64, now: f64, beat: f64, moving: bool) -> f64 {
    let turns = ((now - last) / beat).round().max(1.0);
    if !moving || turns > 8.0 {
        return now.max(last);
    }
    let next = last + turns * beat;
    (next + 0.1 * (now - next)).min(now + 1.5 * beat).max(last)
}

impl Win {
    pub fn new(stage: &Stage, label: String, kind: Kind, at: (i32, i32), size: (i32, i32), scale: f32, page: Page) -> Result<Win> {
        let r = RECT { left: at.0, top: at.1, right: at.0 + size.0, bottom: at.1 + size.1 };
        let (show, hand) = if kind == Kind::Settings {
            let h = hwnd::create(Class::Framed, w!("Blobi Settings"), r)?;
            hwnd::hint(h, |i| i.framed = Some(Framed { least: ((760.0 * scale) as i32, (560.0 * scale) as i32), ..Default::default() }));
            (h, h)
        } else {
            let show = hwnd::create(Class::Glass, w!("Blobi"), r)?;
            let hand = hwnd::create(Class::Hand, w!("Blobi"), r)?;
            hwnd::shape(hand, &[]);
            (show, hand)
        };
        let mount = stage.composer.mount(show)?;
        let mut size = size;
        if kind == Kind::Settings {
            let mut c = RECT::default();
            // SAFETY: a live window and out pointer.
            unsafe { GetClientRect(show, &mut c)? };
            size = (c.right, c.bottom);
        }
        let mut w = Win {
            label,
            kind,
            show,
            hand,
            page,
            mount,
            target: None,
            at,
            size,
            scale,
            visible: false,
            up: false,
            dirty: true,
            moving: false,
            looping: false,
            wake: None,
            stale: true,
            ready: false,
            asked: None,
            last: 0.0,
            told: 0.0,
            beat: 1.0 / 60.0,
            beat_asked: f64::NEG_INFINITY,
            retry: 0.0,
            large: false,
            narrow: false,
            small_since: None,
            shape: Some(vec![]),
            keys_asked: false,
            wants_keys: false,
            before: HWND::default(),
            tally: None,
        };
        w.large = !w.is_notch();
        w.fit();
        Ok(w)
    }

    pub fn is_notch(&self) -> bool {
        matches!(self.kind, Kind::Notch(_))
    }
    pub fn is_large(&self) -> bool {
        self.large && self.visible
    }
    fn fit(&mut self) {
        self.page.resize(self.size.0 as f32 / self.scale, self.size.1 as f32 / self.scale);
        self.dirty = true;
    }
    fn page_width(&self) -> f32 {
        self.size.0 as f32 / self.scale
    }
    /// A film has a new picture. What goes round and round shows it in its next frame; else it gets one.
    pub fn filmed(&mut self) {
        self.dirty |= !(self.moving && self.looping);
    }
    pub fn resized(&mut self, size: (i32, i32), scale: f32) {
        if (size, scale) != (self.size, self.scale) && size.0 > 0 && size.1 > 0 {
            (self.size, self.scale) = (size, scale);
            self.stale = true;
            self.fit();
        }
    }
    pub fn on_card(&self) -> bool {
        self.target.as_ref().is_some_and(|t| t.device().is_card())
    }
    pub fn redraw(&mut self) {
        (self.dirty, self.stale) = (true, true);
    }
    /// Puts it elsewhere on the screen, or at another size.
    pub fn place(&mut self, at: (i32, i32), size: (i32, i32), scale: f32) {
        if (at, size) != (self.at, self.size) {
            for h in [self.show, self.hand] {
                // SAFETY: windows of this thread.
                let _ = unsafe { SetWindowPos(h, None, at.0, at.1, size.0, size.1, SWP_NOZORDER | SWP_NOACTIVATE) };
            }
            self.at = at;
        }
        self.resized(size, scale);
    }

    /// A pixel of the window as a point of the page.
    pub fn point(&self, x: i32, y: i32) -> Point {
        pt(x as f32 / self.scale, y as f32 / self.scale)
    }
    pub fn from_screen(&self, x: i32, y: i32) -> Point {
        if self.kind == Kind::Settings {
            // This one the user moves about.
            let mut p = windows::Win32::Foundation::POINT { x, y };
            // SAFETY: a window of this thread and a live out pointer.
            let _ = unsafe { windows::Win32::Graphics::Gdi::ScreenToClient(self.hand, &mut p) };
            return self.point(p.x, p.y);
        }
        self.point(x - self.at.0, y - self.at.1)
    }
    fn pixels(&self, r: Rect) -> RECT {
        let s = self.scale;
        RECT {
            left: ((r.x * s).floor() as i32).clamp(0, self.size.0),
            top: ((r.y * s).floor() as i32).clamp(0, self.size.1),
            right: ((r.right() * s).ceil() as i32).clamp(0, self.size.0),
            bottom: ((r.bottom() * s).ceil() as i32).clamp(0, self.size.1),
        }
    }

    /// When it has something to do next, and what it waits for before it can.
    pub fn next(&self, awake: bool) -> (Option<f64>, Option<windows::Win32::Foundation::HANDLE>) {
        let shown = self.visible && awake;
        let busy = self.dirty || (self.moving && shown);
        match &self.target {
            // Due already, and waiting for the last picture to be on screen.
            Some(t) if shown && !busy && !self.ready && self.asked.is_some() => (self.asked.map(|a| a + PATIENCE), Some(t.ready())),
            _ if !busy => (self.wake, None),
            Some(t) if shown && !self.ready => (Some(self.asked.unwrap_or(self.last) + PATIENCE), Some(t.ready())),
            _ => (Some(self.not_before()), None),
        }
    }
    fn not_before(&self) -> f64 {
        let next = if self.dirty || !self.looping { 0.0 } else { self.told + lap(self.beat, self.large) * self.beat };
        next.max(self.retry)
    }

    /// The time to show things at. Frames reach the screen one refresh apart, but this thread is woken
    /// for them now a little sooner, now a little later: going by the clock alone, things would move by
    /// uneven steps. So time goes on by whole refreshes, and only leans towards the clock.
    fn time(&mut self, now: f64) -> f64 {
        if (!self.moving || self.looping) && now > self.beat_asked + RATE_KNOWN {
            self.beat_asked = now;
            self.beat = hwnd::refresh(self.show).map_or(1.0 / 60.0, |hz| 1.0 / hz);
        }
        steady(self.told, now, self.beat, self.moving)
    }

    /// Something is about to happen to the page. While it moves its own time is right: the next frame's
    /// follows on from it.
    pub fn rouse(&mut self, now: f64) {
        if !self.moving || now > self.told + 8.0 * self.beat {
            self.page.clock(now);
        }
    }

    /// The loop's wait ended with this window's handle. That took the signal, so asking the handle
    /// again would find nothing: it has to be remembered here.
    pub fn came(&mut self, handle: windows::Win32::Foundation::HANDLE) {
        self.ready |= self.target.as_ref().is_some_and(|t| t.ready() == handle);
    }

    /// Brings the page up to now and shows it. False when drawing failed.
    pub fn turn(&mut self, stage: &mut Stage, now: f64, awake: bool) -> bool {
        if now < self.retry {
            return true;
        }
        let shown = self.visible && awake;
        let woken = self.wake.is_some_and(|w| w <= now);
        if !(self.dirty || woken || (self.moving && shown && now >= self.not_before())) {
            return true;
        }
        let mut late = false;
        if let Some(t) = self.target.as_ref().filter(|_| shown && !self.ready) {
            // SAFETY: the target's own handle. A signal found here is taken, and kept in `ready`.
            self.ready = unsafe { WaitForSingleObject(t.ready(), 0) } == WAIT_OBJECT_0;
            late = now >= *self.asked.get_or_insert(now) + PATIENCE;
            if !self.ready && !late {
                return true;
            }
        }
        self.asked = None;
        let began = std::time::Instant::now();
        self.told = self.time(now);
        let Frame { paint, moving, looping, wake } = self.page.step(self.told);
        if let Some(t) = &mut self.tally {
            t.steps.push(began.elapsed().as_secs_f64());
        }
        (self.dirty, self.moving, self.looping, self.wake, self.last) = (false, moving, looping, wake, now);
        self.stale |= paint;
        self.look(stage, now);
        if !shown || !self.stale {
            return true;
        }
        let began = std::time::Instant::now();
        match self.paint(stage, late && !self.ready) {
            Ok(()) => {
                if let Some(t) = &mut self.tally {
                    t.frames.push((now, began.elapsed().as_secs_f64()));
                }
                self.stale = false;
                if !self.up {
                    self.up = true;
                    self.appear();
                }
                true
            }
            Err(e) => {
                eprintln!("[app] drawing {}: {e}", self.label);
                self.target = None;
                self.dirty = true;
                self.retry = now + 0.5;
                false
            }
        }
    }

    /// What the page is now means for its windows: how much of it to draw, where it takes the mouse.
    fn look(&mut self, stage: &mut Stage, now: f64) {
        if self.kind == Kind::Settings {
            let caption = blobi_views::views::settings::TITLE_BAR * self.scale;
            let holes = self.page.stops().into_iter().map(|r| self.pixels(r)).filter(|r| (r.top as f32) < caption).collect();
            return hwnd::hint(self.show, |h| {
                if let Some(f) = &mut h.framed {
                    (f.caption, f.holes) = (caption as i32, holes);
                }
            });
        }
        let parts = self.page.parts();
        if self.is_notch() {
            let low = parts.iter().map(|p| p.0.bottom()).fold(0.0, f32::max);
            if low + SHADOW > BAND {
                self.small_since = None;
                self.stale |= !std::mem::replace(&mut self.large, true);
                stage.call_card();
            } else if self.large {
                let since = *self.small_since.get_or_insert(now);
                if now >= since + LINGER {
                    (self.large, self.stale, self.small_since) = (false, true, None);
                } else {
                    let again = since + LINGER;
                    self.wake = Some(self.wake.map_or(again, |w| w.min(again)));
                }
            }
        }
        let middle = self.page_width() / 2.0;
        let reach = parts.iter().map(|p| (middle - p.0.x).max(p.0.right() - middle)).fold(0.0, f32::max);
        let narrow = self.is_notch() && !self.large && reach + SHADOW <= REACH / 2.0;
        self.stale |= std::mem::replace(&mut self.narrow, narrow) != narrow;
        let mut hit: Vec<RECT> = parts.iter().filter(|p| p.1.hit).map(|p| self.pixels(p.0)).filter(|r| r.right > r.left && r.bottom > r.top).collect();
        if !self.visible {
            hit.clear();
        }
        let old = self.shape.as_ref();
        if old.is_none_or(|old| old.len() != hit.len() || !old.iter().zip(&hit).all(|(a, b)| same(a, b))) {
            hwnd::shape(self.hand, &hit);
            self.shape = Some(hit);
        }
    }

    fn paint(&mut self, stage: &mut Stage, late: bool) -> Result<()> {
        let height = if self.large { self.size.1 } else { ((BAND * self.scale).ceil() as i32).min(self.size.1) };
        let wide = if self.narrow { ((REACH * self.scale).ceil() as i32).min(self.size.0) } else { self.size.0 };
        let left = (self.size.0 - wide) / 2;
        let (w, h) = (wide.max(1) as u32, height.max(1) as u32);
        let device = stage.device(self.large)?;
        let fits = self.target.as_ref().is_some_and(|t| Rc::ptr_eq(t.device(), &device));
        let (page, scale) = (&self.page, self.scale);
        if fits && self.kind == Kind::Settings {
            self.target.as_mut().unwrap().resize(w, h)?;
        }
        if let Some(t) = self.target.as_ref().filter(|t| fits && (t.left, t.width, t.height) == (left, w, h)) {
            t.paint(&stage.gfx, scale, late, |c| page.paint(c))?;
            self.ready = false;
            return Ok(());
        }
        // Another size or another device: the new picture takes the old one's place whole.
        let mut t = Target::new(&device, w, h)?;
        t.left = left;
        // SAFETY: the target's own handle; there is always room for the first frame.
        unsafe { WaitForSingleObject(t.ready(), 100) };
        t.paint(&stage.gfx, scale, false, |c| page.paint(c))?;
        self.mount.show(Some(&t))?;
        self.target = Some(t);
        self.ready = false;
        Ok(())
    }

    /// The window goes up with its first picture, not before.
    fn appear(&mut self) {
        // SAFETY: windows of this thread.
        unsafe {
            if self.kind == Kind::Settings {
                let _ = ShowWindow(self.show, SW_SHOW);
                let _ = SetForegroundWindow(self.show);
                return;
            }
            for h in [self.show, self.hand] {
                let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
        }
    }
    pub fn set_visible(&mut self, on: bool) {
        if self.visible == on {
            return;
        }
        self.visible = on;
        (self.dirty, self.stale) = (true, true);
        if !on {
            self.up = false;
            // Its pictures are not worth keeping while nobody sees them.
            let _ = self.mount.show(None);
            self.target = None;
            for h in [self.hand, self.show] {
                // SAFETY: windows of this thread.
                let _ = unsafe { ShowWindow(h, SW_HIDE) };
            }
        }
    }

    pub fn has_keys(&self) -> bool {
        // SAFETY: no preconditions.
        unsafe { GetForegroundWindow() == self.hand }
    }
    /// The keyboard comes when there is a use for it, and goes back to where it was after. `press`:
    /// the user just clicked here.
    pub fn mind_keys(&mut self, press: bool) {
        if self.kind == Kind::Settings {
            return;
        }
        let want = self.visible && (self.keys_asked || self.page.typing());
        let was = std::mem::replace(&mut self.wants_keys, want);
        let have = self.has_keys();
        // SAFETY: the windows may be gone by now, which only fails.
        unsafe {
            if want && !have && (press || !was) {
                self.before = GetForegroundWindow();
                let _ = SetForegroundWindow(self.hand);
                let _ = SetFocus(Some(self.hand));
            } else if was && !want && have && IsWindow(Some(self.before)).as_bool() {
                let _ = SetForegroundWindow(self.before);
            }
        }
    }

    /// Left out of screenshots and recordings, or not.
    pub fn exclude(&self, on: bool) {
        let how = if on { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
        for h in [self.show, self.hand] {
            // SAFETY: windows of this process.
            let _ = unsafe { SetWindowDisplayAffinity(h, how) };
        }
    }
    /// Windows moved it by itself, as when a display goes: back to where it is meant to be, which
    /// is also what places on it are worked out from.
    pub fn stay(&self) {
        for h in [self.show, self.hand] {
            let mut r = RECT::default();
            // SAFETY: windows of this thread and a live out pointer.
            unsafe {
                if GetWindowRect(h, &mut r).is_ok() && (r.left, r.top) != self.at {
                    let _ = SetWindowPos(h, None, self.at.0, self.at.1, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                }
            }
        }
    }
    pub fn close(mut self) {
        // What was being typed is kept, as when typing goes elsewhere.
        self.page.active(false);
        let Win { show, hand, mount, target, page, .. } = self;
        drop((page, target, mount));
        hwnd::destroy(hand);
        if show != hand {
            hwnd::destroy(show);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{lap, steady};

    #[test]
    fn frames_woken_unevenly_still_move_evenly() {
        let beat = 1.0 / 165.0;
        let late = [0.0, 0.002, 0.0005, 0.0025, 0.0, 0.001, 0.0022, 0.0003];
        let (mut told, mut steps) = (10.0, vec![]);
        for i in 1..200usize {
            let next = steady(told, 10.0 + i as f64 * beat + late[i % 8], beat, true);
            steps.push(next - told);
            told = next;
        }
        assert!(steps[20..].iter().all(|s| (s - beat).abs() < 0.0003), "{steps:?}");
    }

    #[test]
    fn loops_take_an_even_share_of_the_refreshes() {
        let laps = |hz: f64| (lap(1.0 / hz, true), lap(1.0 / hz, false));
        assert_eq!([60.0, 75.0, 120.0, 144.0, 165.0].map(laps), [(1.0, 1.0), (1.0, 1.0), (2.0, 2.0), (2.0, 2.0), (2.0, 3.0)]);
    }

    #[test]
    fn missed_refreshes_and_long_pauses_are_caught_up_with() {
        let beat = 0.01;
        assert!((steady(1.0, 1.03, beat, true) - 1.03).abs() < 1e-9);
        assert_eq!(steady(1.0, 5.0, beat, true), 5.0);
        assert_eq!(steady(1.0, 1.004, beat, false), 1.004);
        // Two frames at once: the second is for the next refresh, and a third does not run off.
        let two = steady(1.0, 1.0, beat, true);
        assert!(two > 1.008 && steady(two, 1.0, beat, true) <= 1.0 + 1.5 * beat);
    }
}
