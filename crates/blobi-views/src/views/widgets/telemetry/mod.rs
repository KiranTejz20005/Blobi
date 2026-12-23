//! The sky and the machine: weather, sun, air, batteries, load, disks, sound, light, network.
mod batteries;
mod controls;
mod load;
mod screen;
mod sky;
mod storage;
mod weather;

pub use batteries::batteries;
pub use controls::{brightness, network, toggles, volume};
pub use load::system;
pub use screen::{screen_time, screen_week};
pub use sky::{air, sun, wind};
pub use storage::storage;
pub use weather::weather;

use super::WidgetData;

/// "Pune" of "Pune, India".
fn city(name: &str) -> &str {
    name.split(',').next().unwrap_or(name)
}
