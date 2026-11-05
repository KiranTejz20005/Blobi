/**
 * The network-backed widgets: Events (a calendar link), Crypto, News and Air
 * quality. None of them runs unless the user turned the widget on and, where it
 * needs one, gave it a link or a city. What leaves the PC is only that link or
 * those coin names or those rounded coordinates. No account, no key, no tracking.
 *
 * - Events: the private .ics link the user pastes (Google, Outlook, iCloud).
 * - Crypto: CoinGecko's public markets endpoint.
 * - News: the RSS/Atom feed the user picks or pastes.
 * - Air quality: Open-Meteo's air-quality API (CC BY 4.0).
 */
import { app, ipcMain, shell } from 'electron'
import { parseIcs, type CalEvent } from '../../shared/ics'
import { parseFeed, type NewsItem } from '../../shared/rss'

const TIMEOUT_MS = 10_000
/** A calendar or feed bigger than this is not read: it is not what the widget wants. */
const MAX_BYTES = 4 * 1024 * 1024

/**
 * A link the user gave, made safe to fetch: https only (webcal:// is how calendars
 * are shared, and means https), and never this PC or its network.
 */
export const safeUrl = (raw: unknown): URL | null => {
  if (typeof raw !== 'string' || raw.length > 2000) return null
  try {
    const url = new URL(raw.trim().replace(/^webcals?:\/\//i, 'https://'))
    if (url.protocol !== 'https:') return null
    const host = url.hostname.toLowerCase()
    if (host === 'localhost' || host.endsWith('.local') || host.endsWith('.internal') || !host.includes('.')) return null
    // An address in the private ranges, written out.
    if (/^(10\.|127\.|0\.|169\.254\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.)/.test(host) || host.startsWith('[')) return null
    return url
  } catch {
    return null
  }
}

const headers = () => ({ 'User-Agent': `NotchForYou/${app.getVersion()} github.com/KiranTejz20005/NotchForYou`, Accept: '*/*' })

/** The body of `url` as text, refusing anything over MAX_BYTES. */
const getText = async (url: URL | string) => {
  const response = await fetch(url, { headers: headers(), signal: AbortSignal.timeout(TIMEOUT_MS), redirect: 'follow' })
  if (!response.ok) throw new Error(`HTTP ${response.status}`)
  const declared = Number(response.headers.get('content-length') ?? 0)
  if (declared > MAX_BYTES) throw new Error('too large')
  const buffer = await response.arrayBuffer()
  if (buffer.byteLength > MAX_BYTES) throw new Error('too large')
  return new TextDecoder().decode(buffer)
}

const getJson = async (url: string) => JSON.parse(await getText(url)) as any

/** One cache for all four: key → value and when it was read. A failed refresh serves the last good read. */
const cache = new Map<string, { at: number; value: unknown }>()
/** Backoff tracker for failed endpoints to prevent repeated hammering and log spam. */
const failedBackoff = new Map<string, { at: number; error: string }>()
const BACKOFF_MS = 60_000

const cached = async <T>(key: string, freshMs: number, read: () => Promise<T>): Promise<T | null> => {
  const held = cache.get(key)
  if (held && Date.now() - held.at < freshMs) return held.value as T

  // If this endpoint failed recently, return held value or null during backoff
  const failure = failedBackoff.get(key)
  if (failure && Date.now() - failure.at < BACKOFF_MS) {
    return (held?.value as T | undefined) ?? null
  }

  try {
    const value = await read()
    cache.set(key, { at: Date.now(), value })
    failedBackoff.delete(key)
    return value
  } catch (error) {
    const msg = (error as Error).message
    // Only log warning on initial failure or if the error message changes
    if (!failure || failure.error !== msg) {
      console.warn(`[feeds] ${key.split(':')[0]} feed unavailable:`, msg)
    }
    failedBackoff.set(key, { at: Date.now(), error: msg })
    return (held?.value as T | undefined) ?? null
  }
}

// ── Events ──────────────────────────────────────────────────────────────────

export interface EventsReading {
  events: CalEvent[]
  updatedAt: number
}

// ── News ────────────────────────────────────────────────────────────────────

export interface NewsReading {
  items: NewsItem[]
  updatedAt: number
}

/** The links last handed to the page: the only ones the page can ask to open. */
const offered = new Set<string>()

// ── Crypto ──────────────────────────────────────────────────────────────────

export interface CoinReading {
  id: string
  name: string
  symbol: string
  price: number
  /** Percent over 24 hours. */
  change: number | null
  /** The last week, hourly, oldest first. */
  trend: number[]
}

const COIN_ID = /^[a-z0-9-]{1,40}$/
const CURRENCY = /^[a-z]{3}$/

// ── Air quality ─────────────────────────────────────────────────────────────

export interface AirReading {
  /** US AQI, 0–500. */
  aqi: number | null
  pm25: number | null
  pm10: number | null
  uv: number | null
  updatedAt: number
}

export function registerFeedsIpc() {
  ipcMain.handle('events:get', async (_event, link: unknown): Promise<EventsReading | null> => {
    const url = safeUrl(link)
    if (!url) return null
    return cached(`events:${url.href}`, 10 * 60_000, async () => {
      const text = await getText(url)
      if (!/BEGIN:VCALENDAR/i.test(text)) {
        if (/<!DOCTYPE|<html/i.test(text)) {
          throw new Error('URL returns a web page instead of an iCalendar (.ics) feed')
        }
        throw new Error('link does not return an iCalendar (.ics) stream')
      }
      const now = Date.now()
      // From the start of today (so an all-day event still shows) to a month out.
      const startOfToday = new Date()
      startOfToday.setHours(0, 0, 0, 0)
      return { events: parseIcs(text, startOfToday.getTime(), now + 31 * 86_400_000), updatedAt: now }
    })
  })

  ipcMain.handle('news:get', async (_event, link: unknown): Promise<NewsReading | null> => {
    const url = safeUrl(link)
    if (!url) return null
    const reading = await cached(`news:${url.href}`, 10 * 60_000, async () => {
      const items = parseFeed(await getText(url), 20)
      if (items.length === 0) throw new Error('no items')
      return { items, updatedAt: Date.now() }
    })
    for (const item of reading?.items ?? []) offered.add(item.link)
    return reading
  })

  /** Opens a headline in the browser: only a link a feed handed out, never one the page made up. */
  ipcMain.handle('news:open', async (_event, link: unknown) => {
    if (typeof link === 'string' && offered.has(link)) await shell.openExternal(link)
  })

  ipcMain.handle('crypto:get', async (_event, ids: unknown, currency: unknown): Promise<CoinReading[] | null> => {
    if (!Array.isArray(ids) || typeof currency !== 'string') return null
    const coins = ids.filter((id): id is string => typeof id === 'string' && COIN_ID.test(id)).slice(0, 8)
    const vs = currency.toLowerCase()
    if (coins.length === 0 || !CURRENCY.test(vs)) return null
    return cached(`crypto:${vs}:${coins.join(',')}`, 2 * 60_000, async () => {
      const data = await getJson(`https://api.coingecko.com/api/v3/coins/markets?vs_currency=${vs}&ids=${coins.join(',')}&sparkline=true&price_change_percentage=24h`)
      if (!Array.isArray(data)) throw new Error('unexpected reply')
      const readings: CoinReading[] = data.map((coin: any) => ({
        id: String(coin.id),
        name: String(coin.name),
        symbol: String(coin.symbol).toUpperCase(),
        price: Number(coin.current_price),
        change: typeof coin.price_change_percentage_24h === 'number' ? coin.price_change_percentage_24h : null,
        trend: Array.isArray(coin.sparkline_in_7d?.price) ? coin.sparkline_in_7d.price.filter((n: unknown) => typeof n === 'number') : [],
      }))
      // In the order the user chose them.
      return coins.flatMap((id) => readings.filter((r) => r.id === id))
    })
  })

  ipcMain.handle('air:get', async (_event, lat: unknown, lon: unknown): Promise<AirReading | null> => {
    if (typeof lat !== 'number' || typeof lon !== 'number' || !Number.isFinite(lat) || !Number.isFinite(lon)) return null
    // Rounded to about a kilometre: no need to say more to know the air.
    const [rlat, rlon] = [Math.round(lat * 100) / 100, Math.round(lon * 100) / 100]
    return cached(`air:${rlat},${rlon}`, 30 * 60_000, async () => {
      const data = await getJson(`https://air-quality-api.open-meteo.com/v1/air-quality?latitude=${rlat}&longitude=${rlon}&current=us_aqi,pm2_5,pm10,uv_index`)
      const current = data.current ?? {}
      const num = (v: unknown) => (typeof v === 'number' ? v : null)
      return { aqi: num(current.us_aqi), pm25: num(current.pm2_5), pm10: num(current.pm10), uv: num(current.uv_index), updatedAt: Date.now() }
    })
  })
}
