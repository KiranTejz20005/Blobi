//! The widgets on offer, their sizes and the grid they sit on (`renderer/lib/widgets.ts`).
use std::collections::HashMap;

/// One unit is a quarter of a small widget's side, so a half-height widget fits where a small and
/// a medium one do.
pub const UNIT: f32 = 63.0;
pub const GAP: f32 = 10.0;
/// The pixels across `n` units, gaps included: 2 is 136 (small), 4 is 282 (medium).
pub const fn span(n: u32) -> f32 {
    n as f32 * UNIT + (n as f32 - 1.0) * GAP
}
/// A medium widget: two tiles and the gap between them, so it lines up with the small ones.
pub const MEDIUM: f32 = span(4);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SizeKey {
    S,
    B,
    M,
    W,
    L,
}
use SizeKey::*;

const SIZE_ORDER: [SizeKey; 5] = [S, B, M, W, L];

impl SizeKey {
    /// Width and height in units.
    pub const fn dims(self) -> (u32, u32) {
        match self {
            S => (2, 2),
            B => (4, 1),
            M => (4, 2),
            W => (6, 2),
            L => (4, 4),
        }
    }
    pub const fn name(self) -> &'static str {
        match self {
            S => "Small",
            B => "Bar",
            M => "Medium",
            W => "Wide",
            L => "Large",
        }
    }
    /// As settings store it.
    pub const fn key(self) -> &'static str {
        match self {
            S => "S",
            B => "B",
            M => "M",
            W => "W",
            L => "L",
        }
    }
    pub fn from_key(key: &str) -> Option<SizeKey> {
        SIZE_ORDER.into_iter().find(|s| s.key() == key)
    }
}

pub struct Def {
    pub id: &'static str,
    pub label: &'static str,
    /// What it was drawn at before sizes could be chosen.
    pub native: SizeKey,
    /// The other sizes it draws. A bigger box is never just a stretch.
    extra: &'static [SizeKey],
}

const fn w(id: &'static str, label: &'static str, native: SizeKey, extra: &'static [SizeKey]) -> Def {
    Def { id, label, native, extra }
}

pub static WIDGETS: [Def; 46] = [
    w("calendar", "Calendar", M, &[S, L]),
    w("agenda", "Agenda", B, &[]),
    w("clock", "Clock", S, &[M, L]),
    w("worldclock", "World clock", M, &[]),
    w("weather", "Weather", M, &[S, L]),
    w("wind", "Wind", B, &[]),
    w("batteries", "Batteries", S, &[M, L]),
    w("system", "CPU", S, &[M, L]),
    w("storage", "Storage", S, &[M, L]),
    w("notes", "Notes", S, &[M, L]),
    w("reminders", "Reminders & todos", M, &[]),
    w("tasks", "Tasks", S, &[]),
    w("timer", "Timer", M, &[B, L]),
    w("stopwatch", "Stopwatch", M, &[B, L]),
    w("progress", "Progress", B, &[]),
    w("nowplaying", "Now playing", B, &[]),
    w("toggles", "Quick toggles", B, &[]),
    w("calculator", "Calculator", M, &[]),
    w("converter", "Converter", B, &[]),
    w("search", "Search web", B, &[]),
    w("countdown", "Countdown", S, &[]),
    w("screen", "Screen time", S, &[]),
    w("screenweek", "Screen time · week", M, &[]),
    w("github", "GitHub Pulse", W, &[]),
    w("githubgraph", "GitHub Activity Graph", M, &[L]),
    w("gitrepo", "Local Git Repo", M, &[]),
    w("agents", "Agents", M, &[]),
    w("clipboard", "Clipboard", M, &[]),
    w("claudetasks", "Claude tasks", M, &[]),
    w("cursor", "Cursor", M, &[]),
    w("downloads", "Downloads", M, &[]),
    w("brightness", "Brightness", B, &[]),
    w("network", "Network speed", B, &[]),
    w("volume", "Volume", B, &[]),
    w("events", "Events", M, &[S, L]),
    w("air", "Air quality", S, &[M]),
    w("sun", "Sunrise & sunset", S, &[M]),
    w("crypto", "Crypto", M, &[S, L]),
    w("news", "News", M, &[L]),
    w("focusstats", "Focus", S, &[M, L]),
    w("habits", "Habits", M, &[S, L]),
    w("water", "Water", S, &[M]),
    w("nextup", "Next up", M, &[B]),
    w("tip", "Tip calculator", M, &[S]),
    w("week", "This week", M, &[B]),
    w("quickapps", "Quick apps", M, &[S, B]),
];

/// The size the user picked for each widget; absent means native.
pub type WidgetSizes = HashMap<String, String>;

pub fn def(id: &str) -> Option<&'static Def> {
    WIDGETS.iter().find(|w| w.id == id)
}
pub fn native_size(id: &str) -> SizeKey {
    def(id).map_or(S, |w| w.native)
}
/// Every size on offer for a widget, smallest first.
pub fn sizes_of(id: &str) -> Vec<SizeKey> {
    let Some(w) = def(id) else { return vec![S] };
    SIZE_ORDER.into_iter().filter(|s| *s == w.native || w.extra.contains(s)).collect()
}
/// The size a widget is shown at: the user's pick if the widget still offers it, else native.
pub fn size_for(id: &str, chosen: Option<&WidgetSizes>) -> SizeKey {
    chosen.and_then(|c| c.get(id)).and_then(|k| SizeKey::from_key(k)).filter(|s| sizes_of(id).contains(s)).unwrap_or_else(|| native_size(id))
}
/// Width and height in units.
pub fn dims_for(id: &str, chosen: Option<&WidgetSizes>) -> (u32, u32) {
    size_for(id, chosen).dims()
}
pub fn widget_label(id: &str) -> &str {
    def(id).map_or(id, |w| w.label)
}
/// The Smart Stack holds the small ones.
pub fn is_small(id: &str, chosen: Option<&WidgetSizes>) -> bool {
    size_for(id, chosen) == S
}

/// Every widget is on offer in the Widgets tab, in the order the user arranged them in Settings.
pub fn ordered_widgets<T: AsRef<str>>(order: &[T]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(WIDGETS.len());
    for id in order.iter().map(AsRef::as_ref).chain(WIDGETS.iter().map(|w| w.id)) {
        if def(id).is_some() && !out.iter().any(|o| o == id) {
            out.push(id.to_string());
        }
    }
    out
}

/// The widgets to show, in the user's order. Screen time and Agents only when there is something
/// behind them; a saved id that no longer exists is dropped.
pub fn available_widgets(ids: &[String], screen_time: bool, agents: bool) -> Vec<String> {
    ids.iter().filter(|id| def(id).is_some() && (*id != "screen" || screen_time) && (*id != "agents" || agents)).cloned().collect()
}

/// The cards these widgets take on Home: bars share a card two at a time.
pub fn home_card_count(ids: &[String]) -> usize {
    let bars = ids.iter().filter(|id| native_size(id).dims().1 == 1).count();
    ids.len() - bars + bars.div_ceil(2)
}

/// The cities the World clock can show: IANA zone, and the name to say.
pub const WORLD_CITIES: [(&str, &str); 12] = [
    ("America/Los_Angeles", "Cupertino"),
    ("America/New_York", "New York"),
    ("America/Toronto", "Toronto"),
    ("America/Sao_Paulo", "São Paulo"),
    ("Europe/London", "London"),
    ("Europe/Paris", "Paris"),
    ("Europe/Berlin", "Berlin"),
    ("Asia/Dubai", "Dubai"),
    ("Asia/Kolkata", "Mumbai"),
    ("Asia/Singapore", "Singapore"),
    ("Asia/Tokyo", "Tokyo"),
    ("Australia/Sydney", "Sydney"),
];
pub fn city_label(zone: &str) -> &str {
    WORLD_CITIES.iter().find(|c| c.0 == zone).map_or(zone, |c| c.1)
}
/// As many dials as fit a medium widget.
pub const MAX_CITIES: usize = 4;
pub const DEFAULT_CITIES: [&str; 4] = ["America/Los_Angeles", "America/New_York", "Europe/London", "Asia/Tokyo"];

/// Coins on offer for the Crypto widget: CoinGecko's id, and the name to show.
pub const COINS: [(&str, &str); 10] = [
    ("bitcoin", "Bitcoin"),
    ("ethereum", "Ethereum"),
    ("solana", "Solana"),
    ("ripple", "XRP"),
    ("dogecoin", "Dogecoin"),
    ("cardano", "Cardano"),
    ("the-open-network", "Toncoin"),
    ("litecoin", "Litecoin"),
    ("chainlink", "Chainlink"),
    ("polkadot", "Polkadot"),
];
pub const MAX_COINS: usize = 6;
pub const DEFAULT_COINS: [&str; 3] = ["bitcoin", "ethereum", "solana"];
pub const CURRENCIES: [(&str, &str); 4] = [("usd", "USD"), ("eur", "EUR"), ("gbp", "GBP"), ("inr", "INR")];

/// News sources that need no feed address. Each is the publisher's own public RSS.
pub const NEWS_SOURCES: [(&str, &str); 6] = [
    ("https://feeds.bbci.co.uk/news/world/rss.xml", "BBC World"),
    ("https://feeds.npr.org/1001/rss.xml", "NPR"),
    ("https://www.theguardian.com/world/rss", "The Guardian"),
    ("https://hnrss.org/frontpage", "Hacker News"),
    ("https://feeds.arstechnica.com/arstechnica/index", "Ars Technica"),
    ("https://www.theverge.com/rss/index.xml", "The Verge"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_come_from_what_a_widget_offers() {
        assert_eq!(sizes_of("clock"), [S, M, L]);
        assert_eq!(sizes_of("timer"), [B, M, L]);
        let chosen: WidgetSizes = [("clock".into(), "L".into()), ("news".into(), "S".into())].into();
        assert_eq!(size_for("clock", Some(&chosen)), L);
        assert_eq!(size_for("news", Some(&chosen)), M, "a size it does not offer falls back to native");
    }

    #[test]
    fn order_keeps_known_ids_once() {
        let all = ordered_widgets(&["water", "gone", "water", "clock"]);
        assert_eq!(all.len(), WIDGETS.len());
        assert_eq!(&all[..3], ["water", "clock", "calendar"]);
    }

    #[test]
    fn bars_share_a_card() {
        let ids: Vec<String> = ["agenda", "wind", "volume", "clock"].map(String::from).into();
        assert_eq!(home_card_count(&ids), 3);
    }
}
