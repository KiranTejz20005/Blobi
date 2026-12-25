//! The sections of Settings (`renderer/components/settings/nav.tsx`).
use crate::kit::dock_icons::{dock_icon, Glyph};
use blobi_ui::ui::*;

/// The blocks of settings; a section shows one or more of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Account,
    Usage,
    Glance,
    Widgets,
    Companion,
    Phone,
    Closed,
    Files,
    Apps,
    Tabs,
    Look,
    General,
}

#[derive(Clone, Copy)]
enum Sign {
    Dock(Glyph),
    Lucide(&'static str),
}

pub struct Section {
    pub id: &'static str,
    pub label: &'static str,
    pub blurb: &'static str,
    pub tint: &'static str,
    sign: Sign,
    /// Each with its title, and whether it stays folded until opened, so the page opens on what
    /// most people change.
    pub parts: &'static [(Part, &'static str, bool)],
}
impl Section {
    pub fn icon(&self, size: f32) -> Node {
        match self.sign {
            Sign::Dock(g) => dock_icon(g, size, true),
            Sign::Lucide(name) => icon_stroke(name, size, 2.4),
        }
    }
}

pub static SECTIONS: [Section; 8] = [
    Section {
        id: "account",
        label: "About",
        blurb: "Open source, local-first, and how to contribute.",
        tint: "bg-gradient-to-tr from-[#0A84FF] to-[#5E5CE6] text-white shadow-[0_2px_8px_rgba(10,132,255,0.3)]",
        sign: Sign::Lucide("Info"),
        parts: &[(Part::Account, "", false)],
    },
    Section {
        id: "notch",
        label: "Home",
        blurb: "What shows on Home, on the closed notch and on Files.",
        tint: "bg-gradient-to-tr from-[#0A84FF] to-[#5AC8FA] text-white shadow-[0_2px_8px_rgba(10,132,255,0.35)]",
        sign: Sign::Dock(Glyph::Home),
        parts: &[(Part::Glance, "Cards", false), (Part::Closed, "Closed notch", false), (Part::Files, "Files & screenshots", true)],
    },
    Section {
        id: "widgets",
        label: "Widgets",
        blurb: "Pick what lives on Home, and in what order.",
        tint: "bg-gradient-to-tr from-[#5E5CE6] to-[#7D7AFF] text-white shadow-[0_2px_8px_rgba(94,92,230,0.35)]",
        sign: Sign::Dock(Glyph::Widgets),
        parts: &[(Part::Widgets, "", false)],
    },
    Section {
        id: "companion",
        label: "Companion",
        blurb: "The little friend that lives in your notch.",
        tint: "bg-gradient-to-tr from-[#34C759] to-[#30D158] text-white shadow-[0_2px_8px_rgba(52,199,89,0.35)]",
        sign: Sign::Dock(Glyph::Companion),
        parts: &[(Part::Companion, "", false)],
    },
    Section {
        id: "phone",
        label: "Phone Remote",
        blurb: "Approve terminal permissions from your mobile browser.",
        tint: "bg-gradient-to-tr from-[#30B0C7] to-[#00C7BE] text-white shadow-[0_2px_8px_rgba(48,176,199,0.35)]",
        sign: Sign::Lucide("Smartphone"),
        parts: &[(Part::Phone, "", false)],
    },
    Section {
        id: "layout",
        label: "Look",
        blurb: "How the notch looks, and where it sits.",
        tint: "bg-gradient-to-tr from-[#BF5AF2] to-[#DA8FFF] text-white shadow-[0_2px_8px_rgba(191,90,242,0.35)]",
        sign: Sign::Dock(Glyph::Look),
        parts: &[(Part::Look, "", false), (Part::Tabs, "Tabs", true), (Part::Apps, "Apps bar", true)],
    },
    Section {
        id: "usage",
        label: "Screen time",
        blurb: "How long you used this PC, and which apps.",
        tint: "bg-gradient-to-tr from-[#64D2FF] to-[#5E5CE6] text-white shadow-[0_2px_8px_rgba(100,210,255,0.35)]",
        sign: Sign::Dock(Glyph::Hourglass),
        parts: &[(Part::Usage, "", false)],
    },
    Section {
        id: "general",
        label: "General",
        blurb: "Startup, shortcuts, updates and your layout.",
        tint: "bg-gradient-to-tr from-[#8E8E93] to-[#AEAEB2] text-white shadow-[0_2px_8px_rgba(142,142,147,0.35)]",
        sign: Sign::Dock(Glyph::Settings),
        parts: &[(Part::General, "", false)],
    },
];

/// The section called `id`; Home when there is none.
pub fn section(id: &str) -> &'static Section {
    SECTIONS.iter().find(|s| s.id == id).unwrap_or(&SECTIONS[1])
}
