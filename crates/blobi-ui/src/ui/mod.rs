//! Views, written the way the React app writes them: functions that describe elements with class
//! strings, state kept by hooks, movement described by poses. `Page` runs one window's worth.
mod cx;
mod field;
mod input;
mod keyframes;
mod layout;
mod motion;
mod node;
mod page;
mod paint;
mod svg;
mod tree;

pub use cx::{App, Bridge, Clock, Cx, Every, Film, State, SystemClock, Timeout, Undo};
pub use input::{Button, Ev, Mods};
pub use motion::{instant, pose, settle, spring, tween, Mv, Pose, Prop, Trans, Val, EASE_IN, EASE_IN_OUT, EASE_OUT, LINEAR};
pub use node::*;
pub use page::{Clip, Frame, Page, Tip};
pub use tree::unknown_classes;
