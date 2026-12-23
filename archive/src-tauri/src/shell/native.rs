//! The collapsed notch, drawn natively.
//!
//! The React notch needs a WebView2 browser (about 120 MB) even when it only shows "Sun 6 ... 9:40 PM".
//! While nothing is happening the webview windows are destroyed (the browser exits with them) and
//! this layered window draws that idle pill instead: about 1 MB. Hovering or clicking it, a shortcut,
//! or agent activity wakes the real notch (`wake`); once the notch has been collapsed and idle for a
//! while it goes back to sleep. A bar that shows live content (media, a call, a moment) is wider than
//! the idle pill, so it keeps the webview alive and is never replaced.
use super::{display, notch, sh, visibility, win, NotchEntry};
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::LazyLock;
use std::time::{Duration, Instant};
use tauri::Manager;
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Idle bar size in CSS pixels (NotchChassis BAR_CLOSED, the measured idle width, the 16px corner).
const PILL_W: f64 = 240.0;
const PILL_H: f64 = 30.0;
const RADIUS: f64 = 16.0;
/// A collapsed bar up to this wide shows nothing a clock pill does not; wider means live content.
const IDLE_MAX_W: f64 = 246.0;
const IDLE_MAX_H: f64 = 36.0;
/// How long the notch stays awake after waking, and collapsed and untouched before it sleeps.
const MIN_AWAKE: Duration = Duration::from_secs(20);
const IDLE_FOR: Duration = Duration::from_secs(8);

static ASLEEP: AtomicBool = AtomicBool::new(false);
static PINNED: AtomicBool = AtomicBool::new(false);
static WOKE_AT: LazyLock<Mutex<Instant>> = LazyLock::new(|| Mutex::new(Instant::now()));
static PILLS: LazyLock<Mutex<Vec<Pill>>> = LazyLock::new(Default::default);
/// Displays a fullscreen app covers: no pill there.
static COVERED: LazyLock<Mutex<Vec<String>>> = LazyLock::new(Default::default);
static LAST_MINUTE: AtomicI64 = AtomicI64::new(-1);

struct Pill {
    display_id: String,
    hwnd: isize,
    scale: f64,
    width: i32,
    height: i32,
}

pub fn asleep() -> bool {
    ASLEEP.load(Ordering::SeqCst)
}

pub fn set_pinned(p: bool) {
    PINNED.store(p, Ordering::SeqCst);
}

/// A fullscreen app covers (or stops covering) this display.
pub fn set_covered(display_id: &str, covered: bool) {
    {
        let mut c = COVERED.lock();
        let has = c.iter().any(|d| d == display_id);
        if covered == has {
            return;
        }
        if covered {
            c.push(display_id.to_string());
        } else {
            c.retain(|d| d != display_id);
        }
    }
    if asleep() {
        let _ = sh().app.run_on_main_thread(refresh_visibility);
    }
}

// ---- sleeping and waking ----------------------------------------------------------------------

/// Boots straight into the pill: no webview until something needs one.
pub fn start_asleep() {
    ASLEEP.store(true, Ordering::SeqCst);
    rebuild();
    start_idle_watch();
}

/// Called from the page load of a fresh notch window: the real notch has painted, drop the pills.
pub fn webview_ready() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(350));
        let _ = sh().app.run_on_main_thread(|| {
            if !asleep() {
                destroy_pills();
            }
        });
        // The page may still be hydrating, and it opens on a pointer that arrives, not one that is
        // already there: send it from outside the notch, then where the pointer really is.
        for _ in 0..3 {
            std::thread::sleep(Duration::from_millis(700));
            let labels: Vec<String> = sh().notches.lock().iter().map(|n| n.label.clone()).collect();
            for l in &labels {
                sh().host.emit_to(l, "notch:cursor", vec![serde_json::json!({ "x": -400, "y": -400 })]);
            }
            std::thread::sleep(Duration::from_millis(200));
            notch::RESEND_CURSOR.store(true, Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(150));
            notch::RESEND_CURSOR.store(false, Ordering::Relaxed);
        }
    });
}

/// Starts the real notch (safe from any thread, including a window procedure).
pub fn wake() {
    if !ASLEEP.swap(false, Ordering::SeqCst) {
        return;
    }
    *WOKE_AT.lock() = Instant::now();
    std::thread::spawn(|| {
        let _ = sh().app.run_on_main_thread(|| {
            display::sync();
            // The pills stay until `webview_ready`; if no notch could be made, keep them.
            if sh().notches.lock().is_empty() {
                ASLEEP.store(true, Ordering::SeqCst);
            }
        });
    });
}

fn sleep_now() {
    let s = sh();
    if asleep() {
        return;
    }
    let entries: Vec<NotchEntry> = s.notches.lock().drain(..).collect();
    ASLEEP.store(true, Ordering::SeqCst);
    // Pills first so the screen is never without a notch.
    rebuild();
    for n in entries {
        if let Some(w) = s.app.get_webview_window(&n.label) {
            let _ = w.destroy();
        }
        s.bounds.lock().remove(&n.label);
        s.zoom.lock().remove(&n.label);
    }
}

fn start_idle_watch() {
    std::thread::Builder::new()
        .name("notch-idle".into())
        .spawn(|| {
            let mut idle_since: Option<Instant> = None;
            loop {
                std::thread::sleep(Duration::from_secs(2));
                if asleep() {
                    idle_since = None;
                    continue;
                }
                if is_idle() && WOKE_AT.lock().elapsed() >= MIN_AWAKE {
                    let since = *idle_since.get_or_insert_with(Instant::now);
                    if since.elapsed() >= IDLE_FOR {
                        idle_since = None;
                        let _ = sh().app.run_on_main_thread(|| {
                            // Re-checked on the main thread: the cursor may have just arrived.
                            if !asleep() && is_idle() {
                                sleep_now();
                            }
                        });
                    }
                } else {
                    idle_since = None;
                }
            }
        })
        .ok();
}

/// Every notch is a bare idle bar and the pointer is nowhere near it.
fn is_idle() -> bool {
    if PINNED.load(Ordering::SeqCst) || super::settings_window::is_open() {
        return false;
    }
    let s = sh();
    let entries: Vec<(String, isize)> = s.notches.lock().iter().map(|n| (n.label.clone(), n.hwnd)).collect();
    if entries.is_empty() {
        return false;
    }
    let Some(cursor) = win::cursor_pos() else { return false };
    for (label, raw) in entries {
        let h = HWND(raw as *mut _);
        if !win::is_visible(h) {
            continue;
        }
        let Some(rect) = win::window_rect(h) else { return false };
        let zoom = s.zoom.lock().get(&label).copied().unwrap_or(1.0);
        let (px, py) = notch::to_page(cursor, (rect.left, rect.top), win::scale_of(h), zoom);
        let bounds = s.bounds.lock();
        let Some(rects) = bounds.get(&label) else { return false };
        if rects.is_empty() {
            return false;
        }
        for r in rects {
            if r.width > IDLE_MAX_W || r.height > IDLE_MAX_H {
                return false;
            }
            if px >= r.x - 30.0 && px <= r.x + r.width + 30.0 && py <= r.y + r.height + 30.0 {
                return false;
            }
        }
    }
    true
}

// ---- pills --------------------------------------------------------------------------------------

/// Pills for each target display (or none while the notch is hidden). Main thread.
pub fn rebuild() {
    destroy_pills();
    let mons = display::monitors();
    if mons.is_empty() {
        return;
    }
    let settings = super::current_settings();
    let selected = settings.get("selectedDisplayId").and_then(|v| v.as_str()).filter(|v| !v.is_empty()).unwrap_or("primary").to_string();
    let ids: Vec<String> = mons.iter().map(|m| m.id.clone()).collect();
    let primary = mons.iter().position(|m| m.primary).unwrap_or(0);
    let mut made = Vec::new();
    for i in display::resolve_targets(&selected, &ids, primary) {
        let m = &mons[i];
        let (width, height) = ((PILL_W * m.scale).round() as i32, (PILL_H * m.scale).round() as i32);
        let x = m.work.0 + (m.work.2 as i32 - width) / 2;
        let y = m.work.1;
        if let Some(hwnd) = create_window(x, y, width, height) {
            draw(hwnd, width, height, m.scale);
            made.push(Pill { display_id: m.id.clone(), hwnd: hwnd.0 as isize, scale: m.scale, width, height });
        }
    }
    *PILLS.lock() = made;
    refresh_visibility();
}

fn refresh_visibility() {
    let hidden = visibility::is_hidden();
    let covered = COVERED.lock().clone();
    for p in PILLS.lock().iter() {
        let h = HWND(p.hwnd as *mut _);
        let show = !hidden && !covered.contains(&p.display_id);
        unsafe {
            if show {
                let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
                win::assert_topmost(h);
            } else {
                let _ = ShowWindow(h, SW_HIDE);
            }
        }
    }
}

/// Follows the notch's hidden flag while asleep (tray, Ctrl+Alt+B).
pub fn on_visibility_changed() {
    if asleep() {
        refresh_visibility();
    }
}

fn destroy_pills() {
    for p in PILLS.lock().drain(..) {
        unsafe {
            let _ = DestroyWindow(HWND(p.hwnd as *mut _));
        }
    }
}

pub fn stop() {
    destroy_pills();
}

fn register_class() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| unsafe {
        let Ok(hinst) = GetModuleHandleW(None) else { return };
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: hinst.into(),
            lpszClassName: w!("BlobiNativeNotch"),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&class);
    });
}

fn create_window(x: i32, y: i32, width: i32, height: i32) -> Option<HWND> {
    register_class();
    unsafe {
        let hinst = GetModuleHandleW(None).ok()?;
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("BlobiNativeNotch"),
            w!("Blobi"),
            WS_POPUP,
            x,
            y,
            width,
            height,
            None,
            None,
            Some(hinst.into()),
            None,
        )
        .ok()?;
        // The app's "Hide in screenshots" setting applies to the pill too.
        if super::current_settings().get("hideInScreenshots") == Some(&serde_json::Value::Bool(true)) {
            win::set_capture_excluded(hwnd, true);
        }
        SetTimer(Some(hwnd), 1, 1000, None);
        Some(hwnd)
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
            wake();
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_TIMER => {
            let t = GetLocalTime();
            let minute = t.wHour as i64 * 60 + t.wMinute as i64;
            if LAST_MINUTE.swap(minute, Ordering::SeqCst) != minute {
                let found = PILLS.lock().iter().find(|p| p.hwnd == hwnd.0 as isize).map(|p| (p.width, p.height, p.scale));
                if let Some((w, h, s)) = found {
                    draw(hwnd, w, h, s);
                }
            }
            LRESULT(0)
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            display::schedule_sync();
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_SETTINGCHANGE if wp.0 as u32 == SPI_SETWORKAREA.0 => {
            display::schedule_sync();
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

// ---- drawing ------------------------------------------------------------------------------------

/// Coverage (0..=255) of the notch silhouette at pixel (x, y): flat top, rounded bottom corners.
fn coverage(x: i32, y: i32, w: i32, h: i32, r: f64) -> u8 {
    const N: i32 = 4;
    let mut hit = 0;
    for sy in 0..N {
        for sx in 0..N {
            let px = x as f64 + (sx as f64 + 0.5) / N as f64;
            let py = y as f64 + (sy as f64 + 0.5) / N as f64;
            let inside = if py > h as f64 - r {
                let cx = if px < r {
                    r
                } else if px > w as f64 - r {
                    w as f64 - r
                } else {
                    px
                };
                let (dx, dy) = (px - cx, py - (h as f64 - r));
                dx * dx + dy * dy <= r * r
            } else {
                true
            };
            if inside {
                hit += 1;
            }
        }
    }
    (hit * 255 / (N * N)) as u8
}

struct Canvas {
    w: i32,
    h: i32,
    /// Premultiplied BGRA.
    px: Vec<u32>,
}

impl Canvas {
    fn blend(&mut self, x: i32, y: i32, rgb: (u8, u8, u8), a: u32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || a == 0 {
            return;
        }
        let i = (y * self.w + x) as usize;
        let d = self.px[i];
        let da = d >> 24;
        let mix = |dst: u32, c: u8| ((dst * (255 - a) + c as u32 * a * da / 255) / 255).min(255);
        let (b, g, r) = (mix(d & 255, rgb.2), mix((d >> 8) & 255, rgb.1), mix((d >> 16) & 255, rgb.0));
        self.px[i] = (da << 24) | (r << 16) | (g << 8) | b;
    }
}

struct Scratch {
    dc: HDC,
    bmp: HBITMAP,
    bits: *mut u32,
    w: i32,
    h: i32,
}

fn dib_info(w: i32, h: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: 0,
            ..Default::default()
        },
        ..Default::default()
    }
}

impl Scratch {
    fn new(screen: HDC, w: i32, h: i32) -> Option<Self> {
        unsafe {
            let dc = CreateCompatibleDC(Some(screen));
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let bmp = CreateDIBSection(Some(dc), &dib_info(w, h), DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            SelectObject(dc, bmp.into());
            Some(Scratch { dc, bmp, bits: bits as *mut u32, w, h })
        }
    }
    fn clear(&self) {
        unsafe { std::ptr::write_bytes(self.bits, 0, (self.w * self.h) as usize) }
    }
    fn measure(&self, f: HFONT, s: &str) -> i32 {
        let wide: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            let old = SelectObject(self.dc, f.into());
            let mut sz = SIZE::default();
            let _ = GetTextExtentPoint32W(self.dc, &wide, &mut sz);
            SelectObject(self.dc, old);
            sz.cx
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

fn font(height_px: i32, weight: i32) -> HFONT {
    unsafe {
        CreateFontW(
            -height_px,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
            w!("Segoe UI Variable Text"),
        )
    }
}

/// Draws `s` (left edge at x, vertically centred) tinted `rgb` with `alpha`; returns its pixel width.
fn text(c: &mut Canvas, sc: &Scratch, f: HFONT, s: &str, x: i32, rgb: (u8, u8, u8), alpha: u32) -> i32 {
    let wide: Vec<u16> = s.encode_utf16().collect();
    unsafe {
        let old = SelectObject(sc.dc, f.into());
        let mut sz = SIZE::default();
        let _ = GetTextExtentPoint32W(sc.dc, &wide, &mut sz);
        sc.clear();
        SetBkMode(sc.dc, TRANSPARENT);
        SetTextColor(sc.dc, COLORREF(0x00ff_ffff));
        let y = (sc.h - sz.cy) / 2;
        let _ = TextOutW(sc.dc, x, y, &wide);
        SelectObject(sc.dc, old);
        let bits = std::slice::from_raw_parts(sc.bits, (sc.w * sc.h) as usize);
        for yy in 0..sc.h {
            for xx in x.max(0)..(x + sz.cx + 2).min(sc.w) {
                let cov = bits[(yy * sc.w + xx) as usize] & 255;
                if cov > 0 {
                    c.blend(xx, yy, rgb, cov * alpha / 255);
                }
            }
        }
        sz.cx
    }
}

fn draw(hwnd: HWND, w: i32, h: i32, scale: f64) {
    unsafe {
        let screen = GetDC(None);
        let Some(sc) = Scratch::new(screen, w, h) else {
            ReleaseDC(None, screen);
            return;
        };
        let mut c = Canvas { w, h, px: vec![0; (w * h) as usize] };
        let r = RADIUS * scale;
        for y in 0..h {
            for x in 0..w {
                c.px[(y * w + x) as usize] = (coverage(x, y, w, h, r) as u32) << 24;
            }
        }

        let now = GetLocalTime();
        const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        let weekday = DAYS[(now.wDayOfWeek as usize).min(6)];
        let day = now.wDay.to_string();
        let hour12 = if now.wHour % 12 == 0 { 12 } else { now.wHour % 12 };
        let clock = format!("{}:{:02}", hour12, now.wMinute);
        let meridiem = if now.wHour < 12 { "AM" } else { "PM" };

        let px = |css: f64| (css * scale).round() as i32;
        let (big, small) = (font(px(12.0), 700), font(px(10.5), 500));
        let white = (255, 255, 255);
        let pad = px(20.0);
        let gap = px(3.0);

        // Left: "Sun 6".
        let mut x = pad;
        x += text(&mut c, &sc, big, weekday, x, white, 235) + gap;
        text(&mut c, &sc, small, &day, x, white, 140);

        // Right: "9:40 PM", right-aligned to the same padding.
        let total = sc.measure(big, &clock) + gap + sc.measure(small, meridiem);
        let mut x = w - pad - total;
        x += text(&mut c, &sc, big, &clock, x, white, 235) + gap;
        text(&mut c, &sc, small, meridiem, x, white, 140);

        let _ = DeleteObject(big.into());
        let _ = DeleteObject(small.into());
        drop(sc);

        // Hand the finished bitmap to the layered window.
        let mem = CreateCompatibleDC(Some(screen));
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        if let Ok(bmp) = CreateDIBSection(Some(mem), &dib_info(w, h), DIB_RGB_COLORS, &mut bits, None, 0) {
            std::ptr::copy_nonoverlapping(c.px.as_ptr(), bits as *mut u32, c.px.len());
            let old = SelectObject(mem, bmp.into());
            let size = SIZE { cx: w, cy: h };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let _ = UpdateLayeredWindow(hwnd, Some(screen), None, Some(&size), Some(mem), Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA);
            SelectObject(mem, old);
            let _ = DeleteObject(bmp.into());
        }
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
    }
}
