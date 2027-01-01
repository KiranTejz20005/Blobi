//! Things read from the network: the weather, a calendar, headlines, prices, the air, GitHub.
use super::planner::{until_label, Reminder};
use super::{feed, Feed};
use crate::kit::time::{local, same_day, say, Fmt};
use blobi_ui::ui::Cx;
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Place {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Wind {
    /// Metres a second.
    pub speed: f64,
    /// The bearing it blows from.
    pub from: f64,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct HourAhead {
    pub at: f64,
    pub temp: f64,
    pub code: i32,
    pub is_day: bool,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct DayAhead {
    pub at: f64,
    pub high: f64,
    pub low: f64,
    pub code: i32,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Weather {
    pub code: i32,
    pub is_day: bool,
    pub temp: f64,
    /// Over the next 24 hours.
    pub high: f64,
    pub low: f64,
    /// When this forecast was fetched, so that a stale one can say so.
    pub updated_at: f64,
    pub wind: Wind,
    pub hours: Vec<HourAhead>,
    pub humidity: Option<f64>,
    pub precip: Option<f64>,
    pub days: Vec<DayAhead>,
}
/// `useWeather`: the forecast, and whether the last read failed.
pub fn weather(cx: &Cx, place: Option<&Place>) -> (Option<Weather>, bool) {
    let f = feed::<Weather>(cx, "weather:get", place.map(|p| vec![json!(p.lat), json!(p.lon)]), 30.0 * 60.0);
    (f.data, f.failed)
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct CalEvent {
    /// One for each time it takes place.
    pub id: String,
    pub title: String,
    /// Milliseconds. For an all-day event, midnight here.
    pub start: f64,
    pub end: f64,
    pub all_day: bool,
    pub location: Option<String>,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Events {
    pub events: Vec<CalEvent>,
    pub updated_at: f64,
}
/// `useEvents`: the calendar at a private .ics link, or nothing without one.
pub fn events(cx: &Cx, url: Option<&str>) -> Feed<Events> {
    feed(cx, "events:get", url.filter(|u| !u.is_empty()).map(|u| vec![json!(u)]), 600.0)
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct NewsItem {
    pub title: String,
    pub link: String,
    /// Milliseconds; 0 when the feed gave none.
    pub at: f64,
    pub source: String,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct News {
    pub items: Vec<NewsItem>,
    pub updated_at: f64,
}
/// `useNews`
pub fn news(cx: &Cx, url: Option<&str>) -> Feed<News> {
    feed(cx, "news:get", url.filter(|u| !u.is_empty()).map(|u| vec![json!(u)]), 600.0)
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Coin {
    pub id: String,
    pub name: String,
    pub symbol: String,
    pub price: f64,
    pub change: Option<f64>,
    pub trend: Vec<f64>,
}
/// `useCrypto`: prices for these CoinGecko ids.
pub fn crypto(cx: &Cx, coins: &[String], currency: &str) -> Feed<Vec<Coin>> {
    feed(cx, "crypto:get", (!coins.is_empty()).then(|| vec![json!(coins), json!(currency)]), 120.0)
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Air {
    pub aqi: Option<f64>,
    pub pm25: Option<f64>,
    pub pm10: Option<f64>,
    pub uv: Option<f64>,
    pub updated_at: f64,
}
/// `useAir`
pub fn air(cx: &Cx, place: Option<&Place>) -> Feed<Air> {
    feed(cx, "air:get", place.map(|p| vec![json!(p.lat), json!(p.lon)]), 30.0 * 60.0)
}

/// One thing coming up, from a reminder or from the calendar.
#[derive(Clone, Debug, PartialEq)]
pub struct Upcoming {
    pub id: String,
    pub at: f64,
    pub title: String,
    /// "in 25 min", "All day", "Now": how to say when.
    pub when: String,
    pub from_calendar: bool,
}
/// `upcomingItems`: reminders and events as one list, soonest first, for what has yet to end.
pub fn upcoming(reminders: &[Reminder], events: &[CalEvent], now: i64) -> Vec<Upcoming> {
    let t = now as f64;
    let mut items: Vec<Upcoming> = reminders
        .iter()
        .filter(|r| r.at > t)
        .map(|r| Upcoming { id: format!("r:{}", r.id), at: r.at, title: if r.message.is_empty() { "Reminder".into() } else { r.message.clone() }, when: until_label(r.at, t), from_calendar: false })
        .collect();
    for e in events.iter().filter(|e| e.end > t) {
        let start = local(e.start as i64);
        let when = match (e.all_day, e.start <= t) {
            (true, begun) if begun || same_day(&start, &local(now)) => "All day".into(),
            (true, _) => say(&start, Fmt::WeekdayShort),
            (false, true) => "Now".into(),
            (false, false) => until_label(e.start, t),
        };
        items.push(Upcoming { id: format!("e:{}", e.id), at: e.start.max(t), title: e.title.clone(), when, from_calendar: true });
    }
    items.sort_by(|a, b| a.at.total_cmp(&b.at));
    items
}

/// The closed notch names an event from this long before it starts, until this long after.
const NEXT_BEFORE: f64 = 60.0 * 60_000.0;
const NEXT_AFTER: f64 = 5.0 * 60_000.0;

/// The event about to start, or that has only just started, for the closed notch: its title and
/// when. Reminders are not among them, since they ring by themselves, and nor are all-day events.
pub fn next_event(events: &[CalEvent], now: i64) -> Option<Upcoming> {
    let t = now as f64;
    let near = |e: &&CalEvent| !e.all_day && e.start - t <= NEXT_BEFORE && t - e.start < NEXT_AFTER && (e.start > t || e.end > t);
    // One that is still to start goes before one already begun: that is the one to get ready for.
    let e = events.iter().filter(near).min_by(|a, b| (a.start <= t).cmp(&(b.start <= t)).then(a.start.total_cmp(&b.start)))?;
    let title = if e.title.trim().is_empty() { "Event".into() } else { e.title.trim().to_string() };
    Some(Upcoming { id: format!("e:{}", e.id), at: e.start, title, when: until_label(e.start, t), from_calendar: true })
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Checks {
    Success,
    Pending,
    Failure,
    #[default]
    #[serde(other)]
    Unknown,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct PullRequest {
    pub id: String,
    pub number: u32,
    pub title: String,
    pub url: String,
    pub repo: String,
    pub is_draft: bool,
    pub ci: Checks,
    pub updated_at: String,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct BranchChecks {
    pub repo: String,
    pub branch: String,
    pub state: Checks,
    pub commit_sha: Option<String>,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct GitHubPulse {
    /// A token is saved. Without one nothing is shown: there is no sample data.
    pub configured: bool,
    /// A token is saved but GitHub could not be read (bad token, offline).
    pub failed: bool,
    pub login: Option<String>,
    pub total_stars: f64,
    #[serde(rename = "myPRs")]
    pub my_prs: Vec<PullRequest>,
    pub to_review: Vec<PullRequest>,
    #[serde(rename = "mainBranchCI")]
    pub main_branch_ci: BranchChecks,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct GitHubDay {
    pub date: String,
    pub count: u32,
    /// 0 to 4.
    pub level: u32,
    /// Sunday is 0.
    pub weekday: u32,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct GitHubActivity {
    pub configured: bool,
    pub failed: bool,
    /// In the last year, as GitHub counts them.
    pub total_contributions: f64,
    pub days: Vec<GitHubDay>,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum RepoState {
    Ready,
    /// None chosen.
    #[default]
    Unset,
    NotARepo,
    /// Git is not installed.
    NoGit,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Commit {
    pub hash: String,
    pub message: String,
    pub relative_time: String,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct GitRepo {
    pub state: RepoState,
    pub repo_name: String,
    pub branch: String,
    pub clean: bool,
    pub modified_count: u32,
    pub staged_count: u32,
    pub untracked_count: u32,
    pub ahead: u32,
    pub behind: u32,
    pub last_commit: Option<Commit>,
}

/// Where a day goes on the contribution grid: the oldest week is column 0, Sunday is row 0.
#[derive(Clone, Debug, PartialEq)]
pub struct HeatCell {
    pub day: GitHubDay,
    pub col: u32,
    pub row: u32,
}
/// `heatmapCells`: days placed by their weekday and counted back from the last one, so that a
/// partly finished week sits in a column of its own. Days older than the grid are left out.
pub fn heatmap_cells(days: &[GitHubDay], weeks: u32) -> Vec<HeatCell> {
    let Some(last) = days.last() else { return Vec::new() };
    let last = last.weekday as i64;
    days.iter()
        .enumerate()
        .filter_map(|(i, d)| {
            let back = (days.len() - 1 - i) as i64;
            let weeks_back = if back <= last { 0 } else { (back - last - 1) / 7 + 1 };
            let col = weeks as i64 - 1 - weeks_back;
            (col >= 0).then(|| HeatCell { day: d.clone(), col: col as u32, row: d.weekday })
        })
        .collect()
}
/// `weeksThatFit`
pub fn weeks_that_fit(width: f32, cell: f32, gap: f32) -> u32 {
    ((width + gap) / (cell + gap)).floor().max(1.0) as u32
}
/// `contributionStats`: the current and the best run of days, and today's count. Today with none
/// yet does not end a run.
pub fn contribution_stats(days: &[GitHubDay]) -> (u32, u32, u32) {
    let ended = &days[..days.len() - days.last().is_some_and(|d| d.count == 0) as usize];
    let current = ended.iter().rev().take_while(|d| d.count > 0).count() as u32;
    let (mut best, mut run) = (0, 0);
    for d in days {
        run = if d.count > 0 { run + 1 } else { 0 };
        best = best.max(run);
    }
    (current, best.max(current), days.last().map_or(0, |d| d.count))
}
/// `sumLast`
pub fn sum_last(days: &[GitHubDay], n: usize) -> u32 {
    days[days.len().saturating_sub(n)..].iter().map(|d| d.count).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_closed_notch_names_what_is_about_to_start() {
        const MIN: f64 = 60_000.0;
        let now = 1_800_000_000_000.0;
        let at = |id: &str, from: f64, to: f64| CalEvent { id: id.into(), title: id.into(), start: now + from * MIN, end: now + to * MIN, ..Default::default() };
        let next = |events: &[CalEvent]| next_event(events, now as i64).map(|u| (u.title, u.when));
        let some = |title: &str, when: &str| Some((title.to_string(), when.to_string()));
        assert_eq!(next(&[]), None);
        assert_eq!(next(&[at("later", 61.0, 90.0)]), None);
        assert_eq!(next(&[at("later", 60.0, 90.0), at("sync", 8.0, 30.0)]), some("sync", "in 8 min"));
        assert_eq!(next(&[at("later", 60.0, 90.0)]), some("later", "in 1 h"));
        // Begun: named for a moment more, unless another is coming.
        assert_eq!(next(&[at("begun", -4.0, 30.0)]), some("begun", "now"));
        assert_eq!(next(&[at("begun", -5.0, 30.0)]), None);
        assert_eq!(next(&[at("begun", -4.0, 30.0), at("sync", 20.0, 30.0)]), some("sync", "in 20 min"));
        assert_eq!(next(&[at("over", -3.0, -1.0)]), None);
        assert_eq!(next(&[CalEvent { all_day: true, ..at("holiday", 10.0, 1450.0) }]), None);
        assert_eq!(next(&[at(" ", 10.0, 20.0)]), some("Event", "in 10 min"));
    }

    fn days(counts: &[u32], last_weekday: u32) -> Vec<GitHubDay> {
        let n = counts.len() as i64;
        counts.iter().enumerate().map(|(i, c)| GitHubDay { count: *c, weekday: (last_weekday as i64 - (n - 1 - i as i64)).rem_euclid(7) as u32, ..Default::default() }).collect()
    }

    #[test]
    fn days_sit_on_their_weekday() {
        let cells = heatmap_cells(&days(&[1; 10], 2), 2);
        // Tuesday is last: three days this week, seven the week before.
        assert_eq!(cells.len(), 10);
        assert_eq!((cells[9].col, cells[9].row), (1, 2));
        assert_eq!((cells[7].col, cells[7].row), (1, 0));
        assert_eq!((cells[6].col, cells[6].row), (0, 6));
        assert_eq!(heatmap_cells(&days(&[1; 10], 2), 1).len(), 3);
        assert_eq!(weeks_that_fit(100.0, 9.0, 3.0), 8);
    }

    #[test]
    fn a_run_stands_until_today_is_over() {
        assert_eq!(contribution_stats(&days(&[1, 1, 1, 0, 2, 3, 0], 0)), (2, 3, 0));
        assert_eq!(contribution_stats(&days(&[0, 2, 3, 4], 0)), (3, 3, 4));
        assert_eq!(contribution_stats(&[]), (0, 0, 0));
        assert_eq!(sum_last(&days(&[5, 1, 2], 0), 2), 3);
    }
}
