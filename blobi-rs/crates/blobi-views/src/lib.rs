//! blobi-views: every surface Blobi shows, written over `blobi-ui` with the web app's own classes.
//!
//! Nothing here touches a window or the backend: a view asks for things by channel name through
//! the page's `Bridge`, so the same code runs in the app and in the parity check.
pub mod data;
pub mod kit;
pub mod views;
