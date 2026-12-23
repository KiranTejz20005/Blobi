//! What is playing: the track, where it is, its lyrics and the colour of its cover.
use super::{read, watched};
use crate::kit::parts_image::picture;
use blobi_ui::gfx::Pixels;
use blobi_ui::ui::Cx;
use serde::Deserialize;
use serde_json::json;

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct NowPlaying {
    pub source_app_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub is_playing: bool,
    pub position: f64,
    pub duration: f64,
    /// A data URL.
    pub thumbnail_url: Option<String>,
}
/// `useNowPlaying`
pub fn now_playing(cx: &Cx) -> Option<NowPlaying> {
    watched::<NowPlaying>(cx, "smtc:get", "smtc:now-playing").get()
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Line {
    /// Seconds.
    pub t: f64,
    pub text: String,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Lyrics {
    pub synced: Option<Vec<Line>>,
    pub plain: Option<Vec<String>>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    Loading,
    None,
    Some(Lyrics),
}

/// Most players report seconds; a few report milliseconds.
fn seconds(value: f64, duration: f64) -> f64 {
    if duration > 36_000.0 {
        value / 1000.0
    } else {
        value
    }
}

/// `activeLyricIndex`: the line being sung.
pub fn active_line(lines: &[Line], position: f64) -> Option<usize> {
    lines.iter().take_while(|l| l.t <= position + 0.2).count().checked_sub(1)
}
/// `syncedLyricLine`: that line, for the bar.
pub fn synced_line(lines: &[Line], position: f64) -> Option<&str> {
    lines.get(active_line(lines, position).unwrap_or(0)).map(|l| l.text.trim()).filter(|t| !t.is_empty())
}

/// `useLyrics`: nothing is looked up before `enabled`, which is the person asking for them.
pub fn lyrics(cx: &Cx, media: &NowPlaying, enabled: bool) -> Found {
    let cx = &cx.scope("lyrics");
    let found = cx.state(|| Found::Loading);
    let turn = cx.state(|| 0u32);
    let m = media.clone();
    cx.effect((enabled, m.artist.clone(), m.title.clone(), m.album.clone()), {
        let (found, app) = (found.clone(), cx.app());
        move || {
            turn.quiet(|t| *t += 1);
            if !enabled {
                return;
            }
            found.set(Found::Loading);
            let now = turn.get();
            app.ask("lyrics:get", vec![json!(m.artist), json!(m.title), json!(m.album), json!(seconds(m.duration, m.duration))], move |v| {
                if turn.get() == now {
                    found.put(read(&v).map_or(Found::None, Found::Some));
                }
            });
        }
    });
    found.get()
}

/// `useLivePosition`: where the track is now, and its length, in seconds. Players report their
/// position only when something changes, so between reports it is carried on by the clock.
pub fn live_position(cx: &Cx, media: &NowPlaying, active: bool) -> (f64, f64) {
    let cx = &cx.scope("position");
    let duration = seconds(media.duration, media.duration);
    let reported = seconds(media.position, media.duration);
    let app = cx.app();
    let key = (reported.to_bits(), media.is_playing, media.title.clone());
    let from = cx.memo(key, |_| app.seconds());
    if active && media.is_playing {
        let app = app.clone();
        cx.scope("ticking").interval((), 0.25, move || app.refresh());
    }
    let position = reported + if media.is_playing { app.seconds() - from } else { 0.0 };
    (if duration > 0.0 { position.min(duration) } else { position }, duration)
}

/// The average colour of a picture, without its near-blacks and near-whites, lifted to sit on
/// black. White when there is nothing to go by.
pub fn average(p: &Pixels) -> [u8; 3] {
    const SIZE: usize = 12;
    let (w, h) = (p.width as usize, p.height as usize);
    let (mut sum, mut n) = ([0u32; 3], 0u32);
    for y in 0..SIZE {
        for x in 0..SIZE {
            // The mean of the pixels under each of the twelve by twelve squares.
            let (x0, x1) = (x * w / SIZE, ((x + 1) * w).div_ceil(SIZE).min(w));
            let (y0, y1) = (y * h / SIZE, ((y + 1) * h).div_ceil(SIZE).min(h));
            let (mut c, mut a, mut k) = ([0u32; 3], 0u32, 0u32);
            for yy in y0..y1 {
                for q in p.data[(yy * w + x0) * 4..(yy * w + x1) * 4].as_chunks::<4>().0 {
                    (0..3).for_each(|i| c[i] += q[2 - i] as u32);
                    a += q[3] as u32;
                    k += 1;
                }
            }
            if k == 0 || a == 0 {
                continue;
            }
            // `getImageData` hands out colours without their alpha.
            let c = c.map(|v| (v * 255 / a).min(255));
            let (max, min) = (c.into_iter().max().unwrap_or(0), c.into_iter().min().unwrap_or(0));
            if max >= 28 && min <= 232 {
                (0..3).for_each(|i| sum[i] += c[i]);
                n += 1;
            }
        }
    }
    if n == 0 {
        [255; 3]
    } else {
        sum.map(|v| ((v as f32 / n as f32).round() as u32 + 40).min(255) as u8)
    }
}
/// `useDominantColor`: "r, g, b", ready for `rgba()`.
pub fn dominant_color(cx: &Cx, url: Option<&str>) -> String {
    let cx = &cx.scope("tint");
    let [r, g, b] = cx.memo(url.map(String::from), |u| u.as_deref().and_then(|u| picture(cx, u)).map_or([255; 3], |i| average(i.pixels())));
    format!("{r}, {g}, {b}")
}

/// `simpleMediaTitle`: players often send long titles with bars in them; the first part will do.
pub fn simple_title(title: &str, artist: &str) -> String {
    let first = |s: &str| s.trim().split(['|', '｜']).next().map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    first(title).or_else(|| first(artist)).or_else(|| Some(artist.trim().to_string()).filter(|a| !a.is_empty())).unwrap_or_else(|| "Playing".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lyrics_follow_the_song() {
        let lines: Vec<Line> = [(1.0, "one"), (3.0, " "), (5.0, "three")].map(|(t, s)| Line { t, text: s.into() }).into();
        assert_eq!(active_line(&lines, 0.0), None);
        assert_eq!(synced_line(&lines, 0.0), Some("one"));
        assert_eq!(active_line(&lines, 2.8), Some(1));
        assert_eq!(synced_line(&lines, 3.5), None);
        assert_eq!(synced_line(&lines, 99.0), Some("three"));
    }

    #[test]
    fn titles_lose_what_follows_a_bar() {
        assert_eq!(simple_title("Song | Official Video | 4K", "Band"), "Song");
        assert_eq!(simple_title(" | x", "Band ｜ Topic"), "Band");
        assert_eq!(simple_title("", ""), "Playing");
    }

    #[test]
    fn a_tint_leaves_out_black_and_white() {
        let fill = |f: &dyn Fn(usize) -> [u8; 4]| Pixels { width: 24, height: 24, data: (0..576).flat_map(f).collect() };
        assert_eq!(average(&fill(&|_| [30, 60, 90, 255])), [130, 100, 70]);
        assert_eq!(average(&fill(&|_| [0, 0, 0, 255])), [255; 3]);
        assert_eq!(average(&fill(&|i| if i < 288 { [255; 4] } else { [30, 60, 90, 255] })), [130, 100, 70]);
    }
}
