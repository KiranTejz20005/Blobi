//! What the settings search knows about, and how it ranks what it finds
//! (`renderer/components/settings/search.ts`).
use super::nav::section;

/// `id` is the row's own, so a result can scroll to it and light it; a page with no single row has
/// none and simply opens. Keywords are the words people use for a setting that are not in its name.
#[derive(Debug, PartialEq)]
pub struct Entry {
    pub id: Option<&'static str>,
    pub title: &'static str,
    pub section: &'static str,
    keywords: &'static str,
}

const fn e(id: &'static str, title: &'static str, section: &'static str, keywords: &'static str) -> Entry {
    Entry { id: if id.is_empty() { None } else { Some(id) }, title, section, keywords }
}

static INDEX: [Entry; 54] = [
    e("card-companion", "Companion card", "notch", "home glance avatar bot pet"),
    e("card-music", "Now playing card", "notch", "home glance music media song spotify player"),
    e("card-tasks", "Tasks card", "notch", "home glance todo list"),
    e("card-status", "Status card", "notch", "home glance microphone camera battery privacy usage"),
    e("home-widgets", "Widgets on Home", "notch", "cards glance pick show"),
    e("claude-sessions", "Claude sessions", "notch", "agents terminal code ai"),
    e("smart-stack", "Smart Stack", "notch", "small widgets scroll flip"),
    e("ai-usage", "AI usage", "notch", "claude codex cursor limits quota"),
    e("closed-right", "Closed notch: right side", "notch", "time clock screen time collapsed bar"),
    e("next-event", "Next event", "notch", "calendar meeting agenda upcoming closed bar countdown"),
    e("catch-screenshots", "Open on screenshot", "notch", "capture catch shutter"),
    e("clipboard-history", "Clipboard history", "notch", "copy paste flyout retention privacy local"),
    e("clipboard-retention", "Clipboard history size", "notch", "clipboard count entries"),
    e("shelf-cleanup", "Clear the shelf after", "notch", "files shelf auto cleanup days old remove pinned"),
    e("files-screenshots", "Screenshots on Files", "notch", "files page captures recordings snipping tool history"),
    e("screenshot-history", "Screenshots kept", "notch", "history limit count captures recordings pinned"),
    e("", "Widget sizes", "widgets", "small medium large resize S M L bar"),
    e("", "Widget order", "widgets", "arrange drag reorder"),
    e("opt-weather", "Weather city and units", "widgets", "temperature celsius fahrenheit location air quality sun sunrise sunset"),
    e("opt-events", "Calendar link (Events)", "widgets", "ics google outlook icloud agenda calendar events url"),
    e("opt-github", "GitHub token and local repository", "widgets", "pull requests reviews contributions git repo folder pat access token"),
    e("opt-news", "News source", "widgets", "rss feed headlines bbc npr guardian"),
    e("opt-crypto", "Crypto coins and currency", "widgets", "bitcoin ethereum prices usd eur coingecko"),
    e("opt-world", "World clock cities", "widgets", "time zones"),
    e("opt-countdown", "Countdown", "widgets", "date birthday days left event"),
    e("opt-water", "Water goal", "widgets", "glasses drink hydration"),
    e("companion-character", "Companion character", "companion", "avatar bot photo pal"),
    e("companion-mode", "Companion mode", "companion", "focus reminder time screen time"),
    e("companion-sleep", "Companion sleep", "companion", "night idle"),
    e("", "Phone Remote", "phone", "mobile browser qr approve permissions terminal"),
    e("", "About Blobi", "account", "open source github contributors local"),
    e("", "Screen time", "usage", "apps usage report week"),
    e("theme", "Theme", "layout", "color palette catppuccin tokyo night nord dracula rose pine apple dark"),
    e("notch-position", "Notch position", "layout", "left center right align"),
    e("notch-style", "Notch style", "layout", "glass blur default black material"),
    e("text-size", "Text size", "layout", "scale font zoom large dpi"),
    e("music-glow", "Music glow", "layout", "ambient light video"),
    e("tabs-size", "Tabs size", "layout", "dock buttons large bigger icons"),
    e("tabs-order", "Tabs order", "layout", "dock pages reorder arrange move first"),
    e("tabs-position", "Tabs position", "layout", "dock left bottom right"),
    e("apps-show", "Apps bar", "layout", "most used favourites favorites tray launcher"),
    e("apps-position", "Apps bar position", "layout", "side left bottom right"),
    e("apps-on", "Apps bar: show on", "layout", "views tabs home widgets files"),
    e("keyboard-shortcut", "Open with keyboard", "general", "shortcut hotkey ctrl alt space"),
    e("hide-notch-shortcut", "Hide notch shortcut", "general", "tray hide show visible ctrl alt b"),
    e("layout-file", "Export or import layout", "general", "backup json save restore"),
    e("screentime-track", "Count screen time", "general", "track usage privacy"),
    e("screentime-clear", "Clear screen time", "general", "delete reset privacy"),
    e("start-with-windows", "Start with Windows", "general", "startup boot login autostart"),
    e("display", "Display", "general", "monitor screen multi"),
    e("hide-fullscreen", "Hide in fullscreen", "general", "games video f11"),
    e("hide-screenshots", "Hide in screenshots", "general", "recording sharing capture"),
    e("shrink-browsers", "Shrink over browsers", "general", "tuck tabs chrome edge firefox"),
    e("", "Updates", "general", "version check upgrade"),
];

/// Lower case, accents off, so "rosé" finds "rose".
fn fold(text: &str) -> String {
    let plain = |c: char| match c {
        'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => 'c',
        'ď' => 'd',
        'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => 'g',
        'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' => 'i',
        'ñ' | 'ń' | 'ņ' | 'ň' => 'n',
        'ò'..='ö' | 'ō' | 'ŏ' | 'ő' => 'o',
        'ŕ' | 'ŗ' | 'ř' => 'r',
        'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => 's',
        'ţ' | 'ť' | 'ț' => 't',
        'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => 'u',
        'ý' | 'ÿ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        c => c,
    };
    // Also the accents that come as marks of their own.
    text.to_lowercase().chars().map(plain).filter(|c| !('\u{300}'..='\u{36f}').contains(c)).collect()
}

/// The entries that match every word typed, best first: a title that starts with the word, then a
/// title that has it, then a keyword. The section's name counts too ("look theme").
pub fn search(query: &str) -> Vec<&'static Entry> {
    let query = fold(query);
    let words: Vec<&str> = query.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    let score = |e: &Entry| -> Option<u32> {
        let title = fold(e.title);
        let rest = fold(&format!("{} {}", e.keywords, section(e.section).label));
        words.iter().try_fold(0, |sum, w| {
            Some(
                sum + if title.starts_with(w) {
                    4
                } else if title.split(|c: char| c.is_whitespace() || c == ':').any(|t| t.starts_with(w)) {
                    3
                } else if title.contains(w) {
                    2
                } else if rest.split_whitespace().any(|t| t.starts_with(w)) {
                    1
                } else {
                    return None;
                },
            )
        })
    };
    let mut found: Vec<_> = INDEX.iter().filter_map(|e| Some((score(e)?, e))).collect();
    found.sort_by_key(|f| std::cmp::Reverse(f.0));
    found.into_iter().map(|f| f.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has(query: &str, id: &str) -> bool {
        search(query).iter().any(|e| e.id == Some(id))
    }

    #[test]
    fn no_two_entries_share_an_id() {
        let mut ids: Vec<_> = INDEX.iter().filter_map(|e| e.id).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n);
    }

    #[test]
    fn a_title_that_starts_with_the_word_comes_first() {
        assert_eq!(search("theme")[0].id, Some("theme"));
    }

    #[test]
    fn every_word_has_to_match_in_any_order() {
        assert!(has("calendar link", "opt-events") && has("link calendar", "opt-events"));
        assert!(search("calendar zzzz").is_empty() && search("   ").is_empty());
    }

    #[test]
    fn keywords_sections_and_accents() {
        assert!(has("startup", "start-with-windows") && has("rosé", "theme") && has("ROSE\u{301}", "theme"));
        assert!(has("look text", "text-size"));
    }
}
