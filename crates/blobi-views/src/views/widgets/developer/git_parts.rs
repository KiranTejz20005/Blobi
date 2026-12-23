//! What the three GitHub widgets share, so they sit on one grid: the header (a 20px mark, a title,
//! whatever trails it), the pills, the contribution heatmap and the "needs setting up" state. Each
//! is drawn inside a tile that has its 14px of padding already.
use crate::data::feeds::{heatmap_cells, GitHubDay};
use crate::kit::time::{at_wall, say, Fmt};
use blobi_ui::ui::*;
use chrono::NaiveDate;
use serde_json::json;
use std::rc::Rc;

fn level_color(level: u32) -> &'static str {
    match level {
        1 => "#0e4429",
        2 => "#006d32",
        3 => "#26a641",
        4 => "#30d158",
        _ => "rgba(255, 255, 255, 0.09)",
    }
}

const MARK: &str = "M12 0C5.37 0 0 5.37 0 12c0 5.31 3.435 9.795 8.205 11.385.6.105.825-.255.825-.57 0-.285-.015-1.23-.015-2.235-3.015.555-3.795-.735-4.035-1.41-.135-.345-.72-1.41-1.23-1.695-.42-.225-1.02-.78-.015-.795.945-.015 1.62.87 1.845 1.23 1.08 1.815 2.805 1.305 3.495.99.105-.78.42-1.305.765-1.605-2.67-.3-5.46-1.335-5.46-5.925 0-1.305.465-2.385 1.23-3.225-.12-.3-.54-1.53.12-3.18 0 0 1.005-.315 3.3 1.23.96-.27 1.98-.405 3-.405s2.04.135 3 .405c2.295-1.56 3.3-1.23 3.3-1.23.66 1.65.24 2.88.12 3.18.765.84 1.23 1.905 1.23 3.225 0 4.605-2.805 5.625-5.475 5.925.435.375.81 1.095.81 2.22 0 1.605-.015 2.895-.015 3.3 0 .315.225.69.825.57A12.02 12.02 0 0024 12c0-6.63-5.37-12-12-12z";

pub fn git_mark() -> Node {
    svg("h-3 w-3 fill-current text-white").view(0.0, 0.0, 24.0, 24.0).child(shape::path().attr("d", MARK))
}

pub fn open_github(app: &App, url: &str) {
    app.invoke("github:open-url", vec![json!(url)]);
}

/// "Jan 5", for a day on the heatmap.
pub fn day_label(day: &GitHubDay) -> String {
    NaiveDate::parse_from_str(&day.date, "%Y-%m-%d").ok().and_then(|d| d.and_hms_opt(12, 0, 0)).map_or_else(|| day.date.clone(), |noon| say(&at_wall(noon), Fmt::MonthShortDay))
}

type Press = Rc<dyn Fn()>;

/// The title row: always 20px tall, so a widget's first line sits at the same height in every size.
pub struct Header {
    icon: Node,
    title: String,
    tint: &'static str,
    subtitle: Option<String>,
    press: Option<Press>,
}
pub fn git_header(icon: Node, title: impl Into<String>) -> Header {
    Header { icon, title: title.into(), tint: "bg-white/[0.08]", subtitle: None, press: None }
}
impl Header {
    pub fn tint(self, tint: &'static str) -> Header {
        Header { tint, ..self }
    }
    pub fn subtitle(self, subtitle: Option<String>) -> Header {
        Header { subtitle, ..self }
    }
    pub fn on_click(self, press: Option<impl Fn() + 'static>) -> Header {
        Header { press: press.map(|p| Rc::new(p) as Press), ..self }
    }
    pub fn view(self, trailing: Option<Node>) -> Node {
        let lead = match self.press {
            Some(press) => button("flex min-w-0 items-center gap-1.5 rounded-[6px] text-left outline-none focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-2")
                .on_click(move |_| press()),
            None => div("flex min-w-0 items-center gap-1.5"),
        };
        div("flex h-5 shrink-0 items-center justify-between gap-2")
            .child(
                lead.child(span(format!("grid h-5 w-5 shrink-0 place-items-center rounded-[6px] {}", self.tint)).child(self.icon))
                    .child(span("t-body truncate !font-semibold !leading-none text-white/95").child(self.title))
                    .child(self.subtitle.map(|s| span("t-caption min-w-0 truncate !leading-none").child(s))),
            )
            .child(trailing.map(|t| div("flex shrink-0 items-center gap-1.5").child(t)))
    }
}

/// A small rounded count or state: 18px tall, 11px type (nothing smaller is legible at a glance).
pub fn git_pill(tone: PillTone) -> Node {
    span(format!("inline-flex h-[18px] shrink-0 items-center gap-1 rounded-full px-2 text-[11px] font-semibold leading-none tabular-nums  {}", tone.class()))
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PillTone {
    Blue,
    Purple,
    Orange,
    Gray,
}
impl PillTone {
    fn class(self) -> &'static str {
        match self {
            PillTone::Blue => "bg-ios-blue/15 text-ios-blue",
            PillTone::Purple => "bg-ios-purple/15 text-ios-purple",
            PillTone::Orange => "bg-ios-orange/15 text-ios-orange",
            PillTone::Gray => "bg-white/[0.09] text-white/80",
        }
    }
}

pub struct Grid {
    pub weeks: u32,
    pub cell: f32,
    pub gap: f32,
    /// Opens the columns a hair so that the grid is this wide.
    pub spread: Option<f32>,
}

/// The contribution grid: seven rows, one for each weekday, the last day in the last column. Cells
/// are squares of one size with one gap both ways, so rows and columns line up with each other and
/// with the edges of the box around them. `hovered` is set to the day under the pointer.
pub fn heatmap(cx: &Cx, days: &Rc<[GitHubDay]>, grid: Grid, hovered: &State<Option<GitHubDay>>) -> Node {
    let cx = &cx.scope("Heatmap");
    let Grid { weeks, cell, gap, spread } = grid;
    let cells = cx.memo((days.clone(), weeks), |(days, weeks)| {
        let cells = heatmap_cells(days, *weeks).into_iter().map(|c| {
            let title = format!("{}: {} {}", day_label(&c.day), c.day.count, if c.day.count == 1 { "contribution" } else { "contributions" });
            (c, title)
        });
        cells.collect::<Rc<[_]>>()
    });
    let total: u32 = cells.iter().map(|c| c.0.day.count).sum();
    // `justify-content: space-between`, which Chrome works out in 64ths of a pixel, rounded down.
    let open = spread.map_or(0.0, |width| {
        let gaps = (weeks.max(2) - 1) as f32;
        (((width - weeks as f32 * cell - gaps * gap) / gaps).max(0.0) * 64.0).floor() / 64.0
    });
    let out = hovered.clone();
    div("grid shrink-0")
        .label(format!("{total} contributions in the last {weeks} weeks"))
        .css(format!("grid-template-columns:repeat({weeks}, {cell}px);grid-template-rows:repeat(7, {cell}px);row-gap:{gap}px;column-gap:{}px", gap + open))
        .on_leave(move |_| out.set(None))
        .children(cells.iter().map(|(c, title)| {
            let (over, day) = (hovered.clone(), c.day.clone());
            span("hover:outline hover:outline-1 hover:outline-white/70").key(&c.day.date).title(title.clone()).on_enter(move |_| over.set(Some(day.clone()))).css(format!(
                "grid-column:{};grid-row:{};background:{};border-radius:{}px",
                c.col + 1,
                c.row + 1,
                level_color(c.day.level),
                (cell * 0.22).max(1.5)
            ))
        }))
}

/// "Less ▪▪▪▪▪ More".
pub fn heat_legend() -> Node {
    div("t-caption flex items-center gap-1.5 !leading-none")
        .child(span("").child("Less"))
        .child(span("flex items-center gap-[3px]").children((0..5).map(|level| span("h-[8px] w-[8px] rounded-[2px]").key(level).css(format!("background:{}", level_color(level))))))
        .child(span("").child("More"))
}

/// The widget is waiting for its first answer.
pub fn git_busy(icon: Node, title: &str, what: &str) -> Node {
    div("flex h-full flex-col").child(git_header(icon, title).view(None)).child(p("t-callout mt-auto !font-normal leading-snug text-white/60").child(what))
}

/// The widget has nothing real to show yet: say why, and offer the one thing to do about it.
pub fn git_needs(cx: &Cx, icon: Node, title: &str, what: &str) -> Node {
    let app = cx.app();
    div("flex h-full flex-col").child(git_header(icon, title).view(None)).child(p("t-callout mt-auto !font-normal leading-snug text-white/75").child(what)).child(
        button("t-callout mt-2 h-[26px] self-start rounded-full bg-white/[0.1] px-3 !font-medium text-white outline-none transition-colors hover:bg-white/[0.16] focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-2")
            .on_click(move |_| app.invoke("settings:open", Vec::new()))
            .child("Open Settings"),
    )
}
