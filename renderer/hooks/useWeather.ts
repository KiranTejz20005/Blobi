import { useEffect, useState } from 'react'

/** Mirrors the types in main/ipc/weather.ts. */
export interface Place {
  name: string
  lat: number
  lon: number
}

export interface Weather {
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
  /** The hours ahead, in order. */
  hours: { at: number; temp: number; code: number; isDay: boolean }[]
  humidity: number | null
  precip: number | null
  days: { at: number; high: number; low: number; code: number }[]
}

const REFRESH_MS = 30 * 60_000

/** The forecast for `place`, re-read while the widget is on screen. */
export function useWeather(place: Place | null | undefined) {
  const [state, setState] = useState<{ weather: Weather | null; failed: boolean }>({ weather: null, failed: false })
  const lat = place?.lat
  const lon = place?.lon

  useEffect(() => {
    setState({ weather: null, failed: false })
    if (lat === undefined || lon === undefined) return
    let cancelled = false
    const read = () =>
      window.bridge
        ?.invoke<Weather | null>('weather:get', lat, lon)
        .then((weather) => !cancelled && setState({ weather, failed: !weather }))
        .catch(() => !cancelled && setState((held) => ({ ...held, failed: !held.weather })))
    void read()
    const timer = setInterval(read, REFRESH_MS)
    return () => {
      cancelled = true
      clearInterval(timer)
    }
  }, [lat, lon])

  return state
}
