import React, { useEffect, useMemo, useState } from 'react'
import { motion } from 'motion/react'
import { formatScreenTime, type ScreenReport } from '../../hooks/useScreenTime'

const spring = { type: 'spring' as const, stiffness: 380, damping: 36 }

interface DayDetail {
  date: string
  total: number
  apps: { name: string; ms: number }[]
  /** Milliseconds of use in each hour of the day, when it was recorded. */
  hours: number[] | null
}

type Report = ScreenReport & { weekTop: { name: string; ms: number } | null }

const longDay = (date: string) => new Date(`${date}T12:00:00`).toLocaleDateString(undefined, { weekday: 'long', day: 'numeric', month: 'short' })
const narrowDay = (date: string) => new Date(`${date}T12:00:00`).toLocaleDateString(undefined, { weekday: 'short' }).slice(0, 3)

/** "1h 20m" as the chart's axis would say it: whole hours, or minutes under one. */
const axis = (ms: number) => (ms >= 3_600_000 ? `${Math.round(ms / 3_600_000)}h` : `${Math.round(ms / 60_000)}m`)

/** A steady colour per app name, so the same app is the same hue everywhere. */
const hue = (name: string) => {
  let h = 0
  for (const c of name) h = (h * 31 + c.charCodeAt(0)) % 360
  return h
}
const tint = (name: string, light = 54) => `hsl(${hue(name)} 62% ${light}%)`

const icons = new Map<string, string | null>()

/** Each app's own icon, as Windows shows it, fetched once per app. */
function useIcons(names: string[]) {
  const [, tick] = useState(0)
  const key = names.join('|')
  useEffect(() => {
    const missing = names.filter((name) => !icons.has(name))
    if (!missing.length) return
    let live = true
    void window.bridge
      ?.invoke<Record<string, string | null>>('screentime:icons', missing)
      .then((found) => {
        for (const name of missing) icons.set(name, found?.[name] ?? null)
        if (live) tick((n) => n + 1)
      })
      .catch(() => {})
    return () => {
      live = false
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key])
  return icons
}

const AppIcon: React.FC<{ name: string; size?: number; src: string | null | undefined }> = ({ name, size = 30, src }) =>
  src ? (
    <img src={src} alt="" width={size} height={size} className="shrink-0 rounded-[8px] object-contain" style={{ width: size, height: size }} />
  ) : (
    <span className="squircle grid shrink-0 place-items-center rounded-[8px] font-semibold text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.22)]" style={{ width: size, height: size, background: tint(name, 46), fontSize: size * 0.45 }}>
      {name.charAt(0).toUpperCase()}
    </span>
  )

const Card: React.FC<{ title?: string; right?: React.ReactNode; children: React.ReactNode; className?: string }> = ({ title, right, children, className = '' }) => (
  <div className={`squircle mb-3 rounded-[18px] bg-white/[0.065] p-4 shadow-[inset_0_0_0_1px_rgba(255,255,255,0.07)] ${className}`}>
    {title && (
      <div className="mb-3 flex items-center justify-between">
        <h3 className="text-[10.5px] font-semibold uppercase tracking-[0.08em] text-white/40">{title}</h3>
        {right}
      </div>
    )}
    {children}
  </div>
)

/** The day's share by app, as a ring with the total in its middle. */
const Donut: React.FC<{ parts: { name: string; ms: number; color: string }[]; total: number; label: string }> = ({ parts, total, label }) => {
  const R = 40
  const C = 2 * Math.PI * R
  let offset = 0
  return (
    <div className="relative h-[112px] w-[112px] shrink-0">
      <svg viewBox="0 0 100 100" className="h-full w-full -rotate-90" aria-hidden>
        <circle cx="50" cy="50" r={R} fill="none" stroke="rgba(255,255,255,0.07)" strokeWidth="11" />
        {total > 0 &&
          parts.map((part) => {
            const len = (part.ms / total) * C
            const start = offset
            offset += len
            const gap = Math.min(2.2, len * 0.3)
            return (
              <motion.circle
                key={part.name}
                cx="50"
                cy="50"
                r={R}
                fill="none"
                stroke={part.color}
                strokeWidth="11"
                strokeLinecap="butt"
                strokeDashoffset={-start}
                initial={{ strokeDasharray: `0 ${C}` }}
                animate={{ strokeDasharray: `${Math.max(0, len - gap)} ${C}` }}
                transition={spring}
              />
            )
          })}
      </svg>
      <div className="absolute inset-0 grid place-items-center text-center">
        <div>
          <div className="text-[21px] font-semibold leading-none tracking-tight tabular-nums text-white">{formatScreenTime(total)}</div>
          <div className="mt-1 text-[10px] uppercase tracking-[0.06em] text-white/40">{label}</div>
        </div>
      </div>
    </div>
  )
}

const Stat: React.FC<{ label: string; value: string; sub?: string; icon?: React.ReactNode }> = ({ label, value, sub, icon }) => (
  <div className="squircle flex min-w-0 flex-1 items-center gap-2.5 rounded-[14px] bg-white/[0.065] px-3 py-2.5 shadow-[inset_0_0_0_1px_rgba(255,255,255,0.07)]">
    {icon}
    <div className="min-w-0">
      <div className="text-[10px] font-semibold uppercase tracking-[0.06em] text-white/40">{label}</div>
      <div className="mt-0.5 truncate text-[15px] font-semibold leading-tight tabular-nums text-white">{value}</div>
      {sub && <div className="truncate text-[10.5px] text-white/45">{sub}</div>}
    </div>
  </div>
)

/**
 * The Screen time page, with real data only: a ring of the day's apps, the week as bars you can
 * tap (with the average as a dashed line), the day hour by hour, the numbers that matter, and every
 * app with its own icon. All counted on this PC (see main/ipc/screentime.ts).
 */
export const ScreenTimePanel: React.FC = () => {
  const [report, setReport] = useState<Report | null>(null)
  const [selected, setSelected] = useState<string | null>(null)
  const [detail, setDetail] = useState<DayDetail | null>(null)

  useEffect(() => {
    let live = true
    const read = () =>
      window.bridge
        ?.invoke<Report>('screentime:report')
        .then((next) => live && setReport(next))
        .catch(() => {})
    read()
    const timer = setInterval(read, 30_000)
    return () => {
      live = false
      clearInterval(timer)
    }
  }, [])

  const today = report?.week[6]?.date ?? null
  const date = selected ?? today

  useEffect(() => {
    if (!date) return
    let live = true
    const read = () =>
      window.bridge
        ?.invoke<DayDetail | null>('screentime:day', date)
        .then((next) => live && setDetail(next))
        .catch(() => {})
    read()
    const timer = date === today ? setInterval(read, 30_000) : undefined
    return () => {
      live = false
      clearInterval(timer)
    }
  }, [date, today])

  const apps = detail?.apps ?? []
  const iconFor = useIcons(useMemo(() => apps.map((a) => a.name), [apps]))
  const weekTopName = report?.weekTop?.name
  useIcons(weekTopName ? [weekTopName] : [])

  if (!report) return <div className="py-10 text-center text-[12px] text-white/50">Loading…</div>

  const max = Math.max(1, ...report.week.map((d) => d.ms))
  const weekTotal = report.week.reduce((sum, d) => sum + d.ms, 0)
  const counted = report.week.filter((d) => d.ms > 0).length
  const average = counted ? weekTotal / counted : 0
  const total = detail?.total ?? 0
  const biggest = apps[0]?.ms ?? 1
  const label = date === today ? 'Today' : date ? narrowDay(date) : ''

  // The ring shows the top four apps and folds the rest into "Other".
  const top = apps.slice(0, 4)
  const rest = apps.slice(4).reduce((sum, a) => sum + a.ms, 0)
  const ring = [...top.map((a) => ({ name: a.name, ms: a.ms, color: tint(a.name) })), ...(rest > 0 ? [{ name: 'Other', ms: rest, color: 'rgba(255,255,255,0.28)' }] : [])]

  const hours = detail?.hours ?? null
  const hourMax = Math.max(1, ...(hours ?? [0]))
  const peak = hours && hours.some((h) => h > 0) ? hours.indexOf(Math.max(...hours)) : null
  const hourLabel = (h: number) => `${h % 12 === 0 ? 12 : h % 12}${h < 12 ? 'a' : 'p'}`

  const gridTop = Math.ceil(max / 3_600_000) * 3_600_000 || 3_600_000
  const avgPct = (average / gridTop) * 100

  return (
    <>
      {!report.tracking && <div className="squircle mb-3 rounded-[14px] bg-ios-orange/15 px-3.5 py-2.5 text-[12px] leading-snug text-white/80 shadow-[inset_0_0_0_1px_rgba(255,149,0,0.3)]">Counting is off, so nothing new is recorded. Turn it on in General.</div>}

      <Card>
        <div className="flex items-center gap-4">
          <Donut parts={ring} total={total} label={label} />
          <div className="min-w-0 flex-1">
            <div className="mb-2 text-[11.5px] text-white/50">
              {date === today ? 'Today' : date ? longDay(date) : ''}
              {date === today && average > 0 && total > 0 && (
                <span className={total >= average ? ' text-ios-orange' : ' text-ios-green'}>
                  {' · '}
                  {total >= average ? '▲' : '▼'} {formatScreenTime(Math.abs(total - average))} vs average
                </span>
              )}
            </div>
            <div className="flex flex-col gap-1.5">
              {ring.length === 0 && <span className="text-[12px] text-white/50">{date === today ? 'Nothing counted yet today.' : 'Nothing was counted on this day.'}</span>}
              {ring.map((part) => (
                <div key={part.name} className="flex items-center gap-2 text-[12px]">
                  <span className="h-[8px] w-[8px] shrink-0 rounded-full" style={{ background: part.color }} />
                  <span className="min-w-0 flex-1 truncate text-white/85">{part.name}</span>
                  <span className="shrink-0 tabular-nums text-white/55">{formatScreenTime(part.ms)}</span>
                </div>
              ))}
            </div>
          </div>
        </div>
      </Card>

      <Card title="Last 7 days" right={average > 0 ? <span className="text-[10.5px] text-white/40">avg {formatScreenTime(average)}</span> : undefined}>
        <div className="relative h-[112px] pl-8">
          {[0, 0.5, 1].map((f) => (
            <div key={f} className="absolute inset-x-0 flex items-center gap-2" style={{ bottom: `calc(${f * 100}% * 0.8 + 20px - 5px)` }}>
              <span className="w-6 shrink-0 text-right text-[9.5px] tabular-nums text-white/35">{f === 0 ? '0' : axis(gridTop * f)}</span>
              <span className="h-px flex-1 bg-white/[0.07]" />
            </div>
          ))}
          {avgPct > 0 && (
            <div className="pointer-events-none absolute left-8 right-0 border-t border-dashed border-white/30" style={{ bottom: `calc(${avgPct}% * 0.8 + 20px)` }} />
          )}
          <div className="relative flex h-full items-end gap-2" role="group" aria-label="Pick a day">
            {report.week.map((day) => {
              const on = day.date === date
              const height = (day.ms / gridTop) * 100
              return (
                <button
                  key={day.date}
                  type="button"
                  aria-pressed={on}
                  aria-label={`${longDay(day.date)}: ${formatScreenTime(day.ms)}`}
                  onClick={(event) => {
                    event.stopPropagation()
                    setSelected(day.date === today ? null : day.date)
                  }}
                  className="group flex h-full min-w-0 flex-1 flex-col items-center justify-end outline-none"
                >
                  <div className="flex w-full flex-1 flex-col items-center justify-end pb-1.5" style={{ minHeight: 0 }}>
                    {on && day.ms > 0 && <span className="mb-1 whitespace-nowrap text-[10px] font-semibold tabular-nums text-white">{formatScreenTime(day.ms)}</span>}
                    <motion.span
                      className="w-full max-w-[34px] rounded-t-[7px] rounded-b-[3px]"
                      style={{ background: on ? 'linear-gradient(180deg, #D79BFF, #8E5BFF)' : 'linear-gradient(180deg, rgba(255,255,255,0.34), rgba(255,255,255,0.14))', boxShadow: on ? '0 6px 18px -6px rgba(166,110,255,0.8)' : undefined }}
                      initial={{ height: 3 }}
                      animate={{ height: `calc(${Math.max(day.ms > 0 ? 3 : 2, height)}% * 0.8)` }}
                      transition={spring}
                    />
                  </div>
                  <span className={`h-[14px] text-[10.5px] leading-[14px] transition-colors ${on ? 'font-semibold text-white' : 'text-white/45 group-hover:text-white/75'}`}>{narrowDay(day.date)}</span>
                </button>
              )
            })}
          </div>
        </div>
      </Card>

      {hours && hours.some((h) => h > 0) && (
        <Card title="By hour" right={peak !== null ? <span className="text-[10.5px] text-white/40">busiest {hourLabel(peak)}</span> : undefined}>
          <div className="flex h-[64px] items-end gap-[3px]" aria-label="Screen time by hour">
            {hours.map((ms, h) => (
              <div key={h} className="flex h-full min-w-0 flex-1 items-end" title={`${hourLabel(h)}: ${formatScreenTime(ms)}`}>
                <motion.span
                  className="w-full rounded-[3px]"
                  style={{ background: h === peak ? 'linear-gradient(180deg, #D79BFF, #8E5BFF)' : 'rgba(255,255,255,0.22)' }}
                  initial={{ height: 2 }}
                  animate={{ height: `${Math.max(ms > 0 ? 4 : 2, (ms / hourMax) * 100)}%` }}
                  transition={{ ...spring, delay: h * 0.008 }}
                />
              </div>
            ))}
          </div>
          <div className="mt-1.5 flex justify-between text-[9.5px] tabular-nums text-white/35">
            {[0, 6, 12, 18].map((h) => (
              <span key={h}>{hourLabel(h)}</span>
            ))}
            <span>12a</span>
          </div>
        </Card>
      )}

      <div className="mb-3 flex gap-2">
        <Stat label="This week" value={formatScreenTime(weekTotal)} sub={counted ? `${counted} ${counted === 1 ? 'day' : 'days'} counted` : undefined} />
        <Stat label="Most used" value={report.weekTop?.name ?? '–'} sub={report.weekTop ? formatScreenTime(report.weekTop.ms) : undefined} icon={report.weekTop ? <AppIcon name={report.weekTop.name} size={26} src={icons.get(report.weekTop.name)} /> : undefined} />
      </div>

      <h3 className="mb-1.5 px-1 text-[10.5px] font-semibold uppercase tracking-[0.08em] text-white/40">Apps · {label.toLowerCase()}</h3>
      <div className="squircle mb-4 divide-y divide-white/[0.06] overflow-hidden rounded-[16px] bg-white/[0.065] shadow-[inset_0_0_0_1px_rgba(255,255,255,0.07)]">
        {apps.length === 0 ? (
          <div className="px-3.5 py-5 text-center text-[12px] text-white/50">{date === today ? 'Nothing counted yet today.' : 'Nothing was counted on this day.'}</div>
        ) : (
          apps.map((app, i) => (
            <motion.div key={app.name} layout="position" initial={{ opacity: 0, y: 4 }} animate={{ opacity: 1, y: 0 }} transition={{ ...spring, delay: Math.min(i, 8) * 0.025 }} className="flex items-center gap-3 px-3.5 py-2.5">
              <AppIcon name={app.name} src={iconFor.get(app.name)} />
              <div className="min-w-0 flex-1">
                <div className="flex items-baseline justify-between gap-2">
                  <span className="truncate text-[13px] font-medium text-white/95">{app.name}</span>
                  <span className="shrink-0 text-[12px] tabular-nums text-white/65">{formatScreenTime(app.ms)}</span>
                </div>
                <div className="mt-1.5 h-[4px] rounded-full bg-white/[0.08]">
                  <motion.div className="h-full rounded-full" style={{ background: tint(app.name) }} initial={{ width: 0 }} animate={{ width: `${(app.ms / biggest) * 100}%` }} transition={spring} />
                </div>
              </div>
              <span className="w-[34px] shrink-0 text-right text-[11px] tabular-nums text-white/40">{total ? `${Math.round((app.ms / total) * 100)}%` : ''}</span>
            </motion.div>
          ))
        )}
      </div>
      <p className="mb-3 px-1 text-[11px] leading-snug text-white/40">Counted on this PC from the app in front while you use it. Idle, locked and sleeping time isn’t counted.</p>
    </>
  )
}
