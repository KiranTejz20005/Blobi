/**
 * Apple Clock–style timer: horizontal minute ruler to set duration, countdown while running.
 * Callers: DeviceWidgets.tsx `case 'timer'`.
 * Idle and running share one shell so Start never overflows the medium tile.
 */
import React, { useEffect, useRef, useState } from 'react'
import {
  AnimatePresence,
  animate,
  motion,
  useMotionValue,
  useMotionValueEvent,
  useReducedMotion,
  type PanInfo,
} from 'motion/react'
import { Tile, TILE } from '../ui/tile'
import { Rolling, stop } from '../ui/widgetParts'
import { useWidgetSize } from '../ui/sizeContext'
import { body, calmTween, easeOut, glide, glyphSwap, press, textSwap } from '../../lib/motion'
import { lengthSeconds } from '../../lib/focus'
import { UNIT, span } from '../../lib/widgets'
import type { Timer } from '../../hooks/useTimer'

const MAX_MIN = 60
const ACCENT = 'var(--color-ios-orange)'

/** Apple's projection for flick landing (`Designing Fluid Interfaces`). */
const project = (velocity: number, deceleration = 0.998) =>
  ((velocity / 1000) * deceleration) / (1 - deceleration)

const padClock = (totalSec: number) => {
  const s = Math.max(0, Math.ceil(totalSec))
  const h = Math.floor(s / 3600)
  const m = Math.floor(s / 60) % 60
  const sec = s % 60
  if (h > 0) return `${h}:${String(m).padStart(2, '0')}:${String(sec).padStart(2, '0')}`
  return `${String(m).padStart(2, '0')}:${String(sec).padStart(2, '0')}`
}

const clampMin = (n: number) => Math.min(MAX_MIN, Math.max(0, Math.round(n)))

/**
 * Horizontal minute ruler — drag the scale under a fixed center caret.
 * Major ticks every 5 min with labels; minor ticks each minute.
 */
const MinuteRuler: React.FC<{
  value: number
  onChange: (minutes: number) => void
  disabled?: boolean
  compact?: boolean
}> = ({ value, onChange, disabled, compact }) => {
  const calm = useReducedMotion()
  const step = compact ? 6 : 8
  const rulerH = compact ? 28 : 48
  const labelH = compact ? 0 : 16
  const x = useMotionValue(-value * step)
  const dragging = useRef(false)
  const last = useRef(value)
  const stepRef = useRef(step)
  stepRef.current = step

  useEffect(() => {
    if (dragging.current) return
    void animate(x, -value * step, calm ? calmTween : textSwap)
  }, [value, calm, x, step])

  useMotionValueEvent(x, 'change', (latest) => {
    if (!dragging.current) return
    const next = clampMin(-latest / stepRef.current)
    if (next === last.current) return
    last.current = next
    onChange(next)
  })

  const snapTo = (rawX: number, velocity: number) => {
    const projected = rawX + project(velocity)
    const next = clampMin(-projected / step)
    onChange(next)
    last.current = next
    void animate(x, -next * step, {
      ...(calm ? calmTween : body),
      velocity,
    })
  }

  const ticks = Array.from({ length: MAX_MIN + 1 }, (_, i) => i)
  const totalH = rulerH + labelH

  return (
    <div
      className="relative w-full select-none"
      style={{ height: totalH }}
      role="slider"
      aria-label="Timer duration in minutes"
      aria-valuemin={0}
      aria-valuemax={MAX_MIN}
      aria-valuenow={value}
      aria-valuetext={`${value} minutes`}
    >
      <div
        className="absolute inset-x-0 top-0 overflow-hidden"
        style={{
          height: totalH,
          maskImage: 'linear-gradient(to right, transparent, black 12%, black 88%, transparent)',
          WebkitMaskImage: 'linear-gradient(to right, transparent, black 12%, black 88%, transparent)',
        }}
      >
        <motion.div
          className="absolute top-0 touch-none will-change-transform"
          style={{
            x,
            left: '50%',
            height: totalH,
            width: MAX_MIN * step,
          }}
          drag={disabled ? false : 'x'}
          dragConstraints={{ left: -MAX_MIN * step, right: 0 }}
          dragElastic={0.18}
          dragMomentum={false}
          onDragStart={() => {
            dragging.current = true
          }}
          onDragEnd={(_: unknown, info: PanInfo) => {
            dragging.current = false
            snapTo(x.get(), info.velocity.x)
          }}
          onPointerDown={(e) => e.stopPropagation()}
        >
          {ticks.map((n) => {
            const major = n % 5 === 0
            return (
              <div
                key={n}
                className="absolute top-0 flex flex-col items-center"
                style={{ left: n * step, transform: 'translateX(-50%)' }}
              >
                <span
                  aria-hidden
                  className="rounded-full"
                  style={{
                    width: major ? 2 : 1.5,
                    height: major ? (compact ? 16 : 26) : compact ? 8 : 13,
                    marginTop: major ? (compact ? 6 : 10) : compact ? 14 : 23,
                    background: ACCENT,
                    opacity: major ? 1 : 0.55,
                  }}
                />
                {major && !compact && (
                  <span
                    className="mt-1.5 text-[11px] font-medium tabular-nums tracking-[-0.01em]"
                    style={{ color: ACCENT }}
                  >
                    {n}
                  </span>
                )}
              </div>
            )
          })}
        </motion.div>
      </div>

      <div
        aria-hidden
        className="pointer-events-none absolute left-1/2 z-[2] -translate-x-1/2"
        style={{ top: rulerH - (compact ? 1 : 2) }}
      >
        <span
          className="block border-x-[5px] border-b-[7px] border-x-transparent border-b-[var(--color-ios-orange)]"
          style={{ width: 0, height: 0 }}
        />
      </div>
    </div>
  )
}

/** Depleting track that occupies the same vertical slot as the ruler. */
const ProgressTrack: React.FC<{ share: number; compact?: boolean; label?: string }> = ({
  share,
  compact,
  label,
}) => {
  const calm = useReducedMotion()
  const left = Math.min(1, Math.max(0, 1 - share))
  return (
    <div
      className="relative flex w-full flex-col justify-center"
      style={{ height: compact ? 28 : 64 }}
      role="progressbar"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(left * 100)}
      aria-label={label ?? 'Time remaining'}
    >
      <div className="relative h-2 w-full overflow-hidden rounded-full bg-white/[0.08]">
        <motion.div
          className="absolute inset-y-0 left-0 origin-left rounded-full bg-ios-orange"
          animate={{ transform: `scaleX(${left})` }}
          transition={calm ? calmTween : glide}
          style={{ width: '100%' }}
        />
      </div>
      {!compact && (
        <span className="mt-2 text-center text-[11px] font-medium tracking-[0.02em] text-white/45">
          {label}
        </span>
      )}
    </div>
  )
}

const Pill: React.FC<{
  label: string
  tone: 'orange' | 'grey' | 'green'
  disabled?: boolean
  compact?: boolean
  onPress: () => void
}> = ({ label, tone, disabled, compact, onPress }) => {
  const calm = useReducedMotion()
  const face =
    tone === 'orange'
      ? { color: ACCENT, background: 'color-mix(in srgb, var(--color-ios-orange) 18%, transparent)' }
      : tone === 'green'
        ? {
            color: 'var(--color-ios-green)',
            background: 'color-mix(in srgb, var(--color-ios-green) 18%, transparent)',
          }
        : { color: 'rgba(255,255,255,0.75)', background: 'rgba(255,255,255,0.1)' }
  return (
    <motion.button
      type="button"
      aria-label={label}
      disabled={disabled}
      whileTap={calm || disabled ? undefined : { scale: 0.97 }}
      transition={press}
      onClick={(e) => {
        stop(e)
        onPress()
      }}
      className={`shrink-0 rounded-full font-semibold tracking-[-0.01em] transition-[background-color,transform,opacity] duration-150 ease-out disabled:opacity-40 ${
        compact ? 'px-2.5 py-1.5 text-[11px]' : 'px-4 py-2 text-[13px]'
      }`}
      style={face}
    >
      {label}
    </motion.button>
  )
}

/** Idle: ruler + Start + mm:ss. Active: progress + Cancel/Pause + countdown. Same shell. */
const TimerFace: React.FC<{
  mode: 'idle' | 'running' | 'paused' | 'done'
  mins: number
  onMins: (n: number) => void
  face: string
  share: number
  compact?: boolean
  large?: boolean
  onStart: () => void
  onPause: () => void
  onResume: () => void
  onCancel: () => void
  onRestart: () => void
}> = ({
  mode,
  mins,
  onMins,
  face,
  share,
  compact,
  large,
  onStart,
  onPause,
  onResume,
  onCancel,
  onRestart,
}) => {
  const calm = useReducedMotion()
  const idle = mode === 'idle'
  const status =
    mode === 'done' ? 'Done' : mode === 'paused' ? 'Paused' : mode === 'running' ? 'Remaining' : undefined

  const readout = (
    <Rolling
      value={face}
      className={`font-light tabular-nums leading-none tracking-[-0.04em] ${
        compact ? 'text-[20px]' : large ? 'text-[44px]' : 'text-[34px]'
      }`}
      style={{ color: ACCENT }}
    />
  )

  const primary =
    idle ? (
      <Pill label={compact ? 'Start' : 'Start Timer'} tone="orange" disabled={mins <= 0} compact={compact} onPress={onStart} />
    ) : mode === 'done' ? (
      <Pill label="Restart" tone="orange" compact={compact} onPress={onRestart} />
    ) : mode === 'running' ? (
      <Pill label="Pause" tone="orange" compact={compact} onPress={onPause} />
    ) : (
      <Pill label="Resume" tone="green" compact={compact} onPress={onResume} />
    )

  const actions = (
    <div className="flex items-center gap-2">
      {!idle && <Pill label="Cancel" tone="grey" compact={compact} onPress={onCancel} />}
      <AnimatePresence mode="wait" initial={false}>
        <motion.div
          key={idle ? 'start' : mode}
          initial={calm ? false : { opacity: 0, scale: 0.96 }}
          animate={{ opacity: 1, scale: 1 }}
          exit={calm ? undefined : { opacity: 0, scale: 0.96 }}
          transition={calm ? calmTween : glyphSwap}
        >
          {primary}
        </motion.div>
      </AnimatePresence>
    </div>
  )

  const stage = (
    <AnimatePresence mode="wait" initial={false}>
      <motion.div
        key={idle ? 'ruler' : 'progress'}
        initial={calm ? false : { opacity: 0 }}
        animate={{ opacity: 1 }}
        exit={calm ? undefined : { opacity: 0 }}
        transition={calm ? calmTween : { duration: 0.16, ease: easeOut }}
        className="w-full"
      >
        {idle ? (
          <MinuteRuler value={mins} onChange={onMins} compact={compact} />
        ) : (
          <ProgressTrack share={share} compact={compact} label={status} />
        )}
      </motion.div>
    </AnimatePresence>
  )

  if (compact) {
    return (
      <div className="flex h-full items-center gap-2.5">
        <div className="min-w-0 flex-1">{stage}</div>
        {readout}
        {actions}
      </div>
    )
  }

  return (
    <motion.div
      className="flex h-full min-h-0 flex-col justify-between gap-2"
      initial={calm ? false : { opacity: 0.85 }}
      animate={{ opacity: 1 }}
      transition={calm ? calmTween : { duration: 0.18, ease: easeOut }}
    >
      <div className={`flex min-h-0 flex-1 flex-col ${large ? 'justify-center gap-3' : 'justify-center'}`}>{stage}</div>
      <div className="flex items-end justify-between gap-3 px-0.5">
        {actions}
        {readout}
      </div>
    </motion.div>
  )
}

/**
 * Timer widget.
 * Idle and running share one layout shell sized for the tile — no overflow on Start.
 */
export const TimerBar: React.FC<{ timer: Timer; minutes: number }> = ({ timer, minutes }) => {
  const size = useWidgetSize('M')
  const { remainingMs, durationMs, isRunning, finished, start, stop: halt, reset } = timer
  const paused = !isRunning && remainingMs > 0 && !finished
  const active = isRunning || paused
  const share = active && durationMs ? 1 - remainingMs / durationMs : finished ? 1 : 0

  const seed = (() => {
    if (minutes <= 0) return 25
    const total = Math.round(lengthSeconds(minutes) / 60)
    return clampMin(total || 25)
  })()
  const [mins, setMins] = useState(seed)

  useEffect(() => {
    if (active || finished) return
    if (minutes <= 0) {
      setMins(25)
      return
    }
    setMins(clampMin(Math.round(lengthSeconds(minutes) / 60) || 25))
  }, [minutes, active, finished])

  const canStart = mins > 0
  const begin = () => {
    if (!canStart) return
    start(mins * 60)
  }
  const resume = () => {
    if (remainingMs <= 0) return
    start(remainingMs / 1000, true)
  }
  const restart = () => {
    const secs = mins > 0 ? mins * 60 : Math.max(1, Math.round(durationMs / 1000))
    reset()
    start(secs)
  }

  const mode = finished ? 'done' : isRunning ? 'running' : paused ? 'paused' : 'idle'
  const face = finished ? '00:00' : active ? padClock(remainingMs / 1000) : padClock(mins * 60)
  const compact = size === 'B'
  const large = size === 'L'
  const height = compact ? UNIT : large ? span(4) : TILE

  return (
    <Tile width={span(4)} height={height} className={compact ? '!px-2.5 !py-1.5' : '!p-3'}>
      <div className="flex h-full min-h-0 flex-col overflow-hidden" onClick={stop}>
        <TimerFace
          mode={mode}
          mins={mins}
          onMins={setMins}
          face={face}
          share={share}
          compact={compact}
          large={large}
          onStart={begin}
          onPause={halt}
          onResume={resume}
          onCancel={reset}
          onRestart={restart}
        />
      </div>
    </Tile>
  )
}
