//! Stand-ins, of the right size, for views that are being written elsewhere. Each goes when its
//! view arrives.
use blobi_ui::ui::*;

pub fn card(width: f32) -> Node {
    div("shrink-0").css(format!("width:{width}px;height:136px"))
}
