//! The size a widget is being drawn at, handed down like a React context.
use super::widgets::{span, SizeKey};
use blobi_ui::ui::Cx;

/// `fit` is set where the widget sits in a grid cell of that size (the Widgets tab): its card then
/// fills the whole cell. Without it (Home cards) a widget keeps the size it always had.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WidgetBox {
    pub size: SizeKey,
    pub fit: bool,
}

/// The size this widget is drawn at, so it can lay itself out for it.
pub fn widget_size(cx: &Cx, fallback: SizeKey) -> SizeKey {
    cx.given::<WidgetBox>().map_or(fallback, |b| b.size)
}

/// The cell's pixels, when the widget is told to fill it.
pub fn fit_box(cx: &Cx) -> Option<(f32, f32)> {
    let b = cx.given::<WidgetBox>().filter(|b| b.fit)?;
    let (w, h) = b.size.dims();
    Some((span(w), span(h)))
}
