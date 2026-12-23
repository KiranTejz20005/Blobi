//! The notch: its shell, what it says when closed, the dock, the circles beside it, and the page
//! that decides which view is open.
pub mod ambient;
pub mod backdrop;
mod bar;
mod cards;
pub mod chassis;
mod dock;
mod home;
mod limits;
mod live;
mod moments;
mod pieces;
mod satellite;

pub use home::page;
