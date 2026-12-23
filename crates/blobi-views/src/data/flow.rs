//! Dictation: what the recogniser hears, and pasting it where the user was typing
//! (`renderer/hooks/useFlowDictation.ts`).
//!
//! The app listens and says so by event: `flow:heard` with { text, final } for each phrase (a guess
//! that may still change, then what was said), `flow:level` with 0 to 1, `flow:error` with a
//! message. `flow:start` and `flow:stop` turn it on and off. `flow:toggle` is the hotkey.
use super::on_event;
use blobi_ui::ui::{App, Cx, State, Timeout};
use serde::Deserialize;
use serde_json::json;

/// Puts text on the clipboard, for the small Copy buttons.
pub fn copy_text(app: &App, text: &str) {
    app.invoke("flow:copy", vec![json!(text)]);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Idle,
    Listening,
    Transcribing,
    Done,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Heard {
    text: String,
    r#final: bool,
}

#[derive(Default)]
struct Now {
    phase: Phase,
    /// Phrases that are settled, and the guess at the one being spoken.
    said: String,
    guess: String,
    error: Option<String>,
    level: f32,
    next: Option<Timeout>,
}
impl Now {
    fn text(&self) -> String {
        format!("{} {}", self.said, self.guess).trim().to_string()
    }
    /// Drops whatever was about to happen.
    fn hold(&mut self) {
        if let Some(t) = self.next.take() {
            t.cancel();
        }
    }
}

#[derive(Clone)]
pub struct Flow {
    now: State<Now>,
    app: App,
}
impl Flow {
    pub fn phase(&self) -> Phase {
        self.now.with(|n| n.phase)
    }
    pub fn active(&self) -> bool {
        self.phase() != Phase::Idle
    }
    pub fn transcript(&self) -> String {
        self.now.with(Now::text)
    }
    pub fn error(&self) -> Option<String> {
        self.now.with(|n| n.error.clone())
    }
    pub fn audio_level(&self) -> f32 {
        self.now.with(|n| n.level)
    }

    fn later(&self, secs: f64, f: impl FnOnce(&Flow) + 'static) {
        let me = self.clone();
        let t = self.app.after(secs, move || f(&me));
        self.now.quiet(|n| {
            n.hold();
            n.next = Some(t);
        });
    }

    pub fn start(&self) {
        self.now.update(|n| {
            n.hold();
            *n = Now { phase: Phase::Listening, ..Default::default() };
        });
        self.app.invoke("flow:start", Vec::new());
    }

    /// Done talking: pastes what was heard, or folds away when that is nothing.
    pub fn stop_and_paste(&self) {
        if self.phase() != Phase::Listening {
            return;
        }
        if self.transcript().is_empty() {
            return self.cancel();
        }
        self.app.invoke("flow:stop", Vec::new());
        self.now.update(|n| (n.phase, n.level) = (Phase::Transcribing, 0.0));
        // A small beat, in which the last phrase may still be corrected.
        self.later(0.4, |me| {
            me.now.update(|n| n.phase = Phase::Done);
            me.app.invoke("flow:paste", vec![json!(me.transcript()), json!(true)]);
            me.later(1.6, |me| me.now.update(|n| *n = Now::default()));
        });
    }

    pub fn cancel(&self) {
        if self.phase() == Phase::Listening {
            self.app.invoke("flow:stop", Vec::new());
        }
        self.now.update(|n| {
            n.hold();
            *n = Now::default();
        });
    }

    pub fn toggle(&self) {
        match self.phase() {
            Phase::Idle => self.start(),
            _ => self.stop_and_paste(),
        }
    }

    fn heard(&self, h: Heard) {
        if !matches!(self.phase(), Phase::Listening | Phase::Transcribing) {
            return;
        }
        self.now.update(|n| {
            if h.r#final {
                n.said = format!("{} {}", n.said, h.text.trim()).trim().to_string();
                n.guess.clear();
            } else {
                n.guess = h.text.trim().to_string();
            }
        });
    }

    /// The recogniser gave up: what it heard is not lost, and the message goes away by itself.
    fn failed(&self, message: String) {
        if self.phase() != Phase::Listening {
            return;
        }
        self.now.update(|n| (n.error, n.level) = (Some(message), 0.0));
        if self.transcript().is_empty() {
            self.later(4.0, Flow::cancel);
        } else {
            self.stop_and_paste();
        }
    }
}

/// `useFlowDictation`
pub fn flow(cx: &Cx) -> Flow {
    let cx = &cx.scope("flow dictation");
    let f = Flow { now: cx.state(Now::default), app: cx.app() };
    on_event::<Heard>(cx, "flow:heard", {
        let f = f.clone();
        move |h| f.heard(h.unwrap_or_default())
    });
    on_event::<f32>(cx, "flow:level", {
        let f = f.clone();
        move |l| {
            if f.phase() == Phase::Listening && f.error().is_none() {
                f.now.update(|n| n.level = l.unwrap_or_default().clamp(0.0, 1.0));
            }
        }
    });
    on_event::<String>(cx, "flow:error", {
        let f = f.clone();
        move |e| f.failed(e.filter(|e| !e.is_empty()).unwrap_or_else(|| "Mic access error".into()))
    });
    cx.on("flow:toggle", {
        let f = f.clone();
        move |_| f.toggle()
    });
    cx.effect((), {
        let f = f.clone();
        move || move || f.cancel()
    });
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::desk::Desk;
    use blobi_ui::ui::div;
    use serde_json::Value;

    fn desk() -> Desk {
        let mut d = Desk::new((300.0, 100.0), json!({}), |cx| {
            let f = flow(cx);
            div("").child(format!("{:?} [{}] {}", f.phase(), f.transcript(), f.error().unwrap_or_default()))
        });
        d.emit("flow:toggle", Value::Null);
        assert_eq!(d.calls("flow:start").len(), 1);
        d
    }

    #[test]
    fn pastes_what_was_said_with_the_last_guess_corrected() {
        let mut d = desk();
        d.emit("flow:heard", json!([{ "text": "helo", "final": false }]));
        d.emit("flow:heard", json!([{ "text": "hello", "final": true }]));
        d.emit("flow:heard", json!([{ "text": "their", "final": false }]));
        assert!(d.says("Listening [hello their]"));
        d.emit("flow:toggle", Value::Null);
        d.emit("flow:heard", json!([{ "text": "there", "final": true }]));
        assert!(d.calls("flow:paste").is_empty());
        d.wait(0.5);
        assert_eq!(d.calls("flow:paste"), [json!(["hello there", true])]);
        assert_eq!(d.calls("flow:stop").len(), 1);
        d.wait(1.7);
        assert!(d.says("Idle []"));
    }

    #[test]
    fn nothing_heard_pastes_nothing() {
        let mut d = desk();
        d.emit("flow:toggle", Value::Null);
        assert!(d.says("Idle []"));
        d.wait(3.0);
        assert!(d.calls("flow:paste").is_empty());
        assert_eq!(d.calls("flow:stop").len(), 1);
    }

    #[test]
    fn an_error_is_shown_and_goes_away() {
        let mut d = desk();
        d.emit("flow:error", json!(["No microphone"]));
        assert!(d.says("Listening [] No microphone"));
        d.wait(4.1);
        assert!(d.says("Idle []") && d.calls("flow:paste").is_empty());
    }

    #[test]
    fn an_error_does_not_lose_what_was_heard() {
        let mut d = desk();
        d.emit("flow:heard", json!([{ "text": "keep this", "final": true }]));
        d.emit("flow:error", json!(["Lost the microphone"]));
        d.wait(2.2);
        assert_eq!(d.calls("flow:paste"), [json!(["keep this", true])]);
        assert!(d.says("Idle []"));
    }
}
