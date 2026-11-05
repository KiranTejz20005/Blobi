/**
 * The Weather widget. Forecasts come from MET Norway (api.met.no, CC BY 4.0,
 * free for commercial use with attribution), and city search from Photon
 * (photon.komoot.io, OpenStreetMap data). Neither needs a key or an account.
 *
 * Nothing here runs unless the user turns the widget on and picks a city; the
 * only things sent are what they typed to find it and its rounded coordinates.
 */
import { app, ipcMain } from 'electron'

/** Mirrors renderer/hooks/useWeather.ts. */
interface Place {
  name: string
  lat: number
  lon: number
}

interface Weather {
  code: number
  isDay: boolean
  temp: number
  /** Over the next 24 hours. */
  high: number
  low: number
  /** When this forecast was fetched, so a stale one can say so. */
  updatedAt: number
  /** Right now: metres per second, and the bearing it blows from. */
  wind: { speed: number; from: number }
  /** The hours ahead, in order, a few more than are shown so a held forecast still fills the row. */
  hours: { at: number; temp: number; code: number; isDay: boolean }[]
  /** Relative humidity right now, percent; null when MET does not give it. */
  humidity: number | null
  /** Rain expected in the next hour, millimetres. */
  precip: number | null
  /** The days ahead (today first), each with its high, low and a representative sky. */
  days: { at: number; high: number; low: number; code: number }[]
}

/** The forecast barely moves in less, and every display's notch asks. */
const FRESH_MS = 30 * 60_000
const TIMEOUT_MS = 10_000
const HOURS_KEPT = 18

const cache = new Map<string, { at: number; weather: Weather }>()

const getJson = async (url: string) => {
  // MET Norway refuses requests that do not say who is asking.
  const headers = { 'User-Agent': `NotchForYou/${app.getVersion()} github.com/KiranTejz20005/NotchForYou` }
  const response = await fetch(url, { headers, signal: AbortSignal.timeout(TIMEOUT_MS) })
  if (!response.ok) throw new Error(`HTTP ${response.status}`)
  return response.json() as Promise<any>
}

/** MET's symbol ("lightrainshowers_day") as the WMO code the widget draws from. */
const wmoCode = (symbol: string) => {
  const name = symbol.split('_')[0]
  if (name.includes('thunder')) return 95
  if (name.includes('snow')) return 71
  if (name.includes('sleet') || name.includes('rain')) return 61
  if (name === 'fog') return 45
  if (name === 'cloudy') return 3
  if (name === 'partlycloudy') return 2
  if (name === 'fair') return 1
  return 0
}

const read = async (lat: number, lon: number): Promise<Weather> => {
  const data = await getJson(`https://api.met.no/weatherapi/locationforecast/2.0/compact?lat=${lat}&lon=${lon}`)
  // Hourly at first, then coarser; only the hourly part has a next-hour symbol.
  const steps = (data.properties.timeseries as any[]).filter((step) => step.data.next_1_hours)
  const temps = steps.slice(0, 24).map((step) => step.data.instant.details.air_temperature as number)
  const hours = steps.slice(0, HOURS_KEPT).map((step) => {
    const symbol = String(step.data.next_1_hours.summary.symbol_code)
    // A symbol with no _night suffix (rain, say) reads the same either way, so
    // the hour of day decides those. ponytail: by this PC's clock, not the city's.
    const at = Date.parse(step.time)
    const hour = new Date(at).getHours()
    return {
      at,
      temp: step.data.instant.details.air_temperature as number,
      code: wmoCode(symbol),
      isDay: symbol.endsWith('_night') ? false : symbol.endsWith('_day') ? true : hour >= 6 && hour < 18,
    }
  })
  // Days, by this PC's calendar (as the hours are): the high and low of the
  // temperatures MET gives for that date, and the sky of the step nearest noon.
  const byDay = new Map<string, { at: number; temps: number[]; noon: { gap: number; code: number } | null }>()
  for (const step of data.properties.timeseries as any[]) {
    const at = Date.parse(step.time)
    const date = new Date(at)
    const key = `${date.getFullYear()}-${date.getMonth()}-${date.getDate()}`
    const day = byDay.get(key) ?? { at: new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime(), temps: [], noon: null }
    day.temps.push(step.data.instant.details.air_temperature as number)
    const symbol = step.data.next_1_hours?.summary?.symbol_code ?? step.data.next_6_hours?.summary?.symbol_code
    if (symbol) {
      const gap = Math.abs(date.getHours() - 12)
      if (!day.noon || gap < day.noon.gap) day.noon = { gap, code: wmoCode(String(symbol)) }
    }
    byDay.set(key, day)
  }
  const days = [...byDay.values()]
    .filter((day) => day.temps.length > 0)
    .slice(0, 5)
    .map((day) => ({ at: day.at, high: Math.max(...day.temps), low: Math.min(...day.temps), code: day.noon?.code ?? 0 }))
  return {
    humidity: steps[0].data.instant.details.relative_humidity ?? null,
    precip: steps[0].data.next_1_hours?.details?.precipitation_amount ?? null,
    days,
    code: hours[0].code,
    isDay: hours[0].isDay,
    temp: hours[0].temp,
    high: Math.max(...temps),
    low: Math.min(...temps),
    wind: { speed: steps[0].data.instant.details.wind_speed ?? 0, from: steps[0].data.instant.details.wind_from_direction ?? 0 },
    updatedAt: Date.now(),
    hours,
  }
}

export function registerWeatherIpc() {
  ipcMain.handle('weather:get', async (_event, lat: unknown, lon: unknown): Promise<Weather | null> => {
    if (typeof lat !== 'number' || typeof lon !== 'number' || Math.abs(lat) > 90 || Math.abs(lon) > 180) return null
    // City-level is all a forecast needs, so no more than that is ever sent.
    const [roundedLat, roundedLon] = [lat, lon].map((n) => Math.round(n * 100) / 100)
    const key = `${roundedLat},${roundedLon}`
    const held = cache.get(key)
    if (held && Date.now() - held.at < FRESH_MS) return held.weather
    try {
      const weather = await read(roundedLat, roundedLon)
      cache.set(key, { at: Date.now(), weather })
      return weather
    } catch (error) {
      console.error('[weather] read failed:', error)
      // Offline for a moment: the last reading beats an empty card, and it says how old it is.
      return held?.weather ?? null
    }
  })

  /** Cities matching what was typed in Settings. */
  ipcMain.handle('weather:search', async (_event, query: unknown): Promise<Place[]> => {
    const text = typeof query === 'string' ? query.trim().slice(0, 80) : ''
    if (text.length < 2) return []
    try {
      const data = await getJson(`https://photon.komoot.io/api/?q=${encodeURIComponent(text)}&limit=5&lang=en`)
      return ((data.features ?? []) as any[]).map((feature) => ({
        name: [feature.properties.name, feature.properties.state, feature.properties.country]
          .filter(Boolean)
          .filter((part, i, all) => all.indexOf(part) === i)
          .join(', '),
        lat: feature.geometry.coordinates[1],
        lon: feature.geometry.coordinates[0],
      }))
    } catch (error) {
      console.error('[weather] search failed:', error)
      return []
    }
  })
}
