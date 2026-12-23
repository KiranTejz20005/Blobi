//! Components compared by themselves with their place in a picture of the whole window.
use blobi_ui::ui::{div, Cx, Node};
use blobi_views::data::settings::{settings, Settings, MAX_CARDS};
use blobi_views::data::system::{ai_limits, screen_time};
use blobi_views::kit::widgets::{available_widgets, ordered_widgets};
use blobi_views::views::glance::{
    widget_arranger::{widget_arranger, Arranger},
    widgets_view::widgets_view,
};
use blobi_views::views::widgets::widget_data;
use std::rc::Rc;

pub struct Part {
    pub name: &'static str,
    /// The picture in `parity/ref` it is cut from.
    pub of: &'static str,
    /// Its place there: x, y, width, height. Look it up in the picture's `.json`.
    pub at: [f32; 4],
    /// Draws it at the top left of a window of that size. It gets the scenario's sample data and
    /// settings; no steps are played.
    pub view: fn(&Cx) -> Node,
}

pub static ALL: &[Part] = &[
    Part { name: "widgets", of: "widgets", at: [600.0, 13.0, 720.0, 282.0], view: widgets },
    Part { name: "arranger", of: "settings-widgets", at: [270.0, 155.0, 674.0, 2440.0], view: arranger },
    Part { name: "arranger-set", of: "settings-widgets-set", at: [270.0, 155.0, 674.0, 2416.0], view: arranger },
];

fn widgets(cx: &Cx) -> Node {
    let s = settings(cx, false).get();
    let ids = available_widgets(&ordered_widgets(s.widget_order.as_deref().unwrap_or_default()), screen_time(cx, false).installed, s.show_agents);
    let sizes = s.widget_sizes.clone();
    widgets_view(cx, &ids, &widget_data(cx), sizes.as_ref(), Some(Rc::new(|_, _| {})))
}

/// The top of the settings' Widgets section.
fn arranger(cx: &Cx) -> Node {
    let s = settings(cx, false).get();
    let ai_cards = ai_limits(cx, true).map_or(0, |all| all.len());
    let installed = screen_time(cx, false).installed;
    let agents = s.show_agents;
    let at = widget_arranger(
        cx,
        Arranger {
            home: s.home_widgets.clone(),
            all: ordered_widgets(s.widget_order.as_deref().unwrap_or_default()),
            sizes: s.widget_sizes.clone(),
            full: Rc::new(move |id| {
                let home_widgets = s.home_widgets.iter().cloned().chain([id.to_string()]).collect();
                Settings { home_widgets, ..s.clone() }.card_count(ai_cards) > MAX_CARDS
            }),
            unavailable: Rc::new(move |id| (id == "screen" && !installed) || (id == "agents" && !agents)),
            detail: Rc::new(move |id| (id == "agents" && !agents).then(|| "Turn on Claude sessions in Glance settings".into())),
            on_home: Rc::new(|_| {}),
            on_all: Rc::new(|_| {}),
            on_size: Rc::new(|_, _| {}),
        },
    );
    div("h-full w-full px-1 text-white").css("background: rgb(13, 13, 17); padding-top: 0.28125px").child(at)
}
