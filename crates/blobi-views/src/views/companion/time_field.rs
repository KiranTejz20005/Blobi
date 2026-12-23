//! A time of day, typed or stepped: Chrome's `<input type="time">`, hours and minutes apart.
use crate::kit::js::pad2;
use blobi_ui::ui::*;

/// What the field holds; a part that was cleared is None.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Time {
    pub hour: Option<u32>,
    pub minute: Option<u32>,
}
impl Time {
    /// From "14:30".
    pub fn read(hhmm: &str) -> Time {
        let (h, m) = hhmm.split_once(':').unwrap_or_default();
        Time { hour: h.parse().ok(), minute: m.parse().ok() }
    }
    /// "14:30", once both parts are there.
    pub fn value(self) -> Option<String> {
        Some(format!("{}:{}", pad2(self.hour?), pad2(self.minute?)))
    }
    fn part(&mut self, minutes: bool) -> &mut Option<u32> {
        if minutes {
            &mut self.minute
        } else {
            &mut self.hour
        }
    }
}

/// Where typing is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Typing {
    minutes: bool,
    /// One digit is in, and another may follow it.
    half: bool,
}

/// One key: true when the field had a use for it.
fn key(t: &mut Time, at: &mut Typing, key: &str) -> bool {
    let last = if at.minutes { 59 } else { 23 };
    let part = t.part(at.minutes);
    let digit = key.parse::<u32>().ok().filter(|_| key.len() == 1);
    let go = |minutes| Typing { minutes, half: false };
    match key {
        "ArrowLeft" if at.minutes => *at = go(false),
        "ArrowRight" | ":" if !at.minutes => *at = go(true),
        "ArrowLeft" | "ArrowRight" => {}
        "ArrowUp" => {
            *part = Some(part.map_or(0, |v| if v == last { 0 } else { v + 1 }));
            at.half = false;
        }
        "ArrowDown" => {
            *part = Some(part.map_or(last, |v| v.checked_sub(1).unwrap_or(last)));
            at.half = false;
        }
        "Backspace" | "Delete" => {
            *part = None;
            at.half = false;
        }
        _ => {
            let Some(d) = digit else { return false };
            let v = if at.half { part.unwrap_or(0) * 10 + d } else { d };
            *part = Some(v.min(last));
            // Nothing that could follow would still be a time, so on to the minutes.
            let full = at.half || v * 10 > last;
            *at = Typing { minutes: at.minutes || full, half: !full };
        }
    }
    true
}

pub(super) fn time_field(cx: &Cx, time: &State<Time>, label: &'static str, class: &str) -> Node {
    let cx = &cx.scope("time field");
    let at = cx.state(Typing::default);
    // Which part has the keyboard.
    let here = cx.state(|| false);
    let (now, typing) = (time.get(), at.get());
    let part = |minutes: bool| {
        let on = here.get() && typing.minutes == minutes;
        let v = if minutes { now.minute } else { now.hour };
        let at = at.clone();
        span("").css(format!("padding:0 1px;{}", if on { "background:#0078d7;color:white" } else { "" })).on_down(move |_| at.set(Typing { minutes, half: false })).child(v.map_or("--".to_string(), pad2))
    };
    let (to, a, came, went) = (time.clone(), at.clone(), here.clone(), here.clone());
    let hours = at.clone();
    div(format!("flex items-center select-none {class}"))
        .label(label)
        .focusable(true)
        .on_focus(move |_| came.set(true))
        .on_blur(move |_| went.set(false))
        .on_key(move |ev| {
            // Tab goes through the parts before it leaves.
            let mut typing = a.get();
            if ev.is("Tab") && typing.minutes == ev.mods.shift {
                a.set(Typing { minutes: !typing.minutes, half: false });
                ev.prevent();
                return;
            }
            let mut t = to.get();
            if !ev.mods.ctrl && key(&mut t, &mut typing, &ev.key) {
                ev.prevent();
                to.set(t);
                a.set(typing);
            }
        })
        .child(part(false))
        .child(span("").child(":"))
        .child(part(true))
        .child(div("flex-1"))
        .child(
            div("grid h-[20px] w-[20px] shrink-0 place-items-center")
                .on_down(move |_| hours.set(Typing::default()))
                .child(svg("").view(0.0, 0.0, 24.0, 24.0).size(12.0, 12.0).child(shape::path().attr("d", CLOCK).attr("fill", "white"))),
        )
}

/// Chrome's own sign for a time.
const CLOCK: &str = "M11.99 2C6.47 2 2 6.48 2 12s4.47 10 9.99 10C17.52 22 22 17.52 22 12S17.52 2 11.99 2zM12 20c-4.42 0-8-3.58-8-8s3.58-8 8-8 8 3.58 8 8-3.58 8-8 8zm.5-13H11v6l5.25 3.15.75-1.23-4.5-2.67z";

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(from: &str, keys: &[&str]) -> (Time, Typing) {
        let (mut t, mut at) = (Time::read(from), Typing::default());
        keys.iter().for_each(|k| assert!(key(&mut t, &mut at, k), "{k}"));
        (t, at)
    }

    #[test]
    fn a_time_can_be_typed() {
        assert_eq!(typed("10:19", &["1", "4", "3", "0"]).0.value().as_deref(), Some("14:30"));
        // No hour begins with a 9, so what follows is the minutes.
        assert_eq!(typed("10:19", &["9", "5"]).0.value().as_deref(), Some("09:05"));
        assert_eq!(typed("10:19", &["2", "9"]).0.value().as_deref(), Some("23:19"));
    }

    #[test]
    fn arrows_go_round_and_across() {
        assert_eq!(typed("23:59", &["ArrowUp", "ArrowRight", "ArrowUp"]).0.value().as_deref(), Some("00:00"));
        assert_eq!(typed("00:00", &["ArrowDown", "ArrowRight", "ArrowDown", "ArrowLeft"]), (Time::read("23:59"), Typing::default()));
    }

    #[test]
    fn half_a_time_is_none() {
        assert_eq!(typed("10:19", &["Backspace"]).0.value(), None);
        assert!(!key(&mut Time::default(), &mut Typing::default(), "x"));
    }
}
