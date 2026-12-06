import { upcomingItems, useEvents } from '../../hooks/useFeeds'
import React, { useEffect, useMemo, useState } from 'react'
import { AnimatePresence, motion, useReducedMotion } from 'motion/react'
import { ArrowRight, ArrowUpDown, Bluetooth, Check, Crop, Flag, Lock, Moon, Music, Pause, Play, RotateCcw, Search, SkipBack, SkipForward, Wifi } from 'lucide-react'
import { Tile, TILE } from '../ui/tile'
import { Round, Title, control, mediaKey, stop } from '../ui/widgetParts'
import { useWidgetSize } from '../ui/sizeContext'
import { useNow } from '../../hooks/useNow'
import { useWeather, type Place } from '../../hooks/useWeather'
import { untilLabel, type ReminderStore } from '../../hooks/useReminders'
import { stopwatchFace, stopwatchText, type Stopwatch } from '../../hooks/useStopwatch'
import { press } from '../../lib/motion'
import { UNIT, span, type SizeKey } from '../../lib/widgets'
import type { BluetoothDevice, PrivacyState } from '../../hooks/usePrivacy'
import type { NowPlaying } from '../../hooks/useNowPlaying'
import type { TaskStore } from '../../hooks/useTasks'

/** A bar: four units wide, one tall, the shape of a Mac's timer or search widget. */
export const Bar: React.FC<{ children: React.ReactNode; glow?: string; className?: string }> = ({ children, glow, className = '' }) => (
  <Tile width={span(4)} height={UNIT} glow={glow} className={`!p-2.5 ${className}`}>
    {children}
  </Tile>
)

/** The system colours a list's circles take in turn, as the Reminders widget's do. */
const RING_COLORS = ['#0A84FF', '#34C759', '#FF9500']

// ── Pomodoro and stopwatch ──────────────────────────────────────────────────

/** Apple Clock stopwatch control: soft tinted circle + label (Start green / Stop red). */
const ClockRound: React.FC<{
  label: string
  tone: 'green' | 'red' | 'grey'
  disabled?: boolean
  size?: number
  onPress: () => void
  children: React.ReactNode
}> = ({ label, tone, disabled, size = 44, onPress, children }) => {
  const calm = useReducedMotion()
  const face =
    tone === 'green'
      ? 'bg-[color-mix(in_srgb,var(--color-ios-green)_22%,transparent)] text-[var(--color-ios-green)]'
      : tone === 'red'
        ? 'bg-[color-mix(in_srgb,var(--color-ios-red)_22%,transparent)] text-[var(--color-ios-red)]'
        : 'bg-white/[0.12] text-white'
  return (
    <motion.button
      type="button"
      aria-label={label}
      title={label}
      disabled={disabled}
      whileTap={calm ? undefined : { scale: 0.96 }}
      transition={press}
      onClick={(event) => {
        stop(event)
        onPress()
      }}
      style={{ width: size, height: size }}
      className={`grid shrink-0 place-items-center rounded-full transition-[background-color,transform,opacity] duration-150 ease-out disabled:opacity-35 ${face}`}
    >
      {children}
    </motion.button>
  )
}

const StopwatchDigits: React.FC<{ ms: number; size: SizeKey }> = ({ ms, size }) => {
  const { main, frac } = stopwatchFace(ms)
  const scale =
    size === 'L' ? 'text-[44px] tracking-[-0.04em]' : size === 'B' ? 'text-[22px] tracking-[-0.02em]' : 'text-[34px] tracking-[-0.035em]'
  const fracScale = size === 'L' ? 'text-[34px]' : size === 'B' ? 'text-[18px]' : 'text-[26px]'
  return (
    <span className={`flex items-baseline font-semibold tabular-nums leading-none text-white ${scale}`} aria-live="polite" aria-atomic="true">
      <span>{main}</span>
      <span className={`${fracScale} font-semibold text-white/55`}>{frac}</span>
    </span>
  )
}

/**
 * Apple Clock stopwatch: green Start / red Stop, Lap↔Reset, hundredths, optional laps.
 * Bar is glanceable; Medium is the Clock layout; Large adds the lap list with best/worst tint.
 */
export const StopwatchBar: React.FC<{ stopwatch: Stopwatch }> = ({ stopwatch }) => {
  const size = useWidgetSize('M')
  const calm = useReducedMotion()
  const [, tick] = useState(0)
  useEffect(() => {
    if (!stopwatch.running) return
    // ~centisecond refresh — matches Apple Clock face without thrashing the shell.
    const timer = setInterval(() => tick((t) => t + 1), 32)
    return () => clearInterval(timer)
  }, [stopwatch.running])

  const ms = stopwatch.elapsed()
  const lapSum = useMemo(() => stopwatch.laps.reduce((sum, lap) => sum + lap, 0), [stopwatch.laps])
  const currentLap = Math.max(0, ms - lapSum)
  const best = stopwatch.laps.length ? Math.min(...stopwatch.laps) : null
  const worst = stopwatch.laps.length > 1 ? Math.max(...stopwatch.laps) : null

  const primary = (
    <ClockRound
      label={stopwatch.running ? 'Stop' : 'Start'}
      tone={stopwatch.running ? 'red' : 'green'}
      size={size === 'B' ? 34 : 46}
      onPress={stopwatch.toggle}
    >
      {stopwatch.running ? (
        <Pause size={size === 'B' ? 14 : 18} fill="currentColor" strokeWidth={0} />
      ) : (
        <Play size={size === 'B' ? 14 : 18} fill="currentColor" strokeWidth={0} className="ml-0.5" />
      )}
    </ClockRound>
  )

  const secondary = stopwatch.running ? (
    <ClockRound label="Lap" tone="grey" size={size === 'B' ? 30 : 40} onPress={stopwatch.lap}>
      <Flag size={size === 'B' ? 12 : 14} strokeWidth={2.2} />
    </ClockRound>
  ) : (
    <ClockRound label="Reset" tone="grey" size={size === 'B' ? 30 : 40} disabled={ms === 0} onPress={stopwatch.reset}>
      <RotateCcw size={size === 'B' ? 12 : 14} strokeWidth={2.2} />
    </ClockRound>
  )

  if (size === 'B') {
    return (
      <Bar>
        <div className="flex h-full items-center justify-between gap-2 pl-1">
          <div className="min-w-0">
            <span className="block text-[10.5px] font-medium leading-none tracking-[0.02em] text-white/55">
              {stopwatch.laps.length ? `Lap ${stopwatch.laps.length + (stopwatch.running ? 1 : 0)}` : 'Stopwatch'}
            </span>
            <div className="mt-1">
              <StopwatchDigits ms={ms} size="B" />
            </div>
          </div>
          <div className="flex items-center gap-2">
            {secondary}
            {primary}
          </div>
        </div>
      </Bar>
    )
  }

  const lapRows = (
    <div className="mt-1 min-h-0 flex-1 overflow-y-auto overscroll-contain [scrollbar-width:none]">
      <AnimatePresence initial={false}>
        {stopwatch.running && (
          <motion.div
            key="current"
            initial={calm ? false : { opacity: 0, y: -6 }}
            animate={{ opacity: 1, y: 0 }}
            exit={calm ? { opacity: 0 } : { opacity: 0, y: -8, transition: { duration: 0.15 } }}
            className="flex items-baseline justify-between border-b border-white/[0.08] py-[5px] text-[12px] tabular-nums"
          >
            <span className="text-white/55">Lap {stopwatch.laps.length + 1}</span>
            <span className="font-medium text-white">{stopwatchText(currentLap)}</span>
          </motion.div>
        )}
        {stopwatch.laps.map((lap, i) => {
          const n = stopwatch.laps.length - i
          const tint = lap === best ? 'text-[var(--color-ios-green)]' : lap === worst ? 'text-[var(--color-ios-red)]' : 'text-white'
          return (
            <motion.div
              key={`${n}-${lap}`}
              initial={calm ? false : { opacity: 0, y: -6 }}
              animate={{ opacity: 1, y: 0 }}
              className="flex items-baseline justify-between border-b border-white/[0.06] py-[5px] text-[12px] tabular-nums last:border-0"
            >
              <span className="text-white/55">Lap {n}</span>
              <span className={`font-medium ${tint}`}>{stopwatchText(lap)}</span>
            </motion.div>
          )
        })}
      </AnimatePresence>
      {!stopwatch.laps.length && !stopwatch.running && (
        <p className="pt-2 text-center text-[11.5px] leading-snug text-white/45 text-pretty">Laps show up here when you mark one.</p>
      )}
    </div>
  )

  return (
    <Tile width={span(4)} height={size === 'L' ? span(4) : TILE} className="!p-2.5">
      <div className="flex h-full flex-col" onClick={stop}>
        <div className="flex items-baseline justify-between">
          <Title color="var(--color-ios-orange)">Stopwatch</Title>
          {stopwatch.laps.length > 0 && (
            <span className="text-[11px] font-medium tabular-nums text-white/50">{stopwatch.laps.length} lap{stopwatch.laps.length === 1 ? '' : 's'}</span>
          )}
        </div>

        <div className={`flex ${size === 'L' ? 'mt-1' : 'my-auto'} items-end justify-between gap-3`}>
          <StopwatchDigits ms={ms} size={size} />
          <div className="flex shrink-0 items-center gap-2.5">
            <div className="flex flex-col items-center gap-1">
              {secondary}
              <span className="text-[10px] font-medium text-white/45">{stopwatch.running ? 'Lap' : 'Reset'}</span>
            </div>
            <div className="flex flex-col items-center gap-1">
              {primary}
              <span className={`text-[10px] font-medium ${stopwatch.running ? 'text-[var(--color-ios-red)]' : 'text-[var(--color-ios-green)]'}`}>
                {stopwatch.running ? 'Stop' : 'Start'}
              </span>
            </div>
          </div>
        </div>

        {size === 'L' && lapRows}
      </div>
    </Tile>
  )
}

// ── Now playing ─────────────────────────────────────────────────────────────

export const NowPlayingBar: React.FC<{ media: NowPlaying | null }> = ({ media }) => {
  if (!media)
    return (
      <Bar>
        <div className="flex h-full items-center gap-3 pl-1 text-white/60">
          <span className="grid h-[43px] w-[43px] place-items-center rounded-[9px] bg-[#2c2c2e]">
            <Music size={18} strokeWidth={1.8} />
          </span>
          <span className="text-[13px]">Nothing playing</span>
        </div>
      </Bar>
    )
  const progress = media.duration > 0 ? Math.min(1, media.position / media.duration) : 0
  return (
    <Bar>
      <div className="flex h-full items-center gap-2.5">
        {media.thumbnailUrl ? (
          <img src={media.thumbnailUrl} alt="" className="h-[43px] w-[43px] shrink-0 rounded-[9px] object-cover" />
        ) : (
          <span className="grid h-[43px] w-[43px] shrink-0 place-items-center rounded-[9px] bg-[#2c2c2e]">
            <Music size={18} />
          </span>
        )}
        <div className="min-w-0 flex-1">
          <span className="block truncate text-[13px] font-semibold leading-tight text-white">{media.title}</span>
          <span className="block truncate text-[11.5px] leading-tight text-white/60">{media.artist}</span>
          <span aria-hidden className="mt-1 block h-[3px] overflow-hidden rounded-full bg-white/[0.12]">
            {/* scaleX, not width: it runs on the compositor and glides between ticks. */}
            <motion.span className="block h-full w-full origin-left rounded-full bg-white/70" initial={false} animate={{ scaleX: progress }} transition={{ ease: 'linear', duration: 0.6 }} />
          </span>
        </div>
        <div className="flex shrink-0 items-center gap-1">
          <Round label="Previous track" size={28} tone="dark" onPress={() => mediaKey('previous')}>
            <SkipBack size={12} fill="currentColor" strokeWidth={0} />
          </Round>
          <Round label={media.isPlaying ? 'Pause' : 'Play'} size={32} tone="dark" onPress={() => mediaKey('play-pause')}>
            {media.isPlaying ? <Pause size={14} fill="currentColor" strokeWidth={0} /> : <Play size={14} fill="currentColor" strokeWidth={0} />}
          </Round>
          <Round label="Next track" size={28} tone="dark" onPress={() => mediaKey('next')}>
            <SkipForward size={12} fill="currentColor" strokeWidth={0} />
          </Round>
        </div>
      </div>
    </Bar>
  )
}

// ── Lists ───────────────────────────────────────────────────────────────────

/** A 13px circle in a 20px target: drawn small, easy to hit. It fills before the row leaves. */
const Tick: React.FC<{ label: string; color: string; onTick: () => void }> = ({ label, color, onTick }) => {
  const [done, setDone] = useState(false)
  return (
    <button
      type="button"
      aria-label={label}
      onClick={(event) => {
        stop(event)
        if (done) return
        setDone(true)
        setTimeout(onTick, 320)
      }}
      className="grid h-[20px] w-[20px] shrink-0 place-items-center"
    >
      <motion.span
        animate={done ? { scale: [1, 1.25, 1], backgroundColor: color } : undefined}
        transition={{ duration: 0.3 }}
        className="grid h-[13px] w-[13px] place-items-center rounded-full border-[1.5px]"
        style={{ borderColor: color }}
      >
        {done && <Check size={9} strokeWidth={3.4} className="text-black" />}
      </motion.span>
    </button>
  )
}

/** When a reminder is: the time today, "Tomorrow", or "Overdue" in orange. */
const whenShort = (at: number, now: number) => {
  if (at <= now) return { text: 'Overdue', late: true }
  const d = new Date(at)
  const today = new Date(now).toDateString() === d.toDateString()
  if (today) return { text: d.toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit', hour12: false }), late: false }
  return { text: new Date(now + 86_400_000).toDateString() === d.toDateString() ? 'Tomorrow' : d.toLocaleDateString(undefined, { day: 'numeric', month: 'short' }), late: false }
}

/** Reminders and open tasks in one list, each with its coloured circle and its time. */
export const RemindersList: React.FC<{ reminders: ReminderStore; tasks: TaskStore }> = ({ reminders, tasks }) => {
  const now = useNow().getTime()
  const rows = [
    ...reminders.reminders.map((r) => ({ id: `r${r.id}`, label: r.message || 'Reminder', at: r.at, done: () => reminders.remove(r.id) })),
    ...tasks.tasks.filter((t) => !t.done).map((t) => ({ id: `t${t.id}`, label: t.label, at: null as number | null, done: () => tasks.toggle(t.id) })),
  ].slice(0, 4)
  return (
    <Tile width={span(4)}>
      {rows.length === 0 ? (
        <div className="grid h-full place-items-center text-center text-[13px] text-white/60">All clear. Nothing to do.</div>
      ) : (
        <div className="flex h-full flex-col justify-center gap-[6px]">
          {rows.map((row, i) => {
            const when = row.at === null ? null : whenShort(row.at, now)
            return (
              <div key={row.id} className="flex h-[20px] min-w-0 items-center gap-2">
                <Tick label={`Complete ${row.label}`} color={RING_COLORS[i % RING_COLORS.length]} onTick={row.done} />
                <span className="min-w-0 flex-1 truncate text-[13px] leading-none text-white">{row.label}</span>
                {when && (
                  <span className={`shrink-0 text-[12px] leading-none ${when.late ? 'font-medium text-ios-orange' : 'text-white/60'}`} title={untilLabel(row.at!, now)}>
                    {when.text}
                  </span>
                )}
              </div>
            )
          })}
        </div>
      )}
    </Tile>
  )
}

export const TasksCard: React.FC<{ tasks: TaskStore }> = ({ tasks }) => {
  const open = tasks.tasks.filter((task) => !task.done)
  return (
    <Tile width={span(2)}>
      <div className="flex h-full flex-col">
        <div className="flex items-baseline justify-between">
          <Title color="var(--color-ios-blue)">Tasks</Title>
          {open.length > 0 && <span className="text-[15px] font-semibold leading-none text-white">{open.length}</span>}
        </div>
        {open.length === 0 ? (
          <div className="my-auto flex flex-col items-center gap-1.5">
            <motion.span initial={{ opacity: 0, scale: 0.92 }} animate={{ opacity: 1, scale: 1 }} transition={{ type: 'spring', stiffness: 500, damping: 18 }} className="grid h-[28px] w-[28px] place-items-center rounded-full bg-ios-green">
              <Check size={15} strokeWidth={3} className="text-black" />
            </motion.span>
            <span className="text-[12px] font-medium text-white/80">{tasks.tasks.length ? 'All done' : 'No tasks yet'}</span>
          </div>
        ) : (
          <div className="mt-2.5 flex min-h-0 flex-col gap-[7px] overflow-hidden">
            {open.slice(0, 4).map((task, i) => (
              <div key={task.id} className="flex min-w-0 items-center gap-1.5">
                <Tick label={`Complete ${task.label}`} color={RING_COLORS[i % RING_COLORS.length]} onTick={() => tasks.toggle(task.id)} />
                <span className="min-w-0 flex-1 truncate text-[12.5px] leading-none text-white">{task.label}</span>
              </div>
            ))}
          </div>
        )}
      </div>
    </Tile>
  )
}

/** The date, and the next reminders as meetings: coloured titles over their times. */
export const AgendaBar: React.FC<{ reminders: ReminderStore; icsUrl?: string }> = ({ reminders, icsUrl }) => {
  const now = useNow()
  // Reminders and the calendar link's events together, soonest first.
  const upcoming = upcomingItems(reminders, useEvents(icsUrl).data?.events ?? [], now.getTime())
  const shown = upcoming.slice(0, 2)
  return (
    <Bar>
      <div className="flex h-full items-center gap-2.5">
        <span className="flex h-[43px] w-[43px] shrink-0 flex-col items-center justify-center rounded-[10px] bg-[#2c2c2e]">
          <span className="text-[19px] font-medium leading-none text-white">{now.getDate()}</span>
          <span className="mt-0.5 text-[11px] leading-none text-white/60">{now.toLocaleDateString(undefined, { month: 'short' })}</span>
        </span>
        <div className="min-w-0 flex-1">
          {shown.length === 0 ? (
            <span className="text-[13px] text-white/60">No events today</span>
          ) : (
            shown.map((r, i) => (
              <div key={r.id} className="flex min-w-0 items-baseline gap-2 leading-[1.25]">
                <span className="min-w-0 truncate text-[12.5px] font-semibold [overflow-wrap:anywhere]" style={{ color: i ? 'var(--color-ios-purple)' : 'var(--color-ios-blue)' }} title={r.title}>{r.title}</span>
                <span className="shrink-0 text-[11px] text-white/60">{r.when}</span>
              </div>
            ))
          )}
        </div>
        {upcoming.length > 2 && <span className="shrink-0 self-end rounded-full bg-[#2c2c2e] px-1.5 py-[2px] text-[11px] text-white/70">+{upcoming.length - 2}</span>}
      </div>
    </Bar>
  )
}

// ── System ──────────────────────────────────────────────────────────────────

/** Outlined round toggles: connections that light up when on. Windows has no switch for
 *  them, so a press opens the right settings page. */
export const TogglesBar: React.FC<{ wifi: PrivacyState['wifi']; bluetooth: BluetoothDevice[] }> = ({ wifi, bluetooth }) => {
  const items = [
    { id: 'wifi', label: wifi ? `Wi-Fi: ${wifi.name}` : 'Wi-Fi settings', color: '#0A84FF', on: Boolean(wifi), icon: <Wifi size={17} strokeWidth={2.2} /> },
    { id: 'bluetooth', label: bluetooth.length ? `Bluetooth: ${bluetooth.length} connected` : 'Bluetooth settings', color: '#0A84FF', on: bluetooth.length > 0, icon: <Bluetooth size={17} strokeWidth={2.2} /> },
    { id: 'focus', label: 'Focus settings', color: '#FF9500', on: true, icon: <Moon size={16} strokeWidth={2.2} fill="currentColor" /> },
    { id: 'snip', label: 'Screenshot', color: '#34C759', on: true, icon: <Crop size={16} strokeWidth={2.2} /> },
    { id: 'lock', label: 'Lock PC', color: '#8E8E93', on: false, icon: <Lock size={16} strokeWidth={2.2} /> },
  ]
  return (
    <Bar>
      <div className="flex h-full items-center justify-around">
        {items.map((item) => (
          <motion.button
            key={item.id}
            type="button"
            aria-label={item.label}
            title={item.label}
            whileTap={{ scale: 0.96 }}
            transition={press}
            onClick={(event) => {
              stop(event)
              control(item.id)
            }}
            className={`grid h-[40px] w-[40px] place-items-center rounded-full transition-[background-color,border-color,box-shadow,color,transform] duration-150 ease-out ${
              item.on
                ? 'text-white border border-white/20 shadow-[0_2px_10px_rgba(0,0,0,0.35)]'
                : 'bg-white/[0.08] hover:bg-white/[0.14] text-white/55 hover:text-white border border-white/[0.06]'
            }`}
            style={{
              backgroundColor: item.on ? item.color : undefined,
            }}
          >
            {item.icon}
          </motion.button>
        ))}
      </div>
    </Bar>
  )
}

// ── Utilities ───────────────────────────────────────────────────────────────

const PAIRS = [
  { from: 'km', to: 'mi', factor: 0.621371 },
  { from: 'kg', to: 'lb', factor: 2.204623 },
  { from: 'cm', to: 'in', factor: 0.393701 },
  { from: 'L', to: 'gal', factor: 0.264172 },
  { from: '°C', to: '°F', factor: 0 },
] as const

const convert = (value: number, pair: (typeof PAIRS)[number], reversed: boolean) => {
  if (pair.from === '°C') return reversed ? ((value - 32) * 5) / 9 : (value * 9) / 5 + 32
  return reversed ? value / pair.factor : value * pair.factor
}

const Pill: React.FC<{ label: string; onPress: () => void; children: React.ReactNode }> = ({ label, onPress, children }) => (
  <button
    type="button"
    aria-label={label}
    title={label}
    onClick={(event) => {
      stop(event)
      onPress()
    }}
    className="h-[17px] w-[44px] rounded-full bg-[#3a3a3c] text-[11px] font-semibold leading-none text-white transition-colors hover:bg-[#48484a]"
  >
    {children}
  </button>
)

/** Units, not currency: a number in, the other side out. Tap a unit to change the pair. */
export const ConverterBar: React.FC = () => {
  const [index, setIndex] = useState(0)
  const [reversed, setReversed] = useState(false)
  const [text, setText] = useState('1')
  const pair = PAIRS[index]
  const value = Number(text.replace(',', '.'))
  const result = Number.isFinite(value) && text.trim() !== '' ? convert(value, pair, reversed) : null
  return (
    <Bar>
      <div className="flex h-full items-center gap-3 pl-1.5" onClick={stop}>
        <div className="min-w-0 flex-1">
          <input
            aria-label={`Amount in ${reversed ? pair.to : pair.from}`}
            value={text}
            inputMode="decimal"
            maxLength={12}
            onChange={(event) => setText(event.target.value.replace(/[^0-9.,-]/g, ''))}
            className="block w-full bg-transparent text-[12px] leading-none text-white/60 outline-none"
          />
          <span className="mt-1 block truncate text-[22px] font-semibold tabular-nums leading-none tracking-[-0.02em] text-white" aria-live="polite">
            {result === null ? '—' : String(Number(result.toPrecision(6)))}
          </span>
        </div>
        <div className="flex shrink-0 items-center gap-1.5">
          <div className="flex flex-col items-center gap-[3px]">
            <Pill label="Change the pair" onPress={() => setIndex((i) => (i + 1) % PAIRS.length)}>{reversed ? pair.to : pair.from}</Pill>
            <Pill label="Change the pair" onPress={() => setIndex((i) => (i + 1) % PAIRS.length)}>{reversed ? pair.from : pair.to}</Pill>
          </div>
          <Round label="Swap" size={26} tone="dark" onPress={() => setReversed((r) => !r)}>
            <ArrowUpDown size={12} strokeWidth={2.2} />
          </Round>
        </div>
      </div>
    </Bar>
  )
}

/** Opens the search in the default browser; Blobi itself loads nothing. */
export const SearchBar: React.FC = () => {
  const [query, setQuery] = useState('')
  const go = () => {
    if (!query.trim()) return
    void window.bridge?.invoke('system:search', query)
    setQuery('')
  }
  return (
    <Bar>
      <div className="flex h-full items-center gap-2.5 pl-1.5" onClick={stop}>
        <Search size={16} strokeWidth={2} className="shrink-0 text-white/60" />
        <input
          aria-label="Search the web"
          value={query}
          maxLength={200}
          onChange={(event) => setQuery(event.target.value)}
          onKeyDown={(event) => event.key === 'Enter' && go()}
          placeholder="Search web…"
          className="min-w-0 flex-1 bg-transparent text-[14px] text-white outline-none placeholder:text-white/50"
        />
        <Round label="Search" size={28} tone="dark" disabled={!query.trim()} onPress={go}>
          <ArrowRight size={14} strokeWidth={2.4} />
        </Round>
      </div>
    </Bar>
  )
}

const DIRECTIONS = ['N', 'NE', 'E', 'SE', 'S', 'SW', 'W', 'NW']
const compass = (degrees: number) => DIRECTIONS[Math.round(degrees / 45) % 8]

/** A compass and the wind's speed and direction, from the same forecast as the Weather widget. */
export const WindBar: React.FC<{ place?: Place | null; unit: 'c' | 'f' }> = ({ place, unit }) => {
  const { weather } = useWeather(place)
  const wind = weather?.wind
  const speed = wind ? (unit === 'f' ? wind.speed * 2.236936 : wind.speed * 3.6) : null
  return (
    <Bar>
      <div className="flex h-full items-center gap-3 pl-1">
        <svg viewBox="0 0 100 100" width={43} height={43} className="shrink-0" role="img" aria-label={wind ? `Wind from the ${compass(wind.from)}` : 'Wind'}>
          <circle cx={50} cy={50} r={47} fill="#2c2c2e" />
          {Array.from({ length: 24 }, (_, i) => (
            <line key={i} x1={50} y1={7} x2={50} y2={i % 6 === 0 ? 15 : 11} stroke="#ffffff" strokeOpacity={i % 6 === 0 ? 0.7 : 0.3} strokeWidth={i % 6 === 0 ? 3 : 2} transform={`rotate(${i * 15} 50 50)`} />
          ))}
          {wind && (
            // The arrow points where the wind is going: opposite to where it comes from.
            <motion.g animate={{ rotate: wind.from + 180 }} style={{ originX: '50px', originY: '50px' }} transition={{ type: 'spring', stiffness: 60, damping: 14 }}>
              <path d="M50 22 L60 52 L50 46 L40 52 Z" fill="#ffffff" />
            </motion.g>
          )}
        </svg>
        {wind && speed !== null ? (
          <div className="min-w-0">
            <span className="block text-[22px] font-semibold tabular-nums leading-none text-white">
              {Math.round(speed)} <span className="text-[13px] font-medium text-white/70">{unit === 'f' ? 'mph' : 'km/h'}</span>
            </span>
            <span className="mt-1 block text-[12px] leading-none text-white/60">{compass(wind.from)} wind</span>
          </div>
        ) : (
          <span className="text-[12.5px] leading-snug text-white/60">{place ? 'Loading…' : 'Choose a city in Settings, under Widgets.'}</span>
        )}
      </div>
    </Bar>
  )
}

/** How far through the month: a dot a day, filled as they pass. */
export const ProgressBar: React.FC = () => {
  const now = useNow()
  const days = new Date(now.getFullYear(), now.getMonth() + 1, 0).getDate()
  const done = (now.getDate() - 1 + (now.getHours() * 60 + now.getMinutes()) / 1440) / days
  const percent = Math.round(done * 100)
  return (
    <Bar>
      <div className="flex h-full flex-col justify-between">
        <div className="grid grid-cols-[repeat(16,1fr)] place-items-center gap-y-[5px]" role="img" aria-label={`${percent} percent of ${now.toLocaleDateString(undefined, { month: 'long' })} gone`}>
          {Array.from({ length: days }, (_, i) => (
            <span key={i} className={`h-[7px] w-[7px] rounded-full ${i < now.getDate() - 1 ? 'bg-white' : i === now.getDate() - 1 ? 'bg-white/60' : 'bg-white/[0.18]'}`} />
          ))}
        </div>
        <div className="flex items-baseline justify-between leading-none">
          <span className="text-[11px] text-white/60">{now.toLocaleDateString(undefined, { month: 'long', year: 'numeric' })}</span>
          <span className="text-[12px] font-semibold tabular-nums text-white">{percent}%</span>
        </div>
      </div>
    </Bar>
  )
}
