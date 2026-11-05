import { useEffect, useState } from 'react'
import type { CalEvent } from '../../shared/ics'
import type { NewsItem } from '../../shared/rss'
import type { Place } from './useWeather'
import { untilLabel, type ReminderStore } from './useReminders'

export type { CalEvent, NewsItem }

/** Mirrors the readings in main/ipc/feeds.ts. */
export interface CoinReading {
  id: string
  name: string
  symbol: string
  price: number
  change: number | null
  trend: number[]
}
export interface AirReading {
  aqi: number | null
  pm25: number | null
  pm10: number | null
  uv: number | null
  updatedAt: number
}

interface Feed<T> {
  data: T | null
  /** The last read failed (and there is nothing held to show). */
  failed: boolean
  /** Waiting on the first answer. */
  loading: boolean
}

/**
 * Asks main for `channel(...args)` now and every `refreshMs`, while mounted.
 * Pass `args = null` to stay idle (no link or city chosen yet): nothing is requested.
 * Main holds the cache and the last good read, so this stays a thin poll.
 */
function useFeed<T>(channel: string, args: unknown[] | null, refreshMs: number): Feed<T> {
  const key = JSON.stringify(args)
  const [state, setState] = useState<Feed<T>>({ data: null, failed: false, loading: args !== null })

  useEffect(() => {
    if (args === null) {
      setState({ data: null, failed: false, loading: false })
      return
    }
    setState({ data: null, failed: false, loading: true })
    let cancelled = false
    const read = () =>
      window.bridge
        ?.invoke<T | null>(channel, ...args)
        .then((data) => !cancelled && setState((held) => ({ data: data ?? held.data, failed: !data && !held.data, loading: false })))
        .catch(() => !cancelled && setState((held) => ({ ...held, failed: !held.data, loading: false })))
    void read()
    const timer = setInterval(read, refreshMs)
    return () => {
      cancelled = true
      clearInterval(timer)
    }
  }, [channel, key, refreshMs])

  return state
}

/** The events of the calendar at `url` (a private .ics link), or idle with no link. */
export const useEvents = (url?: string) => useFeed<{ events: CalEvent[]; updatedAt: number }>('events:get', url ? [url] : null, 10 * 60_000)

/** The headlines of the feed at `url`. */
export const useNews = (url?: string) => useFeed<{ items: NewsItem[]; updatedAt: number }>('news:get', url ? [url] : null, 10 * 60_000)

/** Prices for these CoinGecko ids, in `currency`. */
export const useCrypto = (coins: string[], currency: string) => useFeed<CoinReading[]>('crypto:get', coins.length ? [coins, currency] : null, 2 * 60_000)

/** The air at `place`. */
export const useAir = (place?: Place | null) => useFeed<AirReading>('air:get', place ? [place.lat, place.lon] : null, 30 * 60_000)

/** One thing coming up, from a reminder or from the calendar. */
export interface Upcoming {
  id: string
  at: number
  title: string
  /** "in 25 min", "All day", "Now": how to say when. */
  when: string
  fromCalendar: boolean
}

/**
 * Reminders and calendar events as one list, soonest first, for what has yet to
 * end. An event under way says "Now"; an all-day one says "All day" (or its day).
 */
export function upcomingItems(reminders: ReminderStore, events: CalEvent[], now: number): Upcoming[] {
  const today = new Date(now).toDateString()
  const items: Upcoming[] = reminders.reminders
    .filter((r) => r.at > now)
    .map((r) => ({ id: `r:${r.id}`, at: r.at, title: r.message || 'Reminder', when: untilLabel(r.at, now), fromCalendar: false }))
  for (const e of events) {
    if (e.end <= now) continue
    const when = e.allDay
      ? e.start <= now || new Date(e.start).toDateString() === today
        ? 'All day'
        : new Date(e.start).toLocaleDateString(undefined, { weekday: 'short' })
      : e.start <= now
        ? 'Now'
        : untilLabel(e.start, now)
    items.push({ id: `e:${e.id}`, at: Math.max(e.start, now), title: e.title, when, fromCalendar: true })
  }
  return items.sort((a, b) => a.at - b.at)
}
