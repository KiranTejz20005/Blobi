//! Which notches show and tuck: one state machine for the hidden setting, the fullscreen
//! watch and the display list, so none of them can undo what another decided. Plus the `notch:*`
//! channels of main.ts.
use crate::core::Core;
use crate::events::{RectPx, ShellEvent};
use crate::foreground::{decide, Fg, Opts};
use blobi_core::{arg, json, Router, Value};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Visible(String, bool),
    Tucked(String, bool),
}

struct Notch {
    id: String,
    bounds: RectPx,
    /// None until the window has been told.
    visible: Option<bool>,
    tucked: bool,
}

pub struct NotchState {
    /// The user hid the notch.
    hidden: bool,
    opts: Opts,
    fg: Fg,
    notches: Vec<Notch>,
}

impl NotchState {
    pub fn new(hidden: bool, opts: Opts) -> Self {
        Self {
            hidden,
            opts,
            fg: Fg::none(),
            notches: Vec::new(),
        }
    }

    pub fn hidden(&self) -> bool {
        self.hidden
    }

    pub fn set_hidden(&mut self, hidden: bool) -> Vec<Change> {
        self.hidden = hidden;
        self.refresh()
    }

    pub fn set_opts(&mut self, opts: Opts) -> Vec<Change> {
        self.opts = opts;
        self.refresh()
    }

    pub fn set_foreground(&mut self, fg: Fg) -> Vec<Change> {
        self.fg = fg;
        self.refresh()
    }

    /// The displays that have a notch now. One that stays keeps its state.
    pub fn set_displays(&mut self, displays: &[(String, RectPx)]) -> Vec<Change> {
        let mut old = std::mem::take(&mut self.notches);
        self.notches = displays
            .iter()
            .map(|(id, bounds)| match old.iter().position(|n| n.id == *id) {
                Some(i) => Notch {
                    bounds: *bounds,
                    ..old.swap_remove(i)
                },
                None => Notch {
                    id: id.clone(),
                    bounds: *bounds,
                    visible: None,
                    tucked: false,
                },
            })
            .collect();
        self.refresh()
    }

    pub fn is_visible(&self, id: &str) -> bool {
        self.notches
            .iter()
            .any(|n| n.id == id && n.visible == Some(true))
    }

    pub fn is_tucked(&self, id: &str) -> bool {
        self.notches.iter().any(|n| n.id == id && n.tucked)
    }

    fn refresh(&mut self) -> Vec<Change> {
        let mut changes = Vec::new();
        for n in &mut self.notches {
            let d = decide(&self.opts, &self.fg, n.bounds);
            // Hidden by the user wins over whatever is in front.
            let visible = !self.hidden && !d.hide;
            if n.visible != Some(visible) {
                n.visible = Some(visible);
                changes.push(Change::Visible(n.id.clone(), visible));
            }
            if n.tucked != d.tuck {
                n.tucked = d.tuck;
                changes.push(Change::Tucked(n.id.clone(), d.tuck));
            }
        }
        changes
    }
}

pub fn is_hidden(core: &Core) -> bool {
    core.notch.lock().hidden()
}

/// Shows or hides every notch, remembered in `settings.notchHidden`. `decide` gets the current
/// state, so two toggles at once cannot both read the same one.
fn change_hidden(core: &Arc<Core>, decide: impl FnOnce(bool) -> bool) -> bool {
    let hidden = core.with_notch(|s| {
        let hidden = decide(s.hidden());
        // Saved without a store:changed broadcast, as Electron did.
        core.store.set_setting("notchHidden", json!(hidden));
        for (_, label) in core.notches() {
            core.out.push(ShellEvent::Emit {
                window: Some(label),
                except: None,
                channel: "notch:visibility".into(),
                args: vec![json!(!hidden)],
            });
        }
        (hidden, s.set_hidden(hidden))
    });
    core.on_ui(crate::tray::update_tooltip);
    hidden
}

pub fn set_hidden(core: &Arc<Core>, hidden: bool) {
    change_hidden(core, |_| hidden);
}

/// Returns whether the notch is hidden after the toggle.
pub fn toggle_hidden(core: &Arc<Core>) -> bool {
    change_hidden(core, |hidden| !hidden)
}

fn display_of(window: &str) -> &str {
    window.strip_prefix("notch-").unwrap_or("")
}

pub fn register(r: &mut Router, core: &Arc<Core>) {
    // The page reported its clickable rectangles here for the main process to hit-test. A native
    // window tests hits itself, so there is nothing left to do with them.
    r.handle_sync("notch:bounds", |_c, _a| Ok(Value::Null));

    // Pinned open takes the keyboard; merely hovering must not steal it from what the user types in.
    // Opened from the keyboard it needs it too, for Tab and Esc.
    for channel in ["notch:pinned", "notch:keyboard"] {
        let c = core.clone();
        r.handle_sync(channel, move |caller, a| {
            let focus = arg::<bool>(&a, 0).unwrap_or(false);
            c.out.send(ShellEvent::TakeFocus {
                window: caller.window,
                focus,
            });
            Ok(Value::Null)
        });
    }

    let c = core.clone();
    r.handle_sync("notch:tucked", move |caller, _a| {
        Ok(json!(c.notch.lock().is_tucked(display_of(&caller.window))))
    });

    let c = core.clone();
    r.handle_sync("notch:get-hidden", move |_c, _a| Ok(json!(is_hidden(&c))));
    let c = core.clone();
    r.handle_sync("notch:set-hidden", move |_c, a| {
        if let Some(Value::Bool(hidden)) = a.first() {
            set_hidden(&c, *hidden);
        }
        Ok(json!(is_hidden(&c)))
    });
    let c = core.clone();
    r.handle_sync("notch:toggle-hidden", move |_c, _a| {
        Ok(json!(toggle_hidden(&c)))
    });

    let c = core.clone();
    r.handle_sync("notch:playback_session", move |_c, a| {
        let session = a.first().cloned().unwrap_or(Value::Null);
        c.out.emit(None, "notch:playback_session", vec![session]);
        Ok(Value::Null)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::foreground::opts_from;
    use Change::*;

    const LEFT: RectPx = RectPx {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    const RIGHT: RectPx = RectPx {
        x: 1920,
        y: 0,
        width: 1920,
        height: 1080,
    };

    fn state(settings: Value) -> NotchState {
        let mut s = NotchState::new(false, opts_from(settings.as_object().unwrap()));
        assert_eq!(
            s.set_displays(&[("a".into(), LEFT)]),
            vec![Visible("a".into(), true)]
        );
        s
    }

    fn fg(fullscreen: bool, monitor: RectPx, exe: &str) -> Fg {
        Fg {
            fullscreen,
            monitor,
            exe: exe.into(),
        }
    }

    #[test]
    fn hidden_by_the_user_stays_hidden_when_the_foreground_changes() {
        let mut s = state(json!({}));
        assert_eq!(s.set_hidden(true), vec![Visible("a".into(), false)]);
        assert_eq!(s.set_foreground(fg(false, LEFT, "notepad")), vec![]);
        // Into and out of a fullscreen app, which is where Electron brought it back.
        assert_eq!(s.set_foreground(fg(true, LEFT, "vlc")), vec![]);
        assert_eq!(s.set_foreground(fg(false, LEFT, "notepad")), vec![]);
        assert!(!s.is_visible("a"));
        assert_eq!(s.set_hidden(false), vec![Visible("a".into(), true)]);
    }

    #[test]
    fn unhiding_under_a_fullscreen_app_waits_for_it_to_end() {
        let mut s = state(json!({}));
        s.set_foreground(fg(true, LEFT, "vlc"));
        s.set_hidden(true);
        assert_eq!(s.set_hidden(false), vec![]);
        assert_eq!(
            s.set_foreground(Fg::none()),
            vec![Visible("a".into(), true)]
        );
    }

    #[test]
    fn only_the_notch_under_the_fullscreen_app_hides() {
        let mut s = state(json!({}));
        assert_eq!(
            s.set_displays(&[("a".into(), LEFT), ("b".into(), RIGHT)]),
            vec![Visible("b".into(), true)]
        );
        assert_eq!(
            s.set_foreground(fg(true, RIGHT, "vlc")),
            vec![Visible("b".into(), false)]
        );
        assert!(s.is_visible("a") && !s.is_visible("b"));
        // Moving the fullscreen app to the other display swaps them.
        assert_eq!(
            s.set_foreground(fg(true, LEFT, "vlc")),
            vec![Visible("a".into(), false), Visible("b".into(), true)]
        );
    }

    #[test]
    fn a_browser_tucks_the_notch_and_fullscreen_untucks_it() {
        let mut s = state(json!({ "tuckForBrowsers": true }));
        assert_eq!(
            s.set_foreground(fg(false, LEFT, "msedge")),
            vec![Tucked("a".into(), true)]
        );
        assert!(s.is_tucked("a"));
        assert_eq!(
            s.set_foreground(fg(true, LEFT, "msedge")),
            vec![Visible("a".into(), false), Tucked("a".into(), false)]
        );
    }

    #[test]
    fn settings_apply_to_what_is_already_in_front() {
        let mut s = state(json!({}));
        s.set_foreground(fg(true, LEFT, "vlc"));
        let off = json!({ "hideOnFullscreen": false });
        assert_eq!(
            s.set_opts(opts_from(off.as_object().unwrap())),
            vec![Visible("a".into(), true)]
        );
    }

    #[test]
    fn a_new_display_is_judged_by_the_current_foreground() {
        let mut s = state(json!({}));
        s.set_foreground(fg(true, RIGHT, "vlc"));
        assert_eq!(
            s.set_displays(&[("a".into(), LEFT), ("b".into(), RIGHT)]),
            vec![Visible("b".into(), false)]
        );
    }
}
