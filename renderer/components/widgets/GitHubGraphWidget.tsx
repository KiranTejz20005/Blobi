import React, { useEffect, useState, useMemo } from 'react'
import { motion } from 'motion/react'
import { Flame, Star, Clock } from 'lucide-react'
import type { GitHubActivity, GitHubPulse } from '../../../shared/types/github'

const LEVEL_COLORS: Record<number, string> = {
  0: 'rgba(255, 255, 255, 0.07)',
  1: '#0e4429',
  2: '#006d32',
  3: '#26a641',
  4: '#30d158',
}

const LEVEL_GLOW: Record<number, string> = {
  0: 'none',
  1: 'none',
  2: 'none',
  3: '0 0 4px rgba(38, 166, 65, 0.35)',
  4: '0 0 7px rgba(48, 209, 88, 0.6)',
}

const spring = { type: 'spring' as const, stiffness: 450, damping: 30 }

export const GitHubGraphWidget: React.FC = () => {
  const [activity, setActivity] = useState<GitHubActivity | null>(null)
  const [pulse, setPulse] = useState<GitHubPulse | null>(null)
  const [hoveredDay, setHoveredDay] = useState<{ date: string; count: number } | null>(null)

  useEffect(() => {
    let active = true
    const load = () => {
      window.bridge?.invoke<GitHubActivity>('github:get-activity').then((act) => {
        if (active && act) setActivity(act)
      })
      window.bridge?.invoke<GitHubPulse>('github:get-pulse').then((p) => {
        if (active && p) setPulse(p)
      })
    }

    load()
    const interval = setInterval(load, 30_000)
    return () => {
      active = false
      clearInterval(interval)
    }
  }, [])

  const { streak, maxStreak, todayCount } = useMemo(() => {
    if (!activity?.days || activity.days.length === 0) {
      return { streak: 0, maxStreak: 0, todayCount: 0 }
    }

    const days = activity.days
    let current = 0
    let max = 0
    let temp = 0

    // Reverse iterate to find current streak
    for (let i = days.length - 1; i >= 0; i--) {
      if (days[i].count > 0) {
        current++
      } else {
        // If today has 0, but yesterday had >0, keep streak alive for today
        if (i === days.length - 1) continue
        break
      }
    }

    // Longest streak
    for (let i = 0; i < days.length; i++) {
      if (days[i].count > 0) {
        temp++
        if (temp > max) max = temp
      } else {
        temp = 0
      }
    }

    const todayDay = days[days.length - 1]
    const todayCount = todayDay ? todayDay.count : 0

    return {
      streak: current,
      maxStreak: Math.max(max, current),
      todayCount,
    }
  }, [activity])

  // Last 18 weeks (18 * 7 = 126 days) for optimal 4-unit widget width
  const visibleDays = useMemo(() => {
    if (!activity?.days) return []
    return activity.days.slice(-126)
  }, [activity])

  const handleOpenProfile = () => {
    if (pulse?.login) {
      void window.bridge?.invoke('github:open-url', `https://github.com/${pulse.login}`)
    } else {
      void window.bridge?.invoke('github:open-url', 'https://github.com')
    }
  }

  if (!activity) {
    return (
      <div className="flex h-full w-full items-center justify-center gap-2 text-white/40 text-xs">
        <Clock className="w-3.5 h-3.5 animate-spin text-[#0A84FF]" />
        <span className="font-medium tracking-tight">Syncing GitHub Activity…</span>
      </div>
    )
  }

  return (
    <div className="flex h-full w-full select-none flex-col justify-between p-3 text-white">
      {/* ── Top Bar: Header & Streak ── */}
      <div className="flex items-center justify-between h-[22px] shrink-0">
        <motion.div
          whileHover={{ scale: 1.03 }}
          whileTap={{ scale: 0.97 }}
          onClick={handleOpenProfile}
          className="flex items-center gap-1.5 cursor-pointer min-w-0"
        >
          <div className="w-5 h-5 rounded-[6px] bg-white/[0.08] border border-white/10 flex items-center justify-center shrink-0">
            <svg className="w-3 h-3 fill-current text-white" viewBox="0 0 24 24">
              <path d="M12 0C5.37 0 0 5.37 0 12c0 5.31 3.435 9.795 8.205 11.385.6.105.825-.255.825-.57 0-.285-.015-1.23-.015-2.235-3.015.555-3.795-.735-4.035-1.41-.135-.345-.72-1.41-1.23-1.695-.42-.225-1.02-.78-.015-.795.945-.015 1.62.87 1.845 1.23 1.08 1.815 2.805 1.305 3.495.99.105-.78.42-1.305.765-1.605-2.67-.3-5.46-1.335-5.46-5.925 0-1.305.465-2.385 1.23-3.225-.12-.3-.54-1.53.12-3.18 0 0 1.005-.315 3.3 1.23.96-.27 1.98-.405 3-.405s2.04.135 3 .405c2.295-1.56 3.3-1.23 3.3-1.23.66 1.65.24 2.88.12 3.18.765.84 1.23 1.905 1.23 3.225 0 4.605-2.805 5.625-5.475 5.925.435.375.81 1.095.81 2.22 0 1.605-.015 2.895-.015 3.3 0 .315.225.69.825.57A12.02 12.02 0 0024 12c0-6.63-5.37-12-12-12z" />
            </svg>
          </div>
          <span className="font-semibold text-[11.5px] tracking-tight text-white/95">Contributions</span>
          {pulse?.login && (
            <span className="text-[10px] text-white/40 truncate max-w-[70px]">
              @{pulse.login}
            </span>
          )}
        </motion.div>

        {/* Dynamic Streak Badge */}
        <div className="flex items-center gap-1.5">
          {streak > 0 ? (
            <motion.div
              initial={{ scale: 0.9 }}
              animate={{ scale: 1 }}
              transition={spring}
              className="flex items-center gap-1 px-1.5 py-0.5 rounded-full bg-amber-500/15 border border-amber-500/25 text-[10px] text-amber-400 font-semibold tabular-nums shadow-[0_0_10px_rgba(245,158,11,0.2)]"
            >
              <Flame className="w-2.5 h-2.5 fill-amber-400 text-amber-400 animate-pulse shrink-0" />
              <span>{streak}d streak</span>
            </motion.div>
          ) : (
            <div className="flex items-center gap-1 px-1.5 py-0.5 rounded-full bg-white/[0.06] border border-white/[0.08] text-[10px] text-white/70">
              <Star className="w-2.5 h-2.5 fill-white/50 text-white/50" />
              <span className="tabular-nums font-semibold">{pulse?.totalStars ?? 0}</span>
            </div>
          )}

          {hoveredDay && (
            <motion.div
              initial={{ opacity: 0, y: -2 }}
              animate={{ opacity: 1, y: 0 }}
              className="text-[9.5px] font-mono font-semibold text-[#30D158] bg-[#30D158]/15 px-1.5 py-0.5 rounded-full border border-[#30D158]/30"
            >
              {hoveredDay.date.slice(5)}: {hoveredDay.count}
            </motion.div>
          )}
        </div>
      </div>

      {/* ── Center: 18-Week Contribution Heatmap ── */}
      <div className="p-1.5 rounded-[10px] bg-black/35 border border-white/[0.06] overflow-hidden my-auto">
        <div className="grid grid-flow-col grid-rows-7 gap-[2.5px] w-full justify-between">
          {visibleDays.map((day, idx) => (
            <motion.div
              key={idx}
              whileHover={{ scale: 1.48, zIndex: 40 }}
              transition={{ type: 'spring', stiffness: 500, damping: 24 }}
              onMouseEnter={() => setHoveredDay({ date: day.date, count: day.count })}
              onMouseLeave={() => setHoveredDay(null)}
              className="w-[9.5px] h-[9.5px] rounded-[2px] cursor-pointer shrink-0"
              style={{
                backgroundColor: LEVEL_COLORS[day.level],
                boxShadow: LEVEL_GLOW[day.level],
              }}
              title={`${day.date}: ${day.count} contributions`}
            />
          ))}
        </div>
      </div>

      {/* ── Bottom Ribbon: Stats & Legend ── */}
      <div className="flex items-center justify-between h-[16px] shrink-0 text-[10px] text-white/60">
        <div className="flex items-center gap-2">
          <span className="font-semibold text-white/90 tabular-nums">
            {activity.totalContributions}
          </span>
          <span className="text-white/40">contributions</span>
          {todayCount > 0 && (
            <span className="px-1.5 py-0.2 rounded-full bg-emerald-500/15 text-emerald-400 border border-emerald-500/25 text-[9px] font-semibold tabular-nums">
              +{todayCount} today
            </span>
          )}
        </div>

        <div className="flex items-center gap-1.5 text-[9px] text-white/40">
          <span>Best: <strong className="text-white/70 font-semibold">{maxStreak}d</strong></span>
          <div className="flex items-center gap-[2.5px] ml-1">
            {[0, 1, 2, 3, 4].map((lvl) => (
              <div
                key={lvl}
                className="w-[5.5px] h-[5.5px] rounded-[1px]"
                style={{ backgroundColor: LEVEL_COLORS[lvl] }}
              />
            ))}
          </div>
        </div>
      </div>
    </div>
  )
}

