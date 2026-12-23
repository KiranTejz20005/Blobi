//! Everything the candidates share: the scene as plain data, the spring, the
//! phase timeline and the frame statistics. Rendering lives in the candidates.
pub mod shell;

use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetSystemTimePreciseAsFileTime};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN};

/// Fixed window size: the open body plus room for spring overshoot.
pub const WIN_W: u32 = 800;
pub const WIN_H: u32 = 450;
pub const PILL: (f32, f32) = (240.0, 30.0);
pub const OPEN: (f32, f32) = (760.0, 420.0);

// ---------------------------------------------------------------- scene data

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    Left,
    Center,
}

#[derive(Clone, Debug)]
pub struct Text {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub size: f32,
    pub semibold: bool,
    pub rgb: u32,
    pub align: Align,
    pub s: String,
}

#[derive(Clone, Copy, Debug)]
pub struct Card {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub r: f32,
    pub rgb: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Ring {
    pub cx: f32,
    pub cy: f32,
    pub r: f32,
    pub thick: f32,
    pub frac: f32,
    pub rgb: u32,
}

pub struct Scene {
    pub cards: Vec<Card>,
    pub texts: Vec<Text>,
    pub rings: Vec<Ring>,
    /// x, y, w, h of the 256x256 image on screen.
    pub image: (f32, f32, f32, f32),
}

pub const BODY_RGB: u32 = 0x0B0B0D;
pub const TRACK_RGB: u32 = 0x2C2E36;
const WHITE: u32 = 0xF4F4F6;
const GREY: u32 = 0x9A9CA6;

pub fn scene() -> Scene {
    let (ox, pad, gap, cw, ch) = (20.0, 18.0, 12.0, 172.0, 176.0);
    let mut cards = vec![];
    let mut texts = vec![];
    let mut t = |x: f32, y: f32, w: f32, size: f32, semibold, rgb, align, s: &str| {
        texts.push(Text { x, y, w, size, semibold, rgb, align, s: s.to_string() })
    };
    // Header: 4 runs.
    t(ox + pad, 11.0, 200.0, 14.0, true, WHITE, Align::Left, "Good evening");
    t(ox + 250.0, 12.0, 160.0, 12.0, false, GREY, Align::Left, "Tuesday, 22 December");
    t(ox + 480.0, 12.0, 120.0, 12.0, false, GREY, Align::Left, "Battery 84%");
    t(ox + 590.0, 12.0, 100.0, 12.0, false, GREY, Align::Left, "Focus 24:10");
    let copy: [[&str; 4]; 8] = [
        ["Midnight City", "M83", "Hurry Up, We're Dreaming", "2:14 / 4:03"],
        ["Weather", "Light rain, 14 degrees", "Feels like 12, wind 18 km/h", "Humidity 81%, sunset 16:32"],
        ["Next event", "Design review at 15:30", "Room 4B with 6 people", "Then: gym at 18:00"],
        ["Tasks", "Ship the notch rewrite", "Reply to the store team", "Water the plants"],
        ["CPU", "Ryzen 5600X", "4.2 GHz, 61 degrees", "12 threads busy: 3"],
        ["Memory", "9.8 of 16 GB used", "Cached 4.1 GB", "Pagefile 2.0 GB"],
        ["GPU", "RTX 3050", "1.3 of 8 GB used", "Driver 621.47"],
        ["Clipboard", "https://example.com/a/long/url", "The quick brown fox jumps", "Copied 3 minutes ago"],
    ];
    let mut rings = vec![];
    for (i, c) in copy.iter().enumerate() {
        let (col, row) = ((i % 4) as f32, (i / 4) as f32);
        let (x, y) = (ox + pad + col * (cw + gap), 40.0 + row * (ch + gap));
        cards.push(Card { x, y, w: cw, h: ch, r: 16.0, rgb: 0x1A1B20 });
        // Card 0 has the image, 4..=6 the rings: their text sits below.
        let low = i == 0 || (4..=6).contains(&i);
        let base = if low { y + 100.0 } else { y + 12.0 };
        t(x + 12.0, base, cw - 20.0, 13.0, true, WHITE, Align::Left, c[0]);
        for (j, s) in c[1..].iter().enumerate() {
            let step = if low { 17.0 } else { 20.0 };
            let y = base + 20.0 + j as f32 * step;
            t(x + 12.0, y, cw - 14.0, 11.0, false, GREY, Align::Left, s);
        }
        if (4..=6).contains(&i) {
            let k = i - 4;
            let frac = [0.27, 0.61, 0.44][k];
            let rgb = [0x5AC8FA, 0x34C759, 0xFF9F0A][k];
            rings.push(Ring { cx: x + cw / 2.0, cy: y + 52.0, r: 34.0, thick: 8.0, frac, rgb });
            let label = ["27%", "61%", "44%"][k];
            t(x + cw / 2.0 - 30.0, y + 42.0, 60.0, 14.0, true, WHITE, Align::Center, label);
        }
    }
    t(ox + 700.0, 12.0, 50.0, 12.0, true, WHITE, Align::Left, "5G");
    Scene { cards, texts, rings, image: (ox + pad + 12.0, 52.0, 84.0, 84.0) }
}

/// 256x256 opaque RGBA test image (a gradient with some detail).
pub fn image_rgba() -> Vec<u8> {
    let mut v = Vec::with_capacity(256 * 256 * 4);
    for y in 0..256u32 {
        for x in 0..256u32 {
            let ring = (((x as i32 - 128).pow(2) + (y as i32 - 128).pow(2)) as u32 / 64) as u8;
            v.extend_from_slice(&[x as u8, (y / 2) as u8 + (ring & 0x3F), 200 - (y / 2) as u8, 255]);
        }
    }
    v
}

// -------------------------------------------------------- timeline + spring

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Closed,
    Anim,
    Open,
}

/// What to draw this frame. Coordinates are in the WIN_W x WIN_H window.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub x: f32,
    pub w: f32,
    pub h: f32,
    pub r: f32,
    /// Opacity of the open content / of the pill clock.
    pub content: f32,
    pub clock: f32,
    /// At rest in the closed pill.
    pub closed: bool,
}

pub struct Args {
    pub stats: Option<String>,
    pub flags: Vec<String>,
    timeline: Vec<(Phase, f64)>,
    tick_ms: u64,
    refresh_ms: f64,
}

impl Args {
    pub fn parse() -> Args {
        let mut a = Args { stats: None, flags: vec![], timeline: vec![], tick_ms: 1000, refresh_ms: 1000.0 / 165.0 };
        let mut it = std::env::args().skip(1);
        let mut spec = "closed:3,anim:4,open:2,closed:2".to_string();
        while let Some(s) = it.next() {
            match s.as_str() {
                "--timeline" => spec = it.next().expect("--timeline value"),
                "--stats" => a.stats = it.next(),
                "--tick-ms" => a.tick_ms = it.next().and_then(|v| v.parse().ok()).expect("--tick-ms value"),
                "--refresh-ms" => a.refresh_ms = it.next().and_then(|v| v.parse().ok()).expect("--refresh-ms value"),
                _ => a.flags.push(s),
            }
        }
        a.timeline = spec
            .split(',')
            .map(|p| {
                let (n, s) = p.split_once(':').expect("phase:seconds");
                let ph = match n {
                    "closed" => Phase::Closed,
                    "anim" => Phase::Anim,
                    "open" => Phase::Open,
                    _ => panic!("unknown phase {n}"),
                };
                (ph, s.parse().expect("seconds"))
            })
            .collect();
        a
    }
    pub fn has(&self, f: &str) -> bool {
        self.flags.iter().any(|x| x == f)
    }
}

/// How long the anim phase goes between target flips.
const FLIP: f64 = 0.7;

struct OpenEvent {
    at_s: f64,
    /// Trigger to the return of the first present that shows a grown body.
    first_present_ms: f64,
}

pub struct Driver {
    args: Args,
    t0: Instant,
    /// Milliseconds the process had already existed at t0.
    age_ms: f64,
    phase: usize,
    phase_start: f64,
    p: f64,
    v: f64,
    target: f64,
    last: Option<Instant>,
    next_flip: f64,
    next_tick: f64,
    dirty: bool,
    first_frame_ms: Option<f64>,
    pending_open: Option<Instant>,
    opens: Vec<OpenEvent>,
    stamps: Vec<Instant>,
    render_begin: Option<Instant>,
    render_ms: Vec<f64>,
    work_begin: Option<Instant>,
    work_ms: Vec<f64>,
    phases_log: Vec<(Phase, f64)>,
    closed_since: Option<Instant>,
    pub notes: Vec<(String, f64)>,
}

fn ft(f: FILETIME) -> u64 {
    ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
}

/// Milliseconds since the kernel created this process.
pub fn process_age_ms() -> f64 {
    let z = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut c, mut e, mut k, mut u, mut now) = (z, z, z, z, z);
    // SAFETY: all pointers are to live locals of the right type.
    unsafe {
        GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u);
        GetSystemTimePreciseAsFileTime(&mut now);
    }
    ft(now).saturating_sub(ft(c)) as f64 / 1e4
}

pub fn clock_string() -> String {
    let mut s: SYSTEMTIME = unsafe { std::mem::zeroed() };
    // SAFETY: valid out pointer.
    unsafe { GetLocalTime(&mut s) };
    format!("{:02}:{:02}:{:02}", s.wHour, s.wMinute, s.wSecond)
}

/// Top-centre of the primary monitor, in physical pixels.
pub fn window_pos() -> (i32, i32) {
    // SAFETY: no preconditions.
    ((unsafe { GetSystemMetrics(SM_CXSCREEN) } - WIN_W as i32) / 2, 0)
}

impl Driver {
    pub fn new(args: Args) -> Driver {
        let age_ms = process_age_ms();
        let first = args.timeline[0].0;
        let p = if first == Phase::Open { 1.0 } else { 0.0 };
        Driver {
            args,
            t0: Instant::now(),
            age_ms,
            phase: 0,
            phase_start: 0.0,
            p,
            v: 0.0,
            target: p,
            last: None,
            next_flip: 0.0,
            next_tick: 0.0,
            dirty: true,
            first_frame_ms: None,
            pending_open: None,
            opens: vec![],
            stamps: Vec::with_capacity(8192),
            render_begin: None,
            render_ms: Vec::with_capacity(8192),
            work_begin: None,
            work_ms: Vec::with_capacity(8192),
            phases_log: vec![(first, age_ms / 1e3)],
            closed_since: None,
            notes: vec![],
        }
    }
    fn now(&self) -> f64 {
        self.t0.elapsed().as_secs_f64()
    }
    pub fn has(&self, f: &str) -> bool {
        self.args.has(f)
    }
    pub fn phase(&self) -> Phase {
        self.args.timeline[self.phase.min(self.args.timeline.len() - 1)].0
    }
    pub fn done(&self) -> bool {
        self.phase >= self.args.timeline.len()
    }
    fn set_target(&mut self, t: f64) {
        if t > self.target && self.p < 0.02 {
            self.pending_open = Some(Instant::now());
        }
        self.target = t;
    }
    fn settled(&self) -> bool {
        (self.p - self.target).abs() < 5e-4 && self.v.abs() < 5e-3
    }
    pub fn animating(&self) -> bool {
        !self.done() && (self.phase() == Phase::Anim || !self.settled())
    }
    /// Seconds the pill has been at rest, for the release-the-device variant.
    pub fn closed_for(&self) -> Option<f64> {
        self.closed_since.map(|t| t.elapsed().as_secs_f64())
    }

    /// Advance phases and the clock. Returns true when a frame is due.
    pub fn tick(&mut self) -> bool {
        if self.done() {
            return false;
        }
        let now = self.now();
        if now - self.phase_start >= self.args.timeline[self.phase].1 {
            self.phase_start += self.args.timeline[self.phase].1;
            self.phase += 1;
            if self.done() {
                return false;
            }
            let ph = self.phase();
            self.phases_log.push((ph, self.age_ms / 1e3 + now));
            self.next_flip = now;
            match ph {
                Phase::Closed => self.set_target(0.0),
                Phase::Open => self.set_target(1.0),
                Phase::Anim => {}
            }
            self.dirty = true;
        }
        if self.phase() == Phase::Anim && now >= self.next_flip {
            self.next_flip = now + FLIP;
            let t = 1.0 - self.target;
            self.set_target(t);
        }
        if now >= self.next_tick {
            self.next_tick = now + self.args.tick_ms as f64 / 1e3;
            self.dirty = true;
        }
        self.dirty || self.animating()
    }

    /// How long the event loop may sleep. Zero while animating.
    pub fn wait_hint(&self) -> Duration {
        if self.done() || self.animating() || self.dirty {
            return Duration::ZERO;
        }
        let end = self.phase_start + self.args.timeline[self.phase].1;
        Duration::from_secs_f64((end.min(self.next_tick) - self.now()).max(0.0))
    }

    /// Step the spring to now and return the geometry to draw.
    pub fn frame(&mut self) -> Frame {
        let now = Instant::now();
        self.render_begin = Some(now);
        self.work_begin = Some(now);
        if self.settled() {
            self.p = self.target;
            self.v = 0.0;
            self.last = None;
        } else {
            // First frame after rest advances by one 165 Hz interval.
            let dt = self.last.map_or(1.0 / 165.0, |l| (now - l).as_secs_f64()).min(0.05);
            let n = (dt / 0.001).ceil().max(1.0);
            for _ in 0..n as u32 {
                let a = 260.0 * (self.target - self.p) - 24.0 * self.v;
                self.v += a * dt / n;
                self.p += self.v * dt / n;
            }
            self.last = Some(now);
        }
        self.dirty = false;
        let p = self.p as f32;
        let closed = self.p == 0.0 && self.target == 0.0;
        match (closed, self.closed_since) {
            (true, None) => self.closed_since = Some(now),
            (false, _) => self.closed_since = None,
            _ => {}
        }
        let w = (PILL.0 + (OPEN.0 - PILL.0) * p).max(200.0);
        let h = (PILL.1 + (OPEN.1 - PILL.1) * p).max(24.0);
        let q = p.clamp(0.0, 1.0);
        Frame {
            x: (WIN_W as f32 - w) / 2.0,
            w,
            h,
            r: (15.0 + 13.0 * q).min(h / 2.0),
            content: ((q - 0.35) / 0.65).clamp(0.0, 1.0),
            clock: (1.0 - q * 4.0).clamp(0.0, 1.0),
            closed,
        }
    }

    /// Call right before handing the frame to the presentation API.
    pub fn rendered(&mut self) {
        if let Some(b) = self.render_begin.take() {
            if self.phase() == Phase::Anim && !self.done() {
                self.render_ms.push(b.elapsed().as_secs_f64() * 1e3);
            }
        }
    }

    /// Optional: call once drawing and the present call are done but before any
    /// wait for vsync. Gives the CPU-side cost per frame whatever the refresh.
    pub fn work_done(&mut self) {
        if let Some(b) = self.work_begin.take() {
            if self.phase() == Phase::Anim && !self.done() {
                self.work_ms.push(b.elapsed().as_secs_f64() * 1e3);
            }
        }
    }

    /// Call right after present returns.
    pub fn presented(&mut self) {
        self.rendered();
        let now = Instant::now();
        if self.first_frame_ms.is_none() {
            self.first_frame_ms = Some(process_age_ms());
        }
        if self.p > 0.0 {
            if let Some(t) = self.pending_open.take() {
                let at_s = self.now();
                self.opens.push(OpenEvent { at_s, first_present_ms: (now - t).as_secs_f64() * 1e3 });
            }
        }
        if !self.done() && self.phase() == Phase::Anim {
            self.stamps.push(now);
        }
    }

    pub fn finish(&mut self) {
        let q = |v: &[f64], f: f64| if v.is_empty() { 0.0 } else { v[((v.len() - 1) as f64 * f).round() as usize] };
        let mut iv: Vec<f64> = self.stamps.windows(2).map(|w| (w[1] - w[0]).as_secs_f64() * 1e3).collect();
        // Several anim phases may exist; the gap between them is not a frame.
        iv.retain(|d| *d < 1500.0);
        let total: f64 = iv.iter().sum::<f64>() / 1e3;
        let late = iv.iter().filter(|d| **d > 1.5 * self.args.refresh_ms).count();
        iv.sort_by(f64::total_cmp);
        self.render_ms.sort_by(f64::total_cmp);
        self.work_ms.sort_by(f64::total_cmp);
        let (r, k) = (&self.render_ms, &self.work_ms);
        let phases: Vec<String> =
            self.phases_log.iter().map(|(p, t)| format!("{{\"phase\":\"{p:?}\",\"at_s\":{t:.3}}}")).collect();
        let opens: Vec<String> = self
            .opens
            .iter()
            .map(|o| format!("{{\"at_s\":{:.3},\"first_present_ms\":{:.3}}}", o.at_s, o.first_present_ms))
            .collect();
        let notes: Vec<String> = self.notes.iter().map(|(k, v)| format!("{{\"k\":\"{k}\",\"v\":{v:.3}}}")).collect();
        let s = format!(
            "{{\"first_frame_ms\":{:.2},\"anim_frames\":{},\"anim_s\":{:.3},\"fps\":{:.2},\"p50\":{:.3},\"p95\":{:.3},\"p99\":{:.3},\"max\":{:.3},\"late_pct\":{:.3},\"render_p50\":{:.3},\"render_p99\":{:.3},\"work_frames\":{},\"work_p50\":{:.3},\"work_p95\":{:.3},\"work_p99\":{:.3},\"phases\":[{}],\"opens\":[{}],\"notes\":[{}]}}",
            self.first_frame_ms.unwrap_or(-1.0),
            iv.len(),
            total,
            if total > 0.0 { iv.len() as f64 / total } else { 0.0 },
            q(&iv, 0.5),
            q(&iv, 0.95),
            q(&iv, 0.99),
            iv.last().copied().unwrap_or(0.0),
            100.0 * late as f64 / iv.len().max(1) as f64,
            q(r, 0.5),
            q(r, 0.99),
            k.len(),
            q(k, 0.5),
            q(k, 0.95),
            q(k, 0.99),
            phases.join(","),
            opens.join(","),
            notes.join(","),
        );
        match &self.args.stats {
            Some(p) => std::fs::write(p, s).expect("write stats"),
            None => println!("{s}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_matches_the_brief() {
        let s = scene();
        assert_eq!((s.cards.len(), s.rings.len()), (8, 3));
        assert_eq!(s.texts.len(), 40);
        for c in &s.cards {
            assert!(c.x >= 20.0 && c.x + c.w <= 780.0 && c.y + c.h <= OPEN.1, "{c:?}");
        }
        assert_eq!(image_rgba().len(), 256 * 256 * 4);
    }
}
