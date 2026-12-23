//! When the sun rises and sets, worked out from a latitude and a longitude: the standard sunrise
//! equation, good to about a minute.
use super::time::{at_wall, When, DAY_MS};
use chrono::NaiveTime;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Polar {
    Day,
    Night,
}
/// Times in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SunTimes {
    pub sunrise: Option<f64>,
    pub sunset: Option<f64>,
    /// When the sun is highest.
    pub noon: f64,
    /// Set when the sun does not rise or set that day.
    pub polar: Option<Polar>,
}

/// The sun's times for the day here that contains `date`, at degrees north and east.
pub fn sun_times(date: &When, lat: f64, lon: f64) -> SunTimes {
    const J2000: f64 = 2_451_545.0;
    const EPOCH: f64 = 2_440_587.5;
    let sin = |deg: f64| deg.to_radians().sin();
    // Read at noon here, so that a zone far east or west gets its own day.
    let noon = at_wall(date.date_naive().and_time(NaiveTime::from_hms_opt(12, 0, 0).unwrap_or_default())).timestamp_millis();
    let n = (noon as f64 / DAY_MS as f64 + EPOCH - J2000 + 0.0008).ceil();
    let mean = n - lon / 360.0;
    let anomaly = (357.5291 + 0.98560028 * mean) % 360.0;
    let centre = 1.9148 * sin(anomaly) + 0.02 * sin(2.0 * anomaly) + 0.0003 * sin(3.0 * anomaly);
    let ecliptic = (anomaly + centre + 180.0 + 102.9372) % 360.0;
    let transit = J2000 + mean + 0.0053 * sin(anomaly) - 0.0069 * sin(2.0 * ecliptic);
    let sin_dec = sin(ecliptic) * sin(23.4397);
    let cos_hour = (sin(-0.833) - sin(lat) * sin_dec) / (lat.to_radians().cos() * sin_dec.asin().cos());
    let ms = |jd: f64| (jd - EPOCH) * DAY_MS as f64;
    let polar = if cos_hour > 1.0 {
        Some(Polar::Night)
    } else if cos_hour < -1.0 {
        Some(Polar::Day)
    } else {
        None
    };
    let hour = cos_hour.acos() / std::f64::consts::TAU;
    let at = |t: f64| polar.is_none().then(|| ms(t));
    SunTimes { sunrise: at(transit - hour), sunset: at(transit + hour), noon: ms(transit), polar }
}

#[cfg(test)]
mod tests {
    use super::super::time::pretend;
    use super::*;
    use chrono::{FixedOffset, NaiveDate};

    fn on(y: i32, m: u32, d: u32, lat: f64, lon: f64) -> SunTimes {
        pretend(FixedOffset::east_opt(0), None);
        sun_times(&at_wall(NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(12, 0, 0).unwrap()), lat, lon)
    }

    /// The same places and days as `tests/sun.test.ts`.
    #[test]
    fn the_sun_keeps_its_times() {
        let clock = |ms: Option<f64>| (ms.unwrap() / 60_000.0) as i64 % 1440;
        let london = on(2030, 6, 21, 51.5074, -0.1278);
        assert!((clock(london.sunrise) - (3 * 60 + 43)).abs() <= 8);
        assert!((clock(london.sunset) - (20 * 60 + 21)).abs() <= 8);
        let equator = on(2030, 3, 20, 0.0, 0.0);
        assert!(((equator.sunset.unwrap() - equator.sunrise.unwrap()) / 3_600_000.0 - 12.1).abs() < 0.2);
        assert_eq!(on(2030, 12, 21, 78.2, 15.6).polar, Some(Polar::Night));
        assert_eq!(on(2030, 6, 21, 78.2, 15.6).polar, Some(Polar::Day));
    }
}
