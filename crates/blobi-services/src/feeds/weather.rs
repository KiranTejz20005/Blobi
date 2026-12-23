//! Port of `main/ipc/weather.ts`: forecasts from MET Norway (api.met.no) and city
//! search from Photon (photon.komoot.io). No key, no account; only what the user
//! typed or the rounded coordinates leave the PC.

use super::net::{encode_uri_component, get_json, now_ms, round2};
use chrono::{Datelike, Local, TimeZone, Timelike};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::OnceLock;

/// The forecast barely moves in less, and every display's notch asks.
const FRESH_MS: i64 = 30 * 60_000;
const HOURS_KEPT: usize = 18;
const MAX_BODY: usize = usize::MAX;

fn cache() -> &'static Mutex<HashMap<String, (i64, Value)>> {
    static C: OnceLock<Mutex<HashMap<String, (i64, Value)>>> = OnceLock::new();
    C.get_or_init(Default::default)
}

/// MET's symbol ("lightrainshowers_day") as the WMO code the widget draws from.
pub fn wmo_code(symbol: &str) -> i64 {
    let name = symbol.split('_').next().unwrap_or("");
    if name.contains("thunder") {
        95
    } else if name.contains("snow") {
        71
    } else if name.contains("sleet") || name.contains("rain") {
        61
    } else if name == "fog" {
        45
    } else if name == "cloudy" {
        3
    } else if name == "partlycloudy" {
        2
    } else if name == "fair" {
        1
    } else {
        0
    }
}

fn parse_time(step: &Value) -> Result<i64, String> {
    let t = step["time"].as_str().ok_or("no time")?;
    chrono::DateTime::parse_from_rfc3339(t)
        .map(|d| d.timestamp_millis())
        .map_err(|e| e.to_string())
}

fn temp_of(step: &Value) -> f64 {
    step["data"]["instant"]["details"]["air_temperature"]
        .as_f64()
        .unwrap_or(f64::NAN)
}

fn local_of(ms: i64) -> chrono::DateTime<Local> {
    Local
        .timestamp_millis_opt(ms)
        .single()
        .unwrap_or_else(|| Local.timestamp_opt(0, 0).unwrap())
}

fn fmax(v: &[f64]) -> f64 {
    v.iter().copied().fold(f64::NEG_INFINITY, f64::max)
}
fn fmin(v: &[f64]) -> f64 {
    v.iter().copied().fold(f64::INFINITY, f64::min)
}

/// Turns MET's compact forecast into the widget's `Weather` shape.
pub fn summarize(data: &Value, updated_at: i64) -> Result<Value, String> {
    let series = data["properties"]["timeseries"]
        .as_array()
        .ok_or("no timeseries")?;
    // Hourly at first, then coarser; only the hourly part has a next-hour symbol.
    let steps: Vec<&Value> = series
        .iter()
        .filter(|s| s["data"]["next_1_hours"].is_object())
        .collect();
    let first = steps.first().ok_or("no hourly steps")?;
    let temps: Vec<f64> = steps.iter().take(24).map(|s| temp_of(s)).collect();

    let mut hours = Vec::new();
    for step in steps.iter().take(HOURS_KEPT) {
        let symbol = step["data"]["next_1_hours"]["summary"]["symbol_code"]
            .as_str()
            .ok_or("no symbol")?;
        // A symbol with no _night suffix (rain, say) reads the same either way, so the
        // hour of day decides those, by this PC's clock, not the city's.
        let at = parse_time(step)?;
        let hour = local_of(at).hour();
        let is_day = if symbol.ends_with("_night") {
            false
        } else if symbol.ends_with("_day") {
            true
        } else {
            (6..18).contains(&hour)
        };
        hours.push(
            json!({ "at": at, "temp": temp_of(step), "code": wmo_code(symbol), "isDay": is_day }),
        );
    }

    // Days, by this PC's calendar: the high and low of the temperatures for that date,
    // and the sky of the step nearest noon.
    struct Day {
        at: i64,
        temps: Vec<f64>,
        noon: Option<(i64, i64)>,
    }
    let mut keys: Vec<(i32, u32, u32)> = Vec::new();
    let mut days: Vec<Day> = Vec::new();
    for step in series {
        let at = parse_time(step)?;
        let d = local_of(at);
        let key = (d.year(), d.month0(), d.day());
        let idx = match keys.iter().position(|k| *k == key) {
            Some(i) => i,
            None => {
                let midnight = Local
                    .with_ymd_and_hms(d.year(), d.month(), d.day(), 0, 0, 0)
                    .earliest()
                    .map_or(at, |m| m.timestamp_millis());
                keys.push(key);
                days.push(Day {
                    at: midnight,
                    temps: vec![],
                    noon: None,
                });
                days.len() - 1
            }
        };
        let day = &mut days[idx];
        day.temps.push(temp_of(step));
        let symbol = step["data"]["next_1_hours"]["summary"]["symbol_code"]
            .as_str()
            .or_else(|| step["data"]["next_6_hours"]["summary"]["symbol_code"].as_str());
        if let Some(symbol) = symbol {
            let gap = (d.hour() as i64 - 12).abs();
            if day.noon.is_none_or(|(g, _)| gap < g) {
                day.noon = Some((gap, wmo_code(symbol)));
            }
        }
    }
    let days: Vec<Value> = days
        .iter()
        .filter(|d| !d.temps.is_empty())
        .take(5)
        .map(|d| json!({ "at": d.at, "high": fmax(&d.temps), "low": fmin(&d.temps), "code": d.noon.map_or(0, |n| n.1) }))
        .collect();

    let details = &first["data"]["instant"]["details"];
    Ok(json!({
        "humidity": details["relative_humidity"].as_f64(),
        "precip": first["data"]["next_1_hours"]["details"]["precipitation_amount"].as_f64(),
        "days": days,
        "code": hours[0]["code"],
        "isDay": hours[0]["isDay"],
        "temp": hours[0]["temp"],
        "high": fmax(&temps),
        "low": fmin(&temps),
        "wind": { "speed": details["wind_speed"].as_f64().unwrap_or(0.0), "from": details["wind_from_direction"].as_f64().unwrap_or(0.0) },
        "updatedAt": updated_at,
        "hours": hours,
    }))
}

async fn read(lat: f64, lon: f64) -> Result<Value, String> {
    let data = get_json(
        &format!("https://api.met.no/weatherapi/locationforecast/2.0/compact?lat={lat}&lon={lon}"),
        MAX_BODY,
    )
    .await?;
    summarize(&data, now_ms())
}

/// `weather:get`
pub async fn get(lat: &Value, lon: &Value) -> Value {
    let (Some(lat), Some(lon)) = (
        lat.as_f64().filter(|_| lat.is_number()),
        lon.as_f64().filter(|_| lon.is_number()),
    ) else {
        return Value::Null;
    };
    if lat.abs() > 90.0 || lon.abs() > 180.0 {
        return Value::Null;
    }
    // City-level is all a forecast needs, so no more than that is ever sent.
    let (rlat, rlon) = (round2(lat), round2(lon));
    let key = format!("{rlat},{rlon}");
    let held = cache().lock().get(&key).cloned();
    if let Some((at, w)) = &held {
        if now_ms() - at < FRESH_MS {
            return w.clone();
        }
    }
    match read(rlat, rlon).await {
        Ok(w) => {
            cache().lock().insert(key, (now_ms(), w.clone()));
            w
        }
        Err(e) => {
            eprintln!("[weather] read failed: {e}");
            // Offline for a moment: the last reading beats an empty card.
            held.map_or(Value::Null, |(_, w)| w)
        }
    }
}

fn nonempty_str(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.is_empty())
}

/// Photon's features as `[{ name, lat, lon }]`.
pub fn places_from(data: &Value) -> Result<Value, String> {
    let features = match data.get("features") {
        None | Some(Value::Null) => return Ok(json!([])),
        Some(f) => f.as_array().ok_or("features is not a list")?,
    };
    let mut out = Vec::new();
    for f in features {
        let p = f
            .get("properties")
            .filter(|p| p.is_object())
            .ok_or("no properties")?;
        let mut parts: Vec<&str> = Vec::new();
        for k in ["name", "state", "country"] {
            if let Some(s) = nonempty_str(&p[k]) {
                if !parts.contains(&s) {
                    parts.push(s);
                }
            }
        }
        let c = f["geometry"]["coordinates"]
            .as_array()
            .ok_or("no coordinates")?;
        out.push(json!({ "name": parts.join(", "), "lat": c.get(1).cloned().unwrap_or(Value::Null), "lon": c.first().cloned().unwrap_or(Value::Null) }));
    }
    Ok(Value::Array(out))
}

/// `weather:search`: cities matching what was typed in Settings.
pub async fn search(query: &Value) -> Value {
    let text: String = query
        .as_str()
        .map(|s| s.trim().encode_utf16().take(80).collect::<Vec<u16>>())
        .map(|u| String::from_utf16_lossy(&u))
        .unwrap_or_default();
    if text.encode_utf16().count() < 2 {
        return json!([]);
    }
    let url = format!(
        "https://photon.komoot.io/api/?q={}&limit=5&lang=en",
        encode_uri_component(&text)
    );
    match get_json(&url, MAX_BODY).await.and_then(|d| places_from(&d)) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("[weather] search failed: {e}");
            json!([])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols_map_to_wmo_codes() {
        assert_eq!(wmo_code("lightrainshowers_day"), 61);
        assert_eq!(wmo_code("heavysnow"), 71);
        assert_eq!(wmo_code("rainandthunder"), 95);
        assert_eq!(wmo_code("sleet"), 61);
        assert_eq!(wmo_code("fog"), 45);
        assert_eq!(wmo_code("cloudy"), 3);
        assert_eq!(wmo_code("partlycloudy_night"), 2);
        assert_eq!(wmo_code("fair_day"), 1);
        assert_eq!(wmo_code("clearsky_day"), 0);
    }

    #[test]
    fn coordinates_round_to_two_places_like_js() {
        assert_eq!(round2(51.5074), 51.51);
        assert_eq!(round2(-0.1278), -0.13);
        assert_eq!(round2(-0.125), -0.12); // JS Math.round(-12.5) is -12
        assert_eq!(round2(-0.001), 0.0);
        assert_eq!(format!("{}", round2(52.0)), "52");
    }

    fn step(time: &str, temp: f64, symbol: Option<&str>) -> Value {
        let mut data = json!({ "instant": { "details": { "air_temperature": temp, "relative_humidity": 70.0, "wind_speed": 3.5, "wind_from_direction": 200.0 } } });
        if let Some(s) = symbol {
            data["next_1_hours"] = json!({ "summary": { "symbol_code": s }, "details": { "precipitation_amount": 0.4 } });
        } else {
            data["next_6_hours"] = json!({ "summary": { "symbol_code": "cloudy" } });
        }
        json!({ "time": time, "data": data })
    }

    #[test]
    fn summarizes_a_met_forecast() {
        let mut series: Vec<Value> = (0..30)
            .map(|i| {
                step(
                    &format!("2030-06-{:02}T{:02}:00:00Z", 1 + i / 24, i % 24),
                    10.0 + i as f64,
                    Some(if i % 2 == 0 { "fair_day" } else { "rain" }),
                )
            })
            .collect();
        series.push(step("2030-06-02T12:00:00Z", 40.0, None));
        let w = summarize(&json!({ "properties": { "timeseries": series } }), 123).unwrap();
        assert_eq!(w["temp"], 10.0);
        assert_eq!(w["code"], 1);
        assert_eq!(w["isDay"], true);
        assert_eq!(w["high"], 33.0);
        assert_eq!(w["low"], 10.0);
        assert_eq!(w["humidity"], 70.0);
        assert_eq!(w["precip"], 0.4);
        assert_eq!(w["wind"], json!({ "speed": 3.5, "from": 200.0 }));
        assert_eq!(w["hours"].as_array().unwrap().len(), 18);
        assert_eq!(w["updatedAt"], 123);
        assert!(
            !w["days"].as_array().unwrap().is_empty() && w["days"].as_array().unwrap().len() <= 5
        );
        assert!(summarize(&json!({ "properties": { "timeseries": [] } }), 0).is_err());
    }

    #[test]
    fn place_names_are_deduplicated_and_joined() {
        let data = json!({ "features": [
            { "properties": { "name": "Paris", "state": "Paris", "country": "France" }, "geometry": { "coordinates": [2.35, 48.85] } },
            { "properties": { "name": "Tokyo", "country": "Japan" }, "geometry": { "coordinates": [139.7, 35.68] } },
        ] });
        assert_eq!(
            places_from(&data).unwrap(),
            json!([{ "name": "Paris, France", "lat": 48.85, "lon": 2.35 }, { "name": "Tokyo, Japan", "lat": 35.68, "lon": 139.7 }])
        );
        assert_eq!(places_from(&json!({})).unwrap(), json!([]));
    }

    #[tokio::test]
    async fn bad_input_never_reaches_the_network() {
        assert_eq!(get(&json!("x"), &json!(1)).await, Value::Null);
        assert_eq!(get(&json!(91), &json!(0)).await, Value::Null);
        assert_eq!(get(&json!(0), &json!(181)).await, Value::Null);
        assert_eq!(search(&json!("a")).await, json!([]));
        assert_eq!(search(&json!(5)).await, json!([]));
    }
}
