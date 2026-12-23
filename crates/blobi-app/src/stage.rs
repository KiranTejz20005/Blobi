//! What windows are drawn with. The small closed notch is drawn in software, which costs little
//! memory and wakes nothing; the graphics card draws while something large is on show. It is made
//! ready once, soon after starting, and kept: starting it takes longer than the notch takes to open,
//! and would be seen as stutter each time.
use crate::post::{Mailbox, Post};
use blobi_ui::gfx::{Composer, Device, Driver, Driving, Gfx, Image};
use std::rc::Rc;
use windows::core::Result;
use windows::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows::Win32::System::Threading::GetCurrentProcess;

/// How long what was made for drawing is kept with nothing large to draw: the notch is often opened
/// again soon.
const KEEP: f64 = 12.0;
/// How long after starting the card is made ready, once nothing else is going on.
const SOON: f64 = 1.5;

pub struct Stage {
    pub gfx: Rc<Gfx>,
    pub composer: Composer,
    soft: Option<Rc<Device>>,
    card: Option<Rc<Device>>,
    /// Being made on another thread.
    coming: bool,
    /// This PC has none that works; do not ask again until something changes.
    barren: bool,
    idle_since: Option<f64>,
    /// What only the last large thing needed, or starting, has been handed back.
    settled: bool,
    mail: Mailbox,
}

impl Stage {
    pub fn new(mail: Mailbox) -> Result<Stage> {
        Ok(Stage { gfx: Gfx::new()?, composer: Composer::new()?, soft: None, card: None, coming: false, barren: false, idle_since: None, settled: false, mail })
    }

    /// Something large is about to be shown.
    pub fn call_card(&mut self) {
        self.idle_since = None;
        if self.card.as_ref().is_some_and(|c| c.lost()) {
            // Reset or updated since it was last used.
            self.check();
        }
        self.fetch_card();
    }
    fn fetch_card(&mut self) {
        if self.card.is_some() || self.coming || self.barren {
            return;
        }
        self.coming = true;
        let mail = self.mail.clone();
        let made = std::thread::Builder::new().name("card".into()).spawn(move || mail.put(Post::Card(Driving::new(Driver::Auto).ok())));
        self.coming = made.is_ok();
    }
    /// `waiting`: something large is on show already, and better drawn at once.
    pub fn card_came(&mut self, made: Option<Driving>, waiting: bool) {
        self.coming = false;
        self.card = made.and_then(|d| Device::on(&self.gfx, d).ok());
        self.barren = self.card.is_none();
        if let Some(d) = self.card.as_ref().filter(|_| !waiting) {
            if let Err(e) = d.rehearse(&self.gfx) {
                eprintln!("[app] rehearsing: {e}");
            }
        }
    }

    /// The card when it is wanted and there, else software.
    pub fn device(&mut self, large: bool) -> Result<Rc<Device>> {
        if large {
            self.call_card();
            if let Some(d) = &self.card {
                return Ok(d.clone());
            }
        }
        if let Some(d) = &self.soft {
            return Ok(d.clone());
        }
        let d = Device::new(&self.gfx, Driver::Software)?;
        self.soft = Some(d.clone());
        Ok(d)
    }

    /// Drawing failed: whatever devices are gone are forgotten, to be made anew. The card goes in
    /// any case: it may fail without saying that it is lost, and software draws meanwhile.
    pub fn check(&mut self) {
        if let Some(card) = self.card.take() {
            Image::unload_all(&card);
        }
        if let Some(gone) = self.soft.take_if(|d| d.lost()) {
            Image::unload_all(&gone);
        }
        self.barren = false;
    }

    /// Gives back what drawing needed once nothing large has been shown for a while, and makes the
    /// card ready the first time. Answers when to look again. Memory goes back to Windows with it:
    /// most of what was touched by then is code and data that a closed notch never comes back to.
    /// What it does need is still in memory and mapped in again at its next use. Only once after each
    /// use, never on a timer.
    pub fn rest(&mut self, large: bool, now: f64) -> Option<f64> {
        if large {
            (self.idle_since, self.settled) = (None, false);
            return None;
        }
        if self.settled {
            return None;
        }
        let since = *self.idle_since.get_or_insert(now);
        if now < since + SOON {
            return Some(since + SOON);
        }
        self.fetch_card();
        if now < since + KEEP {
            return Some(since + KEEP);
        }
        self.idle_since = None;
        // Letters, paths and pictures stay: making them again would hold up the next opening.
        for d in [&self.card, &self.soft].into_iter().flatten() {
            d.trim();
        }
        self.settled = true;
        // SAFETY: this process's own pseudo handle.
        let _ = unsafe { K32EmptyWorkingSet(GetCurrentProcess()) };
        None
    }
}
