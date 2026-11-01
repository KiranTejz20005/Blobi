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

/** "1:23.4", or "1:02:03" past an hour. */
export const stopwatchText = (ms: number) => {
  const seconds = Math.floor(ms / 1000)
  const h = Math.floor(seconds / 3600)
  const m = Math.floor(seconds / 60) % 60
  const s = String(seconds % 60).padStart(2, '0')
  return h ? `${h}:${String(m).padStart(2, '0')}:${s}` : `${m}:${s}.${Math.floor(ms / 100) % 10}`
}
