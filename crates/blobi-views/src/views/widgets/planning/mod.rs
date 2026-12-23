//! Calendar, clocks to count with, lists and what comes next.
mod dates;
mod lists;
mod stopwatch;
#[cfg(test)]
mod tests;
mod timer;
mod upcoming;

pub use dates::{calendar, countdown, progress, week};
pub use lists::{reminders, tasks};
pub use stopwatch::stopwatch;
pub use timer::timer;
pub use upcoming::{agenda, events, next_up};

use super::WidgetData;
