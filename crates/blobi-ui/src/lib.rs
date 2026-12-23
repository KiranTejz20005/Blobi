//! blobi-ui: the native drawing, motion and interaction toolkit behind every Blobi surface.
//!
//! `geom`, `anim` and `theme` are plain Rust with no Windows calls, so they are unit tested directly.
pub mod anim;
pub mod css;
pub mod geom;
pub mod gfx;
pub mod icons;
pub mod theme;
pub mod ui;

pub use anim::{Animated, Curve, Motion, Spring};
pub use geom::{Color, Point, Rect, Size};
pub use theme::{Theme, ThemeId};
