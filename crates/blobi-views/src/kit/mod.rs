//! What the views share: how things move, the card, the small parts, and JavaScript's own ways of
//! rounding and writing numbers and dates.
pub mod calculator;
pub mod dock_icons;
pub mod frame;
pub mod icu;
pub mod js;
pub mod media_controls;
pub mod motion;
pub mod orb;
pub mod parts;
pub mod parts_image;
pub mod size;
pub mod slider;
pub mod sun;
pub mod text;
pub mod tile;
pub mod time;
pub mod widgets;

pub use frame::{clock, frame, needs};
pub use media_controls::glyph;
pub use motion::*;
pub use parts::{burst, control, media_key, ring, rolling, round, title, title_of, Ring, Round, Shot, Tone};
pub use parts_image::picture;
pub use size::{fit_box, widget_size, WidgetBox};
pub use slider::{slider, Slider};
pub use text::{animated_phrase, scrolling_text};
pub use tile::{bar, tile, tile_label, Alone, Tile, TILE, TILE_GAP};
