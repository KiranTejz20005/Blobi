import React, { useCallback, useEffect, useRef, useState } from 'react'
import { AnimatePresence, motion } from 'motion/react'
import { ArrowDown, ArrowUp, Check, ClipboardList, Trash2, Volume1, Volume2, VolumeX } from 'lucide-react'
import { Tile } from '../ui/tile'
import { Round, Title, stop } from '../ui/widgetParts'
import { glide } from '../../lib/motion'
import { span } from '../../lib/widgets'
import { formatScreenTime, useScreenReport } from '../../hooks/useScreenTime'
import { Bar } from './ReferenceWidgets'
import { AppleSlider } from '../ui/AppleSlider'

const spring = { type: 'spring' as const, stiffness: 420, damping: 36 }

/** Bytes per second as a short figure: 1.2 MB/s. */
const rate = (bytes: number) => {
  if (bytes >= 1e6) return `${(bytes / 1e6).toFixed(bytes >= 1e7 ? 0 : 1)} MB/s`
  if (bytes >= 1e3) return `${Math.round(bytes / 1e3)} KB/s`
  return `${Math.round(bytes)} B/s`
}

/** Download and upload speed, from Windows' own counters; blank until the first reading. */
export const NetworkBar: React.FC = () => {
  const [now, setNow] = useState<{ down: number; up: number } | null>(null)
  const [failed, setFailed] = useState(false)
  useEffect(() => {
    let live = true
    const read = () =>
      window.bridge
        ?.invoke<{ down: number; up: number } | null>('network:get')
        .then((next) => {
          if (!live) return
          if (next) {
            setNow(next)
            setFailed(false)
          }
        })
        .catch(() => {
          if (live) setFailed(true)
        })
    void read()
    const timer = setInterval(read, 2000)
    return () => {
      live = false
      clearInterval(timer)
    }
  }, [])
  const cell = (icon: React.ReactNode, label: string, bytes: number | undefined, color: string) => (
    <div className="flex min-w-0 flex-1 items-center gap-2">
      <span className="grid h-[28px] w-[28px] shrink-0 place-items-center rounded-full" style={{ background: `${color}33`, color }}>
        {icon}
      </span>
      <div className="min-w-0">
        <div className="text-[10.5px] leading-none text-white/50">{label}</div>
        <div className="mt-1 truncate text-[14px] font-semibold leading-none tabular-nums text-white">
          {failed && bytes == null ? 'Unavailable' : bytes == null ? 'Loading…' : rate(bytes)}
        </div>
      </div>
    </div>
  )
  return (
    <Bar>
      <div className="flex h-full items-center gap-3 px-1">
        {cell(<ArrowDown size={14} strokeWidth={2.6} />, 'Download', now?.down, 'var(--color-ios-blue)')}
        {cell(<ArrowUp size={14} strokeWidth={2.6} />, 'Upload', now?.up, 'var(--color-ios-green)')}
      </div>
    </Bar>
  )
}

interface Volume {
  level: number
  muted: boolean
}

/** The speakers' volume and mute. The slider moves as you drag and is written when you let go. */
export const VolumeBar: React.FC = () => {
  const [volume, setVolume] = useState<Volume | null>(null)
  const [drag, setDrag] = useState<number | null>(null)
  const ready = volume !== null

  useEffect(() => {
    let live = true
    window.bridge
      ?.invoke<Volume | null>('volume:get')
      .then((next) => live && setVolume(next))
      .catch(() => {})
    return () => {
      live = false
    }
  }, [])

  const set = (level: number) =>
    window.bridge
      ?.invoke<Volume | null>('volume:set', level)
      .then((next) => next && setVolume(next))
      .catch(() => {})
  const toggleMute = () =>
    window.bridge
      ?.invoke<Volume | null>('volume:mute', !volume?.muted)
      .then((next) => next && setVolume(next))
      .catch(() => {})

  const level = drag ?? volume?.level ?? 0
  const Icon = volume?.muted || level === 0 ? VolumeX : level < 0.5 ? Volume1 : Volume2
  return (
    <Bar>
      <div className="flex h-full items-center gap-2.5 pl-1" onClick={stop}>
        <Round label={volume?.muted ? 'Unmute' : 'Mute'} size={28} tone="dark" disabled={!ready} onPress={toggleMute}>
          <Icon size={14} strokeWidth={2.2} />
        </Round>
        <AppleSlider
          value={level}
          disabled={!ready}
          ariaLabel="Volume"
          onChange={(v) => setDrag(v)}
          onCommit={(v) => {
            void set(v).then(() => setDrag(null))
          }}
        />
        <span className="w-[34px] shrink-0 text-right text-[13px] font-semibold tabular-nums text-white/80">{ready ? `${Math.round(level * 100)}%` : '–'}</span>
      </div>
    </Bar>
  )
}

/** What you copied lately, newest first. Click a line to copy it again. Kept in memory only. */
export const ClipboardWidget: React.FC = () => {
  const [items, setItems] = useState<string[]>([])
  const [copied, setCopied] = useState<number | null>(null)
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)

  const refresh = useCallback(
    () =>
      window.bridge
        ?.invoke<string[]>('clipboard:get')
        .then(setItems)
        .catch(() => {}),
    [],
  )
  useEffect(() => {
    void refresh()
    const poll = setInterval(refresh, 1500)
    const off = window.bridge?.on('clipboard:updated', refresh)
    return () => {
      clearInterval(poll)
      clearTimeout(timer.current)
      off?.()
    }
  }, [refresh])

  const copy = (index: number) => {
    void window.bridge?.invoke('clipboard:copy', index).then(refresh)
    setCopied(index)
    clearTimeout(timer.current)
    timer.current = setTimeout(() => setCopied(null), 900)
  }

  return (
    <Tile width={span(4)}>
      <div className="flex h-full flex-col">
        <div className="flex items-center justify-between">
          <Title color="var(--color-ios-orange)">Clipboard</Title>
          {items.length > 0 && (
            <button
              type="button"
              aria-label="Clear clipboard history"
              onClick={() => void window.bridge?.invoke('clipboard:clear').then(refresh)}
              className="grid h-[20px] w-[20px] place-items-center rounded-full text-white/50 transition-colors hover:bg-white/10 hover:text-white"
            >
              <Trash2 size={12} strokeWidth={2.2} />
            </button>
          )}
        </div>
        {items.length === 0 ? (
          <div className="my-auto flex flex-col items-center gap-1.5 text-center">
            <ClipboardList size={20} strokeWidth={1.8} className="text-white/45" />
            <span className="text-[12px] leading-snug text-white/60">Nothing copied yet.</span>
          </div>
        ) : (
          <div className="mt-2 flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto [scrollbar-width:none]" data-no-drag>
            <AnimatePresence initial={false}>
              {items.map((text, index) => (
                <motion.button
                  key={`${index}:${text.slice(0, 48)}`}
                  layout="position"
                  type="button"
                  onClick={() => copy(index)}
                  initial={{ opacity: 0, transform: 'translateY(-6px)' }}
                  animate={{ opacity: 1, transform: 'translateY(0)' }}
                  exit={{ opacity: 0 }}
                  transition={spring}
                  className="flex shrink-0 items-center gap-2 rounded-[9px] bg-white/[0.07] px-2.5 py-[6px] text-left transition-colors hover:bg-white/[0.13]"
                >
                  <span className="min-w-0 flex-1 truncate text-[12px] leading-none text-white text-pretty">{text.replace(/\s+/g, ' ').trim()}</span>
                  {copied === index && <Check size={12} strokeWidth={3} className="shrink-0 text-ios-green" />}
                </motion.button>
              ))}
            </AnimatePresence>
          </div>
        )}
      </div>
    </Tile>
  )
}

const weekday = (date: string) => new Date(`${date}T12:00:00`).toLocaleDateString(undefined, { weekday: 'narrow' })

/** The last seven days as bars, today highlighted, and today's busiest apps. Counted on this PC. */
export const ScreenWeekWidget: React.FC = () => {
  const report = useScreenReport()
  const max = Math.max(1, ...(report?.week ?? []).map((d) => d.ms))
  const top = report?.apps[0]?.ms ?? 1
  return (
    <Tile width={span(4)}>
      <div className="flex h-full flex-col">
        <div className="flex items-baseline justify-between">
          <Title color="var(--color-ios-purple)">Screen time</Title>
          {report && <span className="text-[15px] font-semibold leading-none tabular-nums text-white">{formatScreenTime(report.week[6]?.ms ?? 0)}</span>}
        </div>
        {!report ? (
          <div className="my-auto text-center text-[12px] leading-snug text-white/60 text-pretty">Loading screen time…</div>
        ) : !report.tracking ? (
          <div className="my-auto text-center text-[12px] leading-snug text-white/60 text-pretty">Tracking is off.<br />Turn it on in Settings → General.</div>
        ) : (
          <div className="mt-2.5 flex min-h-0 flex-1 gap-3">
            <div className="flex w-[104px] shrink-0 items-end gap-[5px]" aria-label="Screen time, last seven days">
              {report.week.map((day, i) => (
                <div key={day.date} className="flex h-full min-w-0 flex-1 flex-col items-center justify-end gap-1" title={`${day.date}: ${formatScreenTime(day.ms)}`}>
                  <div className="flex h-full w-full items-end">
                    <motion.div
                      className="w-full origin-bottom rounded-[4px]"
                      style={{
                        height: '100%',
                        background: i === 6 ? 'var(--color-ios-purple)' : 'rgba(255,255,255,0.22)',
                      }}
                      initial={false}
                      animate={{ transform: `scaleY(${Math.max(0.03, day.ms / max)})` }}
                      transition={spring}
                    />
                  </div>
                  <span className={`text-[9px] leading-none ${i === 6 ? 'text-white' : 'text-white/45'}`}>{weekday(day.date)}</span>
                </div>
              ))}
            </div>
            <div className="flex min-w-0 flex-1 flex-col gap-[7px] overflow-hidden">
              {(report?.apps ?? []).slice(0, 3).map((app) => (
                <div key={app.name} className="min-w-0">
                  <div className="flex items-baseline justify-between gap-2">
                    <span className="truncate text-[11.5px] leading-none text-white">{app.name}</span>
                    <span className="shrink-0 text-[10.5px] leading-none tabular-nums text-white/55">{formatScreenTime(app.ms)}</span>
                  </div>
                  <div className="mt-1 h-[3px] rounded-full bg-white/10">
                    <motion.div className="h-full w-full origin-left rounded-full bg-ios-purple" initial={{ scaleX: 0 }} animate={{ scaleX: app.ms / top }} transition={glide} />
                  </div>
                </div>
              ))}
              {report && report.apps.length === 0 && <span className="my-auto text-[12px] text-white/55">Nothing counted yet today.</span>}
            </div>
          </div>
        )}
      </div>
    </Tile>
  )
}
