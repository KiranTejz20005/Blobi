import { useState } from 'react'

export interface Stopwatch {
  running: boolean
  /** Milliseconds so far; the widget calls this on its own tick, so a running
   *  stopwatch re-renders only itself. */
  elapsed: () => number
  /** Each lap's length, newest first. */
  laps: number[]
  toggle: () => void
  lap: () => void
  reset: () => void
}

/** Held above the views, so it keeps counting while another one is showing. */
export function useStopwatch(): Stopwatch {
  const [state, setState] = useState<{ startedAt: number | null; banked: number; laps: number[] }>({ startedAt: null, banked: 0, laps: [] })
  const total = (s: typeof state) => s.banked + (s.startedAt === null ? 0 : Date.now() - s.startedAt)
  return {
    running: state.startedAt !== null,
    elapsed: () => total(state),
    laps: state.laps,
    toggle: () =>
      setState((s) => (s.startedAt === null ? { ...s, startedAt: Date.now() } : { ...s, startedAt: null, banked: s.banked + Date.now() - s.startedAt })),
    lap: () => setState((s) => ({ ...s, laps: [total(s) - s.laps.reduce((sum, lap) => sum + lap, 0), ...s.laps] })),
    reset: () => setState({ startedAt: null, banked: 0, laps: [] }),
  }
}

/** Apple Clock style: `00:00.00`, or `1:02:03.45` past an hour.
 *  Called from StopwatchBar / stopwatchFace in ReferenceWidgets.tsx. */
export const stopwatchText = (ms: number) => {
  const clamped = Math.max(0, ms)
  const cs = Math.floor(clamped / 10) % 100
  const totalSec = Math.floor(clamped / 1000)
  const h = Math.floor(totalSec / 3600)
  const m = Math.floor(totalSec / 60) % 60
  const s = totalSec % 60
  const cc = String(cs).padStart(2, '0')
  if (h > 0) return `${h}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}.${cc}`
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}.${cc}`
}

/** Split face for Apple-like digit hierarchy: main time + lighter hundredths. */
export const stopwatchFace = (ms: number) => {
  const text = stopwatchText(ms)
  const dot = text.lastIndexOf('.')
  if (dot < 0) return { main: text, frac: '' }
  return { main: text.slice(0, dot), frac: text.slice(dot) }
}
