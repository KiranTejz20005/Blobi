//! Drives a sandboxed Blobi from a file, for tests and measurements: the real windows, drawn the
//! real way, with nobody's mouse needed. One command a line; WINDOW is a label or the start of one.
//!
//! ```text
//! wait SECONDS
//! emit WINDOW CHANNEL [ARGS]      as if the shell had sent it
//! call WINDOW CHANNEL [ARGS]      as if the page had asked for it
//! press WINDOW NAME               clicks what is called NAME
//! point WINDOW X Y | point off    the pointer, in the page's pixels
//! hand WINDOW down|move|up X Y    the left button, as Windows would report it
//! type WINDOW TEXT                what the keyboard writes
//! key WINDOW KEY                  one key, by its name in a browser: Enter, Escape, ArrowDown
//! drop WINDOW X Y FILE            a file dragged over a point, then let go there
//! read WINDOW                     prints the text on show
//! frames TEXT                     prints how the frames went since the last time
//! picture WINDOW FILE             saves what the window shows, which a screenshot may not
//! say TEXT
//! quit
//! ```
use crate::app::App;
use crate::hwnd::Input;
use blobi_ui::ui::Button;
use serde_json::Value;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

pub struct Script {
    lines: VecDeque<String>,
    next: f64,
}

/// When each frame was drawn, and how long that took, in seconds.
#[derive(Default)]
pub struct Tally {
    pub frames: Vec<(f64, f64)>,
    /// How long the page took each time it was brought up to date.
    pub steps: Vec<f64>,
}

impl Tally {
    fn tell(&mut self, name: &str, text: &str, card: bool) {
        let all = std::mem::take(&mut self.frames);
        let mut steps = std::mem::take(&mut self.steps);
        if all.is_empty() {
            return println!("{text}: {name}: no frames");
        }
        // Pauses are not frames: only gaps shorter than a tenth of a second count as motion.
        let mut gaps: Vec<f64> = all.windows(2).map(|w| w[1].0 - w[0].0).filter(|g| *g < 0.1).collect();
        let mut work: Vec<f64> = all.iter().map(|w| w.1).collect();
        gaps.sort_by(f64::total_cmp);
        work.sort_by(f64::total_cmp);
        steps.sort_by(f64::total_cmp);
        let at = |v: &[f64], p: f64| v.get(((v.len().max(1) - 1) as f64 * p).round() as usize).map_or(0.0, |v| v * 1000.0);
        println!(
            "{text}: {name}: {} frames on {}; gap ms median {:.2} p95 {:.2} p99 {:.2} worst {:.2}; drawing ms median {:.2} p95 {:.2} worst {:.2}; {} steps ms median {:.2} p95 {:.2} worst {:.2}",
            all.len(),
            if card { "the card" } else { "software" },
            at(&gaps, 0.5),
            at(&gaps, 0.95),
            at(&gaps, 0.99),
            at(&gaps, 1.0),
            at(&work, 0.5),
            at(&work, 0.95),
            at(&work, 1.0),
            steps.len(),
            at(&steps, 0.5),
            at(&steps, 0.95),
            at(&steps, 1.0)
        );
    }
}

impl Script {
    pub fn read(path: &Path) -> std::io::Result<Script> {
        let text = std::fs::read_to_string(path)?;
        Ok(Script { lines: text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(String::from).collect(), next: 0.0 })
    }

    /// Runs what is due, and says when to come back.
    pub fn turn(&mut self, app: &mut App, now: f64) -> Option<f64> {
        while now >= self.next {
            let line = self.lines.pop_front()?;
            let mut parts = line.splitn(4, ' ');
            let mut word = || parts.next().unwrap_or_default().to_string();
            let what = word();
            let rest = || line[what.len()..].trim().to_string();
            match what.as_str() {
                "wait" => self.next = now + rest().parse::<f64>().unwrap_or(0.0),
                "say" => println!("{}", rest()),
                "quit" => app.end(),
                "frames" => {
                    let text = rest();
                    app.windows().for_each(|w| {
                        let card = w.on_card();
                        if let Some(t) = &mut w.tally {
                            t.tell(&w.label, &text, card)
                        }
                    });
                }
                "emit" | "call" => {
                    let (window, channel) = (word(), word());
                    let args = match serde_json::from_str(&word()) {
                        Ok(Value::Array(a)) => a,
                        Ok(one) => vec![one],
                        Err(_) => vec![],
                    };
                    app.scripted(&window, &channel, args, what == "call");
                }
                "press" => {
                    let window = word();
                    let name = rest()[window.len()..].trim().to_string();
                    let done = app.windows().find(|w| w.label.starts_with(&window)).is_some_and(|w| {
                        w.dirty = true;
                        w.page.press(&name)
                    });
                    if !done {
                        println!("nothing to press called {name:?} in {window}");
                    }
                }
                "point" => {
                    let window = word();
                    let at = word().parse().ok().zip(word().parse().ok());
                    app.pretend(&window, at);
                }
                "hand" => {
                    let (window, how) = (word(), word());
                    let to = word();
                    let to: Vec<f32> = to.split(' ').filter_map(|n| n.parse().ok()).collect();
                    let [x, y] = to[..] else {
                        println!("no place in {line:?}");
                        continue;
                    };
                    app.report(&window, |w| {
                        let (x, y) = ((x * w.scale) as i32, (y * w.scale) as i32);
                        match how.as_str() {
                            "down" => Input::Down(x, y, Button::Left),
                            "up" => Input::Up(x, y, Button::Left),
                            _ => Input::Move(x, y),
                        }
                    });
                }
                "drop" => {
                    let window = word();
                    let all = rest()[window.len()..].trim().to_string();
                    let mut parts = all.splitn(3, ' ');
                    let mut n = || parts.next().and_then(|n| n.parse::<f32>().ok()).unwrap_or(0.0);
                    let (x, y) = (n(), n());
                    let file = PathBuf::from(parts.next().unwrap_or_default());
                    println!("wanted: {}", app.pretend_drop(&window, x, y, file));
                }
                "type" => {
                    let window = word();
                    let text = rest()[window.len()..].trim().to_string();
                    app.report(&window, |_| Input::Text(text));
                }
                "key" => {
                    let (window, key) = (word(), word());
                    app.report(&window, |_| Input::Key(key, false));
                }
                "picture" => {
                    let window = word();
                    let file = PathBuf::from(rest()[window.len()..].trim());
                    if let Err(e) = app.picture(&window, &file) {
                        println!("no picture: {e}");
                    }
                }
                "read" => {
                    let window = word();
                    for w in app.windows().filter(|w| w.label.starts_with(&window)) {
                        let text: Vec<_> = w.page.lines().into_iter().map(|l| l.0).collect();
                        println!("{} at {:?} {:?}: {}", w.label, w.at, w.size, text.join(" | "));
                    }
                }
                other => println!("no such command: {other}"),
            }
        }
        Some(self.next)
    }
}
