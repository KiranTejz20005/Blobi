//! Home's own cards: the player, the time, the tasks (`GlanceTiles.tsx`).
use super::lyrics_panel::lyrics_panel;
use super::quick_add::quick_add;
use crate::data::media::{live_position, lyrics, NowPlaying};
use crate::data::planner::Tasks;
use crate::kit::media_controls::media_controls;
use crate::kit::time::{say, Fmt};
use crate::kit::*;
use blobi_ui::ui::*;
use chrono::Timelike;
use serde_json::json;

pub const MEDIA_WIDTH: f32 = 328.0;
/// The player with the song's words beside it.
pub const MEDIA_LYRICS_WIDTH: f32 = 596.0;
pub const TIME_WIDTH: f32 = 160.0;
pub const TASK_WIDTH: f32 = 200.0;

fn lively() -> Trans {
    spring(380.0, 32.0)
}

/// A player's id as a name people know: "Spotify", "Chrome", "Edge".
fn player_name(id: &str) -> String {
    const KNOWN: [(&str, &str); 10] = [
        ("spotify", "Spotify"),
        ("chrome", "Chrome"),
        ("msedge", "Edge"),
        ("firefox", "Firefox"),
        ("brave", "Brave"),
        ("opera", "Opera"),
        ("vlc", "VLC"),
        ("zune", "Media Player"),
        ("music", "Music"),
        ("applemusic", "Apple Music"),
    ];
    let lower = id.to_lowercase();
    if let Some((_, name)) = KNOWN.iter().find(|(key, _)| lower.contains(key)) {
        return name.to_string();
    }
    let bare = id.split('!').next().unwrap_or(id);
    let end = bare.len().saturating_sub(4);
    let bare = if bare.get(end..).is_some_and(|e| e.eq_ignore_ascii_case(".exe")) { &bare[..end] } else { bare };
    let bare = bare.rsplit('.').next().unwrap_or(bare);
    let mut letters = bare.chars();
    letters.next().map_or(String::new(), |c| c.to_uppercase().chain(letters).collect())
}

/// Three bars that dance while music plays and lie flat when paused.
fn bars(cx: &Cx, playing: bool, color: &str) -> Node {
    let calm = cx.calm();
    span("flex h-[9px] items-end gap-[2px]").children([0.9, 1.3, 1.05].into_iter().enumerate().map(|(i, secs)| {
        let bar = span("w-[2px] rounded-full").key(i);
        if calm {
            let height = if playing { 40 + i * 18 } else { 30 };
            return bar.css(format!("background:{color};height:{height}%"));
        }
        let (to, how) = if playing { (pose().height(["35%", "100%", "50%", "35%"]), tween(secs).ease(EASE_IN_OUT).forever().delay(i as f32 * 0.12)) } else { (pose().height("30%"), tween(0.2).ease(EASE_STRONG)) };
        bar.css(format!("background:{color}")).animate(to).transition(how)
    }))
}

/// 63 as "1:03".
fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// A small round button in the corner of the player.
fn corner(label: &'static str, active: bool, face: Node, press_it: impl Fn() + 'static) -> Node {
    button("grid h-[24px] w-[24px] shrink-0 place-items-center rounded-full transition-colors focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-2")
        .class(if active { "bg-white text-black" } else { "bg-white/[0.1] text-white/75 hover:bg-white/[0.18] hover:text-white" })
        .label(label)
        .title(label)
        .pressed(active)
        .while_tap(pose().scale(0.96))
        .transition(press())
        .on_click(move |ev| {
            ev.stop();
            press_it();
        })
        .child(face)
}

fn open_player(cx: &Cx, media: &NowPlaying) -> impl Fn() + Clone + 'static {
    let (app, id) = (cx.app(), media.source_app_id.clone());
    move || app.invoke("media:focus", vec![json!(id)])
}
fn controls(cx: &Cx, media: &NowPlaying) -> Node {
    let app = cx.app();
    media_controls(cx, media.is_playing, move |c| media_key(&app, if c == "playpause" { "play-pause" } else { c }))
}
fn cover(cx: &Cx, media: &NowPlaying) -> Option<Node> {
    let url = media.thumbnail_url.as_deref().filter(|u| !u.is_empty())?;
    Some(img(picture(cx, url), "absolute inset-0 h-full w-full object-cover"))
}

/// The player with the lyrics: art, title, progress and controls on the left, the words on the right.
fn lyrics_media(cx: &Cx, media: &NowPlaying, close: impl Fn() + 'static) -> Node {
    let cx = &cx.scope("LyricsMedia");
    let words = lyrics(cx, media, true);
    let (position, duration) = live_position(cx, media, true);
    let share = if duration > 0.0 { (position / duration).min(1.0) as f32 } else { 0.0 };
    let open = open_player(cx, media);
    let art = open.clone();
    div("flex h-full items-stretch gap-4")
        .key("lyrics")
        .initial(pose().opacity(0).scale(0.97))
        .animate(pose().opacity(1).scale(1))
        .exit(pose().opacity(0).scale(0.97).with(tween(0.12)))
        .transition(body().delay(0.06))
        .child(
            div("flex w-[212px] shrink-0 flex-col justify-between py-0.5")
                .child(
                    div("flex items-center gap-2")
                        .child(
                            button(
                                "relative h-[42px] w-[42px] shrink-0 overflow-hidden rounded-[9px] bg-white/[0.06] focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-2",
                            )
                            .label("Open the player")
                            .title("Open the player")
                            .on_click(move |ev| {
                                ev.stop();
                                art();
                            })
                            .while_tap(pose().scale(0.94))
                            .child(cover(cx, media))
                            .child(span("absolute inset-0 rounded-[9px] shadow-[inset_0_0_0_1px_rgba(255,255,255,0.1)]")),
                        )
                        .child(
                            div("min-w-0 flex-1")
                                .child(scrolling_text(cx, &media.title, "text-[13.5px] font-semibold leading-tight text-white", 28.0, 2.0))
                                .child(span("mt-0.5 block truncate text-[12px] leading-tight text-white/55").child(&media.artist)),
                        )
                        // Both sit with the player, so neither lands on the words. The arrow brings the player forward.
                        .child(corner("Hide lyrics", true, icon_stroke("Mic2", 12.0, 2.2), close))
                        .child(corner("Open the player", false, icon_stroke("ArrowUpRight", 13.0, 2.4), open)),
                )
                .child(
                    div("")
                        .child(
                            span("block h-[4px] overflow-hidden rounded-full bg-white/[0.16]")
                                .child(span("block h-full w-full origin-left rounded-full bg-white/80").no_initial().animate(pose().scale_x(share)).transition(tween(0.25).ease(LINEAR))),
                        )
                        .child(span("mt-1 flex justify-between text-[10.5px] font-medium tabular-nums leading-none text-white/55").child(span("").child(clock(position))).child(span("").child(if duration > 0.0 {
                            format!("-{}", clock(duration - position))
                        } else {
                            String::new()
                        }))),
                )
                .child(div("flex justify-center").child(controls(cx, media))),
        )
        .child(div("w-px shrink-0 self-stretch bg-white/[0.1]"))
        .child(div("relative min-w-0 flex-1").child(lyrics_panel(cx, &words, position)))
}

/// The art fills the tile's height, the words and controls beside it.
fn compact(cx: &Cx, media: &NowPlaying, tint: &str, show: impl Fn() + 'static) -> Node {
    let cx = &cx.scope("compact");
    let open = open_player(cx, media);
    let name = player_name(&media.source_app_id);
    div("flex h-full items-stretch gap-3.5")
        .key("compact")
        .initial(pose().opacity(0).scale(0.97))
        .animate(pose().opacity(1).scale(1))
        .exit(pose().opacity(0).scale(0.97).with(tween(0.12)))
        .transition(body())
        // The art is the way in: tap it and the player comes forward, maximised.
        .child(
            button("group relative aspect-square h-full shrink-0 overflow-hidden rounded-[12px] bg-white/[0.06] focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-2")
                .label("Open the player")
                .title("Open the player")
                .on_click(move |ev| {
                    ev.stop();
                    open();
                })
                .while_tap(pose().scale(0.95))
                .animate(pose().opacity(if media.is_playing { 1.0 } else { 0.7 }))
                .transition(lively())
                .child(cover(cx, media))
                .child(div("absolute inset-0 rounded-[12px] shadow-[inset_0_0_0_1px_rgba(255,255,255,0.1)]"))
                .child(
                    div("absolute inset-0 grid place-items-center bg-black/50 opacity-0 transition-opacity group-hover:opacity-100 group-focus-visible:opacity-100")
                        .child(icon_stroke("Maximize2", 16.0, 2.0).class("text-white")),
                ),
        )
        .child(
            div("flex min-w-0 flex-1 flex-col justify-between py-0.5")
                .child(
                    div("min-w-0")
                        // Where it is playing, and that it is: the source, with the bars.
                        .child(
                            div("mb-1.5 flex items-center gap-1.5")
                                .child(bars(cx, media.is_playing, &format!("rgb({tint})")))
                                .child(span("truncate text-[11px] font-semibold leading-none text-white/55").child(if media.is_playing { name } else { format!("Paused · {name}") }))
                                .child(span("ml-auto").child(corner("Show lyrics", false, icon_stroke("Mic2", 12.0, 2.2), show))),
                        )
                        .child(scrolling_text(cx, &media.title, "text-[17px] font-semibold leading-tight tracking-[-0.01em] text-white", 28.0, 2.0))
                        .child(span("mt-0.5 block truncate text-[13px] leading-tight text-white/50").child(&media.artist)),
                )
                // In line with the words: the buttons' own padding is pulled back so the first icon lines up.
                .child(div("-ml-2 flex justify-start").child(controls(cx, media))),
        )
}

/// Now playing. `tint` is the art's own colour as "r, g, b", so the card glows with the cover.
pub fn media_tile(cx: &Cx, media: &NowPlaying, tint: &str, lyrics: bool, on_lyrics: impl Fn(bool) + Clone + 'static) -> Node {
    let cx = &cx.scope("MediaTile");
    tile(if lyrics { MEDIA_LYRICS_WIDTH } else { MEDIA_WIDTH })
        .tinted(true)
        .glow(Some(format!("radial-gradient(70% 150% at 14% 50%, rgba({tint}, 0.4), rgba({tint}, 0.08) 55%, transparent 78%)")))
        .view(cx, presence(Leave::Pop).skip_first().child(if lyrics { lyrics_media(cx, media, move || on_lyrics(false)) } else { compact(cx, media, tint, move || on_lyrics(true)) }))
}

fn part_of_day(hour: u32) -> &'static str {
    match hour {
        0..5 | 21.. => "night",
        5..12 => "morning",
        12..17 => "afternoon",
        _ => "evening",
    }
}

/// The time, when there is no music to lead with.
pub fn time_tile(cx: &Cx) -> Node {
    let cx = &cx.scope("TimeTile");
    let now = cx.now(Every::Minute);
    tile(TIME_WIDTH).view(
        cx,
        // Stacked and centred: a clock is read, not scanned.
        div("flex h-full flex-col justify-center")
            .child(tile_label("", format!("{} {}", say(&now, Fmt::Weekday), part_of_day(now.hour()))))
            .child(span("mt-2 block text-[32px] font-semibold leading-none tracking-[-0.04em] text-white").child(say(&now, Fmt::Time12)))
            .child(span("mt-2 block text-[11.5px] font-medium leading-none text-white/50").child(say(&now, Fmt::MonthDay))),
    )
}

/// How many open tasks the card lists before it says "N more".
const SHOWN: usize = 3;

/// The next few tasks as rows with a round checkbox. Ticking one fills the circle, strikes the
/// text, and lets the row slide away a beat later, so the list settles rather than jumps.
pub fn task_tile(cx: &Cx, tasks: &Tasks, accent: &str) -> Node {
    let cx = &cx.scope("TaskTile");
    let (adding, ticked) = (cx.state(|| false), cx.state(Vec::<String>::new));
    let all = tasks.all();
    let open: Vec<_> = all.iter().filter(|t| !t.done).collect();
    let is_adding = adding.get();

    let tick = |id: &str| {
        let (ticked, tasks, app, id) = (ticked.clone(), tasks.clone(), cx.app(), id.to_string());
        move |ev: &mut Ev| {
            ev.stop();
            if ticked.with(|t| t.contains(&id)) {
                return;
            }
            ticked.update(|t| t.push(id.clone()));
            let (ticked, tasks, id) = (ticked.clone(), tasks.clone(), id.clone());
            app.after(0.42, move || {
                tasks.toggle(&id);
                ticked.update(|t| t.retain(|x| *x != id));
            });
        }
    };

    let add = adding.clone();
    let head = div("mb-2 flex items-center justify-between")
        .child(
            span("flex items-baseline gap-1.5 leading-none")
                .child(span("text-[12px] font-semibold").css(format!("color:{accent}")).child(if is_adding { "New task" } else { "Tasks" }))
                .child((!is_adding && !open.is_empty()).then(|| span("text-[12px] font-semibold tabular-nums text-white/65").child(open.len().to_string()))),
        )
        .child((!is_adding).then(|| {
            button("-mr-1 grid h-[22px] w-[22px] place-items-center rounded-full text-white/60 transition-colors hover:bg-white/[0.1] hover:text-white focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-1")
                .label("Add a task")
                .while_tap(pose().scale(0.88))
                .on_click(move |ev| {
                    ev.stop();
                    add.set(true);
                })
                .child(icon_stroke("Plus", 13.0, 2.4))
        }));

    let content = if is_adding {
        let adding = adding.clone();
        quick_add(cx, tasks, "mt-1", move || adding.set(false)).key("add")
    } else if open.is_empty() {
        let (glyph, words) = if all.is_empty() { ("Plus", "No tasks yet") } else { ("Check", "All done") };
        div("flex flex-1 flex-col items-center justify-center gap-1.5 pb-2")
            .key("none")
            .initial(pose().opacity(0).scale(0.96))
            .animate(pose().opacity(1).scale(1))
            .child(span("grid h-[26px] w-[26px] place-items-center rounded-full").css(format!("background:{accent}")).child(icon_stroke(glyph, 14.0, 3.0).class("text-black")))
            .child(span("text-[12.5px] font-medium text-white/85").child(words))
    } else {
        div("-mr-1 flex min-h-0 flex-1 flex-col overflow-y-auto pr-1 [scrollbar-width:none]")
            .key("list")
            .child(presence(Leave::Sync).skip_first().children(open.iter().take(SHOWN).map(|task| {
                let done = ticked.with(|t| t.contains(&task.id));
                button(
                    "group/row flex min-h-[26px] min-w-0 shrink-0 items-start gap-2 rounded-[6px] py-[4px] text-left focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-1",
                )
                .key(&task.id)
                .layout()
                .initial(pose().opacity(0).y(6))
                .animate(pose().opacity(1).y(0))
                .exit(pose().opacity(0).x(12).with(tween(0.18)))
                .transition(lively())
                .on_click(tick(&task.id))
                .child(
                    span("mt-[-1px] grid h-[15px] w-[15px] shrink-0 place-items-center rounded-full border-[1.5px] transition-colors duration-150")
                        .class(if done { "" } else { "border-white/30 group-hover/row:border-white/60" })
                        .css(if done { format!("border-color:{accent};background:{accent}") } else { String::new() })
                        .child(done.then(|| span("").initial(pose().opacity(0).scale(0.92)).animate(pose().opacity(1).scale(1)).transition(spring(600.0, 20.0)).child(icon_stroke("Check", 9.0, 3.4).class("text-black")))),
                )
                // Long tasks wrap as a paragraph; ticked, the text is struck through on every line.
                .child(
                    span("min-w-0 break-words text-[12.5px] leading-snug transition-colors duration-200").class(if done { "text-white/55 line-through decoration-white/45" } else { "text-white/90" }).child(&task.label),
                )
            })))
            .child((open.len() > SHOWN).then(|| span("mt-0.5 pl-[23px] text-[11px] font-medium text-white/65").child((open.len() - SHOWN).to_string()).child(" more")))
    };
    tile(TASK_WIDTH).view(cx, div("flex h-full flex-col").child(head).child(content))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_have_names() {
        assert_eq!(
            ["Spotify.exe", "MSEdge", "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic", "foobar2000.exe", "com.squirrel.tidal.TIDAL", "é", ""].map(player_name),
            ["Spotify", "Edge", "Spotify", "Media Player", "Foobar2000", "TIDAL", "É", ""]
        );
    }

    #[test]
    fn a_song_is_timed_in_minutes() {
        assert_eq!([0.0, 59.9, 63.0, 3725.0, -1.0].map(clock), ["0:00", "0:59", "1:03", "62:05", "0:00"]);
    }

    #[test]
    fn a_day_has_parts() {
        assert_eq!([0, 4, 5, 11, 12, 16, 17, 20, 21, 23].map(part_of_day), ["night", "night", "morning", "morning", "afternoon", "afternoon", "evening", "evening", "night", "night"]);
    }
}
