/**
 * Widgets that read something real and say so when they have nothing: Events
 * (your calendar link), Air quality, Sunrise & sunset, Crypto, News, Focus,
 * Habits and Water. None invents a reading. With no link, city or coin chosen
 * (or with the network down) the widget says what it needs, not a made-up number.
 */
import React, { useState } from 'react'
import { AnimatePresence, motion } from 'motion/react'
import { Check, Droplet, Flame, Minus, Plus, Sunrise, Sunset, TrendingDown, TrendingUp, X } from 'lucide-react'
import { Tile, TILE } from '../ui/tile'
import { Ring, Rolling, Title, stop } from '../ui/widgetParts'
import { useWidgetSize } from '../ui/sizeContext'
import { glide, press } from '../../lib/motion'
import { span, type SizeKey } from '../../lib/widgets'
import { sunTimes } from '../../lib/sun'
import { MAX_HABITS, dayKey, lastDays, streak, toggleDay, type Habit } from '../../lib/habits'
import { useNow } from '../../hooks/useNow'
import { useStored } from '../../hooks/useStored'
import { useAir, useCrypto, useEvents, useNews, type CalEvent, type CoinReading } from '../../hooks/useFeeds'
import type { Place } from '../../hooks/useWeather'

const MEDIUM = span(4)

/** The Tile for a size: Small is a square, Medium is wide, Large is wide and tall. */
const Frame: React.FC<{ size: SizeKey; children: React.ReactNode; glow?: string; className?: string }> = ({ size, children, glow, className }) => (
  <Tile width={size === 'S' ? TILE : MEDIUM} height={size === 'L' ? span(4) : undefined} glow={glow} className={className}>
    {children}
  </Tile>
)

/** What a widget says when it has nothing to show yet, and what to do about it. */
const Needs: React.FC<{ size: SizeKey; title: string; color: string; children: React.ReactNode }> = ({ size, title, color, children }) => (
  <Frame size={size}>
    <div className="flex h-full flex-col">
      <Title color={color}>{title}</Title>
      <span className="t-callout mt-auto !font-normal leading-snug text-white/70">{children}</span>
    </div>
  </Frame>
)

const clock = (ms: number) => new Date(ms).toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' })

// ── Events ──────────────────────────────────────────────────────────────────

const dayHeading = (ms: number, now: number) => {
  const day = new Date(ms)
  const diff = Math.round((new Date(day.getFullYear(), day.getMonth(), day.getDate()).getTime() - new Date(new Date(now).getFullYear(), new Date(now).getMonth(), new Date(now).getDate()).getTime()) / 86_400_000)
  return diff <= 0 ? 'Today' : diff === 1 ? 'Tomorrow' : day.toLocaleDateString(undefined, { weekday: 'long', day: 'numeric', month: 'short' })
}

const EventRow: React.FC<{ event: CalEvent; now: number; compact?: boolean }> = ({ event, now, compact }) => {
  const live = event.start <= now && event.end > now && !event.allDay
  const when = event.allDay ? 'All day' : `${clock(event.start)} – ${clock(event.end)}`
  return (
    <div className="flex min-w-0 items-stretch gap-2">
      <span className={`w-[3px] shrink-0 rounded-full ${live ? 'bg-ios-orange' : 'bg-ios-blue'}`} />
      <div className="min-w-0 flex-1">
        <span className={`block min-w-0 truncate font-medium leading-tight text-white [overflow-wrap:anywhere] ${compact ? 'text-[12px]' : 'text-[12.5px]'}`} title={event.title}>{event.title}</span>
        <span className="t-caption block min-w-0 truncate leading-tight" title={event.location ? `${when} · ${event.location}` : when}>
          {live && <span className="font-semibold text-ios-orange">Now · </span>}
          {when}
          {event.location ? ` · ${event.location}` : ''}
        </span>
      </div>
    </div>
  )
}

export const EventsWidget: React.FC<{ url?: string }> = ({ url }) => {
  const size = useWidgetSize('M')
  const now = useNow().getTime()
  const { data, failed, loading } = useEvents(url)

  if (!url) return <Needs size={size} title="Events" color="var(--color-ios-red)">Paste your calendar link in Settings, under Widgets.</Needs>
  if (!data) return <Needs size={size} title="Events" color="var(--color-ios-red)">{failed ? "Can't read that calendar. Check the link in Settings." : loading ? 'Loading…' : ''}</Needs>

  const upcoming = data.events.filter((e) => e.end > now)

  if (size === 'S') {
    const next = upcoming[0]
    return (
      <Frame size="S">
        <div className="flex h-full flex-col">
          <Title color="var(--color-ios-red)">{next ? (next.start <= now && !next.allDay ? 'Now' : dayHeading(next.start, now)) : 'Events'}</Title>
          {next ? (
            <>
              <span className="t-title mt-2 line-clamp-3 !text-[14px]">{next.title}</span>
              <span className="t-caption mt-auto leading-tight">{next.allDay ? 'All day' : `${clock(next.start)} – ${clock(next.end)}`}</span>
            </>
          ) : (
            <span className="t-callout mt-auto !font-normal text-white/70">Nothing coming up</span>
          )}
        </div>
      </Frame>
    )
  }

  if (size === 'L') {
    const groups: { heading: string; events: CalEvent[] }[] = []
    for (const e of upcoming.slice(0, 8)) {
      const heading = dayHeading(Math.max(e.start, now), now)
      const last = groups[groups.length - 1]
      if (last && last.heading === heading) last.events.push(e)
      else groups.push({ heading, events: [e] })
    }
    return (
      <Frame size="L">
        <div className="flex h-full flex-col">
          <Title color="var(--color-ios-red)">Events</Title>
          <div className="mt-2.5 flex min-h-0 flex-1 flex-col gap-2.5 overflow-hidden">
            {groups.length === 0 && <span className="t-callout !font-normal text-white/70">Nothing coming up</span>}
            {groups.map((g) => (
              <div key={g.heading} className="flex flex-col gap-1.5">
                <span className="t-eyebrow">{g.heading}</span>
                {g.events.map((e) => <EventRow key={e.id} event={e} now={now} compact />)}
              </div>
            ))}
          </div>
        </div>
      </Frame>
    )
  }

  return (
    <Frame size="M">
      <div className="flex h-full flex-col">
        <Title color="var(--color-ios-red)">Events</Title>
        <div className="mt-2 flex flex-1 flex-col justify-around">
          {upcoming.length === 0 && <span className="t-callout !font-normal text-white/70">Nothing coming up</span>}
          {upcoming.slice(0, 3).map((e) => <EventRow key={e.id} event={e} now={now} />)}
        </div>
      </div>
    </Frame>
  )
}

// ── Air quality ─────────────────────────────────────────────────────────────

/** US AQI bands, as the EPA names them. */
const aqiBand = (aqi: number) =>
  aqi <= 50 ? { label: 'Good', color: 'var(--color-ios-green)' }
  : aqi <= 100 ? { label: 'Moderate', color: 'var(--color-ios-yellow)' }
  : aqi <= 150 ? { label: 'Unhealthy for sensitive groups', color: 'var(--color-ios-orange)' }
  : aqi <= 200 ? { label: 'Unhealthy', color: 'var(--color-ios-red)' }
  : aqi <= 300 ? { label: 'Very unhealthy', color: 'var(--color-ios-purple)' }
  : { label: 'Hazardous', color: '#a52a4a' }

/** The WHO's UV index bands. */
const uvBand = (uv: number) => (uv < 3 ? 'Low' : uv < 6 ? 'Moderate' : uv < 8 ? 'High' : uv < 11 ? 'Very high' : 'Extreme')

export const AirQualityWidget: React.FC<{ place?: Place | null }> = ({ place }) => {
  const size = useWidgetSize('S')
  const { data, failed, loading } = useAir(place)
  if (!place) return <Needs size={size} title="Air quality" color="var(--color-ios-green)">Choose a city in Settings, under Widgets.</Needs>
  if (!data || data.aqi == null) return <Needs size={size} title="Air quality" color="var(--color-ios-green)">{failed ? "Can't reach the air readings right now." : loading ? 'Loading…' : 'No reading for this place.'}</Needs>
  const band = aqiBand(data.aqi)
  const city = place.name.split(',')[0]

  if (size === 'M') {
    const fact = (label: string, value: string, sub?: string) => (
      <div className="min-w-0">
        <span className="t-eyebrow block">{label}</span>
        <span className="t-headline mt-1 block">{value}</span>
        {sub && <span className="t-caption block truncate leading-tight">{sub}</span>}
      </div>
    )
    return (
      <Frame size="M">
        <div className="flex h-full items-center gap-4">
          <div className="flex shrink-0 flex-col items-center gap-1.5">
            <Ring size={74} share={Math.min(1, data.aqi / 300)} color={band.color} stroke={7}>
              <Rolling value={String(Math.round(data.aqi))} className="t-headline" />
            </Ring>
            <span className="t-caption leading-none">AQI · {city}</span>
          </div>
          <div className="flex min-w-0 flex-1 flex-col gap-2.5">
            <span className="t-title truncate" style={{ color: band.color }}>{band.label}</span>
            <div className="grid grid-cols-3 gap-2">
              {fact('UV', data.uv == null ? '—' : data.uv.toFixed(0), data.uv == null ? undefined : uvBand(data.uv))}
              {fact('PM2.5', data.pm25 == null ? '—' : data.pm25.toFixed(0), 'µg/m³')}
              {fact('PM10', data.pm10 == null ? '—' : data.pm10.toFixed(0), 'µg/m³')}
            </div>
          </div>
        </div>
      </Frame>
    )
  }

  return (
    <Frame size="S">
      <div className="flex h-full flex-col">
        <Title color={band.color}>Air · {city}</Title>
        <div className="my-auto flex items-center gap-3">
          <Ring size={50} share={Math.min(1, data.aqi / 300)} color={band.color}>
            <Rolling value={String(Math.round(data.aqi))} className="text-[15px] font-semibold leading-none text-white" />
          </Ring>
          <span className="t-callout min-w-0 !font-semibold leading-tight text-white">{band.label.replace(' for sensitive groups', '')}</span>
        </div>
        <span className="t-caption leading-none">{data.uv != null ? `UV ${data.uv.toFixed(0)} · ${uvBand(data.uv)}` : 'US AQI'}</span>
      </div>
    </Frame>
  )
}

// ── Sunrise & sunset ────────────────────────────────────────────────────────

const lengthLabel = (ms: number) => `${Math.floor(ms / 3_600_000)}h ${Math.round((ms % 3_600_000) / 60_000)}m`

export const SunWidget: React.FC<{ place?: Place | null }> = ({ place }) => {
  const size = useWidgetSize('S')
  const now = useNow().getTime()
  if (!place) return <Needs size={size} title="Sun" color="var(--color-ios-orange)">Choose a city in Settings, under Widgets.</Needs>

  const today = sunTimes(new Date(now), place.lat, place.lon)
  if (today.sunrise === null || today.sunset === null) {
    return <Needs size={size} title="Sun" color="var(--color-ios-orange)">{today.polar === 'day' ? 'The sun does not set today.' : 'The sun does not rise today.'}</Needs>
  }
  const { sunrise, sunset } = today
  const daylight = sunset - sunrise
  const up = now >= sunrise && now < sunset
  const next = now < sunrise ? { label: 'Sunrise', at: sunrise, Icon: Sunrise } : now < sunset ? { label: 'Sunset', at: sunset, Icon: Sunset } : { label: 'Sunrise', at: sunTimes(new Date(now + 86_400_000), place.lat, place.lon).sunrise ?? sunrise, Icon: Sunrise }
  const city = place.name.split(',')[0]

  if (size === 'M') {
    // The sun rides an arc from the left horizon to the right; at night it waits at the end it is nearest.
    const t = Math.min(1, Math.max(0, (now - sunrise) / daylight))
    const W = 254
    const H = 74
    const rx = (W - 20) / 2
    const x = W / 2 - rx * Math.cos(Math.PI * t)
    const y = H - 8 - (H - 18) * Math.sin(Math.PI * t)
    return (
      <Frame size="M" glow={up ? 'linear-gradient(180deg, #1a3f6e, #1c1c1e 90%)' : 'linear-gradient(180deg, #0b1533, #1c1c1e 90%)'}>
        <div className="flex h-full flex-col">
          <div className="flex items-baseline justify-between">
            <Title color="var(--color-ios-orange)">Sun · {city}</Title>
            <span className="t-caption">{up ? `${lengthLabel(sunset - now)} of daylight left` : `${next.label} ${clock(next.at)}`}</span>
          </div>
          <svg viewBox={`0 0 ${W} ${H}`} width="100%" height={H} className="mt-1" aria-hidden>
            <line x1={0} x2={W} y1={H - 8} y2={H - 8} stroke="rgba(255,255,255,0.25)" strokeWidth={1} />
            <path d={`M 10 ${H - 8} A ${rx} ${H - 18} 0 0 1 ${W - 10} ${H - 8}`} fill="none" stroke="rgba(255,255,255,0.28)" strokeWidth={1.5} strokeDasharray="3 4" />
            <circle cx={x} cy={y} r={up ? 6 : 4.5} fill={up ? '#ffd60a' : 'rgba(255,255,255,0.5)'} />
          </svg>
          <div className="mt-auto flex justify-between">
            <div>
              <span className="t-eyebrow flex items-center gap-1"><Sunrise size={11} strokeWidth={2.4} />Sunrise</span>
              <span className="t-title mt-0.5 block">{clock(sunrise)}</span>
            </div>
            <div className="text-right">
              <span className="t-eyebrow flex items-center justify-end gap-1"><Sunset size={11} strokeWidth={2.4} />Sunset</span>
              <span className="t-title mt-0.5 block">{clock(sunset)}</span>
            </div>
          </div>
        </div>
      </Frame>
    )
  }

  return (
    <Frame size="S" glow={up ? 'linear-gradient(180deg, #1a3f6e, #1c1c1e 95%)' : 'linear-gradient(180deg, #0b1533, #1c1c1e 95%)'}>
      <div className="flex h-full flex-col">
        <div className="flex items-start justify-between gap-2">
          <Title color="var(--color-ios-orange)">{next.label}</Title>
          <next.Icon size={16} strokeWidth={2.2} className="shrink-0 text-ios-orange" />
        </div>
        <span className="t-headline mt-2 !text-[26px]">{clock(next.at)}</span>
        <span className="t-caption mt-1 leading-tight">{up ? `${lengthLabel(sunset - now)} of daylight left` : `${lengthLabel(daylight)} of daylight`}</span>
        <span className="t-caption mt-auto truncate leading-none">{next.label === 'Sunset' ? `Sunrise was ${clock(sunrise)}` : `Sunset ${clock(sunset)}`}</span>
      </div>
    </Frame>
  )
}

// ── Crypto ──────────────────────────────────────────────────────────────────

const money = (price: number, currency: string) => {
  try {
    return new Intl.NumberFormat(undefined, { style: 'currency', currency: currency.toUpperCase(), maximumFractionDigits: price >= 100 ? 0 : price >= 1 ? 2 : 4 }).format(price)
  } catch {
    return `${price.toFixed(2)} ${currency.toUpperCase()}`
  }
}

/** A line over `values`, scaled to its own range; green if it ended up, red if down. */
const Trend: React.FC<{ values: number[]; width: number; height: number; className?: string }> = ({ values, width, height, className }) => {
  if (values.length < 2) return <span style={{ width, height }} className={className} />
  const lo = Math.min(...values)
  const hi = Math.max(...values)
  const range = hi - lo || 1
  const points = values.map((v, i) => `${(i / (values.length - 1)) * width},${height - 2 - ((v - lo) / range) * (height - 4)}`).join(' ')
  const up = values[values.length - 1] >= values[0]
  return (
    <svg viewBox={`0 0 ${width} ${height}`} width={width} height={height} aria-hidden className={className}>
      <polyline points={points} fill="none" stroke={up ? 'var(--color-ios-green)' : 'var(--color-ios-red)'} strokeWidth={1.5} strokeLinejoin="round" strokeLinecap="round" />
    </svg>
  )
}

const Change: React.FC<{ value: number | null; className?: string }> = ({ value, className = '' }) => {
  if (value == null) return <span className={`t-caption ${className}`}>—</span>
  const up = value >= 0
  const Icon = up ? TrendingUp : TrendingDown
  return (
    <span className={`inline-flex items-center gap-0.5 text-[11.5px] font-semibold leading-none ${up ? 'text-ios-green' : 'text-ios-red'} ${className}`}>
      <Icon size={11} strokeWidth={2.6} />
      {Math.abs(value).toFixed(1)}%
    </span>
  )
}

export const CryptoWidget: React.FC<{ coins: string[]; currency: string }> = ({ coins, currency }) => {
  const size = useWidgetSize('M')
  const { data, failed, loading } = useCrypto(coins, currency)
  if (coins.length === 0) return <Needs size={size} title="Crypto" color="var(--color-ios-orange)">Pick coins in Settings, under Widgets.</Needs>
  if (!data || data.length === 0) return <Needs size={size} title="Crypto" color="var(--color-ios-orange)">{failed ? "Can't reach the price feed right now." : loading ? 'Loading…' : 'No prices.'}</Needs>

  if (size === 'S') {
    const c = data[0]
    return (
      <Frame size="S">
        <div className="flex h-full flex-col">
          <div className="flex items-baseline justify-between gap-2">
            <Title color="var(--color-ios-orange)">{c.symbol}</Title>
            <Change value={c.change} />
          </div>
          <span className="t-headline mt-2 block truncate !text-[22px]">{money(c.price, currency)}</span>
          <Trend values={c.trend} width={108} height={36} className="mt-auto w-full" />
        </div>
      </Frame>
    )
  }

  const rows = data.slice(0, size === 'L' ? 6 : 3)
  const row = (c: CoinReading, big: boolean) => (
    <div key={c.id} className="flex min-w-0 items-center gap-3">
      <div className="min-w-0 flex-1">
        <span className="block truncate text-[13px] font-semibold leading-none text-white">{c.symbol}</span>
        <span className="t-caption mt-1 block truncate leading-none">{c.name}</span>
      </div>
      <Trend values={c.trend} width={big ? 74 : 60} height={big ? 28 : 24} />
      <div className="w-[86px] shrink-0 text-right">
        <span className="block truncate text-[13px] font-semibold leading-none tabular-nums text-white">{money(c.price, currency)}</span>
        <Change value={c.change} className="mt-1" />
      </div>
    </div>
  )
  return (
    <Frame size={size}>
      <div className="flex h-full flex-col">
        <Title color="var(--color-ios-orange)">Crypto</Title>
        <div className={`mt-2.5 flex flex-1 flex-col ${size === 'L' ? 'justify-between' : 'justify-around'}`}>{rows.map((c) => row(c, size === 'L'))}</div>
      </div>
    </Frame>
  )
}

// ── News ────────────────────────────────────────────────────────────────────

const ago = (at: number, now: number) => {
  if (!at) return ''
  const minutes = Math.max(0, Math.round((now - at) / 60_000))
  return minutes < 1 ? 'now' : minutes < 60 ? `${minutes}m` : minutes < 1440 ? `${Math.round(minutes / 60)}h` : `${Math.round(minutes / 1440)}d`
}

export const NewsWidget: React.FC<{ feed?: string }> = ({ feed }) => {
  const size = useWidgetSize('M')
  const now = useNow().getTime()
  const { data, failed, loading } = useNews(feed)
  if (!feed) return <Needs size={size} title="News" color="var(--color-ios-pink)">Pick a news source in Settings, under Widgets.</Needs>
  if (!data) return <Needs size={size} title="News" color="var(--color-ios-pink)">{failed ? "Can't read that feed. Check it in Settings." : loading ? 'Loading…' : ''}</Needs>

  const shown = data.items.slice(0, size === 'L' ? 6 : 3)
  return (
    <Frame size={size === 'L' ? 'L' : 'M'}>
      <div className="flex h-full flex-col" onClick={stop}>
        <Title color="var(--color-ios-pink)">{data.items[0]?.source || 'News'}</Title>
        <div className="mt-2 flex min-h-0 flex-1 flex-col justify-around overflow-hidden">
          {shown.map((item) => (
            <button
              key={item.link}
              type="button"
              onClick={() => void window.bridge?.invoke('news:open', item.link)}
              className="group block w-full min-w-0 rounded-[6px] text-left outline-none focus-visible:outline-2 focus-visible:outline-ios-blue"
              title="Open in your browser"
            >
              <span className={`block font-medium leading-snug text-white transition-colors group-hover:text-white/75 ${size === 'L' ? 'line-clamp-2 text-[12.5px]' : 'truncate text-[12.5px]'}`}>{item.title}</span>
              <span className="t-caption block leading-tight">{ago(item.at, now)}</span>
            </button>
          ))}
        </div>
      </div>
    </Frame>
  )
}

// ── Focus ───────────────────────────────────────────────────────────────────

export interface FocusStats {
  today: { sessions: number; minutes: number }
  /** Minutes per day this week, Monday first. */
  week: number[]
  /** Index of today in `week`. */
  weekday: number
}

const hoursMinutes = (minutes: number) => (minutes >= 60 ? `${Math.floor(minutes / 60)}h ${minutes % 60}m` : `${minutes}m`)
const DAY_LETTERS = ['M', 'T', 'W', 'T', 'F', 'S', 'S']

export const FocusStatsWidget: React.FC<{ focus: FocusStats }> = ({ focus }) => {
  const size = useWidgetSize('S')
  const total = focus.week.reduce((a, b) => a + b, 0)
  const best = Math.max(...focus.week, 1)

  const bars = (height: number) => (
    <div className="flex items-end justify-between gap-1.5" style={{ height }}>
      {focus.week.map((minutes, i) => (
        <div key={i} className="flex flex-1 flex-col items-center gap-1">
          <div className="flex w-full flex-1 items-end">
            <motion.span
              className="w-full rounded-[4px]"
              style={{ background: i === focus.weekday ? 'var(--color-ios-orange)' : 'rgba(255,255,255,0.22)', minHeight: 3 }}
              initial={false}
              animate={{ height: `${Math.max(4, (minutes / best) * 100)}%` }}
              transition={glide}
              title={`${DAY_LETTERS[i]}: ${hoursMinutes(minutes)}`}
            />
          </div>
          <span className={`text-[10px] font-semibold leading-none ${i === focus.weekday ? 'text-white' : 'text-white/45'}`}>{DAY_LETTERS[i]}</span>
        </div>
      ))}
    </div>
  )

  if (size === 'S') {
    return (
      <Frame size="S">
        <div className="flex h-full flex-col">
          <Title color="var(--color-ios-orange)">Focus</Title>
          <span className="t-headline mt-auto block !text-[28px]">{hoursMinutes(focus.today.minutes)}</span>
          <span className="t-caption mt-1 leading-none">{focus.today.sessions === 1 ? '1 session today' : `${focus.today.sessions} sessions today`}</span>
        </div>
      </Frame>
    )
  }

  if (size === 'L') {
    const days = focus.week.filter((m) => m > 0).length
    return (
      <Frame size="L">
        <div className="flex h-full flex-col">
          <Title color="var(--color-ios-orange)">Focus</Title>
          <div className="mt-3 flex items-end justify-between">
            <div>
              <span className="t-display block">{hoursMinutes(focus.today.minutes)}</span>
              <span className="t-caption mt-1 block">{focus.today.sessions === 1 ? '1 session today' : `${focus.today.sessions} sessions today`}</span>
            </div>
            <div className="text-right">
              <span className="t-headline block">{hoursMinutes(total)}</span>
              <span className="t-caption mt-1 block">this week</span>
            </div>
          </div>
          <div className="mt-4 flex-1">{bars(140)}</div>
          <div className="mt-3 flex justify-between border-t border-white/[0.08] pt-2">
            <span className="t-caption">Active {days} of 7 days</span>
            <span className="t-caption">Daily average {hoursMinutes(Math.round(total / 7))}</span>
          </div>
        </div>
      </Frame>
    )
  }

  return (
    <Frame size="M">
      <div className="flex h-full gap-4">
        <div className="flex w-[96px] shrink-0 flex-col">
          <Title color="var(--color-ios-orange)">Focus</Title>
          <span className="t-headline mt-auto block !text-[26px]">{hoursMinutes(focus.today.minutes)}</span>
          <span className="t-caption mt-1 leading-tight">{focus.today.sessions === 1 ? '1 session' : `${focus.today.sessions} sessions`} today</span>
        </div>
        <div className="min-w-0 flex-1">{bars(96)}</div>
      </div>
    </Frame>
  )
}

// ── Habits ──────────────────────────────────────────────────────────────────

const newId = () => `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`

export const HabitsWidget: React.FC = () => {
  const size = useWidgetSize('M')
  const now = useNow()
  const [habits, setHabits] = useStored<Habit[]>('habits', [])
  const [draft, setDraft] = useState('')
  const today = dayKey(now)

  const add = () => {
    const name = draft.trim()
    if (!name || habits.length >= MAX_HABITS) return
    setHabits((list) => [...list, { id: newId(), name: name.slice(0, 28), days: [] }])
    setDraft('')
  }
  const rowsShown = size === 'L' ? 7 : size === 'M' ? 3 : 2
  const shown = habits.slice(0, rowsShown)

  const field = (
    <form
      className="flex items-center gap-1.5"
      onSubmit={(event) => {
        event.preventDefault()
        add()
      }}
    >
      <input
        aria-label="New habit"
        value={draft}
        maxLength={28}
        onChange={(event) => setDraft(event.target.value)}
        onKeyDown={(event) => event.stopPropagation()}
        placeholder="New habit"
        className="t-callout h-[24px] min-w-0 flex-1 rounded-[8px] bg-white/[0.08] px-2 !font-normal text-white outline-none placeholder:text-white/45 focus:bg-white/[0.12]"
      />
      <button type="submit" aria-label="Add habit" disabled={!draft.trim()} className="grid h-[24px] w-[24px] shrink-0 place-items-center rounded-full bg-white/[0.14] text-white transition-opacity disabled:opacity-35">
        <Plus size={13} strokeWidth={2.6} />
      </button>
    </form>
  )

  return (
    <Frame size={size} className={size === 'S' ? '!p-2.5' : undefined}>
      <div className="flex h-full flex-col" onClick={stop}>
        <div className="flex items-baseline justify-between">
          <Title color="var(--color-ios-green)">Habits</Title>
          {habits.length > 0 && <span className="t-caption">{habits.filter((h) => h.days.includes(today)).length}/{habits.length} today</span>}
        </div>
        <div className={`mt-1.5 flex min-h-0 flex-1 flex-col ${habits.length > rowsShown && size !== 'L' ? 'justify-start gap-1' : 'justify-around'} overflow-hidden`}>
          {habits.length === 0 && <span className="t-callout !font-normal leading-snug text-white/65">Add something you want to do every day.</span>}
          {shown.map((habit) => {
            const done = habit.days.includes(today)
            const run = streak(habit, now)
            return (
              <div key={habit.id} className="group flex min-w-0 items-center gap-1.5">
                <motion.button
                  type="button"
                  aria-label={`${habit.name}: ${done ? 'done today, tap to undo' : 'mark done today'}`}
                  aria-pressed={done}
                  whileTap={{ scale: 0.96 }}
                  transition={press}
                  onClick={() => setHabits((list) => list.map((h) => (h.id === habit.id ? toggleDay(h, today) : h)))}
                  className={`grid h-[22px] w-[22px] shrink-0 place-items-center rounded-full border-2 transition-[background-color,border-color,color,transform] duration-150 ease-out ${done ? 'border-ios-green bg-ios-green text-black' : 'border-white/30 text-transparent hover:border-white/60'}`}
                >
                  <AnimatePresence initial={false} mode="wait">
                    {done && (
                      <motion.span
                        key="check"
                        initial={{ opacity: 0, scale: 0.92 }}
                        animate={{ opacity: 1, scale: 1 }}
                        exit={{ opacity: 0, scale: 0.92 }}
                        transition={press}
                        className="grid place-items-center"
                      >
                        <Check size={13} strokeWidth={3.2} />
                      </motion.span>
                    )}
                  </AnimatePresence>
                </motion.button>
                <span className={`t-callout min-w-0 flex-1 truncate !font-medium ${done ? 'text-white/55' : 'text-white'}`}>{habit.name}</span>
                {size !== 'S' && (
                  <span className="flex shrink-0 gap-[3px]" aria-hidden>
                    {lastDays(habit, now, 7).map((d) => (
                      <span key={d.key} className={`h-[7px] w-[7px] rounded-full ${d.done ? 'bg-ios-green' : 'bg-white/[0.16]'}`} />
                    ))}
                  </span>
                )}
                <span className="inline-flex w-[26px] shrink-0 items-center justify-end gap-0.5 text-[11px] font-semibold leading-none text-ios-orange" title={`${run} day streak`}>
                  {run > 0 && <Flame size={11} strokeWidth={2.4} fill="currentColor" />}
                  {run > 0 ? run : ''}
                </span>
                {size !== 'S' && (
                  <button
                    type="button"
                    aria-label={`Remove ${habit.name}`}
                    onClick={() => setHabits((list) => list.filter((h) => h.id !== habit.id))}
                    className="grid h-[16px] w-[16px] shrink-0 place-items-center rounded-full text-white/30 opacity-0 transition-opacity hover:text-white focus-visible:opacity-100 group-hover:opacity-100"
                  >
                    <X size={11} strokeWidth={2.6} />
                  </button>
                )}
              </div>
            )
          })}
        </div>
        {habits.length < MAX_HABITS && (size !== 'S' || habits.length < 2) && <div className="mt-1">{field}</div>}
      </div>
    </Frame>
  )
}

// ── Water ───────────────────────────────────────────────────────────────────

const GLASS_ML = 250

export const WaterWidget: React.FC<{ goal: number }> = ({ goal }) => {
  const size = useWidgetSize('S')
  const now = useNow()
  const today = dayKey(now)
  const [stored, setStored] = useStored<{ day: string; count: number }>('water', { day: today, count: 0 })
  // A new day starts at zero, whenever the notch was last opened.
  const count = stored.day === today ? stored.count : 0
  const change = (delta: number) => setStored({ day: today, count: Math.max(0, Math.min(40, count + delta)) })
  const reached = count >= goal

  const buttons = (box: 'S' | 'M') => (
    <div className="flex items-center gap-1.5">
      <motion.button type="button" aria-label="Remove a glass" disabled={count === 0} whileTap={{ scale: 0.96 }} transition={press} onClick={(event) => { stop(event); change(-1) }} className={`grid place-items-center rounded-full bg-white/[0.12] text-white transition-opacity disabled:opacity-30 ${box === 'M' ? 'h-8 w-8' : 'h-[26px] w-[26px]'}`}>
        <Minus size={13} strokeWidth={2.8} />
      </motion.button>
      <motion.button type="button" aria-label="Add a glass of water" whileTap={{ scale: 0.96 }} transition={press} onClick={(event) => { stop(event); change(1) }} className={`grid place-items-center rounded-full bg-ios-blue text-white ${box === 'M' ? 'h-8 w-8' : 'h-[26px] w-[26px]'}`}>
        <Plus size={14} strokeWidth={2.8} />
      </motion.button>
    </div>
  )

  if (size === 'M') {
    return (
      <Frame size="M" className="!p-2.5">
        <div className="flex h-full flex-col" onClick={stop}>
          <div className="flex items-baseline justify-between">
            <Title color="var(--color-ios-blue)">Water</Title>
            <span className="t-caption">{reached ? 'Goal reached' : `${goal - count} to go`}</span>
          </div>
          <div className="my-auto flex max-h-[52px] flex-wrap content-center justify-center gap-x-2 gap-y-1 overflow-hidden">
            {Array.from({ length: Math.max(goal, count) }, (_, i) => (
              <Droplet key={i} size={18} strokeWidth={2} className={i < count ? 'text-ios-blue' : 'text-white/25'} fill={i < count ? 'currentColor' : 'none'} />
            ))}
          </div>
          <div className="flex items-center justify-between gap-2">
            <span className="t-caption min-w-0 truncate">{((count * GLASS_ML) / 1000).toFixed(2).replace(/\.?0+$/, '')} L of {((goal * GLASS_ML) / 1000).toFixed(2).replace(/\.?0+$/, '')} L</span>
            {buttons('M')}
          </div>
        </div>
      </Frame>
    )
  }

  return (
    <Frame size="S" className="!p-2.5">
      <div className="flex h-full flex-col items-center" onClick={stop}>
        <div className="flex w-full items-baseline justify-between">
          <Title color="var(--color-ios-blue)">Water</Title>
          <span className="t-caption">{goal} goal</span>
        </div>
        <div className="my-auto">
          <Ring size={52} share={goal ? count / goal : 0} color={reached ? 'var(--color-ios-green)' : 'var(--color-ios-blue)'} stroke={5.5}>
            <Rolling value={String(count)} className="t-headline !text-[18px]" />
          </Ring>
        </div>
        {buttons('S')}
      </div>
    </Frame>
  )
}
