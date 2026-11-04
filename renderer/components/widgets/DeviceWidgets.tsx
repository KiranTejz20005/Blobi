import { BrightnessBar, ClaudeTasksWidget, CursorWidget, DownloadsWidget } from './DevWidgets'
import { ClipboardWidget, NetworkBar, ScreenWeekWidget, VolumeBar } from './SystemWidgets'
import { AgentsWidget } from './AgentsWidget'
import { GitHubPulseWidget } from './GitHubPulseWidget'
import { GitHubGraphWidget } from './GitHubGraphWidget'
import { GitRepoWidget } from './GitRepoWidget'
import React, { useEffect, useState } from 'react'
import { motion } from 'motion/react'
import {
  Bluetooth,
  Cloud,
  CloudDrizzle,
  CloudFog,
  CloudLightning,
  CloudMoon,
  CloudRain,
  CloudSnow,
  CloudSun,
  HardDrive,
  Laptop,
  Moon,
  Plug,
  Sun,
  Zap,
} from 'lucide-react'
import { Tile, TILE } from '../ui/tile'
import { Ring, Rolling, Title, spring, stop } from '../ui/widgetParts'
import { AgendaBar, ConverterBar, NowPlayingBar, ProgressBar, RemindersList, SearchBar, StopwatchBar, TasksCard, TimerBar, TogglesBar, WindBar } from './ReferenceWidgets'
import { useNow, useNowSeconds } from '../../hooks/useNow'
import { useNotes } from '../../hooks/useNotes'
import { useUsage } from '../../hooks/useUsage'
import { useWeather, type Place } from '../../hooks/useWeather'
import { formatScreenTime } from '../../hooks/useScreenTime'
import { untilLabel, type ReminderStore } from '../../hooks/useReminders'
import type { Stopwatch } from '../../hooks/useStopwatch'
import { CALC_START, pressDigit, pressEquals, pressNegate, pressOp, pressPercent, type CalcOp, type CalcState } from '../../lib/calculator'
import { WORLD_CITIES, span, type WidgetId } from '../../lib/widgets'
import type { BatteryState } from '../../hooks/useBattery'
import type { BluetoothDevice, PrivacyState } from '../../hooks/usePrivacy'
import type { NowPlaying } from '../../hooks/useNowPlaying'
import type { TaskStore } from '../../hooks/useTasks'
import type { Timer } from '../../hooks/useTimer'

/** A medium widget: two tiles and the gap between them, so it lines up with the small ones. */
export const MEDIUM = span(4)

// ── Clock faces ─────────────────────────────────────────────────────────────

/** A clock face, white by day and dark by night, with the orange second hand when there are seconds. */
const Dial: React.FC<{ size: number; hour: number; minute: number; second?: number; numerals?: boolean }> = ({ size, hour, minute, second, numerals }) => {
  const day = hour >= 6 && hour < 18
  const ink = day ? '#000000' : '#ffffff'
  return (
    <svg viewBox="0 0 100 100" width={size} height={size} aria-hidden className="shrink-0">
      <circle cx={50} cy={50} r={50} fill={day ? '#ffffff' : '#1c1c1e'} />
      {Array.from({ length: 12 }, (_, i) =>
        numerals ? (
          <text
            key={i}
            x={50 + 37 * Math.sin(((i + 1) * Math.PI) / 6)}
            y={50 - 37 * Math.cos(((i + 1) * Math.PI) / 6)}
            fill={ink}
            fontSize={12}
            fontWeight={600}
            textAnchor="middle"
            dominantBaseline="central"
          >
            {i + 1}
          </text>
        ) : (
          <line key={i} x1={50} y1={6} x2={50} y2={i % 3 === 0 ? 15 : 11} stroke={ink} strokeOpacity={i % 3 === 0 ? 0.85 : 0.4} strokeWidth={i % 3 === 0 ? 3 : 2} transform={`rotate(${i * 30} 50 50)`} />
        ),
      )}
      <line x1={50} y1={50} x2={50} y2={numerals ? 28 : 26} stroke={ink} strokeWidth={numerals ? 3.5 : 5} strokeLinecap="round" transform={`rotate(${((hour % 12) + minute / 60) * 30} 50 50)`} />
      <line x1={50} y1={50} x2={50} y2={numerals ? 16 : 12} stroke={ink} strokeWidth={numerals ? 2.5 : 3.5} strokeLinecap="round" transform={`rotate(${minute * 6} 50 50)`} />
      {second !== undefined && <line x1={50} y1={58} x2={50} y2={12} stroke="var(--color-ios-orange)" strokeWidth={1.2} strokeLinecap="round" transform={`rotate(${second * 6} 50 50)`} />}
      <circle cx={50} cy={50} r={second !== undefined ? 2.4 : 3} fill={second !== undefined ? 'var(--color-ios-orange)' : ink} />
    </svg>
  )
}

const ClockWidget: React.FC = () => {
  const now = useNowSeconds()
  return (
    <Tile width={TILE} className="!p-2.5">
      <div className="grid h-full place-items-center" role="img" aria-label={now.toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' })}>
        <Dial size={116} hour={now.getHours()} minute={now.getMinutes()} second={now.getSeconds()} numerals />
      </div>
    </Tile>
  )
}

const zoneFormat = new Map<string, Intl.DateTimeFormat>()
/** The wall clock in `zone`, and how far it is from here. */
const zoneTime = (zone: string, now: Date) => {
  let format = zoneFormat.get(zone)
  if (!format) {
    format = new Intl.DateTimeFormat('en-US', { timeZone: zone, hourCycle: 'h23', year: 'numeric', month: 'numeric', day: 'numeric', hour: 'numeric', minute: 'numeric' })
    zoneFormat.set(zone, format)
  }
  const part = (type: string) => Number(format!.formatToParts(now).find((p) => p.type === type)?.value ?? 0)
  const there = Date.UTC(part('year'), part('month') - 1, part('day'), part('hour'), part('minute'))
  const here = Date.UTC(now.getFullYear(), now.getMonth(), now.getDate(), now.getHours(), now.getMinutes())
  return { hour: part('hour'), minute: part('minute'), offsetMinutes: Math.round((there - here) / 60_000) }
}

/** "+5:30" or "−8h", the way the Clock app says how far away a city is. */
const offsetLabel = (minutes: number) => {
  if (minutes === 0) return 'Same time'
  const whole = Math.floor(Math.abs(minutes) / 60)
  const rest = Math.abs(minutes) % 60
  return `${minutes > 0 ? '+' : '−'}${whole}${rest ? `:${String(rest).padStart(2, '0')}` : 'h'}`
}

const WorldClockWidget: React.FC<{ cities: string[] }> = ({ cities }) => {
  const now = useNow()
  return (
    <Tile width={MEDIUM}>
      <div className="flex h-full items-center justify-around">
        {cities.map((zone) => {
          const { hour, minute, offsetMinutes } = zoneTime(zone, now)
          return (
            <div key={zone} className="flex w-[60px] min-w-0 flex-col items-center">
              <Dial size={54} hour={hour} minute={minute} />
              <span className="mt-2 w-full truncate text-center text-[11.5px] font-medium leading-none text-white">{WORLD_CITIES.find((c) => c.zone === zone)?.label ?? zone}</span>
              <span className="mt-1 whitespace-nowrap text-[11px] leading-none text-white/60">{offsetLabel(offsetMinutes)}</span>
            </div>
          )
        })}
      </div>
    </Tile>
  )
}

// ── Calendar ────────────────────────────────────────────────────────────────

/** Sunday-based index of the day the locale starts its week on. */
const firstWeekday = () => {
  try {
    const locale = new Intl.Locale(navigator.language) as Intl.Locale & { getWeekInfo?: () => { firstDay: number }; weekInfo?: { firstDay: number } }
    return ((locale.getWeekInfo?.() ?? locale.weekInfo)?.firstDay ?? 7) % 7
  } catch {
    return 0
  }
}

const CalendarWidget: React.FC<{ reminders: ReminderStore }> = ({ reminders }) => {
  const now = useNow()
  const year = now.getFullYear()
  const month = now.getMonth()
  const first = firstWeekday()
  const lead = (new Date(year, month, 1).getDay() - first + 7) % 7
  const days = new Date(year, month + 1, 0).getDate()
  // A week of real dates, for the letters in the locale's own language.
  const letters = Array.from({ length: 7 }, (_, i) => new Date(2023, 0, 1 + first + i).toLocaleDateString(undefined, { weekday: 'narrow' }))
  const next = reminders.reminders.find((r) => r.at > now.getTime())

  return (
    <Tile width={MEDIUM}>
      <div className="flex h-full gap-3">
        <div className="flex w-[92px] shrink-0 flex-col">
          <Title color="var(--color-ios-red)">{now.toLocaleDateString(undefined, { weekday: 'long' })}</Title>
          <span className="mt-1 text-[38px] font-medium leading-none tracking-[-0.02em] text-white">{now.getDate()}</span>
          {next ? (
            <div className="mt-auto border-l-2 border-ios-orange pl-1.5">
              <span className="block truncate text-[11.5px] font-medium leading-tight text-white">{next.message || 'Reminder'}</span>
              <span className="block truncate text-[11px] leading-tight text-white/60">{untilLabel(next.at, now.getTime())}</span>
            </div>
          ) : (
            <span className="mt-auto text-[11px] leading-tight text-white/55">{now.toLocaleDateString(undefined, { month: 'long' })}</span>
          )}
        </div>
        <div className="grid min-w-0 flex-1 grid-cols-7 auto-rows-[15px] place-items-center text-[11px] leading-none" role="grid" aria-label={now.toLocaleDateString(undefined, { month: 'long', year: 'numeric' })}>
          {letters.map((letter, i) => (
            <span key={i} className="font-semibold text-white/55">{letter}</span>
          ))}
          {Array.from({ length: lead }, (_, i) => <span key={`lead-${i}`} />)}
          {Array.from({ length: days }, (_, i) => {
            const today = i + 1 === now.getDate()
            return (
              <span key={i} className={`grid h-[15px] w-[15px] place-items-center rounded-full font-medium ${today ? 'bg-ios-red-fill font-semibold text-white' : 'text-white/85'}`}>
                {i + 1}
              </span>
            )
          })}
        </div>
      </div>
    </Tile>
  )
}

// ── Weather ─────────────────────────────────────────────────────────────────

/** A WMO weather code as words, an icon and a sky. */
const sky = (code: number, isDay: boolean): { label: string; Icon: typeof Sun; background: string } => {
  const clear = isDay ? 'linear-gradient(180deg, #1a5fa8, #2a74bc)' : 'linear-gradient(180deg, #0b1533, #27365f)'
  const cloudy = isDay ? 'linear-gradient(180deg, #4a5a6c, #66778a)' : 'linear-gradient(180deg, #1c222c, #363f4d)'
  const wet = isDay ? 'linear-gradient(180deg, #37475a, #526377)' : 'linear-gradient(180deg, #161b24, #2c3543)'
  if (code === 0 || code === 1) return { label: isDay ? 'Sunny' : 'Clear', Icon: isDay ? Sun : Moon, background: clear }
  if (code === 2) return { label: 'Partly cloudy', Icon: isDay ? CloudSun : CloudMoon, background: clear }
  if (code === 3) return { label: 'Cloudy', Icon: Cloud, background: cloudy }
  if (code <= 48) return { label: 'Fog', Icon: CloudFog, background: cloudy }
  if (code <= 57) return { label: 'Drizzle', Icon: CloudDrizzle, background: wet }
  if (code <= 67 || (code >= 80 && code <= 82)) return { label: 'Rain', Icon: CloudRain, background: wet }
  if (code <= 77 || code === 85 || code === 86) return { label: 'Snow', Icon: CloudSnow, background: cloudy }
  return { label: 'Thunderstorm', Icon: CloudLightning, background: wet }
}

const hourLabel = (hour: number) => `${hour % 12 || 12} ${hour < 12 ? 'AM' : 'PM'}`

/** A forecast older than this says so. */
const STALE_MS = 90 * 60_000

const ago = (ms: number) => {
  const minutes = Math.round(ms / 60_000)
  return minutes < 60 ? `${minutes} min ago` : `${Math.round(minutes / 60)} h ago`
}

const WeatherWidget: React.FC<{ place?: Place | null; unit: 'c' | 'f' }> = ({ place, unit }) => {
  const { weather, failed } = useWeather(place)
  const now = useNow().getTime()
  const degrees = (celsius: number) => `${Math.round(unit === 'f' ? (celsius * 9) / 5 + 32 : celsius)}°`

  if (!weather) {
    return (
      <Tile width={MEDIUM}>
        <div className="flex h-full flex-col">
          <Title color="var(--color-ios-teal)">Weather</Title>
          <span className="mt-auto text-[12.5px] leading-snug text-white/70">
            {!place ? 'Choose a city in Settings, under Widgets.' : failed ? "Can't reach the forecast right now." : 'Loading…'}
          </span>
        </div>
      </Tile>
    )
  }

  // A forecast held while offline still shows the hours that are ahead now.
  const ahead = weather.hours.filter((hour) => hour.at + 3_600_000 > now).slice(0, 6)
  const current = ahead[0] ?? weather.hours[0]
  const stale = now - weather.updatedAt > STALE_MS
  const { label, Icon, background } = sky(current.code, current.isDay)
  return (
    <Tile width={MEDIUM} glow={background}>
      <div className="flex h-full flex-col justify-between text-white">
        <div className="flex items-start justify-between gap-3">
          <div className="min-w-0">
            <span className="block truncate text-[13px] font-semibold leading-none">
              {place?.name.split(',')[0]}
              {stale && <span className="font-normal text-white/75"> · {ago(now - weather.updatedAt)}</span>}
            </span>
            <span className="mt-1 block text-[30px] font-normal leading-none tracking-[-0.02em]">{degrees(current.temp)}</span>
          </div>
          <div className="flex shrink-0 flex-col items-end">
            <Icon size={16} strokeWidth={2} />
            <span className="mt-1 text-[11.5px] font-medium leading-none">{label}</span>
            <span className="mt-1 text-[11.5px] font-medium leading-none">
              H:{degrees(weather.high)} L:{degrees(weather.low)}
            </span>
          </div>
        </div>
        <div className="flex justify-between">
          {ahead.map((hour, i) => {
            const Hour = sky(hour.code, hour.isDay).Icon
            return (
              <div key={hour.at} className="flex w-[38px] flex-col items-center gap-[5px]">
                <span className="text-[11px] font-medium leading-none text-white/90">{i === 0 ? 'Now' : hourLabel(new Date(hour.at).getHours())}</span>
                <Hour size={15} strokeWidth={2} />
                <span className="text-[12px] font-medium leading-none">{degrees(hour.temp)}</span>
              </div>
            )
          })}
        </div>
      </div>
    </Tile>
  )
}

// ── Batteries ───────────────────────────────────────────────────────────────

/** The machine's own battery, then each Bluetooth device that reports one. */
const batteryRows = (battery: BatteryState, bluetooth: BluetoothDevice[]) => [
  ...(battery.supported ? [{ name: 'This PC', share: battery.level, charging: battery.charging, Icon: Laptop }] : []),
  ...bluetooth.flatMap((device) => (device.battery == null ? [] : [{ name: device.name, share: device.battery / 100, charging: false, Icon: Bluetooth }])),
]

const BatteriesWidget: React.FC<{ battery: BatteryState; bluetooth: BluetoothDevice[] }> = ({ battery, bluetooth }) => {
  const rows = batteryRows(battery, bluetooth).slice(0, 4)
  const color = (row: (typeof rows)[number]) => (row.share <= 0.2 && !row.charging ? 'var(--color-ios-red)' : 'var(--color-ios-green)')
  return (
    <Tile width={TILE}>
      {rows.length === 0 ? (
        // A desktop, or a laptop with no Bluetooth devices reporting a charge.
        <div className="flex h-full flex-col">
          <Title color="var(--color-ios-green)">Batteries</Title>
          <div className="my-auto flex flex-col items-center gap-2 text-white/70">
            <Plug size={24} strokeWidth={1.8} />
            <span className="text-center text-[12px] leading-snug">Plugged in. No battery to show.</span>
          </div>
        </div>
      ) : rows.length <= 2 ? (
        <div className="flex h-full flex-col justify-center gap-3">
          {rows.map((row) => (
            <div key={row.name} className="flex min-w-0 items-center gap-2.5">
              <Ring size={40} share={row.share} color={color(row)}>
                {row.charging ? (
                  <Zap size={15} strokeWidth={2.4} fill="currentColor" className="text-ios-green" />
                ) : (
                  <row.Icon size={15} strokeWidth={2} className="text-white" />
                )}
              </Ring>
              <div className="min-w-0">
                <Rolling value={`${Math.round(row.share * 100)}%`} className="text-[17px] font-semibold leading-none text-white" />
                <span className="mt-1 block truncate text-[11px] leading-none text-white/60">{row.charging ? 'Charging' : row.name}</span>
              </div>
            </div>
          ))}
        </div>
      ) : (
        <div className="grid h-full grid-cols-2 place-items-center">
          {rows.map((row) => (
            <div key={row.name} title={`${row.name} · ${Math.round(row.share * 100)}%`} className="flex flex-col items-center gap-[3px]">
              <Ring size={36} share={row.share} color={color(row)}>
                {row.charging ? (
                  <Zap size={13} strokeWidth={2.4} fill="currentColor" className="text-ios-green" />
                ) : (
                  <row.Icon size={13} strokeWidth={2} className="text-white" />
                )}
              </Ring>
              <span className="text-[11px] font-medium leading-none text-white/80">{Math.round(row.share * 100)}%</span>
            </div>
          ))}
        </div>
      )}
    </Tile>
  )
}

// ── System ──────────────────────────────────────────────────────────────────

const SPARK_POINTS = 30
const SPARK_W = 108
const SPARK_H = 30

/** CPU over the last minute, Activity Monitor style, with memory and GPU beneath.
 *  The minute is kept by the main process, so the graph is not empty on opening. */
const SystemWidget: React.FC = () => {
  const usage = useUsage(true)
  const percent = (share: number | null | undefined) => (share == null ? '—' : `${Math.round(share * 100)}%`)
  const history = usage?.cpuHistory ?? []
  const line = history.map((value, i) => `${SPARK_W - ((history.length - 1 - i) * SPARK_W) / (SPARK_POINTS - 1)},${SPARK_H - Math.min(1, value) * (SPARK_H - 2) - 1}`)
  return (
    <Tile width={TILE}>
      <div className="flex h-full flex-col">
        <div className="flex items-baseline justify-between">
          <Title color="var(--color-ios-green)">CPU</Title>
          <Rolling value={percent(usage?.cpu)} className="text-[20px] font-semibold leading-none tracking-[-0.02em] text-white" />
        </div>
        <svg viewBox={`0 0 ${SPARK_W} ${SPARK_H}`} width="100%" height={SPARK_H} className="my-auto" aria-hidden preserveAspectRatio="none">
          {line.length > 1 && (
            <>
              <polygon points={`${line[0].split(',')[0]},${SPARK_H} ${line.join(' ')} ${SPARK_W},${SPARK_H}`} fill="var(--color-ios-green)" fillOpacity={0.22} />
              <polyline points={line.join(' ')} fill="none" stroke="var(--color-ios-green)" strokeWidth={1.5} strokeLinejoin="round" />
            </>
          )}
        </svg>
        <div className="flex justify-between text-[11px] leading-none">
          <span className="text-white/60">Memory <span className="font-medium text-white">{percent(usage?.memory)}</span></span>
          <span className="text-white/60">GPU <span className="font-medium text-white">{percent(usage?.gpu == null ? null : usage.gpu / 100)}</span></span>
        </div>
      </div>
    </Tile>
  )
}

// ── Notes, reminders, tasks ─────────────────────────────────────────────────

const NotesWidget: React.FC = () => {
  const { text, edit } = useNotes()
  return (
    <Tile width={TILE}>
      <div className="flex h-full flex-col" onClick={stop}>
        <Title color="var(--color-ios-yellow)">Notes</Title>
        <textarea
          aria-label="Notes"
          value={text}
          maxLength={2000}
          onChange={(event) => edit(event.target.value)}
          placeholder="Write something"
          className="mt-1.5 min-h-0 w-full flex-1 resize-none bg-transparent text-[12.5px] leading-snug text-white caret-ios-yellow outline-none [scrollbar-width:none] placeholder:text-white/50"
        />
      </div>
    </Tile>
  )
}

// ── Storage, moon, countdown, calculator ────────────────────────────────────

const GB = 1024 ** 3

const StorageWidget: React.FC = () => {
  const [disk, setDisk] = useState<{ name: string; total: number; free: number } | null>(null)
  useEffect(() => {
    const read = () => void window.bridge?.invoke<{ name: string; total: number; free: number }>('system:disk').then(setDisk).catch(() => {})
    read()
    const timer = setInterval(read, 5 * 60_000)
    return () => clearInterval(timer)
  }, [])
  const used = disk ? 1 - disk.free / disk.total : 0
  return (
    <Tile width={TILE}>
      <div className="flex h-full flex-col">
        <Title color="var(--color-ios-teal)">Storage</Title>
        <div className="my-auto flex items-center gap-3">
          <Ring size={46} share={used} color={used > 0.9 ? 'var(--color-ios-red)' : 'var(--color-ios-teal)'}>
            <HardDrive size={17} strokeWidth={2} className="text-white" />
          </Ring>
          <div className="min-w-0">
            <span className="block whitespace-nowrap text-[15px] font-semibold leading-none text-white">{disk ? `${Math.round(disk.free / GB)} GB` : '—'}</span>
            <span className="mt-1 block text-[11px] leading-none text-white/60">free</span>
          </div>
        </div>
        <span className="text-[11px] leading-none text-white/60">{disk ? `${disk.name} · ${Math.round(disk.total / GB)} GB` : 'Reading…'}</span>
      </div>
    </Tile>
  )
}

const CountdownWidget: React.FC<{ countdown?: { label: string; date: string } }> = ({ countdown }) => {
  const now = useNow()
  const target = countdown?.date ? new Date(`${countdown.date}T00:00:00`) : null
  const valid = target && !Number.isNaN(target.getTime())
  const days = valid ? Math.round((target.getTime() - new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime()) / 86_400_000) : 0
  return (
    <Tile width={TILE}>
      <div className="flex h-full flex-col">
        <Title color="var(--color-ios-pink)">{countdown?.label || 'Countdown'}</Title>
        {valid ? (
          <>
            <Rolling value={String(Math.abs(days))} className="mt-auto text-[44px] font-semibold leading-none tracking-[-0.03em] text-white" />
            <span className="mt-1.5 text-[12px] leading-none text-white/60">{days === 0 ? 'Today' : days > 0 ? (days === 1 ? 'day to go' : 'days to go') : days === -1 ? 'day ago' : 'days ago'}</span>
          </>
        ) : (
          <span className="mt-auto text-[12px] leading-snug text-white/60">Pick a date in Settings, under Widgets.</span>
        )}
      </div>
    </Tile>
  )
}

const Key: React.FC<{ label: string; tone: 'num' | 'fn' | 'op' | 'eq'; lit?: boolean; className?: string; onPress: () => void }> = ({ label, tone, lit, className = '', onPress }) => (
  <motion.button
    type="button"
    aria-label={label === '÷' ? 'divide' : label === '×' ? 'multiply' : label === '−' ? 'minus' : label}
    whileTap={{ scale: 0.92 }}
    transition={spring}
    onClick={(event) => {
      stop(event)
      onPress()
    }}
    className={`h-[24px] rounded-full text-[13px] font-medium transition-colors ${
      {
        num: 'bg-[#333333] hover:bg-[#3d3d3d] active:bg-[#505050] text-white border border-white/[0.04]',
        fn: 'bg-[#A5A5A5] hover:bg-[#b8b8b8] active:bg-[#d4d4d2] text-black font-semibold',
        op: lit ? 'bg-white text-[#FF9F0A] font-bold shadow-sm' : 'bg-[#FF9F0A] hover:bg-[#f39c12] active:bg-[#cc7a00] text-white font-medium',
        eq: 'bg-[#FF9F0A] hover:bg-[#f39c12] active:bg-[#cc7a00] text-white font-semibold',
      }[tone]
    } ${className}`}
  >
    {label}
  </motion.button>
)

const CalculatorWidget: React.FC = () => {
  const [calc, setCalc] = useState<CalcState>(CALC_START)
  const digit = (d: string) => () => setCalc((c) => pressDigit(c, d))
  const op = (o: CalcOp) => () => setCalc((c) => pressOp(c, o))
  const clear = calc.display === '0' && calc.stored === null
  // Shrinks a long number to fit rather than cutting it off.
  const size = calc.display.length > 8 ? 17 : calc.display.length > 6 ? 21 : 26
  return (
    <Tile width={MEDIUM}>
      <div className="flex h-full gap-2" onClick={stop}>
        <div className="flex w-[84px] shrink-0 flex-col">
          <span className="mt-auto truncate text-right font-light leading-none text-white" style={{ fontSize: size }} aria-live="polite">
            {calc.display}
          </span>
          <div className="mt-2 grid grid-cols-2 gap-1.5">
            <Key label="0" tone="num" onPress={digit('0')} className="col-span-1" />
            <Key label="." tone="num" onPress={digit('.')} />
            <Key label="=" tone="eq" className="col-span-2" onPress={() => setCalc(pressEquals)} />
          </div>
        </div>
        <div className="grid min-w-0 flex-1 grid-cols-4 content-between gap-1.5">
          <Key label={clear ? 'AC' : 'C'} tone="fn" onPress={() => setCalc(CALC_START)} />
          <Key label="±" tone="fn" onPress={() => setCalc(pressNegate)} />
          <Key label="%" tone="fn" onPress={() => setCalc(pressPercent)} />
          <Key label="÷" tone="op" lit={calc.op === '÷' && calc.fresh} onPress={op('÷')} />
          {['7', '8', '9'].map((d) => <Key key={d} label={d} tone="num" onPress={digit(d)} />)}
          <Key label="×" tone="op" lit={calc.op === '×' && calc.fresh} onPress={op('×')} />
          {['4', '5', '6'].map((d) => <Key key={d} label={d} tone="num" onPress={digit(d)} />)}
          <Key label="−" tone="op" lit={calc.op === '−' && calc.fresh} onPress={op('−')} />
          {['1', '2', '3'].map((d) => <Key key={d} label={d} tone="num" onPress={digit(d)} />)}
          <Key label="+" tone="op" lit={calc.op === '+' && calc.fresh} onPress={op('+')} />
        </div>
      </div>
    </Tile>
  )
}

// ── Photo, screen time ──────────────────────────────────────────────────────

const ScreenTimeWidget: React.FC<{ ms: number | null }> = ({ ms }) => {
  const now = useNow()
  return (
    <Tile width={TILE}>
      <div className="flex h-full flex-col">
        <Title color="var(--color-ios-purple)">Screen time</Title>
        <span className="mt-auto text-[30px] font-semibold leading-none tracking-[-0.02em] text-white">{ms == null ? '—' : formatScreenTime(ms)}</span>
        <span className="mt-1.5 text-[11.5px] leading-none text-white/60">Today, {now.toLocaleDateString(undefined, { day: 'numeric', month: 'short' })}</span>
      </div>
    </Tile>
  )
}

// ── One way in ──────────────────────────────────────────────────────────────

export interface WidgetData {
  battery: BatteryState
  bluetooth: BluetoothDevice[]
  wifi: PrivacyState['wifi']
  reminders: ReminderStore
  tasks: TaskStore
  timer: Timer
  /** The focus length, in minutes, the Timer widget starts. */
  minutes: number
  stopwatch: Stopwatch
  media: NowPlaying | null
  /** The artwork's colour as "r, g, b". */
  tint: string
  screenMs: number | null
  cities: string[]
  place?: Place | null
  unit: 'c' | 'f'
  countdown?: { label: string; date: string }
}

export const Widget: React.FC<{ id: WidgetId; data: WidgetData }> = ({ id, data }) => {
  switch (id) {
    case 'calendar':
      return <CalendarWidget reminders={data.reminders} />
    case 'agenda':
      return <AgendaBar reminders={data.reminders} />
    case 'clock':
      return <ClockWidget />
    case 'worldclock':
      return <WorldClockWidget cities={data.cities} />
    case 'weather':
      return <WeatherWidget place={data.place} unit={data.unit} />
    case 'wind':
      return <WindBar place={data.place} unit={data.unit} />
    case 'batteries':
      return <BatteriesWidget battery={data.battery} bluetooth={data.bluetooth} />
    case 'system':
      return <SystemWidget />
    case 'storage':
      return <StorageWidget />
    case 'notes':
      return <NotesWidget />
    case 'reminders':
      return <RemindersList reminders={data.reminders} tasks={data.tasks} />
    case 'tasks':
      return <TasksCard tasks={data.tasks} />
    case 'timer':
      return <TimerBar timer={data.timer} minutes={data.minutes} />
    case 'stopwatch':
      return <StopwatchBar stopwatch={data.stopwatch} />
    case 'progress':
      return <ProgressBar />
    case 'nowplaying':
      return <NowPlayingBar media={data.media} />
    case 'toggles':
      return <TogglesBar wifi={data.wifi} bluetooth={data.bluetooth} />
    case 'calculator':
      return <CalculatorWidget />
    case 'converter':
      return <ConverterBar />
    case 'search':
      return <SearchBar />
    case 'countdown':
      return <CountdownWidget countdown={data.countdown} />
    case 'screen':
      return <ScreenTimeWidget ms={data.screenMs} />
    case 'screenweek':
      return <ScreenWeekWidget />
    case 'claudetasks':
      return <ClaudeTasksWidget />
    case 'cursor':
      return <CursorWidget />
    case 'downloads':
      return <DownloadsWidget />
    case 'brightness':
      return <BrightnessBar />
    case 'clipboard':
      return <ClipboardWidget />
    case 'network':
      return <NetworkBar />
    case 'volume':
      return <VolumeBar />
    case 'agents':
      return <AgentsWidget />
    case 'github':
      return (
        <Tile width={span(6)} className="h-full w-full overflow-hidden p-0">
          <GitHubPulseWidget />
        </Tile>
      )
    case 'githubgraph':
      return (
        <Tile width={span(4)} className="h-full w-full overflow-hidden p-0">
          <GitHubGraphWidget />
        </Tile>
      )
    case 'gitrepo':
      return (
        <Tile width={span(4)} className="h-full w-full overflow-hidden p-0">
          <GitRepoWidget />
        </Tile>
      )
  }
}
