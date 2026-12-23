//! The part of CSS the UI is written in. Class strings are the React app's own, looked up in a table
//! generated from its compiled stylesheet, so a view ported here keeps its exact measurements.
pub mod style;
mod table;
pub mod value;

pub use style::{Align, Cond, Cursor, Lines, Style, Text, Vars, Wrap};
pub use value::{Env, Filter, Gradient, Len, Shadow, Transform};
