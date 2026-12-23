//! Dates and numbers in the user's own language, by the ICU that comes with Windows 10 1903 and
//! later: the library Chrome's `Intl` is built on. It is loaded only for languages other than
//! American English, which `time` writes itself.
//!
//! The functions are looked up by hand instead of linked, so that a PC that never needs them does
//! not load them.
use std::cell::RefCell;
use std::ffi::{c_char, c_void, CString};
use std::sync::OnceLock;
use windows::core::{s, w, PCSTR};
use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

type Status = *mut i32;
type Obj = *mut c_void;

/// Keeps "hh" two digits long where the language would write one (`UDATPG_MATCH_HOUR_FIELD_LENGTH`), as V8 asks.
const MATCH_HOUR_LENGTH: i32 = 1 << 11;

struct Icu {
    udatpg_open: unsafe extern "C" fn(*const c_char, Status) -> Obj,
    udatpg_best: unsafe extern "C" fn(Obj, *const u16, i32, i32, *mut u16, i32, Status) -> i32,
    udatpg_close: unsafe extern "C" fn(Obj),
    udat_open: unsafe extern "C" fn(i32, i32, *const c_char, *const u16, i32, *const u16, i32, Status) -> Obj,
    udat_format: unsafe extern "C" fn(Obj, f64, *mut u16, i32, Obj, Status) -> i32,
    udat_close: unsafe extern "C" fn(Obj),
    ucal_open: unsafe extern "C" fn(*const u16, i32, *const c_char, i32, Status) -> Obj,
    ucal_get_attribute: unsafe extern "C" fn(Obj, i32) -> i32,
    ucal_close: unsafe extern "C" fn(Obj),
    unum_open: unsafe extern "C" fn(i32, *const u16, i32, *const c_char, Obj, Status) -> Obj,
    unum_set_attribute: unsafe extern "C" fn(Obj, i32, i32),
    unum_set_text: unsafe extern "C" fn(Obj, i32, *const u16, i32, Status),
    unum_format: unsafe extern "C" fn(Obj, f64, *mut u16, i32, Obj, Status) -> i32,
    unum_close: unsafe extern "C" fn(Obj),
}

fn icu() -> Option<&'static Icu> {
    static ICU: OnceLock<Option<Icu>> = OnceLock::new();
    ICU.get_or_init(|| {
        // SAFETY: a system library, by name, from System32 only. It stays loaded for good, so the
        // addresses taken from it stay valid.
        let lib = unsafe { LoadLibraryExW(w!("icu.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.ok()?;
        macro_rules! get {
            ($name:literal) => {
                // SAFETY: the types in `Icu` are the signatures in Windows' `icu.h`, all cdecl.
                unsafe { std::mem::transmute(GetProcAddress(lib, s!($name) as PCSTR)?) }
            };
        }
        Some(Icu {
            udatpg_open: get!("udatpg_open"),
            udatpg_best: get!("udatpg_getBestPatternWithOptions"),
            udatpg_close: get!("udatpg_close"),
            udat_open: get!("udat_open"),
            udat_format: get!("udat_format"),
            udat_close: get!("udat_close"),
            ucal_open: get!("ucal_open"),
            ucal_get_attribute: get!("ucal_getAttribute"),
            ucal_close: get!("ucal_close"),
            unum_open: get!("unum_open"),
            unum_set_attribute: get!("unum_setAttribute"),
            unum_set_text: get!("unum_setTextAttribute"),
            unum_format: get!("unum_formatDouble"),
            unum_close: get!("unum_close"),
        })
    })
    .as_ref()
}

/// The language Windows is shown in, such as `en-US`: what Electron takes for the page's.
pub fn user_language() -> &'static str {
    static LANG: OnceLock<String> = OnceLock::new();
    LANG.get_or_init(|| {
        let (mut count, mut len) = (0u32, 0u32);
        // SAFETY: asked first for the length, then given a buffer of that length.
        let list = unsafe {
            GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, None, &mut len).ok().and_then(|_| {
                let mut buf = vec![0u16; len as usize];
                GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, Some(windows::core::PWSTR(buf.as_mut_ptr())), &mut len).ok().map(|_| buf)
            })
        };
        list.map(|b| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)])).filter(|s| !s.is_empty()).unwrap_or_else(|| "en-US".into())
    })
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn len(s: &[u16]) -> i32 {
    s.len() as i32
}
/// Windows' ICU puts narrow no-break spaces in times; Chrome does not.
fn text(buf: &[u16], n: i32) -> String {
    String::from_utf16_lossy(&buf[..(n.max(0) as usize).min(buf.len())]).replace('\u{202f}', " ")
}

/// `wall` (milliseconds of the clock on the wall, as if it were UTC) written with the parts that
/// `skeleton` names, in the order `lang` puts them.
pub fn date(lang: &str, skeleton: &'static str, wall: i64) -> Option<String> {
    thread_local! {
        /// Making a formatter is slow, and the same few are used over and over.
        static PATTERNS: RefCell<Vec<(String, &'static str, Vec<u16>)>> = const { RefCell::new(Vec::new()) };
    }
    let f = icu()?;
    let locale = CString::new(lang).ok()?;
    let mut status = 0i32;
    let known = PATTERNS.with_borrow(|p| p.iter().find(|(l, s, _)| l == lang && *s == skeleton).map(|x| x.2.clone()));
    let pattern = match known {
        Some(p) => p,
        None => {
            let sk = wide(skeleton);
            let mut buf = [0u16; 128];
            // SAFETY: lengths match the buffers; the generator is closed on every path.
            let n = unsafe {
                let g = (f.udatpg_open)(locale.as_ptr(), &mut status);
                if status > 0 || g.is_null() {
                    return None;
                }
                let n = (f.udatpg_best)(g, sk.as_ptr(), len(&sk), MATCH_HOUR_LENGTH, buf.as_mut_ptr(), 128, &mut status);
                (f.udatpg_close)(g);
                n
            };
            if status > 0 {
                return None;
            }
            let p = buf[..n as usize].to_vec();
            PATTERNS.with_borrow_mut(|all| all.push((lang.to_string(), skeleton, p.clone())));
            p
        }
    };
    let utc = wide("UTC");
    let mut buf = [0u16; 128];
    // SAFETY: as above. -2 is UDAT_PATTERN: use the pattern given.
    let n = unsafe {
        let d = (f.udat_open)(-2, -2, locale.as_ptr(), utc.as_ptr(), len(&utc), pattern.as_ptr(), len(&pattern), &mut status);
        if status > 0 || d.is_null() {
            return None;
        }
        let n = (f.udat_format)(d, wall as f64, buf.as_mut_ptr(), 128, std::ptr::null_mut(), &mut status);
        (f.udat_close)(d);
        n
    };
    (status <= 0).then(|| text(&buf, n))
}

/// The day a week starts on in `lang`, counted from Sunday as 0.
pub fn first_weekday(lang: &str) -> Option<u32> {
    let f = icu()?;
    let locale = CString::new(lang).ok()?;
    let utc = wide("UTC");
    let mut status = 0i32;
    // SAFETY: lengths match, and the calendar is closed. 1 is UCAL_FIRST_DAY_OF_WEEK.
    let day = unsafe {
        let c = (f.ucal_open)(utc.as_ptr(), len(&utc), locale.as_ptr(), 0, &mut status);
        if status > 0 || c.is_null() {
            return None;
        }
        let day = (f.ucal_get_attribute)(c, 1);
        (f.ucal_close)(c);
        day
    };
    Some((day - 1).rem_euclid(7) as u32)
}

/// A number with `least` to `most` decimals, as money when `currency` is given.
pub fn number(lang: &str, x: f64, currency: Option<&str>, least: i32, most: i32) -> Option<String> {
    let f = icu()?;
    let locale = CString::new(lang).ok()?;
    let mut status = 0i32;
    let mut buf = [0u16; 96];
    // SAFETY: lengths match, and the formatter is closed. Styles: 1 decimal, 2 currency.
    // Attributes: 6 most decimals, 7 least decimals, 11 rounding (6: halves away from zero).
    // Text attribute 5 is the currency code.
    let n = unsafe {
        let u = (f.unum_open)(if currency.is_some() { 2 } else { 1 }, std::ptr::null(), 0, locale.as_ptr(), std::ptr::null_mut(), &mut status);
        if status > 0 || u.is_null() {
            return None;
        }
        if let Some(c) = currency {
            let c = wide(c);
            (f.unum_set_text)(u, 5, c.as_ptr(), len(&c), &mut status);
        }
        (f.unum_set_attribute)(u, 7, least);
        (f.unum_set_attribute)(u, 6, most);
        (f.unum_set_attribute)(u, 11, 6);
        let n = (f.unum_format)(u, x, buf.as_mut_ptr(), 96, std::ptr::null_mut(), &mut status);
        (f.unum_close)(u);
        n
    };
    (status <= 0).then(|| text(&buf, n))
}
