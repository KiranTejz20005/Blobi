/**
 * When the sun rises and sets, worked out on this PC from a latitude and a
 * longitude: no network and no account. This is the standard "sunrise equation"
 * (solar transit, declination, hour angle at -0.833°), good to about a minute.
 */

const RAD = Math.PI / 180
const J2000 = 2451545
const UNIX_EPOCH_JD = 2440587.5
const DAY_MS = 86_400_000

export interface SunTimes {
  /** Ms since the epoch; null in the polar day and the polar night. */
  sunrise: number | null
  sunset: number | null
  /** Solar noon, when the sun is highest. */
  noon: number
  /** Set when the sun does not rise or set that day. */
  polar: 'day' | 'night' | null
}

const toMs = (jd: number) => (jd - UNIX_EPOCH_JD) * DAY_MS

/** The sun's times for the local calendar day that contains `date`, at (lat, lon in degrees east). */
export function sunTimes(date: Date, lat: number, lon: number): SunTimes {
  // The day is read at its local noon, so a far-east or far-west zone gets its own day, not the UTC one.
  const noonLocal = new Date(date.getFullYear(), date.getMonth(), date.getDate(), 12)
  const jd = noonLocal.getTime() / DAY_MS + UNIX_EPOCH_JD
  const n = Math.ceil(jd - J2000 + 0.0008)
  const meanSolarTime = n - lon / 360
  const anomaly = (357.5291 + 0.98560028 * meanSolarTime) % 360
  const centre = 1.9148 * Math.sin(anomaly * RAD) + 0.02 * Math.sin(2 * anomaly * RAD) + 0.0003 * Math.sin(3 * anomaly * RAD)
  const eclipticLongitude = (anomaly + centre + 180 + 102.9372) % 360
  const transit = J2000 + meanSolarTime + 0.0053 * Math.sin(anomaly * RAD) - 0.0069 * Math.sin(2 * eclipticLongitude * RAD)
  const sinDeclination = Math.sin(eclipticLongitude * RAD) * Math.sin(23.4397 * RAD)
  const declination = Math.asin(sinDeclination)
  const cosHour = (Math.sin(-0.833 * RAD) - Math.sin(lat * RAD) * sinDeclination) / (Math.cos(lat * RAD) * Math.cos(declination))

  if (cosHour > 1) return { sunrise: null, sunset: null, noon: toMs(transit), polar: 'night' }
  if (cosHour < -1) return { sunrise: null, sunset: null, noon: toMs(transit), polar: 'day' }
  const hour = Math.acos(cosHour) / (2 * Math.PI)
  return { sunrise: toMs(transit - hour), sunset: toMs(transit + hour), noon: toMs(transit), polar: null }
}
