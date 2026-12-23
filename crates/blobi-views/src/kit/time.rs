//! Dates as the page writes them: `toLocaleDateString` and its relatives, on the user's clock.
use super::{icu, js};
use chrono::{DateTime, Datelike, FixedOffset, Local, NaiveDate, NaiveDateTime, NaiveTime, Offset, TimeZone, Timelike, Utc};
use std::cell::{Cell, RefCell};
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::System::Time::{GetTimeZoneInformationForYear, SystemTimeToTzSpecificLocalTimeEx, DYNAMIC_TIME_ZONE_INFORMATION, TIME_ZONE_INFORMATION};

pub type When = DateTime<FixedOffset>;

pub const MINUTE_MS: i64 = 60_000;
pub const HOUR_MS: i64 = 60 * MINUTE_MS;
pub const DAY_MS: i64 = 24 * HOUR_MS;

thread_local! {
    static ZONE: Cell<Option<FixedOffset>> = const { Cell::new(None) };
    static LANG: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Pretends the PC is in this zone and language. For the parity check and tests.
pub fn pretend(zone: Option<FixedOffset>, lang: Option<&str>) {
    ZONE.set(zone);
    LANG.set(lang.map(String::from));
}

fn with_lang<R>(f: impl FnOnce(&str) -> R) -> R {
    LANG.with_borrow(|l| f(l.as_deref().unwrap_or_else(|| icu::user_language())))
}

/// `new Date(ms)` on this PC's clock.
pub fn local(ms: i64) -> When {
    let utc = Utc.timestamp_millis_opt(ms).single().unwrap_or_default();
    match ZONE.get() {
        Some(z) => utc.with_timezone(&z),
        None => utc.with_timezone(&Local).fixed_offset(),
    }
}

/// `new Date(year, month, day, …)`: that moment by the clock on the wall here.
pub fn at_wall(wall: NaiveDateTime) -> When {
    if let Some(z) = ZONE.get() {
        return z.from_local_datetime(&wall).single().unwrap_or_default();
    }
    // A time the clocks skip counts on from before the jump; one they repeat is the first.
    Local.from_local_datetime(&wall).earliest().map(|t| t.fixed_offset()).unwrap_or_else(|| {
        let before = Local.offset_from_utc_datetime(&(wall - chrono::TimeDelta::hours(3))).fix();
        before.from_local_datetime(&wall).single().map(|t| t.with_timezone(&Local).fixed_offset()).unwrap_or_default()
    })
}
/// Midnight at the start of a day.
pub fn day_start(d: NaiveDate) -> When {
    at_wall(d.and_time(NaiveTime::MIN))
}
/// Sunday is 0, as `getDay()` has it.
pub fn weekday(d: &impl Datelike) -> u32 {
    d.weekday().num_days_from_sunday()
}
pub fn same_day(a: &When, b: &When) -> bool {
    a.date_naive() == b.date_naive()
}
/// The time on a 12-hour clock, the way a phone shows it: "3:42" and "PM".
pub fn time12(t: &When) -> (String, &'static str) {
    let (pm, h) = t.hour12();
    (format!("{h}:{:02}", t.minute()), if pm { "PM" } else { "AM" })
}

/// The parts of a date to write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fmt {
    /// `{ weekday: 'long' }`: Tuesday
    Weekday,
    /// Tue
    WeekdayShort,
    /// T
    WeekdayNarrow,
    /// November
    Month,
    /// Nov
    MonthShort,
    /// `{ month: 'long', year: 'numeric' }`: November 2026
    MonthYear,
    /// `{ weekday: 'long', month: 'long', day: 'numeric' }`: Tuesday, November 17
    WeekdayMonthDay,
    /// `{ weekday: 'long', day: 'numeric', month: 'short' }`: Tuesday, Nov 17
    WeekdayMonthShortDay,
    /// `{ weekday: 'short', day: 'numeric', month: 'short' }`: Tue, Nov 17
    WeekdayShortMonthShortDay,
    /// `{ weekday: 'short', month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }`:
    /// Tue, Nov 17, 10:09 AM
    DayAndTime,
    /// `{ month: 'long', day: 'numeric' }`: November 17
    MonthDay,
    /// `{ month: 'short', day: 'numeric' }`: Nov 17
    MonthShortDay,
    /// `{ hour: 'numeric', minute: '2-digit' }`: 9:05 AM
    Time,
    /// `{ hour: '2-digit', minute: '2-digit' }`: 09:05 AM
    Time2,
    /// The same with `hour12: true`.
    Time12,
    /// `{ hour: '2-digit', minute: '2-digit', hour12: false }`: 09:05
    Time24,
}

const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

impl Fmt {
    fn skeleton(self) -> &'static str {
        match self {
            Fmt::Weekday => "cccc",
            Fmt::WeekdayShort => "ccc",
            Fmt::WeekdayNarrow => "ccccc",
            Fmt::Month => "LLLL",
            Fmt::MonthShort => "LLL",
            Fmt::MonthYear => "yMMMM",
            Fmt::WeekdayMonthDay => "EEEEMMMMd",
            Fmt::WeekdayMonthShortDay => "EEEEMMMd",
            Fmt::WeekdayShortMonthShortDay => "EEEMMMd",
            Fmt::DayAndTime => "EEEMMMdjmm",
            Fmt::MonthDay => "MMMMd",
            Fmt::MonthShortDay => "MMMd",
            // `j` is the hour as the language counts them.
            Fmt::Time => "jmm",
            Fmt::Time2 => "jjmm",
            Fmt::Time12 => "hmm",
            Fmt::Time24 => "HHmm",
        }
    }

    fn american(self, t: &When) -> String {
        let (day, month, d) = (DAYS[weekday(t) as usize], MONTHS[t.month0() as usize], t.day());
        let (pm, h) = t.hour12();
        let half = if pm { "PM" } else { "AM" };
        match self {
            Fmt::Weekday => day.into(),
            Fmt::WeekdayShort => day[..3].into(),
            Fmt::WeekdayNarrow => day[..1].into(),
            Fmt::Month => month.into(),
            Fmt::MonthShort => month[..3].into(),
            Fmt::MonthYear => format!("{month} {}", t.year()),
            Fmt::WeekdayMonthDay => format!("{day}, {month} {d}"),
            Fmt::WeekdayMonthShortDay => format!("{day}, {} {d}", &month[..3]),
            Fmt::WeekdayShortMonthShortDay => format!("{}, {} {d}", &day[..3], &month[..3]),
            Fmt::DayAndTime => format!("{}, {}", Fmt::WeekdayShortMonthShortDay.american(t), Fmt::Time.american(t)),
            Fmt::MonthDay => format!("{month} {d}"),
            Fmt::MonthShortDay => format!("{} {d}", &month[..3]),
            Fmt::Time | Fmt::Time12 => format!("{h}:{:02} {half}", t.minute()),
            Fmt::Time2 => format!("{h:02}:{:02} {half}", t.minute()),
            Fmt::Time24 => format!("{:02}:{:02}", t.hour(), t.minute()),
        }
    }
}

/// `t.toLocaleDateString(undefined, …)` or `toLocaleTimeString`.
pub fn say(t: &When, f: Fmt) -> String {
    with_lang(|lang| {
        if lang == "en-US" {
            return f.american(t);
        }
        icu::date(lang, f.skeleton(), t.naive_local().and_utc().timestamp_millis()).unwrap_or_else(|| f.american(t))
    })
}

/// The day the user's language starts its week on, counted from Sunday as 0.
pub fn first_weekday() -> u32 {
    with_lang(|lang| if lang == "en-US" { 0 } else { icu::first_weekday(lang).unwrap_or(0) })
}

/// `x.toLocaleString()`: thousands apart, at most three decimals.
pub fn grouped(x: f64) -> String {
    decimal(x, 0, 3)
}
/// The same with `least` to `most` decimals.
pub fn decimal(x: f64, least: usize, most: usize) -> String {
    with_lang(|lang| {
        if lang != "en-US" {
            if let Some(s) = icu::number(lang, x, None, least as i32, most as i32) {
                return s;
            }
        }
        american_number(x, least, most)
    })
}
/// `Intl.NumberFormat(undefined, { style: 'currency', currency, maximumFractionDigits: most })`.
pub fn money(x: f64, currency: &str, most: usize) -> String {
    let least = most.min(2);
    with_lang(|lang| {
        let sign = match currency {
            "USD" => "$",
            "EUR" => "€",
            "GBP" => "£",
            "INR" => "₹",
            _ => "",
        };
        if lang != "en-US" || sign.is_empty() {
            if let Some(s) = icu::number(lang, x, Some(currency), least as i32, most as i32) {
                return s;
            }
        }
        let n = american_number(x.abs(), least, most);
        format!("{}{sign}{n}", if x < 0.0 { "-" } else { "" })
    })
}

fn american_number(x: f64, least: usize, most: usize) -> String {
    let s = js::fixed(x.abs(), most);
    let (whole, frac) = s.split_once('.').unwrap_or((&s, ""));
    let mut out = String::with_capacity(s.len() + 4);
    if x < 0.0 {
        out.push('-');
    }
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    let keep = frac.trim_end_matches('0').len().max(least);
    if keep > 0 {
        out.push('.');
        out.push_str(&frac[..keep]);
    }
    out
}

/// Windows' name for each of the zones the World clock offers.
fn windows_zone(iana: &str) -> Option<&'static str> {
    Some(match iana {
        "America/Los_Angeles" => "Pacific Standard Time",
        "America/New_York" | "America/Toronto" => "Eastern Standard Time",
        "America/Sao_Paulo" => "E. South America Standard Time",
        "Europe/London" => "GMT Standard Time",
        "Europe/Paris" => "Romance Standard Time",
        "Europe/Berlin" => "W. Europe Standard Time",
        "Asia/Dubai" => "Arabian Standard Time",
        "Asia/Kolkata" => "India Standard Time",
        "Asia/Singapore" => "Singapore Standard Time",
        "Asia/Tokyo" => "Tokyo Standard Time",
        "Australia/Sydney" => "AUS Eastern Standard Time",
        _ => return None,
    })
}

fn zone_rules(name: &'static str) -> Option<DYNAMIC_TIME_ZONE_INFORMATION> {
    thread_local!(static FOUND: RefCell<Vec<(&'static str, Option<DYNAMIC_TIME_ZONE_INFORMATION>)>> = const { RefCell::new(Vec::new()) });
    if let Some(z) = FOUND.with_borrow(|f| f.iter().find(|(n, _)| *n == name).map(|(_, z)| *z)) {
        return z;
    }
    // Asked for by name. Going through the list of all zones takes 40 ms: each comes with its translated names.
    let mut rules = DYNAMIC_TIME_ZONE_INFORMATION::default();
    rules.TimeZoneKeyName.iter_mut().zip(name.encode_utf16()).for_each(|(to, c)| *to = c);
    let mut z = TIME_ZONE_INFORMATION::default();
    // SAFETY: both point at live values of the right types.
    let known = unsafe { GetTimeZoneInformationForYear(chrono::Utc::now().year() as u16, Some(&rules), &mut z) }.is_ok();
    let found = known.then(|| DYNAMIC_TIME_ZONE_INFORMATION {
        Bias: z.Bias,
        StandardName: z.StandardName,
        StandardDate: z.StandardDate,
        StandardBias: z.StandardBias,
        DaylightName: z.DaylightName,
        DaylightDate: z.DaylightDate,
        DaylightBias: z.DaylightBias,
        ..rules
    });
    FOUND.with_borrow_mut(|f| f.push((name, found)));
    found
}

/// The clock on the wall in `zone` at `now`, and how many minutes it is ahead of here.
pub fn zone_time(zone: &str, now: &When) -> (u32, u32, i64) {
    let here = now.naive_local();
    let there = windows_zone(zone).and_then(zone_rules).and_then(|rules| {
        let u = now.naive_utc();
        let utc = SYSTEMTIME { wYear: u.year() as u16, wMonth: u.month() as u16, wDayOfWeek: 0, wDay: u.day() as u16, wHour: u.hour() as u16, wMinute: u.minute() as u16, wSecond: 0, wMilliseconds: 0 };
        let mut t = SYSTEMTIME::default();
        // SAFETY: all three point at live values of the right types.
        unsafe { SystemTimeToTzSpecificLocalTimeEx(Some(&rules), &utc, &mut t) }.ok()?;
        NaiveDate::from_ymd_opt(t.wYear as i32, t.wMonth as u32, t.wDay as u32)?.and_hms_opt(t.wHour as u32, t.wMinute as u32, 0)
    });
    let there = there.unwrap_or(here);
    let floor = |t: NaiveDateTime| t.and_utc().timestamp().div_euclid(60);
    (there.hour(), there.minute(), floor(there) - floor(here))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// By name, the rules are those of the list of all zones.
    #[test]
    fn a_zone_by_name_is_the_one_in_the_list() {
        use windows::Win32::System::Time::EnumDynamicTimeZoneInformation;
        let list: Vec<_> = (0..)
            .map_while(|i| {
                let mut z = DYNAMIC_TIME_ZONE_INFORMATION::default();
                // SAFETY: `z` is a valid place to write to; the call says when the list ends.
                (unsafe { EnumDynamicTimeZoneInformation(i, &mut z) } == 0).then_some(z)
            })
            .collect();
        for iana in ["America/Los_Angeles", "America/New_York", "America/Sao_Paulo", "Europe/London", "Europe/Paris", "Europe/Berlin", "Asia/Dubai", "Asia/Kolkata", "Asia/Singapore", "Asia/Tokyo", "Australia/Sydney"] {
            let name = windows_zone(iana).unwrap();
            let want: Vec<u16> = name.encode_utf16().chain([0]).collect();
            let (a, b) = (zone_rules(name).expect(name), list.iter().find(|z| z.TimeZoneKeyName.starts_with(&want)).expect(name));
            assert_eq!((a.Bias, a.StandardDate, a.StandardBias, a.DaylightDate, a.DaylightBias), (b.Bias, b.StandardDate, b.StandardBias, b.DaylightDate, b.DaylightBias), "{name}");
        }
    }

    const ALL: [Fmt; 16] = [
        Fmt::Weekday,
        Fmt::WeekdayShort,
        Fmt::WeekdayNarrow,
        Fmt::Month,
        Fmt::MonthShort,
        Fmt::MonthYear,
        Fmt::WeekdayMonthDay,
        Fmt::WeekdayMonthShortDay,
        Fmt::WeekdayShortMonthShortDay,
        Fmt::DayAndTime,
        Fmt::MonthDay,
        Fmt::MonthShortDay,
        Fmt::Time,
        Fmt::Time2,
        Fmt::Time12,
        Fmt::Time24,
    ];

    #[test]
    fn american_dates_are_what_icu_writes() {
        // Every month, every weekday, both halves of the day, one-digit hours and days.
        for i in 0..24i64 {
            let t = Utc.timestamp_millis_opt(1_767_258_300_000 + i * (15 * DAY_MS + 5 * HOUR_MS)).unwrap().fixed_offset();
            for f in ALL {
                let icu = icu::date("en-US", f.skeleton(), t.naive_local().and_utc().timestamp_millis()).expect("Windows has ICU");
                assert_eq!(f.american(&t), icu, "{f:?} of {t}");
            }
        }
    }

    #[test]
    fn american_numbers_are_what_icu_writes() {
        for x in [0.0, 7.0, 999.0, 1234.0, 1234.5, 1234567.891, -42.25] {
            assert_eq!(american_number(x, 0, 3), icu::number("en-US", x, None, 0, 3).unwrap());
            for c in ["USD", "EUR", "GBP", "INR"] {
                pretend(None, Some("en-US"));
                assert_eq!(money(x, c, 2), icu::number("en-US", x, Some(c), 2, 2).unwrap());
            }
        }
    }

    #[test]
    fn other_languages_use_their_own_order() {
        pretend(None, Some("de-DE"));
        let t = Utc.with_ymd_and_hms(2026, 11, 17, 9, 5, 0).unwrap().fixed_offset();
        assert_eq!(say(&t, Fmt::WeekdayMonthDay), "Dienstag, 17. November");
        assert_eq!(say(&t, Fmt::Time), "9:05");
        assert_eq!(say(&t, Fmt::Time2), "09:05");
        assert_eq!(first_weekday(), 1);
        assert_eq!(grouped(1234567.0), "1.234.567");
        pretend(None, None);
    }

    #[test]
    fn cities_keep_their_own_summer_time() {
        let zone = |z, t: &str| {
            let t = DateTime::parse_from_rfc3339(t).unwrap();
            zone_time(z, &t)
        };
        assert_eq!(zone("America/New_York", "2026-11-17T10:09:30+05:30"), (23, 39, -630));
        assert_eq!(zone("America/New_York", "2026-07-17T10:09:30+05:30"), (0, 39, -570));
        assert_eq!(zone("Australia/Sydney", "2026-01-01T00:00:00+00:00"), (11, 0, 660));
        assert_eq!(zone("Asia/Kolkata", "2026-11-17T10:09:30+05:30"), (10, 9, 0));
    }
}
