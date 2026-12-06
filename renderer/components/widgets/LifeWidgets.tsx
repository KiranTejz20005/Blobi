/**
 * Day-to-day life widgets: Next up, Tip calculator, This week, Quick apps.
 * Callers: DeviceWidgets.tsx WidgetBody switch.
 * No prior LifeWidgets file (new surface). Reads reminders/ICS/top apps via existing hooks; tip state is local.
 */
import React, { useMemo, useState } from 'react'
import { AnimatePresence, motion, useReducedMotion } from 'motion/react'
import { Percent } from 'lucide-react'
import { Tile, TILE } from '../ui/tile'
import { Rolling, Title, stop } from '../ui/widgetParts'
import { useWidgetSize } from '../ui/sizeContext'
import { body, press, stagger } from '../../lib/motion'
import { UNIT, span } from '../../lib/widgets'
import { upcomingItems, useEvents } from '../../hooks/useFeeds'
import { useNow, useNowSeconds } from '../../hooks/useNow'
import { launchApp, useTopApps } from '../../hooks/useTopApps'
import type { ReminderStore } from '../../hooks/useReminders'

const MEDIUM = span(4)

const until = (ms: number, now: number) => {
  const diff = Math.max(0, ms - now)
  const m = Math.round(diff / 60_000)
  if (m < 1) return 'Now'
  if (m < 60) return `in ${m}m`
  const h = Math.floor(m / 60)
  const rem = m % 60
  return rem ? `in ${h}h ${rem}m` : `in ${h}h`
}

/** Next reminder or calendar event, with a live countdown — Apple Lock Screen style. */
export const NextUpWidget: React.FC<{ reminders: ReminderStore; icsUrl?: string }> = ({ reminders, icsUrl }) => {
  const size = useWidgetSize('M')
  const now = useNowSeconds().getTime()
  const { data } = useEvents(icsUrl)
  const upcoming = upcomingItems(reminders, data?.events ?? [], now)
  const next = upcoming[0]
  const bar = size === 'B'

  return (
    <Tile width={MEDIUM} height={bar ? UNIT : undefined} className={bar ? '!p-2.5' : undefined}>
      <div className={`flex h-full min-w-0 items-center gap-3 ${bar ? '' : 'py-0.5'}`}>
        <div className="min-w-0 flex-1">
          <Title color="var(--color-ios-orange)">Next up</Title>
          {next ? (
            <>
              <p
                className={`mt-1 min-w-0 truncate font-semibold leading-tight tracking-[-0.01em] text-white text-balance ${bar ? 'text-[13px]' : 'text-[15px]'}`}
                title={next.title}
              >
                {next.title}
              </p>
              {!bar && <p className="mt-1 truncate text-[11.5px] leading-none text-white/55">{next.when}</p>}
            </>
          ) : (
            <p className={`mt-1.5 text-[12.5px] leading-snug text-white/60 text-pretty ${bar ? 'line-clamp-1' : 'line-clamp-2'}`}>
              Nothing scheduled. Add a reminder or connect a calendar.
            </p>
          )}
        </div>
        {next && (
          <motion.span
            key={next.id}
            initial={{ opacity: 0, scale: 0.92 }}
            animate={{ opacity: 1, scale: 1 }}
            transition={body}
            className={`shrink-0 rounded-full bg-[color-mix(in_srgb,var(--color-ios-orange)_22%,transparent)] font-semibold tabular-nums text-[var(--color-ios-orange)] ${
              bar ? 'px-2 py-1 text-[11px]' : 'px-2.5 py-1.5 text-[12px]'
            }`}
          >
            {until(next.at, now)}
          </motion.span>
        )}
      </div>
    </Tile>
  )
}

/** Tip calculator — bill, tip %, split. Everyday utility, no network. */
export const TipWidget: React.FC = () => {
  const size = useWidgetSize('M')
  const calm = useReducedMotion()
  const [bill, setBill] = useState('48.50')
  const [tipPct, setTipPct] = useState(18)
  const [split, setSplit] = useState(2)
  const amount = Number.parseFloat(bill.replace(/[^0-9.]/g, '')) || 0
  const tip = amount * (tipPct / 100)
  const total = amount + tip
  const each = total / Math.max(1, split)
  const money = (n: number) =>
    n.toLocaleString(undefined, { style: 'currency', currency: 'USD', maximumFractionDigits: 2 })

  const tips = [15, 18, 20, 25]

  if (size === 'S') {
    return (
      <Tile width={TILE} className="!p-2.5">
        <div className="flex h-full flex-col" onClick={stop}>
          <Title color="var(--color-ios-green)">Tip</Title>
          <Rolling value={money(each)} className="mt-auto text-[22px] font-semibold tracking-[-0.02em] text-white" />
          <span className="mt-1 text-[11px] text-white/55">
            {tipPct}% · {split} {split === 1 ? 'person' : 'people'}
          </span>
        </div>
      </Tile>
    )
  }

  return (
    <Tile width={MEDIUM} className="!p-2.5">
      <div className="flex h-full flex-col gap-1.5" onClick={stop}>
        <div className="flex items-baseline justify-between">
          <Title color="var(--color-ios-green)">Tip calculator</Title>
          <Percent size={13} strokeWidth={2.2} className="text-[var(--color-ios-green)]" aria-hidden />
        </div>
        <label className="flex min-w-0 items-center gap-2">
          <span className="shrink-0 text-[11px] font-medium text-white/50">Bill</span>
          <input
            inputMode="decimal"
            aria-label="Bill amount"
            value={bill}
            onChange={(e) => setBill(e.target.value)}
            onKeyDown={(e) => e.stopPropagation()}
            className="h-6 min-w-0 flex-1 rounded-[9px] border border-white/[0.08] bg-white/[0.08] px-2 text-[12.5px] font-semibold tabular-nums text-white outline-none focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)]"
          />
        </label>
        <div className="flex gap-1" role="group" aria-label="Tip percent">
          {tips.map((p, i) => (
            <motion.button
              key={p}
              type="button"
              aria-pressed={tipPct === p}
              initial={calm ? false : { opacity: 0, y: 4 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ ...(calm ? { duration: 0.15, ease: [0.23, 1, 0.32, 1] as const } : body), delay: stagger(i) }}
              whileTap={calm ? undefined : { scale: 0.96 }}
              onClick={() => setTipPct(p)}
              className={`h-6 flex-1 rounded-full text-[11.5px] font-semibold transition-[background-color,color] duration-150 ${
                tipPct === p ? 'bg-ios-green text-black' : 'bg-white/[0.1] text-white/70 [@media(hover:hover)]:hover:bg-white/[0.16]'
              }`}
            >
              {p}%
            </motion.button>
          ))}
        </div>
        <div className="mt-auto flex items-end justify-between gap-2">
          <div className="min-w-0">
            <div className="text-[10.5px] text-white/50">Tip {money(tip)}</div>
            <div className="truncate text-[18px] font-semibold tracking-[-0.02em] tabular-nums text-white" title={money(total)}>
              {money(total)}
            </div>
          </div>
          <div className="flex items-center gap-1.5">
            <motion.button
              type="button"
              aria-label="Fewer people"
              whileTap={{ scale: 0.96 }}
              transition={press}
              disabled={split <= 1}
              onClick={() => setSplit((n) => Math.max(1, n - 1))}
              className="grid h-7 w-7 place-items-center rounded-full bg-white/[0.12] text-white disabled:opacity-35"
            >
              −
            </motion.button>
            <span className="w-5 text-center text-[12.5px] font-semibold tabular-nums">{split}</span>
            <motion.button
              type="button"
              aria-label="More people"
              whileTap={{ scale: 0.96 }}
              transition={press}
              disabled={split >= 12}
              onClick={() => setSplit((n) => Math.min(12, n + 1))}
              className="grid h-7 w-7 place-items-center rounded-full bg-white/[0.12] text-white disabled:opacity-35"
            >
              +
            </motion.button>
          </div>
          <div className="min-w-0 text-right">
            <div className="text-[10.5px] text-white/50">Each</div>
            <div className="text-[15px] font-semibold tabular-nums text-[var(--color-ios-green)]">{money(each)}</div>
          </div>
        </div>
      </div>
    </Tile>
  )
}

/** Seven-day strip with today lit — wayfinding for the week. */
export const WeekWidget: React.FC = () => {
  const size = useWidgetSize('M')
  const now = useNow()
  const calm = useReducedMotion()
  const bar = size === 'B'
  const days = useMemo(() => {
    const start = new Date(now)
    start.setHours(0, 0, 0, 0)
    start.setDate(start.getDate() - ((start.getDay() + 6) % 7))
    return Array.from({ length: 7 }, (_, i) => {
      const d = new Date(start)
      d.setDate(start.getDate() + i)
      return d
    })
  }, [now.getFullYear(), now.getMonth(), now.getDate()])

  const todayKey = `${now.getFullYear()}-${now.getMonth()}-${now.getDate()}`

  return (
    <Tile width={MEDIUM} height={bar ? UNIT : undefined} className={bar ? '!p-2' : '!p-2.5'}>
      <div className="flex h-full flex-col">
        {!bar && (
          <div className="flex items-baseline justify-between">
            <Title color="var(--color-ios-blue)">This week</Title>
            <span className="text-[11px] font-medium text-white/50">
              {now.toLocaleDateString(undefined, { month: 'short', day: 'numeric' })}
            </span>
          </div>
        )}
        <div className={`flex flex-1 items-center gap-1 ${bar ? '' : 'mt-1.5 items-end'}`}>
          {days.map((d, i) => {
            const key = `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`
            const today = key === todayKey
            const past = d.getTime() < new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime()
            return (
              <motion.div
                key={key}
                initial={calm ? false : { opacity: 0, y: 6 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ ...body, delay: stagger(i, 0.03) }}
                className={`flex min-w-0 flex-1 flex-col items-center gap-0.5 rounded-[10px] ${
                  bar ? 'py-0.5' : 'py-1'
                } ${today ? 'bg-[color-mix(in_srgb,var(--color-ios-blue)_28%,transparent)]' : ''}`}
              >
                <span className={`text-[9.5px] font-semibold uppercase tracking-[0.06em] ${today ? 'text-[var(--color-ios-blue)]' : 'text-white/40'}`}>
                  {d.toLocaleDateString(undefined, { weekday: 'narrow' })}
                </span>
                <span
                  className={`grid place-items-center rounded-full font-semibold tabular-nums ${
                    bar ? 'h-5 w-5 text-[11px]' : 'h-6 w-6 text-[12.5px]'
                  } ${today ? 'bg-ios-blue text-white' : past ? 'text-white/35' : 'text-white'}`}
                >
                  {d.getDate()}
                </span>
              </motion.div>
            )
          })}
        </div>
      </div>
    </Tile>
  )
}

/** Top apps as a launch pad inside the Widgets tab. */
export const QuickAppsWidget: React.FC = () => {
  const size = useWidgetSize('M')
  const apps = useTopApps(true)
  const calm = useReducedMotion()
  const bar = size === 'B'
  const count = size === 'S' ? 4 : bar ? 5 : 8
  const list = (apps ?? []).slice(0, count)
  const icon = bar ? 28 : size === 'S' ? 32 : 30

  return (
    <Tile
      width={size === 'S' ? TILE : MEDIUM}
      height={bar ? UNIT : undefined}
      className={bar || size === 'S' ? '!p-2' : '!p-2.5'}
    >
      <div className="flex h-full flex-col">
        {!bar && <Title color="var(--color-ios-indigo)">Quick apps</Title>}
        {!apps ? (
          <p className="mt-auto text-[12px] text-white/55">Loading apps…</p>
        ) : list.length === 0 ? (
          <p className="mt-auto text-[12px] leading-snug text-white/60 text-pretty">No recent apps yet. Use your PC a bit, then reopen.</p>
        ) : bar ? (
          <div className="flex h-full items-center gap-1.5">
            {list.map((app, i) => (
              <motion.button
                key={app.id}
                type="button"
                aria-label={`Open ${app.name}`}
                title={app.name}
                initial={calm ? false : { opacity: 0, scale: 0.92 }}
                animate={{ opacity: 1, scale: 1 }}
                transition={{ ...(calm ? { duration: 0.15, ease: [0.23, 1, 0.32, 1] as const } : body), delay: stagger(i, 0.028) }}
                whileTap={calm ? undefined : { scale: 0.96 }}
                onClick={(e) => {
                  stop(e)
                  launchApp(app.id)
                }}
                className="grid min-w-0 flex-1 place-items-center rounded-[10px] p-1 transition-[background-color] duration-150 ease-out [@media(hover:hover)]:hover:bg-white/[0.08]"
              >
                {app.icon ? (
                  <img
                    src={app.icon}
                    alt=""
                    className="shrink-0 rounded-[8px] object-contain outline outline-1 outline-black/20 outline-offset-[-1px]"
                    style={{ width: icon, height: icon }}
                  />
                ) : (
                  <span
                    className="grid shrink-0 place-items-center rounded-[8px] bg-white/10 text-[11px] font-semibold text-white/80"
                    style={{ width: icon, height: icon }}
                  >
                    {[...app.name.trim()][0]?.toUpperCase() ?? '?'}
                  </span>
                )}
              </motion.button>
            ))}
          </div>
        ) : (
          <div className={`mt-1.5 grid flex-1 content-center gap-1 ${size === 'S' ? 'grid-cols-2' : 'grid-cols-4'}`}>
            <AnimatePresence initial={false}>
              {list.map((app, i) => (
                <motion.button
                  key={app.id}
                  type="button"
                  aria-label={`Open ${app.name}`}
                  title={app.name}
                  initial={calm ? false : { opacity: 0, scale: 0.92 }}
                  animate={{ opacity: 1, scale: 1 }}
                  transition={{ ...(calm ? { duration: 0.15, ease: [0.23, 1, 0.32, 1] as const } : body), delay: stagger(i, 0.028) }}
                  whileTap={calm ? undefined : { scale: 0.96 }}
                  onClick={(e) => {
                    stop(e)
                    launchApp(app.id)
                  }}
                  className="flex min-w-0 flex-col items-center gap-0.5 rounded-[10px] p-1 transition-[background-color] duration-150 ease-out [@media(hover:hover)]:hover:bg-white/[0.08]"
                >
                  {app.icon ? (
                    <img
                      src={app.icon}
                      alt=""
                      className="shrink-0 rounded-[8px] object-contain outline outline-1 outline-black/20 outline-offset-[-1px]"
                      style={{ width: icon, height: icon }}
                    />
                  ) : (
                    <span
                      className="grid shrink-0 place-items-center rounded-[8px] bg-white/10 text-[11px] font-semibold text-white/80"
                      style={{ width: icon, height: icon }}
                    >
                      {[...app.name.trim()][0]?.toUpperCase() ?? '?'}
                    </span>
                  )}
                  <span className="w-full truncate text-center text-[9.5px] font-medium leading-tight text-white/70">{app.name}</span>
                </motion.button>
              ))}
            </AnimatePresence>
          </div>
        )}
      </div>
    </Tile>
  )
}
