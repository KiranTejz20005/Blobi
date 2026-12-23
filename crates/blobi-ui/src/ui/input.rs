//! What handlers are told.
use crate::geom::Rect;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Button {
    #[default]
    Left,
    Middle,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}

/// One event, as the handler it is given to sees it.
#[derive(Clone, Debug, Default)]
pub struct Ev {
    /// The pointer, in the window's pixels.
    pub x: f32,
    pub y: f32,
    /// The box of the element whose handler this is.
    pub rect: Rect,
    /// The element itself was hit, not something in it.
    pub target_is_self: bool,
    pub button: Button,
    pub mods: Mods,
    /// Named as in JavaScript: `a`, `Enter`, `ArrowLeft`, ` `.
    pub key: String,
    pub repeat: bool,
    /// The pointer is on a text field; for the wheel, one with more in it than it shows.
    pub on_field: bool,
    /// How far a wheel or touchpad moved; for a scroll, how much further it can go.
    pub dx: f32,
    pub dy: f32,
    /// Files held over the window or dropped on it.
    pub files: Vec<PathBuf>,
    /// Text or a link dropped on it.
    pub text: String,
    pub(crate) stopped: bool,
    pub(crate) prevented: bool,
    pub(crate) captured: bool,
}

impl Ev {
    /// Elements further out do not hear of it.
    pub fn stop(&mut self) {
        self.stopped = true;
    }
    /// What would have happened by itself does not.
    pub fn prevent(&mut self) {
        self.prevented = true;
    }
    /// Until the button is let go, this element hears every move wherever the pointer is.
    pub fn capture(&mut self) {
        self.captured = true;
    }
    pub fn is(&self, key: &str) -> bool {
        self.key == key
    }
}
