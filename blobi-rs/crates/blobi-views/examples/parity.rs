//! Draws the native views with the sample data the original was photographed with, and compares.
//!
//!   cargo run -p blobi-views --example parity -- [--out DIR] [--tell] [--zoom X,Y,W,H] NAME...
//!
//! A part is one component against its place in a picture of the whole window: `part-<name>`, listed
//! in `parts/mod.rs` next to this file. `part-` compares all of them.
//!
//! NAME is a picture in `parity/ref`; `widget-` or any other start of a name stands for all that
//! begin with it. DIR gets, for each, `<name>.png`: ours, the original, and the difference made
//! four times stronger. `--tell` also lists the lines of text that are out of place, and
//! `--zoom X,Y,W,H` makes the picture of that part only, eight times as large.
#[path = "parts/mod.rs"]
mod parts;

use blobi_ui::geom::{pt, rect, Color, Rect};
use blobi_ui::gfx::{Device, Driver, Gfx, Image, Offscreen, Pixels, Shape};
use blobi_ui::theme::Theme;
use blobi_ui::ui::{Bridge, Button, Clock, Frame, Mods, Page};
use blobi_views::views::notch::ambient::GLOW;
use blobi_views::{kit, views};
use chrono::{DateTime, FixedOffset, TimeDelta, TimeZone, Utc};
use serde_json::{json, Map, Value};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Answers from the fixture, as the stand-in for the preload bridge does.
#[derive(Default)]
struct Sample {
    store: RefCell<Map<String, Value>>,
    invoke: Map<String, Value>,
    answers: RefCell<Vec<(u64, Value)>>,
    missing: RefCell<BTreeSet<String>>,
}
impl Bridge for Sample {
    fn invoke(&self, channel: &str, args: Vec<Value>, ticket: u64) {
        let key = || args.first().and_then(Value::as_str).unwrap_or_default().to_string();
        let answer = match channel {
            "store:get" => self.store.borrow().get(&key()).cloned().unwrap_or(Value::Null),
            "store:set" => {
                self.store.borrow_mut().insert(key(), args.get(1).cloned().unwrap_or(Value::Null));
                json!(true)
            }
            _ => self.invoke.get(channel).cloned().unwrap_or_else(|| {
                self.missing.borrow_mut().insert(channel.into());
                Value::Null
            }),
        };
        self.answers.borrow_mut().push((ticket, answer));
    }
    fn send(&self, _: &str, _: Value) {}
}

/// The time of day stands still until a step moves it on, or goes on with the page where the original's was moved by hand.
struct Stopped(Rc<Cell<DateTime<FixedOffset>>>);
impl Clock for Stopped {
    fn wall(&self) -> DateTime<FixedOffset> {
        self.0.get()
    }
}

struct Run {
    page: Page,
    bridge: Rc<Sample>,
    now: f64,
    /// The clock and when it began, when it goes on.
    clock: Option<(Rc<Cell<DateTime<FixedOffset>>>, DateTime<FixedOffset>)>,
}
impl Run {
    /// Lets so many seconds go by at 60 frames a second.
    fn wait(&mut self, secs: f64) -> Frame {
        (0..(secs * 60.0).ceil() as usize).map(|_| self.frame(1.0 / 60.0)).last().unwrap_or_default()
    }
    fn frame(&mut self, secs: f64) -> Frame {
        for (ticket, answer) in self.bridge.answers.take() {
            self.page.reply(ticket, answer);
        }
        self.now += secs;
        if let Some((clock, began)) = &self.clock {
            clock.set(*began + TimeDelta::milliseconds((self.now * 1000.0) as i64));
        }
        self.page.step(self.now)
    }
}

fn read(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}
fn merge(into: &mut Map<String, Value>, from: &Value) {
    into.extend(from.as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v.clone())));
}

struct Score {
    /// Share of pixels that differ by more than an edge smoothed differently would (32 of 255 in any channel).
    off: f64,
    mean: f64,
    max: u8,
}

/// Over black, as the notch is.
fn flat(p: &Pixels) -> Vec<[u8; 3]> {
    p.data.as_chunks::<4>().0.iter().map(|c| [c[0], c[1], c[2]]).collect()
}

fn compare(ours: &Pixels, theirs: &Pixels, zoom: Option<[usize; 4]>, to: &Path) -> Score {
    let (w, h) = (theirs.width as usize, theirs.height as usize);
    let (a, b) = (flat(ours), flat(theirs));
    let mut sheet = vec![0u8; (w * 3 + 8) * h * 4];
    let (mut off, mut sum, mut max) = (0usize, 0u64, 0u8);
    for y in 0..h {
        for x in 0..w {
            let (p, q) = (a[y * w + x], b[y * w + x]);
            let d = [p[0].abs_diff(q[0]), p[1].abs_diff(q[1]), p[2].abs_diff(q[2])];
            let worst = d.into_iter().max().unwrap_or(0);
            off += (worst > 32) as usize;
            sum += d.iter().map(|v| *v as u64).sum::<u64>();
            max = max.max(worst);
            for (n, c) in [p, q, d.map(|v| v.saturating_mul(4))].into_iter().enumerate() {
                let i = (y * (w * 3 + 8) + x + n * (w + 4)) * 4;
                sheet[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
    }
    let sheet = Pixels { width: (w * 3 + 8) as u32, height: h as u32, data: sheet };
    let sheet = match zoom {
        None => sheet,
        Some([zx, zy, zw, zh]) => {
            const K: usize = 8;
            let (tw, th) = ((zw * 3 + 2) * K, zh * K);
            let mut big = vec![0u8; tw * th * 4];
            for y in 0..th {
                for x in 0..tw {
                    let (n, col) = ((x / K) / (zw + 1), (x / K) % (zw + 1));
                    if col < zw {
                        let from = ((zy + y / K) * sheet.width as usize + zx + col + n * (w + 4)) * 4;
                        big[(y * tw + x) * 4..][..4].copy_from_slice(&sheet.data[from..from + 4]);
                    }
                }
            }
            Pixels { width: tw as u32, height: th as u32, data: big }
        }
    };
    sheet.save_png(to).expect("writing the comparison");
    let n = (w * h) as f64;
    Score { off: off as f64 / n, mean: sum as f64 / (n * 3.0), max }
}

/// Lines of text the original has and where ours are, when more than half a pixel apart.
fn misplaced(items: &Value, ours: &[(String, Rect)]) -> Vec<String> {
    let mut left: Vec<_> = ours.iter().collect();
    let mut out = Vec::new();
    for item in items.as_array().into_iter().flatten() {
        let Some(text) = item["text"].as_str() else { continue };
        let mut rows: Vec<f32> = Vec::new();
        // Spaces that are kept come as a box of their own.
        let mut boxes: Vec<Rect> = Vec::new();
        for line in item["lines"].as_array().into_iter().flatten() {
            let n = |i: usize| line[i].as_f64().unwrap_or_default() as f32;
            match boxes.last_mut() {
                Some(l) if (l.y - n(1)).abs() < 0.05 && (l.right() - n(0)).abs() < 0.05 => l.w += n(2),
                _ => boxes.push(rect(n(0), n(1), n(2), n(3))),
            }
        }
        for want in boxes {
            if want.w < 0.5 {
                continue;
            }
            // Text cut short comes as two boxes on one line: all of it, and the part that shows.
            if item["overflow"] == "ellipsis" && rows.contains(&want.y) {
                continue;
            }
            rows.push(want.y);
            let trim = text.trim();
            let near = left.iter().enumerate().filter(|(_, (t, _))| t.trim() == trim).min_by(|a, b| {
                let far = |r: &Rect| (r.center().x - want.center().x).abs() + (r.center().y - want.center().y).abs();
                far(&a.1 .1).total_cmp(&far(&b.1 .1))
            });
            let Some((i, (_, got))) = near else {
                out.push(format!("    missing  {trim:?} at {:.1},{:.1}", want.x, want.y));
                continue;
            };
            // Lines past the last that `line-clamp` lets through are measured in the original, though they do not show.
            if got.w == 0.0 {
                left.remove(i);
                continue;
            }
            // What is cut short with an ellipsis is measured differently.
            let cut = item["overflow"] == "ellipsis" && got.w < want.w;
            let (dx, dy, dw) = (got.x - want.x, got.y - want.y, if cut { 0.0 } else { got.w - want.w });
            if dx.abs() > 0.5 || dy.abs() > 0.5 || dw.abs() > 0.6 {
                out.push(format!("    moved    {trim:?} by {dx:+.2},{dy:+.2}, wider by {dw:+.2} (should be {:.1},{:.1} {:.1} wide)", want.x, want.y, want.w));
            }
            left.remove(i);
        }
    }
    out.extend(left.iter().filter(|(t, r)| !t.trim().is_empty() && r.w > 0.5).map(|(t, r)| format!("    extra    {:?} at {:.1},{:.1}", t.trim(), r.x, r.y)));
    out
}

/// Keeps what lies within a part, measured from its corner.
fn crop_items(info: &mut Value, [x, y, w, h]: [f32; 4]) {
    let within = |l: &Value| {
        let n = |i: usize| l[i].as_f64().unwrap_or_default() as f32;
        n(0) + n(2) > x && n(0) < x + w && n(1) + n(3) > y && n(1) < y + h
    };
    if let Some(items) = info["items"].as_array_mut() {
        for i in items.iter_mut() {
            if let Some(lines) = i.get_mut("lines").and_then(Value::as_array_mut) {
                lines.retain(within);
                for l in lines {
                    l[0] = json!(l[0].as_f64().unwrap_or_default() as f32 - x);
                    l[1] = json!(l[1].as_f64().unwrap_or_default() as f32 - y);
                }
            }
        }
    }
    (info["width"], info["height"]) = (json!(w), json!(h));
}
fn cut(p: &Pixels, [x, y, w, h]: [f32; 4], scale: f32) -> Pixels {
    let [x, y, w, h] = [x, y, w, h].map(|v| (v * scale).round() as usize);
    let row = p.width as usize * 4;
    let data = (y..y + h).flat_map(|r| p.data[r * row + x * 4..r * row + (x + w) * 4].iter().copied()).collect();
    Pixels { width: w as u32, height: h as u32, data }
}

fn main() {
    let mut names: Vec<String> = std::env::args().skip(1).collect();
    let tell = names.iter().position(|a| a == "--tell").map(|i| names.remove(i)).is_some();
    let zoom = names.iter().position(|a| a == "--zoom").map(|i| {
        let n: Vec<usize> = names.drain(i..i + 2).nth(1).expect("X,Y,W,H after --zoom").split(',').map(|v| v.parse().expect("a number")).collect();
        [n[0], n[1], n[2], n[3]]
    });
    // One frame of the glow's video, which the original's pictures have and only the app plays.
    let glow = names.iter().position(|a| a == "--glow").map(|i| names.drain(i..i + 2).nth(1).expect("a picture after --glow"));
    let out = match names.iter().position(|a| a == "--out") {
        Some(i) => PathBuf::from(names.drain(i..i + 2).nth(1).expect("a folder after --out")),
        None => std::env::temp_dir().join("blobi-parity"),
    };
    std::fs::create_dir_all(&out).expect("the output folder");
    // SAFETY: once, on this thread, before anything uses COM.
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) }.unwrap();
    let glow = glow.map(|file| Image::decode(&std::fs::read(file).expect("the glow's picture")).expect("a picture"));
    let parity = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../parity");
    let (fixtures, scenarios) = (read(&parity.join("fixtures.json")), read(&parity.join("scenarios.json")));
    let zone = FixedOffset::east_opt(19800).unwrap();
    kit::time::pretend(Some(zone), Some("en-US"));

    let mut all: Vec<String> = std::fs::read_dir(parity.join("ref")).unwrap().filter_map(|f| f.unwrap().file_name().to_str()?.strip_suffix(".json").map(String::from)).collect();
    all.sort();
    all.extend(parts::ALL.iter().map(|p| format!("part-{}", p.name)));
    let wanted: Vec<String> = all.iter().filter(|n| names.iter().any(|want| *n == want) || names.iter().any(|want| !all.contains(want) && n.starts_with(want.as_str()))).cloned().collect();
    assert!(!wanted.is_empty(), "no picture by that name; there are: {}", all.join(" "));

    let gfx = Gfx::new().expect("Direct2D");
    let device = Device::new(&gfx, Driver::Auto).expect("a drawing device");
    let mut poor = 0;
    for name in &wanted {
        let part = name.strip_prefix("part-").and_then(|n| parts::ALL.iter().find(|p| p.name == n));
        let from = part.map_or(name.as_str(), |p| p.of);
        let mut info = read(&parity.join(format!("ref/{from}.json")));
        if let Some(p) = part {
            crop_items(&mut info, p.at);
        }
        let widget = name.strip_prefix("widget-").and_then(|n| n.rsplit_once('-')).map(|(id, size)| (id.to_string(), size.to_string()));
        let scenario = &scenarios[widget.as_ref().map_or(from.to_string(), |(_, size)| format!("each-{size}"))];
        let now = scenario["now"].as_i64().or(fixtures["now"].as_i64()).unwrap();
        let wall = zone.from_utc_datetime(&Utc.timestamp_millis_opt(now).unwrap().naive_utc());
        let mut store = fixtures["store"].as_object().cloned().unwrap_or_default();
        merge(&mut store, &scenario["store"]);
        merge(store.entry("settings").or_insert(json!({})).as_object_mut().unwrap(), &scenario["settings"]);
        let mut invoke = fixtures["invoke"].as_object().cloned().unwrap_or_default();
        merge(&mut invoke, &scenario["invoke"]);
        let theme = store["settings"]["theme"].clone();
        let bridge = Rc::new(Sample { store: RefCell::new(store), invoke, ..Default::default() });
        let (w, h) = (info["width"].as_f64().unwrap() as f32, info["height"].as_f64().unwrap() as f32);
        let scale = info["scale"].as_f64().unwrap() as f32;
        // Only a part of the window was kept.
        let clip = scenario["clip"].as_array().filter(|_| part.is_none()).map(|c| [0, 1, 2, 3].map(|i| c[i].as_f64().unwrap_or_default() as f32));
        let (w, h) = if clip.is_some() { (1920.0, 640.0) } else { (w, h) };
        let time = Rc::new(Cell::new(wall));
        let sizes = scenario["settings"]["widgetSizes"].clone();
        let page = match (&widget, part) {
            (_, Some(p)) => Page::new(gfx.clone(), bridge.clone(), Rc::new(Stopped(time.clone())), p.view),
            (Some((id, size)), _) => {
                let (id, size) = (id.clone(), kit::widgets::SizeKey::from_key(size).or_else(|| kit::widgets::SizeKey::from_key(sizes[id].as_str()?)));
                Page::new(gfx.clone(), bridge.clone(), Rc::new(Stopped(time.clone())), move |cx| views::widgets::alone(cx, &id, size))
            }
            _ => match scenario["page"].as_str() {
                Some("settings") => Page::new(gfx.clone(), bridge.clone(), Rc::new(Stopped(time.clone())), views::settings::page),
                None => Page::new(gfx.clone(), bridge.clone(), Rc::new(Stopped(time.clone())), views::notch::page),
                Some("desktop-companion") => Page::new(gfx.clone(), bridge.clone(), Rc::new(Stopped(time.clone())), |cx| views::companion::desktop(cx, "primary")),
                Some(other) => {
                    println!("skip {name}: {other} is not ported yet");
                    continue;
                }
            },
        };
        views::companion::pretend_seed(scenario["seed"].as_f64());
        let clock = (scenario["still"] == true).then(|| (time.clone(), wall));
        let mut run = Run { page, bridge, now: 0.0, clock };
        run.page.vars(Theme::by_key(theme.as_str().unwrap_or_default()).vars());
        run.page.resize(w, h);
        run.page.active(true);
        if scenario["still"] == true {
            // Its time had not begun while it loaded and got its answers.
            (0..6).for_each(|_| {
                run.frame(0.0);
            });
        }
        run.wait(0.9);
        if widget.is_none() && part.is_none() {
            for step in scenario["steps"].as_array().into_iter().flatten() {
                if step["hover"] == true {
                    for y in [20.0, 3.0] {
                        run.page.pointer(Some(pt(960.0, y)), Mods::default());
                        // No time goes by for this in a page whose time is moved by hand.
                        if run.clock.is_some() {
                            run.frame(0.0)
                        } else {
                            run.wait(0.05)
                        };
                    }
                    run.wait(0.9);
                }
                if let (Some(x), Some(y)) = (step["point"][0].as_f64(), step["point"][1].as_f64()) {
                    run.page.pointer(Some(pt(x as f32, y as f32)), Mods::default());
                }
                if let Some(ms) = step["later"].as_i64() {
                    let by = TimeDelta::milliseconds(ms);
                    match &mut run.clock {
                        Some((_, began)) => *began += by,
                        None => time.set(time.get() + by),
                    }
                }
                if let Some(ms) = step["wait"].as_f64() {
                    run.wait(ms / 1000.0);
                }
                if let Some([channel, args @ ..]) = step["emit"].as_array().map(Vec::as_slice) {
                    run.page.emit(channel.as_str().unwrap(), &Value::Array(args.to_vec()));
                }
                if let Some([label, text]) = step["type"].as_array().map(Vec::as_slice) {
                    if let Some(field) = run.page.find(label.as_str().unwrap()) {
                        run.page.down(field.center(), Button::Left, Mods::default());
                        run.page.up(field.center(), Button::Left, Mods::default());
                        run.page.text(text.as_str().unwrap());
                    } else {
                        println!("     {name}: no field called {label}");
                    }
                }
                // A button named only by part of what it says is pressed at those words.
                if let Some(words) = step["tap"].as_str() {
                    match run.page.lines().into_iter().find(|l| l.0.trim() == words) {
                        Some((_, r)) => {
                            run.page.pointer(Some(r.center()), Mods::default());
                            run.page.down(r.center(), Button::Left, Mods::default());
                            run.page.up(r.center(), Button::Left, Mods::default());
                        }
                        None => println!("     {name}: nothing says {words:?}"),
                    }
                }
                if let Some(label) = step["click"].as_str() {
                    if !run.page.press(label) {
                        println!("     {name}: nothing to click called {label:?}");
                    }
                    run.frame(0.0);
                }
                if let (Some(x), Some(y)) = (step["rightClick"][0].as_f64(), step["rightClick"][1].as_f64()) {
                    // The original is told of it without the pointer going there.
                    let at = pt(x as f32, y as f32);
                    run.page.down(at, Button::Right, Mods::default());
                    run.page.up(at, Button::Right, Mods::default());
                    run.page.pointer(Some(pt(960.0, 3.0)), Mods::default());
                }
            }
        }
        // A widget by itself: only what is done to it once the tab is open.
        if let Some((id, _)) = &widget {
            for step in scenario["steps"].as_array().into_iter().flatten().skip_while(|s| s["click"] != "Widgets") {
                if let Some(ms) = step["wait"].as_f64() {
                    run.wait(ms / 1000.0);
                }
                if let Some([channel, args @ ..]) = step["emit"].as_array().map(Vec::as_slice) {
                    run.page.emit(channel.as_str().unwrap(), &Value::Array(args.to_vec()));
                }
                if let Some(ms) = step["later"].as_i64() {
                    time.set(time.get() + chrono::Duration::milliseconds(ms));
                }
                if let Some(label) = step["press"].as_str().filter(|_| step["of"] == id.as_str()) {
                    if !run.page.press(label) {
                        println!("     {name}: nothing to press called {label:?}");
                    }
                    run.wait(1.0 / 60.0);
                }
            }
        }
        run.wait(scenario["settle"].as_f64().unwrap_or(1500.0) / 1000.0);

        if let Some(glow) = glow.as_ref().filter(|_| run.page.watching(GLOW)) {
            run.page.project(GLOW, Some((glow.clone(), Rect::default())));
            run.frame(0.0);
        }

        let (pw, ph) = ((w * scale).round() as u32, (h * scale).round() as u32);
        // Two passes: glyphs and gradients are made on the first.
        let ours = Offscreen::render(&device, &gfx, pw, ph, scale, |c| {
            if widget.is_some() || part.is_some() {
                c.fill(&Shape::Rect(rect(0.0, 0.0, w, h)), Color::BLACK);
            }
            run.page.paint(c)
        })
        .expect("drawing");
        let ours = clip.map_or(ours.clone(), |at| cut(&ours, at, scale));
        let (pw, ph) = (ours.width, ours.height);
        let theirs = Pixels::decode(&std::fs::read(parity.join(format!("ref/{from}.png"))).unwrap(), 8192).expect("the original's picture");
        let theirs = part.map_or(theirs.clone(), |p| cut(&theirs, p.at, scale));
        assert_eq!((theirs.width, theirs.height), (pw, ph), "{name}");
        let s = compare(&ours, &theirs, zoom, &out.join(format!("{name}.png")));
        let mut lines = run.page.lines();
        if part.is_some() {
            // Of the original, too, only what is within the part is kept.
            lines.retain(|(_, r)| r.right() > 0.0 && r.x < w && r.bottom() > 0.0 && r.y < h);
        }
        if let Some([x, y, w, h]) = clip {
            lines.retain(|(_, r)| r.right() > x && r.x < x + w && r.bottom() > y && r.y < y + h);
            lines.iter_mut().for_each(|(_, r)| *r = r.offset(-x, -y));
        }
        let words = misplaced(&info["items"], &lines);
        let good = s.off < 0.005 && s.mean < 1.0 && words.is_empty();
        poor += !good as usize;
        println!("{} {name}: {:.2}% of pixels differ, mean {:.2}, worst {}; {} lines of text out of place", if good { "good" } else { "POOR" }, s.off * 100.0, s.mean, s.max, words.len());
        if tell {
            words.iter().for_each(|w| println!("{w}"));
        }
        let missing = run.bridge.missing.take();
        if !missing.is_empty() {
            println!("     no sample data for {}", missing.into_iter().collect::<Vec<_>>().join(", "));
        }
    }
    let unknown = blobi_ui::ui::unknown_classes();
    if !unknown.is_empty() {
        println!("classes the stylesheet does not have: {}", unknown.join(" "));
    }
    println!("{poor} of {} need work; pictures in {}", wanted.len(), out.display());
}
