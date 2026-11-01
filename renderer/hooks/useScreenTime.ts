import { useEffect, useState } from 'react'

export interface ScreenTime {
  /** Always true: screen time is counted by NotchForYou itself. */
  installed: boolean
  /** Today's screen time in ms; null until the first reading. */
  ms: number | null
}

/** Today's screen time, counted on this PC. Read once; re-read every minute only while `live`. */
export function useScreenTime(live: boolean): ScreenTime {
  const [state, setState] = useState<ScreenTime>({ installed: true, ms: null })
  useEffect(() => {
    const read = () =>
      window.bridge
        ?.invoke<ScreenTime>('screentime:get')
        .then(setState)
        .catch(() => {})
    read()
    const timer = live ? setInterval(read, 60_000) : undefined
    return () => clearInterval(timer)
  }, [live])
  return state
}

/** "3h 44m", or "12m" under an hour. */
export const formatScreenTime = (ms: number) => {
  const minutes = Math.floor(ms / 60_000)
  const h = Math.floor(minutes / 60)
  return h ? `${h}h ${minutes % 60}m` : `${minutes}m`
}

/** Mirrors the report in main/ipc/screentime.ts. */
export interface ScreenReport {
  /** The last seven days, oldest first. */
  week: { date: string; ms: number }[]
  /** Today's busiest apps. */
  apps: { name: string; ms: number }[]
  tracking: boolean
}

/** The week and today's apps, refreshed every 30 s while the widget is on screen. */
export function useScreenReport(): ScreenReport | null {
  const [report, setReport] = useState<ScreenReport | null>(null)
  useEffect(() => {
    const read = () =>
      window.bridge
        ?.invoke<ScreenReport>('screentime:report')
        .then(setReport)
        .catch(() => {})
    read()
    const timer = setInterval(read, 30_000)
    return () => clearInterval(timer)
  }, [])
  return report
}
