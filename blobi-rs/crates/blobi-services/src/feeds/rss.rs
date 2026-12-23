//! Port of `shared/rss.ts`: a small RSS 2.0 / Atom reader. Deliberately not a full
//! XML parser: patterns, decoded text, only http(s) links kept.

use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, TimeZone};
use regex::{Captures, Regex};
use serde::Serialize;
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct NewsItem {
    pub title: String,
    pub link: String,
    /// Ms since the epoch; 0 when the feed gave none.
    pub at: i64,
    pub source: String,
}

fn re(cell: &'static OnceLock<Regex>, p: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(p).unwrap())
}

fn entity(name: &str) -> Option<&'static str> {
    Some(match name {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "nbsp" => " ",
        "rsquo" => "’",
        "lsquo" => "‘",
        "rdquo" => "”",
        "ldquo" => "“",
        "ndash" => "–",
        "mdash" => "—",
        "hellip" => "…",
        _ => return None,
    })
}

/// JS `parseInt(s, radix)`: the leading run of valid digits, NaN (None) when there is none.
fn parse_int(s: &str, radix: u32) -> Option<u64> {
    let digits: String = s.chars().take_while(|c| c.is_digit(radix)).collect();
    if digits.is_empty() {
        None
    } else {
        Some(u64::from_str_radix(&digits, radix).unwrap_or(u64::MAX))
    }
}

/// Entities decoded, CDATA unwrapped, tags removed, whitespace collapsed.
pub fn clean_text(raw: &str) -> String {
    static CDATA: OnceLock<Regex> = OnceLock::new();
    static TAGS: OnceLock<Regex> = OnceLock::new();
    static ENT: OnceLock<Regex> = OnceLock::new();
    static WS: OnceLock<Regex> = OnceLock::new();
    let s = re(&CDATA, r"(?s)<!\[CDATA\[(.*?)\]\]>").replace_all(raw, "$1");
    let s = re(&TAGS, r"<[^>]*>").replace_all(&s, " ");
    let s = re(&ENT, r"(?i)&(#x?[0-9a-f]+|[a-z]+);").replace_all(&s, |c: &Captures| {
        let code = &c[1];
        if let Some(num) = code.strip_prefix('#') {
            let n = if num.starts_with(['x', 'X']) {
                parse_int(&num[1..], 16)
            } else {
                parse_int(num, 10)
            };
            return match n {
                Some(n) if n > 0 && n < 0x110000 => char::from_u32(n as u32)
                    .map(String::from)
                    .unwrap_or_default(),
                _ => String::new(),
            };
        }
        entity(&code.to_lowercase())
            .map(String::from)
            .unwrap_or_else(|| c[0].to_string())
    });
    re(&WS, r"\s+").replace_all(&s, " ").trim().to_string()
}

fn tag(block: &str, name: &str) -> String {
    let r = Regex::new(&format!(
        r"(?i)<{n}(?:\s[^>]*)?>([\s\S]*?)</{n}>",
        n = regex::escape(name)
    ))
    .unwrap();
    r.captures(block)
        .map(|m| m[1].to_string())
        .unwrap_or_default()
}

/// An Atom `<link href="..."/>`, preferring rel="alternate".
fn atom_link(block: &str) -> String {
    static LINK: OnceLock<Regex> = OnceLock::new();
    static ALT: OnceLock<Regex> = OnceLock::new();
    static REL: OnceLock<Regex> = OnceLock::new();
    static HREF: OnceLock<Regex> = OnceLock::new();
    let links: Vec<String> = re(&LINK, r"(?i)<link\b([^>]*)>")
        .captures_iter(block)
        .map(|m| m[1].to_string())
        .collect();
    let pick = links
        .iter()
        .find(|l| re(&ALT, r#"(?i)rel=["']alternate["']"#).is_match(l))
        .or_else(|| links.iter().find(|l| !re(&REL, r"(?i)rel=").is_match(l)))
        .or_else(|| links.first());
    pick.and_then(|p| {
        re(&HREF, r#"(?i)href=["']([^"']+)["']"#)
            .captures(p)
            .map(|m| m[1].to_string())
    })
    .unwrap_or_default()
}

fn http_url(value: &str) -> String {
    match url::Url::parse(&clean_text(value)) {
        Ok(u) if u.scheme() == "https" || u.scheme() == "http" => u.to_string(),
        _ => String::new(),
    }
}

/// `Date.parse` for the shapes feeds use (RFC 2822, ISO 8601); ms since the epoch.
pub fn js_date_parse(s: &str) -> Option<i64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    if let Ok(d) = DateTime::parse_from_rfc3339(s) {
        return Some(d.timestamp_millis());
    }
    static WEEKDAY: OnceLock<Regex> = OnceLock::new();
    let no_day = re(&WEEKDAY, r"^[A-Za-z]{3,9},?\s+")
        .replace(s, "")
        .to_string();
    if let Ok(d) = DateTime::parse_from_rfc2822(&no_day) {
        return Some(d.timestamp_millis());
    }
    for f in [
        "%d %b %Y %H:%M:%S %z",
        "%d %b %Y %H:%M %z",
        "%Y-%m-%dT%H:%M:%S%.f%z",
        "%Y-%m-%d %H:%M:%S%.f%z",
    ] {
        if let Ok(d) = DateTime::parse_from_str(&no_day, f) {
            return Some(d.timestamp_millis());
        }
    }
    // No zone: date-time is local time, a bare date is UTC (as in JS).
    for f in [
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%d %H:%M:%S%.f",
        "%d %b %Y %H:%M:%S",
        "%Y-%m-%dT%H:%M",
    ] {
        if let Ok(n) = NaiveDateTime::parse_from_str(&no_day, f) {
            return Local
                .from_local_datetime(&n)
                .earliest()
                .map(|d| d.timestamp_millis());
        }
    }
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .ok()
        .map(|d| d.and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp_millis())
}

/// The newest `limit` items of a feed. An unreadable feed gives an empty list.
pub fn parse_feed(xml: &str, limit: usize) -> Vec<NewsItem> {
    static RSS: OnceLock<Regex> = OnceLock::new();
    static FEED: OnceLock<Regex> = OnceLock::new();
    static HEAD: OnceLock<Regex> = OnceLock::new();
    static ENTRY: OnceLock<Regex> = OnceLock::new();
    static ITEM: OnceLock<Regex> = OnceLock::new();
    let head: String = xml.chars().take(2000).collect();
    let atom =
        re(&FEED, r"(?i)<feed[\s>]").is_match(&head) && !re(&RSS, r"(?i)<rss[\s>]").is_match(&head);
    let before_items = re(&HEAD, r"(?i)<(item|entry)[\s>][\s\S]*$").replace(xml, "");
    let feed_title = clean_text(&tag(&before_items, "title"));
    let block_re = if atom {
        re(&ENTRY, r"(?i)<entry[\s>][\s\S]*?</entry>")
    } else {
        re(&ITEM, r"(?i)<item[\s>][\s\S]*?</item>")
    };

    let mut items = Vec::new();
    for m in block_re.find_iter(xml) {
        let block = m.as_str();
        let title = clean_text(&tag(block, "title"));
        let raw_link = if atom {
            atom_link(block)
        } else {
            let l = tag(block, "link");
            if l.is_empty() {
                tag(block, "guid")
            } else {
                l
            }
        };
        let link = http_url(&raw_link);
        if title.is_empty() || link.is_empty() {
            continue;
        }
        let date_raw = if atom {
            let u = tag(block, "updated");
            if u.is_empty() {
                tag(block, "published")
            } else {
                u
            }
        } else {
            let p = tag(block, "pubDate");
            if p.is_empty() {
                tag(block, "dc:date")
            } else {
                p
            }
        };
        let at = js_date_parse(&clean_text(&date_raw)).unwrap_or(0);
        let src = clean_text(&tag(block, "source"));
        items.push(NewsItem {
            title,
            link,
            at,
            source: if src.is_empty() {
                feed_title.clone()
            } else {
                src
            },
        });
    }
    // Newest first; a feed with no dates keeps its own order (stable sort).
    items.sort_by(|a, b| b.at.cmp(&a.at));
    items.truncate(limit);
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn utc(y: i32, m: u32, d: u32, h: u32) -> i64 {
        Utc.with_ymd_and_hms(y, m, d, h, 0, 0)
            .unwrap()
            .timestamp_millis()
    }

    #[test]
    fn reads_rss_items_newest_first_decoding_entities_and_cdata() {
        let xml = r#"<?xml version="1.0"?><rss version="2.0"><channel><title>World News</title>
      <item><title><![CDATA[Older & quieter]]></title><link>https://example.com/a</link><pubDate>Tue, 01 Jan 2030 10:00:00 GMT</pubDate></item>
      <item><title>Newer &amp; louder</title><link>https://example.com/b</link><pubDate>Wed, 02 Jan 2030 10:00:00 GMT</pubDate></item>
    </channel></rss>"#;
        let items = parse_feed(xml, 20);
        let titles: Vec<_> = items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles, ["Newer & louder", "Older & quieter"]);
        assert_eq!(items[0].source, "World News");
        assert_eq!(items[0].at, utc(2030, 1, 2, 10));
    }

    #[test]
    fn reads_atom_entries_and_their_alternate_link() {
        let xml = r#"<feed xmlns="http://www.w3.org/2005/Atom"><title>Blog</title>
      <entry><title>Post</title><link rel="self" href="https://example.com/self"/><link rel="alternate" href="https://example.com/post"/><updated>2030-01-02T10:00:00Z</updated></entry></feed>"#;
        let items = parse_feed(xml, 20);
        assert_eq!(items[0].link, "https://example.com/post");
        assert_eq!(items[0].source, "Blog");
        assert_eq!(items[0].at, utc(2030, 1, 2, 10));
    }

    #[test]
    fn drops_non_http_links_and_untitled_items() {
        let xml = r#"<rss><channel><title>T</title>
      <item><title>Bad</title><link>javascript:alert(1)</link></item>
      <item><title></title><link>https://example.com/x</link></item>
      <item><title>Good</title><link>https://example.com/g</link></item></channel></rss>"#;
        let t: Vec<_> = parse_feed(xml, 20).into_iter().map(|i| i.title).collect();
        assert_eq!(t, ["Good"]);
    }

    #[test]
    fn strips_markup_and_numeric_entities() {
        assert_eq!(
            clean_text("<b>Hi</b>&nbsp;there &#8217;s &#x41;"),
            "Hi there ’s A"
        );
    }

    #[test]
    fn not_a_feed_gives_nothing() {
        assert!(parse_feed("<html><body>nope</body></html>", 20).is_empty());
    }

    #[test]
    fn respects_the_limit() {
        let items: String = (0..30)
            .map(|i| {
                format!("<item><title>N{i}</title><link>https://example.com/{i}</link></item>")
            })
            .collect();
        assert_eq!(
            parse_feed(
                &format!("<rss><channel><title>T</title>{items}</channel></rss>"),
                5
            )
            .len(),
            5
        );
    }
}
