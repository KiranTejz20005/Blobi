//! A glyph for every widget, in the colour of its title (`renderer/components/widgets/widgetIcons.tsx`).
use blobi_ui::ui::*;

/// Widget, Lucide icon, tint.
static GLYPHS: [(&str, &str, &str); 46] = [
    ("calendar", "Calendar", "var(--color-ios-red)"),
    ("agenda", "CalendarDays", "var(--color-ios-red)"),
    ("clock", "Clock", "var(--color-ios-orange)"),
    ("worldclock", "Globe", "var(--color-ios-blue)"),
    ("weather", "CloudSun", "var(--color-ios-teal)"),
    ("wind", "Wind", "var(--color-ios-teal)"),
    ("batteries", "BatteryMedium", "var(--color-ios-green)"),
    ("system", "Cpu", "var(--color-ios-purple)"),
    ("storage", "HardDrive", "var(--color-ios-indigo)"),
    ("notes", "StickyNote", "var(--color-ios-yellow)"),
    ("reminders", "Bell", "var(--color-ios-orange)"),
    ("tasks", "ListTodo", "var(--color-ios-blue)"),
    ("timer", "Timer", "var(--color-ios-orange)"),
    ("stopwatch", "Timer", "var(--color-ios-orange)"),
    ("progress", "Trophy", "var(--color-ios-green)"),
    ("nowplaying", "Headphones", "var(--color-ios-pink)"),
    ("toggles", "ToggleLeft", "var(--color-ios-blue)"),
    ("calculator", "Hash", "var(--color-ios-orange)"),
    ("converter", "Percent", "var(--color-ios-teal)"),
    ("search", "Search", "var(--color-ios-gray)"),
    ("countdown", "Timer", "var(--color-ios-purple)"),
    ("screen", "Gauge", "var(--color-ios-purple)"),
    ("screenweek", "Activity", "var(--color-ios-purple)"),
    ("github", "GitBranch", "#ffffff"),
    ("githubgraph", "GitBranch", "#ffffff"),
    ("gitrepo", "FolderGit2", "var(--color-ios-green)"),
    ("agents", "Sparkles", "var(--color-ios-orange)"),
    ("clipboard", "ClipboardList", "var(--color-ios-orange)"),
    ("claudetasks", "Sparkles", "var(--color-ios-orange)"),
    ("cursor", "Code2", "var(--color-ios-blue)"),
    ("downloads", "Download", "var(--color-ios-blue)"),
    ("brightness", "Sun", "var(--color-ios-yellow)"),
    ("network", "Activity", "var(--color-ios-blue)"),
    ("volume", "Headphones", "var(--color-ios-pink)"),
    ("events", "CalendarRange", "var(--color-ios-red)"),
    ("air", "AirVent", "var(--color-ios-teal)"),
    ("sun", "Sunrise", "var(--color-ios-orange)"),
    ("crypto", "CircleDollarSign", "var(--color-ios-orange)"),
    ("news", "Newspaper", "var(--color-ios-pink)"),
    ("focusstats", "Moon", "var(--color-ios-indigo)"),
    ("habits", "Trophy", "var(--color-ios-green)"),
    ("water", "Droplet", "var(--color-ios-blue)"),
    ("nextup", "Bell", "var(--color-ios-orange)"),
    ("tip", "Percent", "var(--color-ios-green)"),
    ("week", "CalendarDays", "var(--color-ios-blue)"),
    ("quickapps", "AppWindow", "var(--color-ios-indigo)"),
];

/// The widget's icon on a chip of its colour, `size` across and 12 more for the chip.
pub fn widget_glyph(id: &str, size: f32) -> Node {
    let (icon, tint) = GLYPHS.iter().find(|g| g.0 == id).map_or(("LayoutGrid", "var(--color-ios-blue)"), |g| (g.1, g.2));
    span("grid shrink-0 place-items-center rounded-[8px]").css(format!("width:{0}px;height:{0}px;background:color-mix(in srgb, {tint} 22%, transparent);color:{tint}", size + 12.0)).child(icon_stroke(icon, size, 2.2))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::widgets::WIDGETS;

    #[test]
    fn every_widget_has_its_glyph() {
        for w in &WIDGETS {
            let g = GLYPHS.iter().find(|g| g.0 == w.id).unwrap_or_else(|| panic!("{}", w.id));
            assert!(blobi_ui::icons::lucide(g.1).is_some(), "{}", g.1);
        }
    }
}
