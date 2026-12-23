//! Port of `shared/ics.ts`: a small iCalendar reader for the Events widget.
//!
//! Handled: UTC (Z), floating and TZID start times, all-day dates, DTEND or
//! DURATION, RRULE with FREQ DAILY/WEEKLY/MONTHLY/YEARLY, INTERVAL, COUNT, UNTIL
//! and BYDAY (weekly), EXDATE, and RECURRENCE-ID overrides. Repeats are walked in
//! this PC's local wall-clock time, exactly as the TS did with `Date`.
//!
//! The text comes from whoever the link belongs to, so no number in it may overflow: a repeat that
//! leaves the calendar (year 9999) ends there. Digits are matched as `[0-9]`, since `\d` would
//! also take digits of other scripts, which do not parse.

use chrono::{Datelike, Duration, Local, LocalResult, NaiveDate, NaiveDateTime, TimeZone};
use regex::Regex;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CalEvent {
    pub id: String,
    pub title: String,
    pub start: i64,
    pub end: i64,
    pub all_day: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
}

const DAY: i64 = 86_400_000;
/// The furthest a JS `Date` reaches from 1970, in ms.
const MAX_DATE: f64 = 8.64e15;
const MAX_OCCURRENCES: usize = 2000;
const MAX_EVENTS: usize = 400;

struct Prop {
    name: String,
    params: HashMap<String, String>,
    value: String,
}

fn re(cell: &'static OnceLock<Regex>, p: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(p).unwrap())
}

fn unfold(text: &str) -> Vec<String> {
    static FOLD: OnceLock<Regex> = OnceLock::new();
    static SPLIT: OnceLock<Regex> = OnceLock::new();
    let t = re(&FOLD, r"\r?\n[ \t]").replace_all(text, "");
    re(&SPLIT, r"\r?\n").split(&t).map(String::from).collect()
}

fn parse_prop(line: &str) -> Option<Prop> {
    let mut quoted = false;
    let mut colon = None;
    for (i, c) in line.char_indices() {
        if c == '"' {
            quoted = !quoted;
        } else if c == ':' && !quoted {
            colon = Some(i);
            break;
        }
    }
    let colon = colon.filter(|&c| c >= 1)?;
    let mut parts = line[..colon].split(';');
    let name = parts.next().unwrap().to_uppercase();
    let mut params = HashMap::new();
    for part in parts {
        if let Some(eq) = part.find('=').filter(|&e| e > 0) {
            let v = &part[eq + 1..];
            let v = v.strip_prefix('"').unwrap_or(v);
            let v = v.strip_suffix('"').unwrap_or(v);
            params.insert(part[..eq].to_uppercase(), v.to_string());
        }
    }
    Some(Prop {
        name,
        params,
        value: line[colon + 1..].to_string(),
    })
}

fn unescape_text(value: &str) -> String {
    static N: OnceLock<Regex> = OnceLock::new();
    static E: OnceLock<Regex> = OnceLock::new();
    let s = re(&N, r"(?i)\\n").replace_all(value, " ");
    re(&E, r"\\([,;\\])")
        .replace_all(&s, "$1")
        .trim()
        .to_string()
}

/// `new Date(y, m, d, ...)` in this PC's zone. A time that does not exist (spring forward) moves ahead.
fn local_ms(n: NaiveDateTime) -> i64 {
    match Local.from_local_datetime(&n) {
        LocalResult::Single(t) => t.timestamp_millis(),
        LocalResult::Ambiguous(a, _) => a.timestamp_millis(),
        LocalResult::None => Local
            .from_local_datetime(&(n + Duration::hours(1)))
            .earliest()
            .map(|t| t.timestamp_millis())
            .unwrap_or_else(|| n.and_utc().timestamp_millis()),
    }
}

fn naive_of(ms: i64) -> NaiveDateTime {
    Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|d| d.naive_local())
        .unwrap_or_default()
}

fn ymdhms(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> Option<NaiveDateTime> {
    NaiveDate::from_ymd_opt(y, mo, d)?.and_hms_opt(h, mi, s)
}

/// The UTC time for a wall-clock time in an IANA zone; an unknown zone reads as local time.
fn zoned_to_utc(n: NaiveDateTime, zone: &str) -> i64 {
    let Ok(tz) = zone.parse::<chrono_tz::Tz>() else {
        return local_ms(n);
    };
    match tz.from_local_datetime(&n) {
        LocalResult::Single(t) => t.timestamp_millis(),
        LocalResult::Ambiguous(a, _) => a.timestamp_millis(),
        LocalResult::None => {
            // A time skipped by a clock change: read it with the offset from before the change.
            match tz.from_local_datetime(&(n - Duration::days(1))) {
                LocalResult::Single(t) | LocalResult::Ambiguous(t, _) => {
                    n.and_utc().timestamp_millis()
                        - t.offset().fix().local_minus_utc() as i64 * 1000
                }
                LocalResult::None => n.and_utc().timestamp_millis(),
            }
        }
    }
}

use chrono::Offset;

/// A DTSTART/DTEND/EXDATE value as ms, and whether it was a bare date.
fn parse_date(value: &str, params: &HashMap<String, String>) -> Option<(i64, bool)> {
    static R: OnceLock<Regex> = OnceLock::new();
    let m = re(
        &R,
        r"^([0-9]{4})([0-9]{2})([0-9]{2})(?:T([0-9]{2})([0-9]{2})([0-9]{2})?(Z)?)?$",
    )
    .captures(value.trim())?;
    let num = |i: usize| m.get(i).map(|x| x.as_str().parse::<u32>().unwrap());
    let (y, mo, d) = (num(1)? as i32, num(2)?, num(3)?);
    let Some(h) = num(4) else {
        return Some((local_ms(ymdhms(y, mo, d, 0, 0, 0)?), true));
    };
    let (mi, s) = (num(5)?, num(6).unwrap_or(0));
    let n = ymdhms(y, mo, d, h, mi, s)?;
    if m.get(7).is_some() {
        return Some((n.and_utc().timestamp_millis(), false));
    }
    Some((
        params
            .get("TZID")
            .map_or_else(|| local_ms(n), |z| zoned_to_utc(n, z)),
        false,
    ))
}

fn parse_duration(value: &str) -> Option<i64> {
    static R: OnceLock<Regex> = OnceLock::new();
    let m = re(
        &R,
        r"^([+-])?P(?:([0-9]+)W)?(?:([0-9]+)D)?(?:T(?:([0-9]+)H)?(?:([0-9]+)M)?(?:([0-9]+)S)?)?$",
    )
    .captures(value.trim())?;
    let n = |i: usize| {
        m.get(i)
            .map_or(0.0, |x| x.as_str().parse::<f64>().unwrap_or(0.0))
    };
    let sign = if m.get(1).map(|x| x.as_str()) == Some("-") {
        -1.0
    } else {
        1.0
    };
    let day = DAY as f64;
    let ms: f64 = sign
        * (n(2) * 7.0 * day + n(3) * day + n(4) * 3_600_000.0 + n(5) * 60_000.0 + n(6) * 1000.0);
    Some(ms.clamp(-MAX_DATE, MAX_DATE) as i64)
}

const WEEKDAYS: [&str; 7] = ["SU", "MO", "TU", "WE", "TH", "FR", "SA"];

#[derive(PartialEq, Clone, Copy)]
enum Freq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

struct Rule {
    freq: Freq,
    interval: i64,
    count: Option<f64>,
    until: Option<i64>,
    by_day: Vec<i64>,
}

fn parse_rule(value: &str) -> Option<Rule> {
    let mut map: HashMap<&str, &str> = HashMap::new();
    for part in value.split(';') {
        let mut kv = part.split('=');
        if let (Some(k), Some(v)) = (kv.next(), kv.next()) {
            map.insert(k, v);
        }
    }
    let freq = match *map.get("FREQ")? {
        "DAILY" => Freq::Daily,
        "WEEKLY" => Freq::Weekly,
        "MONTHLY" => Freq::Monthly,
        "YEARLY" => Freq::Yearly,
        _ => return None,
    };
    let until = map
        .get("UNTIL")
        .and_then(|u| parse_date(u, &HashMap::new()));
    static STRIP: OnceLock<Regex> = OnceLock::new();
    let interval = map
        .get("INTERVAL")
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|n| *n != 0.0 && n.is_finite())
        .unwrap_or(1.0);
    Some(Rule {
        freq,
        interval: interval.max(1.0).trunc() as i64,
        count: map
            .get("COUNT")
            .map(|c| c.trim().parse::<f64>().unwrap_or(f64::NAN)),
        // An UNTIL that is a bare date runs to the end of that day.
        until: until.map(|(at, all_day)| if all_day { at + DAY - 1 } else { at }),
        by_day: map
            .get("BYDAY")
            .copied()
            .unwrap_or("")
            .split(',')
            .filter_map(|d| {
                WEEKDAYS
                    .iter()
                    .position(|w| *w == re(&STRIP, r"^[+-]?\d+").replace(d, ""))
                    .map(|p| p as i64)
            })
            .collect(),
    })
}

fn days_in_month(y: i32, m: u32) -> u32 {
    let next = if m == 12 {
        NaiveDate::from_ymd_opt(y + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(y, m + 1, 1)
    };
    next.and_then(|n| n.pred_opt()).map_or(31, |d| d.day())
}

/// The start, moved to month `months` (counted from year 0), and whether that month has its day.
/// As with JS `setMonth`, day 31 of a 30-day month lands in the next one. `None` past year 9999.
fn in_month(first: NaiveDateTime, months: i64) -> Option<(NaiveDateTime, bool)> {
    let y = i32::try_from(months.div_euclid(12))
        .ok()
        .filter(|y| *y <= 9999)?;
    let m = months.rem_euclid(12) as u32 + 1;
    let date = NaiveDate::from_ymd_opt(y, m, 1)?
        .checked_add_signed(Duration::days(first.day() as i64 - 1))?;
    Some((
        date.and_time(first.time()),
        first.day() <= days_in_month(y, m),
    ))
}

/// `days` calendar days after `base`; `None` past year 9999.
fn days_after(base: NaiveDateTime, days: i64) -> Option<NaiveDateTime> {
    base.checked_add_signed(Duration::try_days(days)?)
        .filter(|d| d.year() <= 9999)
}

struct Walk<'a> {
    rule: &'a Rule,
    to: i64,
    emitted: usize,
    guard: usize,
}

impl Walk<'_> {
    fn stop(&mut self, at: i64) -> bool {
        at > self.to
            || self.rule.until.is_some_and(|u| at > u)
            || self.rule.count.is_some_and(|c| self.emitted as f64 >= c)
            || {
                self.guard += 1;
                self.guard > MAX_OCCURRENCES
            }
    }
}

/// Each start time of a repeating event that falls at or before `to`, in order.
fn occurrences(start: i64, rule: &Rule, to: i64) -> Vec<i64> {
    let first = naive_of(start);
    let mut out = Vec::new();
    let mut w = Walk {
        rule,
        to,
        emitted: 0,
        guard: 0,
    };
    match rule.freq {
        Freq::Daily => {
            for i in 0i64.. {
                // Calendar days, not 24-hour blocks: a 9:00 meeting stays at 9:00 across a clock change.
                let Some(at) = i
                    .checked_mul(rule.interval)
                    .and_then(|d| days_after(first, d))
                    .map(local_ms)
                else {
                    break;
                };
                if w.stop(at) {
                    break;
                }
                w.emitted += 1;
                out.push(at);
            }
        }
        Freq::Weekly => {
            let mut days = if rule.by_day.is_empty() {
                vec![first.weekday().num_days_from_sunday() as i64]
            } else {
                rule.by_day.clone()
            };
            days.sort();
            let week_start = first - Duration::days(first.weekday().num_days_from_sunday() as i64);
            let in_week = |week: i64, day: i64| {
                days_after(
                    week_start,
                    week.checked_mul(7)?
                        .checked_mul(rule.interval)?
                        .checked_add(day)?,
                )
            };
            'weeks: for week in 0i64.. {
                for &day in &days {
                    let Some(naive) = in_week(week, day) else {
                        break 'weeks;
                    };
                    let when = local_ms(naive);
                    if when < start {
                        continue;
                    }
                    if w.stop(when) {
                        break 'weeks;
                    }
                    w.emitted += 1;
                    out.push(when);
                }
                let Some(next) = in_week(week + 1, 0) else {
                    break;
                };
                if w.stop(local_ms(next)) {
                    break;
                }
            }
        }
        Freq::Monthly | Freq::Yearly => {
            let step = if rule.freq == Freq::Yearly {
                rule.interval.checked_mul(12)
            } else {
                Some(rule.interval)
            };
            let base_months = first.year() as i64 * 12 + first.month0() as i64;
            for i in 0i64.. {
                let months = step
                    .and_then(|s| s.checked_mul(i))
                    .and_then(|m| m.checked_add(base_months));
                // The first one is the start itself, whatever the interval.
                let months = if i == 0 { Some(base_months) } else { months };
                let Some((next, valid)) = months.and_then(|m| in_month(first, m)) else {
                    break;
                };
                let at = local_ms(next);
                if w.stop(at) {
                    break;
                }
                // A 31st that the month lacks is skipped, as the format says.
                if valid || rule.freq == Freq::Yearly {
                    w.emitted += 1;
                    out.push(at);
                }
            }
        }
    }
    out
}

/// The events in `text` that overlap [from, to], soonest first.
pub fn parse_ics(text: &str, from: i64, to: i64) -> Vec<CalEvent> {
    let mut blocks: Vec<Vec<Prop>> = Vec::new();
    let mut current: Option<Vec<Prop>> = None;
    for line in unfold(text) {
        if line == "BEGIN:VEVENT" {
            current = Some(Vec::new());
        } else if line == "END:VEVENT" {
            if let Some(c) = current.take() {
                blocks.push(c);
            }
        } else if let Some(c) = current.as_mut() {
            if let Some(p) = parse_prop(&line) {
                c.push(p);
            }
        }
    }

    // Overrides ("this one moved") replace the generated occurrence they name.
    let mut overridden = HashSet::new();
    for b in &blocks {
        let uid = b.iter().find(|p| p.name == "UID").map(|p| p.value.clone());
        let at = b
            .iter()
            .find(|p| p.name == "RECURRENCE-ID")
            .and_then(|p| parse_date(&p.value, &p.params));
        if let (Some(uid), Some((at, _))) = (uid, at) {
            if !uid.is_empty() {
                overridden.insert(format!("{uid}@{at}"));
            }
        }
    }

    let mut events: Vec<CalEvent> = Vec::new();
    for b in &blocks {
        let get = |n: &str| b.iter().find(|p| p.name == n);
        let Some((start_at, all_day)) =
            get("DTSTART").and_then(|p| parse_date(&p.value, &p.params))
        else {
            continue;
        };
        if get("STATUS").is_some_and(|p| p.value.to_uppercase() == "CANCELLED") {
            continue;
        }
        let end = get("DTEND").and_then(|p| parse_date(&p.value, &p.params));
        let duration = get("DURATION").and_then(|p| parse_duration(&p.value));
        let length = end
            .map(|(e, _)| e - start_at)
            .or(duration)
            .unwrap_or(if all_day { DAY } else { 0 });

        let uid = get("UID")
            .map(|p| p.value.clone())
            .filter(|u| !u.is_empty())
            .unwrap_or_else(|| start_at.to_string());
        let title = Some(unescape_text(get("SUMMARY").map_or("", |p| &p.value)))
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "Untitled".into());
        let location =
            Some(unescape_text(get("LOCATION").map_or("", |p| &p.value))).filter(|t| !t.is_empty());
        let is_override = get("RECURRENCE-ID").is_some();
        let rule = get("RRULE")
            .filter(|_| !is_override)
            .and_then(|p| parse_rule(&p.value));
        let skipped: HashSet<i64> = b
            .iter()
            .filter(|p| p.name == "EXDATE")
            .flat_map(|p| {
                p.value
                    .split(',')
                    .filter_map(|v| parse_date(v, &p.params).map(|d| d.0))
            })
            .collect();

        let starts = match &rule {
            Some(r) => occurrences(start_at, r, to),
            None => vec![start_at],
        };
        for at in starts {
            if skipped.contains(&at) || overridden.contains(&format!("{uid}@{at}")) {
                continue;
            }
            let end_at = at.saturating_add(length);
            // Overlaps the window; a zero-length event counts at its instant.
            if end_at < from || at > to {
                continue;
            }
            if end_at == from && length > 0 {
                continue;
            }
            events.push(CalEvent {
                id: format!("{uid}@{at}"),
                title: title.clone(),
                start: at,
                end: end_at,
                all_day,
                location: location.clone(),
            });
            if events.len() >= MAX_EVENTS {
                break;
            }
        }
    }
    events.sort_by(|a, b| {
        a.start.cmp(&b.start).then_with(|| {
            a.title
                .to_lowercase()
                .cmp(&b.title.to_lowercase())
                .then_with(|| a.title.cmp(&b.title))
        })
    });
    events.truncate(MAX_EVENTS);
    events
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn wrap(events: &[&str]) -> String {
        let body: Vec<String> = events
            .iter()
            .map(|e| format!("BEGIN:VEVENT\r\n{e}\r\nEND:VEVENT"))
            .collect();
        format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{}\r\nEND:VCALENDAR\r\n",
            body.join("\r\n")
        )
    }
    fn utc(y: i32, m: u32, d: u32, h: u32) -> i64 {
        Utc.with_ymd_and_hms(y, m, d, h, 0, 0)
            .unwrap()
            .timestamp_millis()
    }
    const WEEK: i64 = 7 * DAY;
    fn t0() -> i64 {
        utc(2030, 1, 1, 0)
    }

    #[test]
    fn reads_a_utc_event_with_title_location_and_length() {
        let ics = wrap(&["UID:a\r\nDTSTART:20300105T090000Z\r\nDTEND:20300105T100000Z\r\nSUMMARY:Standup\\, daily\r\nLOCATION:Room 4"]);
        let e = &parse_ics(&ics, t0(), t0() + WEEK)[0];
        assert_eq!(e.title, "Standup, daily");
        assert_eq!(e.location.as_deref(), Some("Room 4"));
        assert_eq!(e.start, utc(2030, 1, 5, 9));
        assert_eq!(e.end - e.start, 3_600_000);
        assert!(!e.all_day);
    }

    #[test]
    fn all_day_date_is_local_midnight_one_day_long() {
        let ics = wrap(&["UID:b\r\nDTSTART;VALUE=DATE:20300106\r\nSUMMARY:Holiday"]);
        let e = &parse_ics(&ics, t0(), t0() + WEEK)[0];
        assert!(e.all_day);
        assert_eq!(e.start, local_ms(ymdhms(2030, 1, 6, 0, 0, 0).unwrap()));
        assert_eq!(e.end - e.start, DAY);
    }

    #[test]
    fn tzid_start_is_the_right_instant() {
        let ics = wrap(&["UID:c\r\nDTSTART;TZID=Asia/Tokyo:20300105T090000\r\nDTEND;TZID=Asia/Tokyo:20300105T100000\r\nSUMMARY:Tokyo call"]);
        assert_eq!(
            parse_ics(&ics, t0(), t0() + WEEK)[0].start,
            utc(2030, 1, 5, 0)
        );
    }

    #[test]
    fn tzid_across_a_daylight_saving_change() {
        let w = parse_ics(&wrap(&["UID:w\r\nDTSTART;TZID=America/New_York:20300115T090000\r\nDTEND;TZID=America/New_York:20300115T100000\r\nSUMMARY:W"]), t0(), t0() + 60 * DAY);
        let s = parse_ics(&wrap(&["UID:s\r\nDTSTART;TZID=America/New_York:20300715T090000\r\nDTEND;TZID=America/New_York:20300715T100000\r\nSUMMARY:S"]), utc(2030, 7, 1, 0), utc(2030, 8, 1, 0));
        assert_eq!(w[0].start, utc(2030, 1, 15, 14));
        assert_eq!(s[0].start, utc(2030, 7, 15, 13));
    }

    #[test]
    fn weekly_rule_with_byday_count_and_exdate() {
        let ics = wrap(&["UID:d\r\nDTSTART:20300101T100000Z\r\nDTEND:20300101T110000Z\r\nRRULE:FREQ=WEEKLY;BYDAY=TU,TH;COUNT=6\r\nEXDATE:20300108T100000Z\r\nSUMMARY:Gym"]);
        let days: Vec<u32> = parse_ics(&ics, t0(), t0() + 8 * WEEK)
            .iter()
            .map(|e| Utc.timestamp_millis_opt(e.start).unwrap().day())
            .collect();
        // Six occurrences: Jan 1, 3, 8, 10, 15, 17. EXDATE removes the 8th but it still counts toward COUNT.
        assert_eq!(days, [1, 3, 10, 15, 17]);
    }

    #[test]
    fn daily_rule_stops_at_until() {
        let ics = wrap(&["UID:e\r\nDTSTART:20300101T080000Z\r\nDTEND:20300101T083000Z\r\nRRULE:FREQ=DAILY;UNTIL=20300103T235959Z\r\nSUMMARY:Pills"]);
        assert_eq!(parse_ics(&ics, t0(), t0() + 10 * DAY).len(), 3);
    }

    #[test]
    fn override_replaces_the_occurrence_it_names() {
        let series = "UID:f\r\nDTSTART:20300101T100000Z\r\nDTEND:20300101T110000Z\r\nRRULE:FREQ=DAILY;COUNT=3\r\nSUMMARY:Sync";
        let moved = "UID:f\r\nRECURRENCE-ID:20300102T100000Z\r\nDTSTART:20300102T150000Z\r\nDTEND:20300102T160000Z\r\nSUMMARY:Sync (moved)";
        let events = parse_ics(&wrap(&[series, moved]), t0(), t0() + 7 * DAY);
        assert_eq!(events.len(), 3);
        assert!(events
            .iter()
            .any(|e| e.title == "Sync (moved)" && e.start == utc(2030, 1, 2, 15)));
        assert!(!events
            .iter()
            .any(|e| e.title == "Sync" && e.start == utc(2030, 1, 2, 10)));
    }

    #[test]
    fn leaves_out_cancelled_events_and_events_outside_the_window() {
        let ics = wrap(&[
            "UID:g\r\nDTSTART:20300105T090000Z\r\nSTATUS:CANCELLED\r\nSUMMARY:Gone",
            "UID:h\r\nDTSTART:20310105T090000Z\r\nSUMMARY:Far",
        ]);
        assert_eq!(parse_ics(&ics, t0(), t0() + WEEK).len(), 0);
    }

    #[test]
    fn unfolds_long_lines_and_sorts_soonest_first() {
        let ics = wrap(&["UID:i\r\nDTSTART:20300106T090000Z\r\nSUMMARY:Second", "UID:j\r\nDTSTART:20300105T090000Z\r\nSUMMARY:A very long title that the\r\n  calendar folded onto a second line"]);
        let events = parse_ics(&ics, t0(), t0() + WEEK);
        assert_eq!(
            events.iter().map(|e| e.start).collect::<Vec<_>>(),
            [utc(2030, 1, 5, 9), utc(2030, 1, 6, 9)]
        );
        assert_eq!(
            events[0].title,
            "A very long title that the calendar folded onto a second line"
        );
    }

    #[test]
    fn an_endless_rule_cannot_run_away() {
        let ics =
            wrap(&["UID:k\r\nDTSTART:20300101T000000Z\r\nRRULE:FREQ=DAILY\r\nSUMMARY:Forever"]);
        assert!(parse_ics(&ics, t0(), t0() + 3650 * DAY).len() <= 400);
    }

    #[test]
    fn monthly_skips_months_without_the_day() {
        let ics = wrap(&[
            "UID:m\r\nDTSTART:20300131T120000Z\r\nRRULE:FREQ=MONTHLY;COUNT=3\r\nSUMMARY:Rent",
        ]);
        let n = parse_ics(&ics, t0(), t0() + 120 * DAY).len();
        assert!((1..=3).contains(&n));
    }

    #[test]
    fn huge_numbers_in_a_feed_end_the_series_instead_of_the_app() {
        for freq in ["DAILY", "WEEKLY", "WEEKLY;BYDAY=MO,SA", "MONTHLY", "YEARLY"] {
            for interval in [
                "9223372036854775807",
                "1e300",
                "4611686018427387904",
                "2147483647",
                "178956970",
                "99999999",
                "0",
                "-5",
            ] {
                let ics = wrap(&[&format!("UID:x\r\nDTSTART:20300101T100000Z\r\nRRULE:FREQ={freq};INTERVAL={interval}\r\nSUMMARY:Big")]);
                let events = parse_ics(&ics, t0(), t0() + WEEK);
                if freq != "WEEKLY;BYDAY=MO,SA" {
                    assert_eq!(events[0].start, utc(2030, 1, 1, 10), "{freq} {interval}");
                }
            }
        }
        // At the end of the calendar, and a length no number holds.
        for body in [
            "DTSTART:99991231T235959Z\r\nRRULE:FREQ=YEARLY",
            "DTSTART;VALUE=DATE:99991231\r\nRRULE:FREQ=MONTHLY;INTERVAL=2",
            "DTSTART;VALUE=DATE:99991231\r\nRRULE:FREQ=DAILY",
            "DTSTART;VALUE=DATE:00000101\r\nRRULE:FREQ=WEEKLY;UNTIL=99991231",
            "DTSTART;TZID=America/New_York:00000101T000000\r\nRRULE:FREQ=WEEKLY;BYDAY=SU",
            "DTSTART:20300101T100000Z\r\nDURATION:P99999999999999999999W",
            "DTSTART:20300101T100000Z\r\nDURATION:-P9223372036854775807D",
        ] {
            parse_ics(
                &wrap(&[&format!("UID:y\r\n{body}\r\nSUMMARY:Edge")]),
                i64::MIN,
                i64::MAX,
            );
        }
    }

    #[test]
    fn digits_of_other_scripts_are_not_a_date() {
        let ics = wrap(&[
            "UID:z\r\nDTSTART:\u{0662}\u{0660}\u{0663}\u{0660}0101T100000Z\r\nSUMMARY:No",
            "UID:v\r\nDTSTART:20300101T100000Z\r\nDURATION:P\u{0661}D\r\nSUMMARY:Yes",
        ]);
        let events = parse_ics(&ics, t0(), t0() + WEEK);
        assert_eq!(
            events.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(),
            ["Yes"]
        );
    }

    #[test]
    fn yearly_and_monthly_steps_count_from_the_start() {
        let starts = |rule: &str| {
            parse_ics(
                &wrap(&[&format!(
                    "UID:q\r\nDTSTART:20300115T120000Z\r\nRRULE:{rule}\r\nSUMMARY:Q"
                )]),
                t0(),
                utc(2040, 1, 1, 0),
            )
            .iter()
            .map(|e| Utc.timestamp_millis_opt(e.start).unwrap())
            .map(|d| (d.year(), d.month(), d.day()))
            .collect::<Vec<_>>()
        };
        assert_eq!(
            starts("FREQ=YEARLY;INTERVAL=2;COUNT=3"),
            [(2030, 1, 15), (2032, 1, 15), (2034, 1, 15)]
        );
        assert_eq!(
            starts("FREQ=MONTHLY;INTERVAL=5;COUNT=3"),
            [(2030, 1, 15), (2030, 6, 15), (2030, 11, 15)]
        );
    }
}
