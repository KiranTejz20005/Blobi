//! Weather and the network-backed widgets (`main/ipc/weather.ts`, `main/ipc/feeds.ts`):
//! Events (ICS link), Crypto (CoinGecko), News (RSS/Atom) and Air quality (Open-Meteo).
//! Nothing runs unless the user turned the widget on; only the link, coin names or
//! rounded coordinates leave the PC.

use blobi_core::{Router, SharedHost, Store};
use parking_lot::Mutex;
use regex::Regex;
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::sync::{Arc, OnceLock};

pub mod ics;
pub mod net;
pub mod rss;
pub mod weather;

use net::{get_json, get_text, now_ms, round2, MAX_BYTES};

fn re(cell: &'static OnceLock<Regex>, p: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(p).unwrap())
}

/// A link the user gave, made safe to fetch: https only (webcal:// means https),
/// and never this PC or its network.
pub fn safe_url(raw: &Value) -> Option<url::Url> {
    static SCHEME: OnceLock<Regex> = OnceLock::new();
    let raw = raw.as_str().filter(|s| s.chars().count() <= 2000)?;
    let swapped = re(&SCHEME, r"(?i)^webcals?://")
        .replace(raw.trim(), "https://")
        .to_string();
    let url = url::Url::parse(&swapped).ok()?;
    is_public(&url).then_some(url)
}

/// Whether an address may be fetched at all: https, and not this PC or its network.
fn is_public(url: &url::Url) -> bool {
    static PRIVATE: OnceLock<Regex> = OnceLock::new();
    if url.scheme() != "https" {
        return false;
    }
    let host = url
        .host_str()
        .unwrap_or("")
        .trim_end_matches('.')
        .to_lowercase();
    if host == "localhost"
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || !host.contains('.')
    {
        return false;
    }
    // An address in the private ranges, written out.
    !(re(
        &PRIVATE,
        r"^(10\.|127\.|0\.|169\.254\.|192\.168\.|172\.(1[6-9]|2[0-9]|3[01])\.)",
    )
    .is_match(&host)
        || host.starts_with('['))
}

const BACKOFF_MS: i64 = 60_000;

#[derive(Default)]
struct Cache {
    held: HashMap<String, (i64, Value)>,
    failed: HashMap<String, (i64, String)>,
}

/// Links and coin lists kept at once; each change of a widget's setting adds one.
const MAX_CACHED: usize = 50;

/// Adds an entry, dropping the oldest when there are too many.
fn keep<T>(map: &mut HashMap<String, (i64, T)>, key: &str, value: T) {
    if map.len() >= MAX_CACHED && !map.contains_key(key) {
        if let Some(oldest) = map
            .iter()
            .min_by_key(|(_, (at, _))| *at)
            .map(|(k, _)| k.clone())
        {
            map.remove(&oldest);
        }
    }
    map.insert(key.to_string(), (now_ms(), value));
}

fn cache() -> &'static Mutex<Cache> {
    static C: OnceLock<Mutex<Cache>> = OnceLock::new();
    C.get_or_init(Default::default)
}

/// One cache for all four: key -> value and when it was read. A failed refresh serves the last good read.
async fn cached<F, Fut>(key: &str, fresh_ms: i64, read: F) -> Value
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<Value, String>>,
{
    let (held, failure) = {
        let c = cache().lock();
        (c.held.get(key).cloned(), c.failed.get(key).cloned())
    };
    if let Some((at, v)) = &held {
        if now_ms() - at < fresh_ms {
            return v.clone();
        }
    }
    let stale = || held.as_ref().map_or(Value::Null, |(_, v)| v.clone());
    // If this endpoint failed recently, hold off during backoff.
    if let Some((at, _)) = &failure {
        if now_ms() - at < BACKOFF_MS {
            return stale();
        }
    }
    match read().await {
        Ok(v) => {
            let mut c = cache().lock();
            keep(&mut c.held, key, v.clone());
            c.failed.remove(key);
            v
        }
        Err(msg) => {
            // Only log on the first failure or when the message changes.
            if failure.as_ref().is_none_or(|(_, m)| *m != msg) {
                eprintln!(
                    "[feeds] {} feed unavailable: {msg}",
                    key.split(':').next().unwrap_or(key)
                );
            }
            keep(&mut cache().lock().failed, key, msg);
            stale()
        }
    }
}

/// The links last handed to the page: the only ones the page can ask to open.
fn offered() -> &'static Mutex<VecDeque<String>> {
    static O: OnceLock<Mutex<VecDeque<String>>> = OnceLock::new();
    O.get_or_init(Default::default)
}

/// Far more headlines than the widgets show at once.
const MAX_OFFERED: usize = 500;

fn offer(links: &mut VecDeque<String>, link: &str) {
    if let Some(i) = links.iter().position(|l| l == link) {
        links.remove(i);
    } else if links.len() >= MAX_OFFERED {
        links.pop_front();
    }
    links.push_back(link.to_string());
}

fn valid_coin(id: &str) -> bool {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"^[a-z0-9-]{1,40}$").is_match(id)
}
fn valid_currency(c: &str) -> bool {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"^[a-z]{3}$").is_match(c)
}

/// JS `String(v)` for the scalar JSON values a coin record holds.
fn js_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "null".into(),
        other => other.to_string(),
    }
}

/// JS `Number(v)`; NaN (serialised as null) when it does not read as a number.
fn js_number(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) if s.trim().is_empty() => 0.0,
        Value::String(s) => s.trim().parse().unwrap_or(f64::NAN),
        Value::Null => 0.0,
        Value::Bool(b) => *b as i64 as f64,
        _ => f64::NAN,
    }
}

/// CoinGecko's markets reply as `CoinReading[]`, in the order the user chose.
pub fn coin_readings(data: &Value, coins: &[String]) -> Result<Value, String> {
    let data = data.as_array().ok_or("unexpected reply")?;
    let readings: Vec<Value> = data
        .iter()
        .map(|c| {
            json!({
                "id": js_string(&c["id"]),
                "name": js_string(&c["name"]),
                "symbol": js_string(&c["symbol"]).to_uppercase(),
                "price": js_number(&c["current_price"]),
                "change": c["price_change_percentage_24h"].as_f64(),
                "trend": c["sparkline_in_7d"]["price"].as_array().map(|a| a.iter().filter(|n| n.is_number()).cloned().collect::<Vec<_>>()).unwrap_or_default(),
            })
        })
        .collect();
    Ok(Value::Array(
        coins
            .iter()
            .flat_map(|id| {
                readings
                    .iter()
                    .filter(move |r| r["id"] == json!(id))
                    .cloned()
            })
            .collect(),
    ))
}

fn air_reading(data: &Value, updated_at: i64) -> Value {
    let cur = &data["current"];
    json!({ "aqi": cur["us_aqi"].as_f64(), "pm25": cur["pm2_5"].as_f64(), "pm10": cur["pm10"].as_f64(), "uv": cur["uv_index"].as_f64(), "updatedAt": updated_at })
}

pub fn register(r: &mut Router, _host: SharedHost, _store: Arc<Store>) {
    r.handle("weather:get", |_, a| async move {
        Ok(weather::get(
            a.first().unwrap_or(&Value::Null),
            a.get(1).unwrap_or(&Value::Null),
        )
        .await)
    });
    r.handle("weather:search", |_, a| async move {
        Ok(weather::search(a.first().unwrap_or(&Value::Null)).await)
    });

    r.handle("events:get", |_, a| async move {
        let Some(url) = safe_url(a.first().unwrap_or(&Value::Null)) else {
            return Ok(Value::Null);
        };
        Ok(cached(
            &format!("events:{}", url.as_str()),
            10 * 60_000,
            || async move {
                static CAL: OnceLock<Regex> = OnceLock::new();
                static HTML: OnceLock<Regex> = OnceLock::new();
                let text = get_text(url.as_str(), MAX_BYTES).await?;
                if !re(&CAL, r"(?i)BEGIN:VCALENDAR").is_match(&text) {
                    if re(&HTML, r"(?i)<!DOCTYPE|<html").is_match(&text) {
                        return Err(
                            "URL returns a web page instead of an iCalendar (.ics) feed".into()
                        );
                    }
                    return Err("link does not return an iCalendar (.ics) stream".into());
                }
                let now = now_ms();
                // From the start of today (so an all-day event still shows) to a month out.
                let start_of_today = {
                    use chrono::TimeZone;
                    let d = chrono::Local::now()
                        .date_naive()
                        .and_hms_opt(0, 0, 0)
                        .unwrap();
                    chrono::Local
                        .from_local_datetime(&d)
                        .earliest()
                        .map_or(now, |t| t.timestamp_millis())
                };
                let events = ics::parse_ics(&text, start_of_today, now + 31 * 86_400_000);
                Ok(json!({ "events": events, "updatedAt": now }))
            },
        )
        .await)
    });

    r.handle("news:get", |_, a| async move {
        let Some(url) = safe_url(a.first().unwrap_or(&Value::Null)) else {
            return Ok(Value::Null);
        };
        let reading = cached(
            &format!("news:{}", url.as_str()),
            10 * 60_000,
            || async move {
                let items = rss::parse_feed(&get_text(url.as_str(), MAX_BYTES).await?, 20);
                if items.is_empty() {
                    return Err("no items".into());
                }
                Ok(json!({ "items": items, "updatedAt": now_ms() }))
            },
        )
        .await;
        if let Some(items) = reading["items"].as_array() {
            let mut o = offered().lock();
            for i in items {
                if let Some(l) = i["link"].as_str() {
                    offer(&mut o, l);
                }
            }
        }
        Ok(reading)
    });

    // Opens a headline in the browser: only a link a feed handed out, never one the page made up.
    r.handle("news:open", |_, a| async move {
        if let Some(link) = a.first().and_then(Value::as_str) {
            if offered().lock().iter().any(|l| l == link) {
                crate::data::provider::open_external(link)?;
            }
        }
        Ok(Value::Null)
    });

    r.handle("crypto:get", |_, a| async move {
        let (Some(ids), Some(currency)) = (a.first().and_then(Value::as_array), a.get(1).and_then(Value::as_str)) else { return Ok(Value::Null) };
        let coins: Vec<String> = ids.iter().filter_map(Value::as_str).filter(|id| valid_coin(id)).take(8).map(String::from).collect();
        let vs = currency.to_lowercase();
        if coins.is_empty() || !valid_currency(&vs) {
            return Ok(Value::Null);
        }
        let key = format!("crypto:{vs}:{}", coins.join(","));
        Ok(cached(&key, 2 * 60_000, || async move {
            let url = format!("https://api.coingecko.com/api/v3/coins/markets?vs_currency={vs}&ids={}&sparkline=true&price_change_percentage=24h", coins.join(","));
            coin_readings(&get_json(&url, MAX_BYTES).await?, &coins)
        })
        .await)
    });

    r.handle("air:get", |_, a| async move {
        let (Some(lat), Some(lon)) = (a.first().filter(|v| v.is_number()).and_then(Value::as_f64), a.get(1).filter(|v| v.is_number()).and_then(Value::as_f64)) else {
            return Ok(Value::Null);
        };
        if !lat.is_finite() || !lon.is_finite() {
            return Ok(Value::Null);
        }
        // Rounded to about a kilometre: no need to say more to know the air.
        let (rlat, rlon) = (round2(lat), round2(lon));
        Ok(cached(&format!("air:{rlat},{rlon}"), 30 * 60_000, || async move {
            let url = format!("https://air-quality-api.open-meteo.com/v1/air-quality?latitude={rlat}&longitude={rlon}&current=us_aqi,pm2_5,pm10,uv_index");
            Ok(air_reading(&get_json(&url, MAX_BYTES).await?, now_ms()))
        })
        .await)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_url_accepts_public_https_and_webcal_only() {
        let ok = |s: &str| safe_url(&json!(s)).is_some();
        assert!(ok("https://calendar.google.com/x/basic.ics"));
        assert!(ok("webcal://example.com/cal.ics"));
        assert!(ok("WEBCALS://example.com/cal.ics"));
        assert!(!ok("http://example.com/cal.ics"));
        assert!(!ok("https://localhost/x"));
        assert!(!ok("https://printer.local/x"));
        assert!(!ok("https://svc.internal/x"));
        assert!(!ok("https://intranet/x"));
        assert!(!ok("https://192.168.1.5/x"));
        assert!(!ok("https://10.0.0.1/x"));
        assert!(!ok("https://172.20.0.1/x"));
        assert!(!ok("https://127.0.0.1/x"));
        assert!(!ok("https://[::1]/x"));
        assert!(!ok("not a url"));
        assert!(safe_url(&json!(5)).is_none());
        assert!(!ok(&format!("https://example.com/{}", "a".repeat(2000))));
    }

    #[test]
    fn coin_readings_follow_the_chosen_order() {
        let data = json!([
            { "id": "ethereum", "name": "Ethereum", "symbol": "eth", "current_price": 2000.5, "price_change_percentage_24h": -1.5, "sparkline_in_7d": { "price": [1, 2, "x", 3] } },
            { "id": "bitcoin", "name": "Bitcoin", "symbol": "btc", "current_price": 50000, "price_change_percentage_24h": null },
        ]);
        let out = coin_readings(&data, &["bitcoin".into(), "ethereum".into()]).unwrap();
        assert_eq!(out[0]["id"], "bitcoin");
        assert_eq!(out[0]["symbol"], "BTC");
        assert_eq!(out[0]["change"], Value::Null);
        assert_eq!(out[0]["trend"], json!([]));
        assert_eq!(out[1]["trend"], json!([1, 2, 3]));
        assert_eq!(out[1]["price"], 2000.5);
        assert!(coin_readings(&json!({}), &[]).is_err());
    }

    #[test]
    fn air_reading_keeps_only_numbers() {
        let r = air_reading(
            &json!({ "current": { "us_aqi": 42, "pm2_5": 8.5, "pm10": "x" } }),
            7,
        );
        assert_eq!(
            r,
            json!({ "aqi": 42.0, "pm25": 8.5, "pm10": null, "uv": null, "updatedAt": 7 })
        );
    }

    #[test]
    fn registers_every_feed_channel() {
        let mut r = Router::new();
        struct H;
        impl blobi_core::Host for H {
            fn emit_all(&self, _: &str, _: Vec<Value>) {}
            fn emit_to(&self, _: &str, _: &str, _: Vec<Value>) {}
            fn emit_except(&self, _: &str, _: &str, _: Vec<Value>) {}
            fn windows(&self) -> Vec<String> {
                vec![]
            }
        }
        let host: SharedHost = Arc::new(H);
        let store = Arc::new(Store::open_in(
            std::env::temp_dir().join(format!("blobi-feeds-{}", uuid::Uuid::new_v4())),
        ));
        register(&mut r, host, store);
        for c in [
            "weather:get",
            "weather:search",
            "events:get",
            "news:get",
            "news:open",
            "crypto:get",
            "air:get",
        ] {
            assert!(r.has(c), "{c}");
        }
    }

    #[tokio::test]
    async fn rejected_inputs_return_null_without_a_request() {
        let mut r = Router::new();
        struct H;
        impl blobi_core::Host for H {
            fn emit_all(&self, _: &str, _: Vec<Value>) {}
            fn emit_to(&self, _: &str, _: &str, _: Vec<Value>) {}
            fn emit_except(&self, _: &str, _: &str, _: Vec<Value>) {}
            fn windows(&self) -> Vec<String> {
                vec![]
            }
        }
        let store = Arc::new(Store::open_in(
            std::env::temp_dir().join(format!("blobi-feeds-{}", uuid::Uuid::new_v4())),
        ));
        register(&mut r, Arc::new(H), store);
        let c = || blobi_core::Caller { window: "t".into() };
        assert_eq!(
            r.dispatch("events:get", c(), vec![json!("http://x.com/a")])
                .await
                .unwrap(),
            Value::Null
        );
        assert_eq!(
            r.dispatch("crypto:get", c(), vec![json!(["BAD ID"]), json!("usd")])
                .await
                .unwrap(),
            Value::Null
        );
        assert_eq!(
            r.dispatch(
                "crypto:get",
                c(),
                vec![json!(["bitcoin"]), json!("dollars")]
            )
            .await
            .unwrap(),
            Value::Null
        );
        assert_eq!(
            r.dispatch("air:get", c(), vec![json!("a"), json!(1)])
                .await
                .unwrap(),
            Value::Null
        );
        // A link a feed never handed out is not opened.
        assert_eq!(
            r.dispatch("news:open", c(), vec![json!("https://evil.example/")])
                .await
                .unwrap(),
            Value::Null
        );
    }

    #[test]
    fn caches_stay_small() {
        let mut m: HashMap<String, (i64, u8)> = HashMap::new();
        m.insert("first".into(), (0, 0));
        (0..MAX_CACHED).for_each(|i| keep(&mut m, &i.to_string(), 1));
        assert!(m.len() == MAX_CACHED && !m.contains_key("first"));

        let mut q = VecDeque::new();
        (0..=MAX_OFFERED).for_each(|i| offer(&mut q, &i.to_string()));
        offer(&mut q, "5");
        assert_eq!(
            (
                q.len(),
                q.front().map(String::as_str),
                q.back().map(String::as_str)
            ),
            (MAX_OFFERED, Some("1"), Some("5"))
        );
    }

    #[test]
    fn a_trailing_dot_does_not_hide_this_pc() {
        for bad in [
            "https://localhost./x",
            "https://printer.local./x",
            "https://2130706433/",
            "https://0x7f.1/",
        ] {
            assert!(safe_url(&json!(bad)).is_none(), "{bad}");
        }
    }
}
