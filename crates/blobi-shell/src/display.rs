//! Displays and which of them get a notch (display.ts, ipc/display.ts).
use crate::core::{notch_label, Core};
use crate::events::{NotchPlace, RectPx, ShellEvent};
use crate::textscale;
use crate::util::{from_wide, wide_eq};
use blobi_core::{json, Router, Value};
use parking_lot::Mutex;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::BOOL;
use windows::Win32::Devices::Display::{
    DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QueryDisplayConfig,
    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
    DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
    DISPLAYCONFIG_TARGET_DEVICE_NAME, QDC_ONLY_ACTIVE_PATHS,
};
use windows::Win32::Foundation::{ERROR_SUCCESS, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
};
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    MDT_EFFECTIVE_DPI,
};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;

#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    pub id: String,
    /// The id Electron used for this display since the last restart of the PC.
    pub electron_id: Option<String>,
    /// The monitor's own name, when it reports one.
    pub name: Option<String>,
    pub bounds: RectPx,
    pub work: RectPx,
    pub scale: f64,
    pub primary: bool,
    /// Bounds and work area in Electron's DIP coordinates.
    pub dip: Dip,
    pub dip_work: Dip,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dip {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Dip {
    fn right(&self) -> f64 {
        self.x + self.width
    }
    fn bottom(&self) -> f64 {
        self.y + self.height
    }
    fn json(&self) -> Value {
        json!({ "x": self.x as i64, "y": self.y as i64, "width": self.width as i64, "height": self.height as i64 })
    }
}

// ---- ids -------------------------------------------------------------------------------------

/// FNV-1a of the device name ("\\.\DISPLAY1"), the id the Tauri build uses.
pub fn display_id(device_name: &str) -> String {
    let hash = device_name.bytes().fold(0x811c_9dc5u32, |h, b| {
        (h ^ b as u32).wrapping_mul(0x0100_0193)
    });
    hash.to_string()
}

/// Chromium's `PersistentHash` (Paul Hsieh's SuperFastHash), which its display ids are made with.
fn super_fast_hash(data: &[u8]) -> u32 {
    let u16_at = |d: &[u8], i: usize| u16::from_le_bytes([d[i], d[i + 1]]) as u32;
    if data.is_empty() {
        return 0;
    }
    let mut hash = data.len() as u32;
    let (chunks, rest) = data.as_chunks::<4>();
    for c in chunks {
        hash = hash.wrapping_add(u16_at(c, 0));
        let tmp = (u16_at(c, 2) << 11) ^ hash;
        hash = (hash << 16) ^ tmp;
        hash = hash.wrapping_add(hash >> 11);
    }
    match rest.len() {
        3 => {
            hash = hash.wrapping_add(u16_at(rest, 0));
            hash ^= hash << 16;
            hash ^= ((rest[2] as i8 as i32) << 18) as u32;
            hash = hash.wrapping_add(hash >> 11);
        }
        2 => {
            hash = hash.wrapping_add(u16_at(rest, 0));
            hash ^= hash << 11;
            hash = hash.wrapping_add(hash >> 17);
        }
        1 => {
            hash = hash.wrapping_add(rest[0] as i8 as i32 as u32);
            hash ^= hash << 10;
            hash = hash.wrapping_add(hash >> 1);
        }
        _ => {}
    }
    hash ^= hash << 3;
    hash = hash.wrapping_add(hash >> 5);
    hash ^= hash << 4;
    hash = hash.wrapping_add(hash >> 17);
    hash ^= hash << 25;
    hash.wrapping_add(hash >> 6)
}

/// Chromium derives the id from the adapter's LUID and the target id. Windows hands out a new LUID
/// at every restart, so such an id only holds until then: it is matched, never handed out.
fn electron_id(luid_low: u32, luid_high: i32, target: u32) -> String {
    super_fast_hash(format!("{luid_low}/{luid_high}/{target}").as_bytes()).to_string()
}

/// Which displays get a notch, as indexes: every one for "all", else the chosen one, or the primary
/// when none is chosen or it is unplugged.
pub fn resolve_targets(selected: &str, displays: &[Display]) -> Vec<usize> {
    if selected == "all" {
        return (0..displays.len()).collect();
    }
    let chosen = displays
        .iter()
        .position(|d| d.id == selected)
        .or_else(|| {
            displays
                .iter()
                .position(|d| d.electron_id.as_deref() == Some(selected))
        })
        .or_else(|| displays.iter().position(|d| d.primary))
        .unwrap_or(0);
    if displays.is_empty() {
        vec![]
    } else {
        vec![chosen]
    }
}

// ---- physical pixels and DIPs ------------------------------------------------------------------

/// Chromium's `ScaleToEnclosingRect` by `1 / scale`.
fn enclosing(r: &RectPx, scale: f64) -> Dip {
    let (x, y) = ((r.x as f64 / scale).floor(), (r.y as f64 / scale).floor());
    let (right, bottom) = (
        (r.right() as f64 / scale).ceil(),
        (r.bottom() as f64 / scale).ceil(),
    );
    Dip {
        x,
        y,
        width: right - x,
        height: bottom - y,
    }
}

fn touch(a: &RectPx, b: &RectPx) -> bool {
    let (left, top) = (a.x.max(b.x), a.y.max(b.y));
    let (right, bottom) = (a.right().min(b.right()), a.bottom().min(b.bottom()));
    (left == right && top <= bottom) || (top == bottom && left <= right)
}

/// Where `child` starts along the shared edge, in DIPs from where `parent` does. `p`/`c` are
/// (begin, end) in pixels, `p_len`/`c_len` the DIP lengths.
fn along(p: (i32, i32), c: (i32, i32), p_scale: f64, c_scale: f64, p_len: f64, c_len: f64) -> f64 {
    let (end, begin, finish) = (p.1 - p.0, c.0 - p.0, c.1 - p.0);
    let scaled = |v: i32, scale: f64| (v as f64 / scale).floor();
    if end == finish && begin != 0 {
        p_len - c_len
    } else if (0..=end).contains(&begin) {
        scaled(begin, p_scale)
    } else if (0..=end).contains(&finish) {
        p_len - c_len - scaled(end - finish, p_scale)
    } else {
        scaled(begin, c_scale)
    }
}

/// Fills `dip` and `dip_work` the way Chromium lays displays out: the primary at its own place, and
/// every other one flush against a neighbour, so that displays of different scales neither overlap
/// nor drift apart.
fn lay_out(displays: &mut [Display]) {
    for d in displays.iter_mut() {
        d.dip = enclosing(&d.bounds, d.scale);
        d.dip_work = enclosing(&d.work, d.scale);
    }
    let Some(root) = displays.iter().position(|d| d.primary) else {
        return;
    };
    let mut placed = vec![false; displays.len()];
    placed[root] = true;
    let mut parents = VecDeque::from([root]);
    while let Some(p) = parents.pop_back() {
        for i in 0..displays.len() {
            if placed[i] || !touch(&displays[p].bounds, &displays[i].bounds) {
                continue;
            }
            let (parent, child) = (&displays[p], &displays[i]);
            let (pb, cb, pd, cd) = (&parent.bounds, &child.bounds, &parent.dip, &child.dip);
            let vertical = |pb: &RectPx, cb: &RectPx| {
                let offset = along(
                    (pb.x, pb.right()),
                    (cb.x, cb.right()),
                    parent.scale,
                    child.scale,
                    pd.width,
                    cd.width,
                );
                pd.x + offset
            };
            let (x, y) = if cb.y == pb.bottom() {
                (vertical(pb, cb), pd.bottom())
            } else if cb.bottom() == pb.y {
                (vertical(pb, cb), pd.y - cd.height)
            } else {
                let offset = along(
                    (pb.y, pb.bottom()),
                    (cb.y, cb.bottom()),
                    parent.scale,
                    child.scale,
                    pd.height,
                    cd.height,
                );
                let x = if cb.x == pb.right() {
                    pd.right()
                } else {
                    pd.x - cd.width
                };
                (x, pd.y + offset)
            };
            let (dx, dy) = (x - cd.x, y - cd.y);
            let child = &mut displays[i];
            for r in [&mut child.dip, &mut child.dip_work] {
                r.x += dx;
                r.y += dy;
            }
            placed[i] = true;
            parents.push_back(i);
        }
    }
}

/// Squared distance from a point to a span on one axis.
fn gap(v: f64, begin: f64, end: f64) -> f64 {
    let d = if v < begin {
        begin - v
    } else if v >= end {
        v - end + 1.0
    } else {
        0.0
    };
    d * d
}

fn nearest(displays: &[Display], distance: impl Fn(&Display) -> f64) -> Option<&Display> {
    displays
        .iter()
        .min_by(|a, b| distance(a).total_cmp(&distance(b)))
}

/// The display a physical point is on, or the nearest one.
pub fn at_pixel(displays: &[Display], x: i32, y: i32) -> Option<&Display> {
    nearest(displays, |d| {
        let b = d.bounds;
        gap(x as f64, b.x as f64, b.right() as f64) + gap(y as f64, b.y as f64, b.bottom() as f64)
    })
}

/// A DIP point in physical pixels, with the scale of the display it is on.
pub fn to_pixels(displays: &[Display], x: f64, y: f64) -> (i32, i32, f64) {
    let at = nearest(displays, |d| {
        gap(x, d.dip.x, d.dip.right()) + gap(y, d.dip.y, d.dip.bottom())
    });
    match at {
        Some(d) => (
            d.bounds.x + ((x - d.dip.x) * d.scale).round() as i32,
            d.bounds.y + ((y - d.dip.y) * d.scale).round() as i32,
            d.scale,
        ),
        None => (x.round() as i32, y.round() as i32, 1.0),
    }
}

/// The other way: a window's physical position in DIPs.
pub fn to_dips(displays: &[Display], x: i32, y: i32) -> (f64, f64) {
    match at_pixel(displays, x, y) {
        Some(d) => (
            (d.dip.x + (x - d.bounds.x) as f64 / d.scale).round(),
            (d.dip.y + (y - d.bounds.y) as f64 / d.scale).round(),
        ),
        None => (x as f64, y as f64),
    }
}

// ---- Windows -----------------------------------------------------------------------------------

fn rect_px(r: &RECT) -> RectPx {
    RectPx {
        x: r.left,
        y: r.top,
        width: r.right - r.left,
        height: r.bottom - r.top,
    }
}

/// GDI device name of each active display, with Electron's id for it and the monitor's name.
fn paths() -> Vec<(Vec<u16>, String, Option<String>)> {
    let (mut n_paths, mut n_modes) = (0u32, 0u32);
    // SAFETY: both counts are valid for writing.
    let sized =
        unsafe { GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut n_paths, &mut n_modes) };
    if sized != ERROR_SUCCESS {
        return vec![];
    }
    let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); n_paths as usize];
    let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); n_modes as usize];
    // SAFETY: the buffers hold as many elements as the counts say.
    let queried = unsafe {
        QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut n_paths,
            paths.as_mut_ptr(),
            &mut n_modes,
            modes.as_mut_ptr(),
            None,
        )
    };
    if queried != ERROR_SUCCESS {
        // The layout changed in between: another display message is on its way.
        return vec![];
    }
    paths.truncate(n_paths as usize);
    paths
        .iter()
        .filter_map(|p| {
            let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            source.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            source.header.size = size_of_val(&source) as u32;
            source.header.adapterId = p.sourceInfo.adapterId;
            source.header.id = p.sourceInfo.id;
            // SAFETY: the header starts a structure of the size and type it states.
            if unsafe { DisplayConfigGetDeviceInfo(&mut source.header) } != 0 {
                return None;
            }
            let adapter = p.targetInfo.adapterId;
            let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            target.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
            target.header.size = size_of_val(&target) as u32;
            target.header.adapterId = adapter;
            target.header.id = p.targetInfo.id;
            // SAFETY: as above.
            let named = unsafe { DisplayConfigGetDeviceInfo(&mut target.header) } == 0;
            // SAFETY: the union's only other view is the same 32 bits; bit 0 is friendlyNameFromEdid.
            let from_edid = named && unsafe { target.flags.Anonymous.value } & 1 != 0;
            let name = Some(from_wide(&target.monitorFriendlyDeviceName))
                .filter(|n| from_edid && !n.is_empty());
            Some((
                source.viewGdiDeviceName.to_vec(),
                electron_id(adapter.LowPart, adapter.HighPart, p.targetInfo.id),
                name,
            ))
        })
        .collect()
}

pub fn enumerate() -> Vec<Display> {
    unsafe extern "system" fn collect(m: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> BOOL {
        // SAFETY: `list` is the Vec below, alive and not otherwise used during the enumeration.
        unsafe { (*(list.0 as *mut Vec<HMONITOR>)).push(m) };
        true.into()
    }
    let mut monitors: Vec<HMONITOR> = Vec::new();
    // Real pixels and scales whatever DPI awareness the process has.
    // SAFETY: changes only this thread, and is put back below.
    let previous =
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    // SAFETY: the callback gets a pointer to `monitors`, which outlives the call.
    unsafe {
        let list = LPARAM(&mut monitors as *mut _ as isize);
        let _ = EnumDisplayMonitors(None, None, Some(collect), list);
    }
    let paths = paths();
    let mut displays: Vec<Display> = monitors
        .into_iter()
        .filter_map(|m| {
            let mut info = MONITORINFOEXW::default();
            info.monitorInfo.cbSize = size_of_val(&info) as u32;
            // SAFETY: a MONITORINFOEXW starts with a MONITORINFO, and cbSize says it is the longer one.
            let ok = unsafe { GetMonitorInfoW(m, &mut info as *mut _ as *mut MONITORINFO) };
            if !ok.as_bool() {
                return None;
            }
            let (mut dpi, mut dpi_y) = (96, 96);
            // SAFETY: both values are valid for writing.
            let _ = unsafe { GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y) };
            let path = paths
                .iter()
                .find(|(device, _, _)| wide_eq(device, &info.szDevice));
            Some(Display {
                id: display_id(&from_wide(&info.szDevice)),
                electron_id: path.map(|p| p.1.clone()),
                name: path.and_then(|p| p.2.clone()),
                bounds: rect_px(&info.monitorInfo.rcMonitor),
                work: rect_px(&info.monitorInfo.rcWork),
                scale: dpi as f64 / 96.0,
                primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
                dip: Dip::default(),
                dip_work: Dip::default(),
            })
        })
        .collect();
    // SAFETY: restores what this thread had.
    unsafe { SetThreadDpiAwarenessContext(previous) };
    lay_out(&mut displays);
    displays
}

// ---- the notches -------------------------------------------------------------------------------

/// `display:get-all`.
fn infos(displays: &[Display]) -> Value {
    let list = displays.iter().enumerate().map(|(i, d)| {
        let name = d
            .name
            .clone()
            .unwrap_or_else(|| format!("Display {}", i + 1));
        let size = format!("{}\u{d7}{}", d.dip.width, d.dip.height);
        let label = if d.primary {
            format!("{name} (Primary - {size})")
        } else {
            format!("{name} ({size})")
        };
        json!({
            "id": d.id,
            "label": label,
            "bounds": d.dip.json(),
            "workArea": d.dip_work.json(),
            "scaleFactor": d.scale,
            "isPrimary": d.primary,
        })
    });
    Value::Array(list.collect())
}

fn places(
    displays: &[Display],
    selected: &str,
    text_size: &str,
    text_scale: f64,
) -> Vec<NotchPlace> {
    resolve_targets(selected, displays)
        .into_iter()
        .map(|i| {
            let d = &displays[i];
            NotchPlace {
                id: d.id.clone(),
                window: notch_label(&d.id),
                work_area: d.work,
                bounds: d.bounds,
                scale: d.scale,
                primary: d.primary,
                zoom: textscale::zoom_for(text_size, text_scale, d.work.width as f64 / d.scale),
            }
        })
        .collect()
}

/// Reads the displays again and tells the UI what changed: the notches, their zoom, the list.
/// UI thread only, so two of them never cross.
pub fn sync(core: &Arc<Core>) {
    let displays = enumerate();
    if displays.is_empty() {
        // Mid-change, or a locked session: keep what there is; another message follows.
        return;
    }
    let settings = core.settings();
    let text = |key: &str| {
        settings
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
    };
    let selected = text("selectedDisplayId");
    let text_scale = f64::from_bits(core.text_scale.load(Ordering::Relaxed));
    let places = places(&displays, selected, text("textSize"), text_scale);

    let changed = {
        let mut known = core.displays.lock();
        let changed = *known != displays;
        known.clone_from(&displays);
        changed
    };
    {
        let mut current = core.places.lock();
        if *current != places {
            current.clone_from(&places);
            core.out.push(ShellEvent::Notches(places.clone()));
        }
    }
    let shown: Vec<_> = places.iter().map(|p| (p.id.clone(), p.bounds)).collect();
    core.with_notch(|s| ((), s.set_displays(&shown)));

    let zoom = places
        .iter()
        .map(|p| p.zoom)
        .fold(f64::INFINITY, f64::min)
        .to_bits();
    if core.zoom.swap(zoom, Ordering::Relaxed) != zoom {
        core.out.send(ShellEvent::Zoom(f64::from_bits(zoom)));
    }
    if changed {
        crate::companion::settle(core, &displays);
        core.emit_to_notches("display:changed", vec![infos(&displays)]);
    }
    adopt_electron_choice(core, &displays, selected);
}

/// A display chosen in the Electron app is saved under an id that ends with the next restart of the
/// PC. While it still matches, save ours instead, so the choice lasts and Settings shows it.
fn adopt_electron_choice(core: &Arc<Core>, displays: &[Display], selected: &str) {
    let ours = displays.iter().all(|d| d.id != selected);
    let Some(d) = displays
        .iter()
        .find(|d| ours && d.electron_id.as_deref() == Some(selected))
    else {
        return;
    };
    let adopted = core.store.update_settings(|settings| {
        // Unless another choice was saved since.
        if settings.get("selectedDisplayId").and_then(Value::as_str) == Some(selected) {
            settings.insert("selectedDisplayId".into(), json!(d.id));
        }
    });
    if adopted {
        let args = vec![json!("settings"), core.store.get("settings")];
        core.out.emit(None, "store:changed", args);
    }
}

pub fn register(r: &mut Router, core: &Arc<Core>) {
    let c = core.clone();
    r.handle_sync("display:get-all", move |_c, _a| {
        Ok(infos(&c.displays.lock()))
    });
    // Whether the calling notch is the one that should open for a reminder or a finished focus
    // session: with several displays, only one does. Each notch asks with the same key for the
    // same reminder or session; the first to ask settles which notch it is, so the pointer moving
    // between the asks can't leave none or two of them opening.
    let c = core.clone();
    let chosen: Arc<Mutex<HashMap<String, (String, Instant)>>> = Default::default();
    r.handle_sync("notch:is-active", move |caller, a| {
        let key = a.first().and_then(Value::as_str).map(str::to_string);
        let mut chosen = chosen.lock();
        chosen.retain(|_, (_, at)| at.elapsed() < Duration::from_secs(600));
        if let Some(w) = key.as_ref().and_then(|k| chosen.get(k)) {
            return Ok(json!(w.0 == caller.window));
        }
        let places = c.places.lock();
        let spots: Vec<crate::here::Spot> = places
            .iter()
            .map(|p| crate::here::Spot {
                window: &p.window,
                bounds: (p.bounds.x, p.bounds.y, p.bounds.width, p.bounds.height),
                primary: p.primary,
            })
            .collect();
        let active = crate::here::active(&spots, crate::util::cursor()).map(str::to_string);
        if let (Some(k), Some(w)) = (key, &active) {
            chosen.insert(k, (w.clone(), Instant::now()));
        }
        Ok(json!(active.is_none_or(|w| w == caller.window)))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display(id: &str, x: i32, y: i32, w: i32, h: i32, scale: f64) -> Display {
        let bounds = RectPx {
            x,
            y,
            width: w,
            height: h,
        };
        Display {
            id: id.into(),
            electron_id: Some(format!("e-{id}")),
            name: None,
            bounds,
            work: RectPx {
                height: h - (40.0 * scale) as i32,
                ..bounds
            },
            scale,
            primary: x == 0 && y == 0,
            dip: Dip::default(),
            dip_work: Dip::default(),
        }
    }

    fn laid_out(mut v: Vec<Display>) -> Vec<Display> {
        lay_out(&mut v);
        v
    }

    #[test]
    fn hash_matches_reference_values() {
        // Printed by Chromium's own superfasthash.c, compiled and run on these strings.
        for (text, want) in HASHES {
            assert_eq!(super_fast_hash(text.as_bytes()), *want, "{text:?}");
        }
    }

    const HASHES: &[(&str, u32)] = &[
        ("", 0),
        ("a", 291415938),
        ("ab", 1366002500),
        ("abc", 3535673738),
        ("abcd", 3671636187),
        ("\\\\.\\DISPLAY1", 2528732444),
        ("68734/0/4352", 44092085),
        ("1234567/-1/41039", 1561174414),
    ];

    #[test]
    fn ids_are_the_ones_the_tauri_build_saved() {
        // FNV-1a of "\\.\DISPLAY1", computed separately.
        assert_eq!(display_id("\\\\.\\DISPLAY1"), FNV_DISPLAY1);
        assert_ne!(display_id("\\\\.\\DISPLAY1"), display_id("\\\\.\\DISPLAY2"));
    }

    const FNV_DISPLAY1: &str = "3229624234";

    #[test]
    fn chosen_display_by_either_id_else_the_primary() {
        let d = vec![
            display("b", 1920, 0, 1920, 1080, 1.0),
            display("a", 0, 0, 1920, 1080, 1.0),
        ];
        assert_eq!(resolve_targets("all", &d), vec![0, 1]);
        assert_eq!(resolve_targets("b", &d), vec![0]);
        assert_eq!(resolve_targets("e-b", &d), vec![0]);
        for none in ["primary", "", "unplugged"] {
            assert_eq!(resolve_targets(none, &d), vec![1], "{none:?}");
        }
        assert_eq!(resolve_targets("primary", &[]), Vec::<usize>::new());
    }

    #[test]
    fn dips_of_one_scaled_display() {
        let d = laid_out(vec![display("a", 0, 0, 2880, 1800, 1.5)]);
        assert_eq!(
            d[0].dip,
            Dip {
                x: 0.0,
                y: 0.0,
                width: 1920.0,
                height: 1200.0
            }
        );
        assert_eq!(d[0].dip_work.height, 1160.0);
        assert_eq!(to_pixels(&d, 100.0, 200.0), (150, 300, 1.5));
        assert_eq!(to_dips(&d, 150, 300), (100.0, 200.0));
    }

    #[test]
    fn displays_of_different_scales_stay_flush() {
        // 4K at 200% with a plain monitor to its right, bottoms aligned, and one above.
        let d = laid_out(vec![
            display("a", 0, 0, 3840, 2160, 2.0),
            display("b", 3840, 1080, 1920, 1080, 1.0),
            display("c", 0, -1080, 1920, 1080, 1.0),
        ]);
        assert_eq!((d[1].dip.x, d[1].dip.y), (1920.0, 0.0));
        assert_eq!((d[2].dip.x, d[2].dip.y), (0.0, -1080.0));
        for (x, y) in [(3850, 1100), (5000, 2000), (10, -5), (3000, 2000)] {
            let (dx, dy) = to_dips(&d, x, y);
            let (px, py, scale) = to_pixels(&d, dx, dy);
            assert!((px - x).abs() as f64 <= scale && (py - y).abs() as f64 <= scale);
        }
        assert_eq!(at_pixel(&d, 5000, 50).unwrap().id, "b");
    }

    #[test]
    fn zoom_is_per_display_and_labels_match_electron() {
        let d = laid_out(vec![
            display("a", 0, 0, 1920, 1080, 1.0),
            Display {
                name: Some("DELL".into()),
                ..display("b", 1920, 0, 1272, 1080, 1.0)
            },
        ]);
        let p = places(&d, "all", "largest", 1.0);
        assert_eq!((p[0].zoom, p[1].zoom), (1.5, 1.2));
        assert_eq!(p[1].window, "notch-b");
        let list = infos(&d);
        assert_eq!(list[0]["label"], "Display 1 (Primary - 1920\u{d7}1080)");
        assert_eq!(list[1]["label"], "DELL (1272\u{d7}1080)");
        assert_eq!(
            list[1]["workArea"],
            json!({ "x": 1920, "y": 0, "width": 1272, "height": 1040 })
        );
    }
}
