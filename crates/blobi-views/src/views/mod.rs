//! The surfaces, one folder for each part of the app.
pub mod companion;
pub mod glance;
pub mod notch;
pub mod panels;
pub mod settings;
pub mod widgets;

#[cfg(test)]
mod tests {
    use crate::data::desk::Desk;
    use serde_json::json;

    #[test]
    fn a_closed_window_leaves_nothing_behind() {
        for wait in [0.1, 1.5] {
            let mut settings = Desk::new((980.0, 720.0), json!({}), super::settings::page);
            settings.wait(wait);
            assert!(!settings.close(), "settings after {wait}");
            let mut notch = Desk::new((1920.0, 640.0), json!({}), super::notch::page);
            notch.wait(wait);
            notch.emit("notch:toggle", json!(null));
            notch.wait(wait);
            assert!(!notch.close(), "the notch after {wait}");
            let mut pal = Desk::new((340.0, 500.0), json!({}), |cx| super::companion::desktop(cx, "one"));
            pal.wait(wait);
            assert!(!pal.close(), "a companion after {wait}");
        }
    }
}
