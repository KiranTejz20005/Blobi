//! Port of `main/ipc/lyrics.ts`: `lyrics:get` via LRCLIB (lrclib.net), with a session cache.

use blobi_core::{json, Value};
use parking_lot::Mutex;
use serde_json::Map;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(6);
const USER_AGENT: &str = "Blobi (https://github.com/KiranTejz20005/NotchForYou)";
/// Bound for the session cache (the TS map was unbounded).
const CACHE_CAP: usize = 256;

#[derive(Debug, Clone, PartialEq)]
pub struct Lyrics {
    pub synced: Option<Vec<(f64, String)>>,
    pub plain: Option<Vec<String>>,
}

impl Lyrics {
    pub fn to_json(&self) -> Value {
        json!({
            "synced": self.synced.as_ref().map(|s| s.iter().map(|(t, text)| json!({"t": t, "text": text})).collect::<Vec<_>>()),
            "plain": self.plain,
        })
    }
}

/// Content of a `[..]` that is `mm:ss(.fff)?`, as seconds.
fn stamp(content: &str) -> Option<f64> {
    let (m, s) = content.split_once(':')?;
    let digits = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit());
    let (whole, frac) = match s.split_once('.') {
        Some((w, f)) => (w, Some(f)),
        None => (s, None),
    };
    if !digits(m) || !digits(whole) || frac.is_some_and(|f| !digits(f)) {
        return None;
    }
    Some(m.parse::<f64>().ok()? * 60.0 + s.parse::<f64>().ok()?)
}

/// `"[01:23.45] words"` lines (a line may carry several stamps) into timed lines.
pub fn parse_synced(lrc: &str) -> Vec<(f64, String)> {
    let mut out: Vec<(f64, String)> = Vec::new();
    for raw in lrc.split('\n') {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        // text: drop every `[...]`
        let mut text = String::new();
        let mut rest = raw;
        while let Some(i) = rest.find('[') {
            match rest[i..].find(']') {
                Some(j) => {
                    text.push_str(&rest[..i]);
                    rest = &rest[i + j + 1..];
                }
                None => break,
            }
        }
        text.push_str(rest);
        let text = text.trim().to_string();
        if text.is_empty() {
            continue;
        }
        for (i, _) in raw.match_indices('[') {
            if let Some(j) = raw[i + 1..].find(']') {
                if let Some(t) = stamp(&raw[i + 1..i + 1 + j]) {
                    out.push((t, text.clone()));
                }
            }
        }
    }
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    out
}

fn truthy_str<'a>(r: &'a Map<String, Value>, k: &str) -> Option<&'a str> {
    r.get(k).and_then(Value::as_str).filter(|s| !s.is_empty())
}

pub fn to_lyrics(record: Option<&Value>) -> Option<Lyrics> {
    let r = record?.as_object()?;
    let synced = truthy_str(r, "syncedLyrics")
        .map(parse_synced)
        .unwrap_or_default();
    let plain: Vec<String> = truthy_str(r, "plainLyrics")
        .map(|p| {
            p.split('\n')
                .map(|l| l.strip_suffix('\r').unwrap_or(l).trim().to_string())
                .collect()
        })
        .unwrap_or_default();
    let has_plain = plain.iter().any(|l| !l.is_empty());
    if synced.is_empty() && !has_plain {
        return None;
    }
    Some(Lyrics {
        synced: (!synced.is_empty()).then_some(synced),
        plain: has_plain.then_some(plain),
    })
}

/// `"Song (feat. X) - Remastered 2011"` is `"Song"` to a lyrics database.
pub fn bare(title: &str) -> String {
    // 1. /\s*[([].*?[)\]]/g
    let chars: Vec<char> = title.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if matches!(chars[i], '(' | '[') {
            let close = chars[i + 1..]
                .iter()
                .take_while(|c| **c != '\n')
                .position(|c| matches!(c, ')' | ']'));
            if let Some(p) = close {
                while out.ends_with(char::is_whitespace) {
                    out.pop();
                }
                i += p + 2;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    // 2. /\s+-\s+.*$/ (`.` excludes newlines)
    let b: Vec<(usize, char)> = out.char_indices().collect();
    let mut cut = None;
    let mut k = 0;
    while k < b.len() {
        if b[k].1.is_whitespace() {
            let mut j = k;
            while j < b.len() && b[j].1.is_whitespace() {
                j += 1;
            }
            if j < b.len() && b[j].1 == '-' {
                let mut m = j + 1;
                while m < b.len() && b[m].1.is_whitespace() {
                    m += 1;
                }
                let sep_end = b.get(m).map_or(out.len(), |x| x.0);
                if m > j + 1 && !out[sep_end..].contains('\n') {
                    cut = Some(b[k].0);
                    break;
                }
            }
            k = j;
        } else {
            k += 1;
        }
    }
    if let Some(c) = cut {
        out.truncate(c);
    }
    let out = out.trim();
    if out.is_empty() {
        title.to_string()
    } else {
        out.to_string()
    }
}

fn cache() -> &'static Mutex<HashMap<String, Option<Lyrics>>> {
    static C: OnceLock<Mutex<HashMap<String, Option<Lyrics>>>> = OnceLock::new();
    C.get_or_init(Default::default)
}

fn client() -> Result<&'static reqwest::Client, String> {
    static C: OnceLock<reqwest::Client> = OnceLock::new();
    if let Some(c) = C.get() {
        return Ok(c);
    }
    let c = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(TIMEOUT)
        .build()
        .map_err(|e| e.to_string())?;
    Ok(C.get_or_init(|| c))
}

async fn get_json(url: &str, query: &[(&str, String)]) -> Result<(u16, Option<Value>), String> {
    let resp = client()?
        .get(url)
        .query(query)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let status = resp.status();
    if !status.is_success() {
        return Ok((status.as_u16(), None));
    }
    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    let body = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    Ok((status.as_u16(), Some(body)))
}

/// Cache key + normalised length from the raw IPC arguments; `None` = answer null.
fn plan(args: &[Value]) -> Option<(String, String, String, i64, String)> {
    let artist = args.first()?.as_str()?.to_string();
    let title = args.get(1)?.as_str()?.to_string();
    if title.trim().is_empty() {
        return None;
    }
    let length = args
        .get(3)
        .and_then(Value::as_f64)
        .filter(|f| f.is_finite())
        .map(|f| (f + 0.5).floor() as i64)
        .unwrap_or(0);
    let album = args
        .get(2)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let key = format!("{artist}\u{0}{title}\u{0}{length}");
    Some((artist, title, album, length, key))
}

async fn lookup(
    artist: &str,
    title: &str,
    album: &str,
    length: i64,
) -> Result<Option<Lyrics>, String> {
    let mut exact = vec![
        ("artist_name", artist.to_string()),
        ("track_name", title.to_string()),
        ("album_name", album.to_string()),
    ];
    if length > 0 {
        exact.push(("duration", length.to_string()));
    }
    let (status, body) = get_json("https://lrclib.net/api/get", &exact).await?;
    let mut found = if status == 200 {
        to_lyrics(body.as_ref())
    } else {
        None
    };
    if found.is_none() {
        let loose = [
            ("track_name", bare(title)),
            ("artist_name", artist.to_string()),
        ];
        let (_, body) = get_json("https://lrclib.net/api/search", &loose).await?;
        let hits: &[Value] = body
            .as_ref()
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let has = |h: &&Value, k: &str| {
            h.get(k)
                .and_then(Value::as_str)
                .is_some_and(|s| !s.is_empty())
        };
        // Lyrics that are timed beat lyrics that are not.
        let pick = hits
            .iter()
            .find(|h| has(h, "syncedLyrics"))
            .or_else(|| hits.iter().find(|h| has(h, "plainLyrics")));
        found = to_lyrics(pick);
    }
    Ok(found)
}

pub fn register(r: &mut blobi_core::Router) {
    r.handle("lyrics:get", |_c, args| async move {
        let Some((artist, title, album, length, key)) = plan(&args) else {
            return Ok(Value::Null);
        };
        if let Some(hit) = cache().lock().get(&key) {
            return Ok(hit.as_ref().map(Lyrics::to_json).unwrap_or(Value::Null));
        }
        match lookup(&artist, &title, &album, length).await {
            Ok(found) => {
                let out = found.as_ref().map(Lyrics::to_json).unwrap_or(Value::Null);
                let mut c = cache().lock();
                if c.len() >= CACHE_CAP {
                    c.clear();
                }
                c.insert(key, found);
                Ok(out)
            }
            // Offline or slow: say nothing, and ask again next time.
            Err(_) => Ok(Value::Null),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synced_parsing() {
        let lrc = "[ti:Song]\r\n[00:12.50] second\n[00:01.5][00:30] chorus\n[00:05]\n\nplain words";
        let p = parse_synced(lrc);
        assert_eq!(
            p,
            vec![
                (1.5, "chorus".into()),
                (12.5, "second".into()),
                (30.0, "chorus".into())
            ]
        );
    }

    #[test]
    fn bare_titles() {
        assert_eq!(bare("Song (feat. X) - Remastered 2011"), "Song");
        assert_eq!(bare("Song [Live]"), "Song");
        assert_eq!(bare("A - B - C"), "A");
        assert_eq!(bare("Plain"), "Plain");
        assert_eq!(bare("(Intro)"), "(Intro)");
        assert_eq!(bare("Un(closed"), "Un(closed");
        assert_eq!(bare("Well-known"), "Well-known");
    }

    #[test]
    fn record_conversion() {
        assert!(to_lyrics(None).is_none());
        assert!(to_lyrics(Some(&json!({"syncedLyrics": "", "plainLyrics": " \n "}))).is_none());
        let l = to_lyrics(Some(&json!({"plainLyrics": "a\r\n b "}))).unwrap();
        assert_eq!(l.synced, None);
        assert_eq!(l.plain, Some(vec!["a".to_string(), "b".to_string()]));
        let l = to_lyrics(Some(&json!({"syncedLyrics": "[00:01.00] hi"}))).unwrap();
        assert_eq!(
            l.to_json(),
            json!({"synced": [{"t": 1.0, "text": "hi"}], "plain": null})
        );
    }

    #[test]
    fn argument_planning() {
        assert!(plan(&[json!("a"), json!("  ")]).is_none());
        assert!(plan(&[json!(1), json!("t")]).is_none());
        let (_, _, album, len, key) =
            plan(&[json!("a"), json!("t"), json!(null), json!(200.5)]).unwrap();
        assert_eq!((album.as_str(), len), ("", 201));
        assert_eq!(key, "a\u{0}t\u{0}201");
    }
}
