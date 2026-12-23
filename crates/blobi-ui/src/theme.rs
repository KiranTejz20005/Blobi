//! Design tokens: the eight themes, the type scale, and the radii and spacing every surface shares.
use crate::css::Vars;
use crate::geom::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThemeId {
    AppleDark,
    Mocha,
    Macchiato,
    Latte,
    TokyoNight,
    Nord,
    Dracula,
    RosePine,
}

/// System colours. A colour means one thing everywhere: green is on or charging, red is low or destructive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub blue: Color,
    pub green: Color,
    pub red: Color,
    pub orange: Color,
    pub yellow: Color,
    pub purple: Color,
    pub teal: Color,
    pub pink: Color,
    pub indigo: Color,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub id: ThemeId,
    /// The value stored in settings.
    pub key: &'static str,
    pub name: &'static str,
    pub family: &'static str,
    pub light: bool,
    pub notch: Color,
    pub ear: Color,
    pub card: Color,
    pub card_hover: Color,
    pub card_tint: Color,
    pub card_tint_hover: Color,
    pub border: Color,
    pub text: Color,
    pub text2: Color,
    pub dock_active: Color,
    pub dock_active_text: Color,
    pub c: Palette,
}

impl Theme {
    /// The theme stored under `key`; anything unknown is Apple Dark.
    pub fn by_key(key: &str) -> &'static Theme {
        THEMES.iter().find(|t| t.key == key).unwrap_or(&THEMES[0])
    }

    /// The layer to lay on a card for a control: light on dark themes, dark on light ones.
    pub fn overlay(&self, a: f32) -> Color {
        if self.light {
            Color::black(a)
        } else {
            Color::white(a)
        }
    }

    /// Red dark enough to put white text on.
    pub fn red_fill(&self) -> Color {
        if self.id == ThemeId::AppleDark {
            Color::hex(0xd70015)
        } else {
            self.c.red.mix(Color::BLACK, 0.22)
        }
    }

    /// The stylesheet's variables under this theme.
    pub fn vars(&self) -> Vars {
        let mut v = Vars::root();
        for (name, color) in [
            ("--notch-bg", self.notch),
            ("--notch-ear", self.ear),
            ("--card-bg", self.card),
            ("--card-hover", self.card_hover),
            ("--card-bg-tint", self.card_tint),
            ("--card-hover-tint", self.card_tint_hover),
            ("--card-border", self.border),
            ("--text-primary", self.text),
            ("--text-secondary", self.text2),
            ("--dock-active-bg", self.dock_active),
            ("--dock-active-text", self.dock_active_text),
            ("--color-ios-blue", self.c.blue),
            ("--color-ios-green", self.c.green),
            ("--color-ios-red", self.c.red),
            ("--color-ios-red-fill", self.red_fill()),
            ("--color-ios-orange", self.c.orange),
            ("--color-ios-yellow", self.c.yellow),
            ("--color-ios-purple", self.c.purple),
            ("--color-ios-teal", self.c.teal),
            ("--color-ios-pink", self.c.pink),
            ("--color-ios-indigo", self.c.indigo),
        ] {
            v.set(name, color.css());
        }
        v
    }

    /// Black or white, whichever reads better on `fill`.
    pub fn on(fill: Color) -> Color {
        if fill.contrast(Color::WHITE) >= fill.contrast(Color::BLACK) {
            Color::WHITE
        } else {
            Color::BLACK
        }
    }
}

const fn a(hex: u32, alpha: f32) -> Color {
    Color::hex(hex).alpha(alpha)
}
const fn h(hex: u32) -> Color {
    Color::hex(hex)
}
/// blue, green, red, orange, yellow, purple, teal, pink, indigo
const fn p(v: [u32; 9]) -> Palette {
    Palette { blue: h(v[0]), green: h(v[1]), red: h(v[2]), orange: h(v[3]), yellow: h(v[4]), purple: h(v[5]), teal: h(v[6]), pink: h(v[7]), indigo: h(v[8]) }
}

pub static THEMES: [Theme; 8] = [
    Theme {
        id: ThemeId::AppleDark,
        key: "apple-dark",
        name: "Apple Dark",
        family: "Apple",
        light: false,
        notch: h(0x000000),
        ear: h(0x000000),
        card: h(0x18181a),
        card_hover: h(0x212123),
        card_tint: h(0x1c1c1e),
        card_tint_hover: h(0x252527),
        border: a(0xffffff, 0.08),
        text: h(0xffffff),
        text2: a(0xffffff, 0.65),
        dock_active: h(0xffffff),
        dock_active_text: h(0x000000),
        c: p([0x0a84ff, 0x34c759, 0xff453a, 0xff9500, 0xffd60a, 0xbf5af2, 0x64d2ff, 0xff375f, 0x5e5ce6]),
    },
    Theme {
        id: ThemeId::Mocha,
        key: "catppuccin-mocha",
        name: "Mocha",
        family: "Catppuccin",
        light: false,
        notch: h(0x181825),
        ear: h(0x11111b),
        card: h(0x1e1e2e),
        card_hover: h(0x313244),
        card_tint: h(0x252538),
        card_tint_hover: h(0x383a52),
        border: a(0xcdd6f4, 0.1),
        text: h(0xcdd6f4),
        text2: h(0xa6adc8),
        dock_active: h(0x89b4fa),
        dock_active_text: h(0x11111b),
        c: p([0x89b4fa, 0xa6e3a1, 0xf38ba8, 0xfab387, 0xf9e2af, 0xcba6f7, 0x94e2d5, 0xf5c2e7, 0xb4befe]),
    },
    Theme {
        id: ThemeId::Macchiato,
        key: "catppuccin-macchiato",
        name: "Macchiato",
        family: "Catppuccin",
        light: false,
        notch: h(0x1e2030),
        ear: h(0x181926),
        card: h(0x24273a),
        card_hover: h(0x363a4f),
        card_tint: h(0x2b2f44),
        card_tint_hover: h(0x40445e),
        border: a(0xcad3f5, 0.1),
        text: h(0xcad3f5),
        text2: h(0xa5adcb),
        dock_active: h(0x8aadf4),
        dock_active_text: h(0x181926),
        c: p([0x8aadf4, 0xa6da95, 0xed8796, 0xf5a97f, 0xeed49f, 0xc6a0f6, 0x8bd5ca, 0xf5bde6, 0xb7bdf8]),
    },
    Theme {
        id: ThemeId::Latte,
        key: "catppuccin-latte",
        name: "Latte",
        family: "Catppuccin",
        light: true,
        notch: h(0xe6e9ef),
        ear: h(0xdce0e8),
        card: h(0xeff1f5),
        card_hover: h(0xe2e5ec),
        card_tint: h(0xe8ecf4),
        card_tint_hover: h(0xdbe0ea),
        border: a(0x4c4f69, 0.12),
        text: h(0x4c4f69),
        text2: h(0x6c6f85),
        dock_active: h(0x1e66f5),
        dock_active_text: h(0xffffff),
        c: p([0x1e66f5, 0x40a02b, 0xd20f39, 0xfe640b, 0xdf8e1d, 0x8839ef, 0x179299, 0xea76cb, 0x7287fd]),
    },
    Theme {
        id: ThemeId::TokyoNight,
        key: "tokyo-night",
        name: "Tokyo Night",
        family: "Tokyo Night",
        light: false,
        notch: h(0x16161e),
        ear: h(0x13141c),
        card: h(0x1a1b26),
        card_hover: h(0x24283b),
        card_tint: h(0x202334),
        card_tint_hover: h(0x2a3048),
        border: a(0x7aa2f7, 0.12),
        text: h(0xc0caf5),
        text2: h(0x9aa5ce),
        dock_active: h(0x7aa2f7),
        dock_active_text: h(0x16161e),
        c: p([0x7aa2f7, 0x9ece6a, 0xf7768e, 0xff9e64, 0xe0af68, 0xbb9af7, 0x7dcfff, 0xff007c, 0x7dcfff]),
    },
    Theme {
        id: ThemeId::Nord,
        key: "nord",
        name: "Nord",
        family: "Nord",
        light: false,
        notch: h(0x242933),
        ear: h(0x1f232a),
        card: h(0x2e3440),
        card_hover: h(0x3b4252),
        card_tint: h(0x343b48),
        card_tint_hover: h(0x434c5e),
        border: a(0xd8dee9, 0.1),
        text: h(0xeceff4),
        text2: h(0xd8dee9),
        dock_active: h(0x88c0d0),
        dock_active_text: h(0x242933),
        c: p([0x88c0d0, 0xa3be8c, 0xbf616a, 0xd08770, 0xebcb8b, 0xb48ead, 0x8fbcbb, 0xb48ead, 0x5e81ac]),
    },
    Theme {
        id: ThemeId::Dracula,
        key: "dracula",
        name: "Dracula",
        family: "Dracula",
        light: false,
        notch: h(0x21222c),
        ear: h(0x191a21),
        card: h(0x282a36),
        card_hover: h(0x383a59),
        card_tint: h(0x303342),
        card_tint_hover: h(0x44475a),
        border: a(0xbd93f9, 0.15),
        text: h(0xf8f8f2),
        text2: h(0xbfbfbf),
        dock_active: h(0xbd93f9),
        dock_active_text: h(0x21222c),
        c: p([0x6272a4, 0x50fa7b, 0xff5555, 0xffb86c, 0xf1fa8c, 0xbd93f9, 0x8be9fd, 0xff79c6, 0xbd93f9]),
    },
    Theme {
        id: ThemeId::RosePine,
        key: "rose-pine",
        name: "Rosé Pine",
        family: "Rosé Pine",
        light: false,
        notch: h(0x15131e),
        ear: h(0x100e17),
        card: h(0x191724),
        card_hover: h(0x26233a),
        card_tint: h(0x211e2f),
        card_tint_hover: h(0x2f2b47),
        border: a(0xebbcba, 0.12),
        text: h(0xe0def4),
        text2: h(0x908caa),
        dock_active: h(0xebbcba),
        dock_active_text: h(0x15131e),
        c: p([0x31748f, 0x9ccfd8, 0xeb6f92, 0xf6c177, 0xf6c177, 0xc4a7e7, 0x56949f, 0xebbcba, 0xc4a7e7]),
    },
];

/// Size, weight, leading and tracking move together: hierarchy comes from all four.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    pub weight: u16,
    /// Line height as a multiple of the size.
    pub leading: f32,
    /// Letter spacing in ems.
    pub tracking: f32,
    pub mono: bool,
}

impl TextStyle {
    const fn new(size: f32, weight: u16, leading: f32, tracking: f32) -> TextStyle {
        TextStyle { size, weight, leading, tracking, mono: false }
    }
    pub const fn weight(self, weight: u16) -> TextStyle {
        TextStyle { weight, ..self }
    }
    pub const fn size(self, size: f32) -> TextStyle {
        TextStyle { size, ..self }
    }
    pub const fn mono(self) -> TextStyle {
        TextStyle { mono: true, ..self }
    }
}

/// The type scale.
pub mod ty {
    use super::TextStyle;
    /// A big reading: the clock, a temperature, a timer.
    pub const DISPLAY: TextStyle = TextStyle::new(34.0, 600, 1.0, -0.032);
    pub const HEADLINE: TextStyle = TextStyle::new(22.0, 600, 1.1, -0.032);
    pub const TITLE: TextStyle = TextStyle::new(15.0, 600, 1.2, -0.018);
    pub const BODY: TextStyle = TextStyle::new(13.0, 450, 1.4, -0.006);
    pub const CALLOUT: TextStyle = TextStyle::new(12.0, 500, 1.3, 0.0);
    pub const CAPTION: TextStyle = TextStyle::new(11.0, 500, 1.3, 0.004);
    /// The closed bar.
    pub const BAR: TextStyle = TextStyle::new(12.0, 600, 1.0, -0.006);
    pub const BAR2: TextStyle = TextStyle::new(10.5, 500, 1.0, 0.004);
    pub const EYEBROW: TextStyle = TextStyle::new(10.0, 600, 1.2, 0.07);
}

pub mod metric {
    pub const RADIUS_CARD: f32 = 20.0;
    pub const RADIUS_CONTROL: f32 = 10.0;
    pub const RADIUS_CHIP: f32 = 8.0;
    pub const RADIUS_CLOSED: f32 = 15.0;
    /// The card's radius plus the notch's padding, so the two curves run parallel.
    pub const RADIUS_OPEN: f32 = RADIUS_CARD + PAD + 4.0;
    pub const PAD: f32 = 12.0;
    /// Padding inside a card.
    pub const CARD_PAD: f32 = 14.0;
    /// The widget grid's unit, the gap between cards, and a glance card's height.
    pub const UNIT: f32 = 63.0;
    pub const GAP: f32 = 10.0;
    pub const TILE: f32 = 136.0;
    /// Pixels across `n` grid units, gaps included.
    pub const fn span(n: u32) -> f32 {
        n as f32 * UNIT + (n as f32 - 1.0) * GAP
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_theme_falls_back() {
        assert_eq!(Theme::by_key("nord").id, ThemeId::Nord);
        assert_eq!(Theme::by_key("gone").id, ThemeId::AppleDark);
    }

    #[test]
    fn spans_match_the_original_grid() {
        assert_eq!(metric::span(2), 136.0);
        assert_eq!(metric::span(4), 282.0);
        assert_eq!(metric::span(2), metric::TILE);
        assert_eq!(metric::RADIUS_OPEN, 36.0);
    }

    #[test]
    fn text_is_readable_on_cards_in_every_theme() {
        for t in &THEMES {
            let main = t.text.over(t.card).contrast(t.card);
            let second = t.text2.over(t.card).contrast(t.card);
            assert!(main >= 4.5, "{}: text {main:.2}", t.name);
            // Latte's secondary text is 4.37 in the original design, which this UI matches exactly.
            let floor = if t.id == ThemeId::Latte { 4.3 } else { 4.5 };
            assert!(second >= floor, "{}: secondary text {second:.2}", t.name);
        }
    }

    #[test]
    fn white_reads_on_the_destructive_fill() {
        let t = Theme::by_key("apple-dark");
        assert!(t.red_fill().contrast(Color::WHITE) >= 4.5);
        assert_eq!(Theme::on(Color::hex(0xffd60a)), Color::BLACK);
    }
}
