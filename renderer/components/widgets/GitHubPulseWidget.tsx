import React, { useEffect, useState } from 'react'
import { motion } from 'motion/react'
import {
  GitPullRequest,
  Eye,
  GitBranch,
  Star,
  CheckCircle2,
  AlertCircle,
  Clock,
  Calendar,
} from 'lucide-react'
import type { GitHubPulse, GitHubActivity } from '../../../shared/types/github'

const LEVEL_COLORS: Record<number, string> = {
  0: 'rgba(255, 255, 255, 0.08)',
  1: '#0e4429',
  2: '#006d32',
  3: '#26a641',
  4: '#30d158',
}

const LEVEL_GLOW: Record<number, string> = {
  0: 'none',
  1: 'none',
  2: 'none',
  3: '0 0 3px rgba(38, 166, 65, 0.3)',
  4: '0 0 6px rgba(48, 209, 88, 0.55)',
}

const CI_ICONS = {
  success: <CheckCircle2 className="w-3 h-3 text-[#30D158] shrink-0" strokeWidth={2.4} />,
  pending: <Clock className="w-3 h-3 text-[#0A84FF] animate-spin shrink-0" strokeWidth={2.4} />,
  failure: <AlertCircle className="w-3 h-3 text-[#FF453A] shrink-0" strokeWidth={2.4} />,
  unknown: <div className="w-2 h-2 rounded-full bg-white/25 shrink-0" />,
}

const spring = { type: 'spring' as const, stiffness: 420, damping: 30 }

export const GitHubPulseWidget: React.FC = () => {
  const [pulse, setPulse] = useState<GitHubPulse | null>(null)
  const [activity, setActivity] = useState<GitHubActivity | null>(null)
  const [hoveredDay, setHoveredDay] = useState<{ date: string; count: number } | null>(null)

  useEffect(() => {
    let active = true
    const load = () => {
      window.bridge?.invoke<GitHubPulse>('github:get-pulse').then((p) => {
        if (active && p) setPulse(p)
      })
      window.bridge?.invoke<GitHubActivity>('github:get-activity').then((a) => {
        if (active && a) setActivity(a)
      })
    }

    load()
    const interval = setInterval(load, 30_000)
    return () => {
      active = false
      clearInterval(interval)
    }
  }, [])

  if (!pulse) {
    return (
      <div className="flex h-full w-full items-center justify-center gap-2 text-white/40 text-xs">
        <Clock className="w-3.5 h-3.5 animate-spin text-[#0A84FF]" />
        <span className="font-medium tracking-tight">Syncing GitHub Pulse…</span>
      </div>
    )
  }

  const handleOpenUrl = (url: string) => {
    void window.bridge?.invoke('github:open-url', url)
  }

  const latestPR = pulse.myPRs[0]
  const latestReview = pulse.toReview[0]

  return (
    <div className="flex h-full w-full select-none items-center p-3 text-white">
      {/* ── Left Column: Pulse & Workflow (Width: flex-1) ── */}
      <div className="flex flex-1 min-w-0 flex-col justify-between h-full pr-2.5">
        {/* Header */}
        <div className="flex items-center justify-between gap-1.5 h-[20px] shrink-0">
          <motion.div
            whileHover={{ scale: 1.02 }}
            whileTap={{ scale: 0.98 }}
            onClick={() => pulse.login && handleOpenUrl(`https://github.com/${pulse.login}`)}
            className="flex items-center gap-1.5 min-w-0 cursor-pointer"
          >
            <div className="w-5 h-5 rounded-[6px] bg-white/[0.08] border border-white/10 flex items-center justify-center shrink-0">
              <svg className="w-3 h-3 fill-current text-white" viewBox="0 0 24 24">
                <path d="M12 0C5.37 0 0 5.37 0 12c0 5.31 3.435 9.795 8.205 11.385.6.105.825-.255.825-.57 0-.285-.015-1.23-.015-2.235-3.015.555-3.795-.735-4.035-1.41-.135-.345-.72-1.41-1.23-1.695-.42-.225-1.02-.78-.015-.795.945-.015 1.62.87 1.845 1.23 1.08 1.815 2.805 1.305 3.495.99.105-.78.42-1.305.765-1.605-2.67-.3-5.46-1.335-5.46-5.925 0-1.305.465-2.385 1.23-3.225-.12-.3-.54-1.53.12-3.18 0 0 1.005-.315 3.3 1.23.96-.27 1.98-.405 3-.405s2.04.135 3 .405c2.295-1.56 3.3-1.23 3.3-1.23.66 1.65.24 2.88.12 3.18.765.84 1.23 1.905 1.23 3.225 0 4.605-2.805 5.625-5.475 5.925.435.375.81 1.095.81 2.22 0 1.605-.015 2.895-.015 3.3 0 .315.225.69.825.57A12.02 12.02 0 0024 12c0-6.63-5.37-12-12-12z" />
              </svg>
            </div>
            <span className="font-semibold text-[11.5px] tracking-tight text-white/95">GitHub</span>
            {pulse.login && (
              <span className="text-[10px] text-white/45 truncate max-w-[80px]">
                @{pulse.login}
              </span>
            )}
          </motion.div>

          <div className="flex items-center gap-1 px-1.5 py-0.5 rounded-full bg-white/[0.06] border border-white/[0.08] text-[10px] text-white/80 shrink-0">
            <Star className="w-2.5 h-2.5 fill-white/60 text-white/60" />
            <span className="tabular-nums font-semibold">{pulse.totalStars}</span>
          </div>
        </div>

        {/* Row 1: Pull Requests */}
        <motion.div
          whileHover={{ scale: 1.015, x: 2 }}
          whileTap={{ scale: 0.98 }}
          transition={spring}
          onClick={() => latestPR && handleOpenUrl(latestPR.url)}
          className={`flex items-center justify-between gap-1.5 px-2 py-1 rounded-[8px] bg-white/[0.035] border border-white/[0.05] transition-colors ${
            latestPR ? 'hover:bg-white/[0.08] cursor-pointer' : ''
          }`}
        >
          <div className="flex items-center gap-1.5 min-w-0">
            <GitPullRequest className="w-3 h-3 text-[#0A84FF] shrink-0" />
            <span className="text-[10.5px] font-medium text-white/85 truncate">
              {latestPR ? `#${latestPR.number} ${latestPR.title}` : 'No open PRs'}
            </span>
          </div>
          <span className="px-1.5 py-0.2 rounded-full bg-blue-500/15 text-blue-400 border border-blue-500/25 text-[9.5px] font-semibold tabular-nums shrink-0">
            {pulse.myPRs.length}
          </span>
        </motion.div>

        {/* Row 2: Review Requests */}
        <motion.div
          whileHover={{ scale: 1.015, x: 2 }}
          whileTap={{ scale: 0.98 }}
          transition={spring}
          onClick={() => latestReview && handleOpenUrl(latestReview.url)}
          className={`flex items-center justify-between gap-1.5 px-2 py-1 rounded-[8px] bg-white/[0.035] border border-white/[0.05] transition-colors ${
            latestReview ? 'hover:bg-white/[0.08] cursor-pointer' : ''
          }`}
        >
          <div className="flex items-center gap-1.5 min-w-0">
            <Eye className="w-3 h-3 text-[#BF5AF2] shrink-0" />
            <span className="text-[10.5px] font-medium text-white/85 truncate">
              {latestReview ? `${latestReview.repo}#${latestReview.number}` : 'All caught up'}
            </span>
          </div>
          <span className="px-1.5 py-0.2 rounded-full bg-purple-500/15 text-purple-400 border border-purple-500/25 text-[9.5px] font-semibold tabular-nums shrink-0">
            {pulse.toReview.length}
          </span>
        </motion.div>

        {/* Row 3: Default Branch CI */}
        <div className="flex items-center justify-between gap-1.5 px-2 py-1 rounded-[8px] bg-white/[0.025] border border-white/[0.04]">
          <div className="flex items-center gap-1.5 min-w-0">
            <GitBranch className="w-3 h-3 text-[#30D158] shrink-0" />
            <span className="text-[10px] font-mono text-white/70 truncate">
              {pulse.mainBranchCI.branch || 'main'}
            </span>
          </div>
          <div className="flex items-center gap-1 shrink-0">
            {CI_ICONS[pulse.mainBranchCI.state]}
            <span className="text-[9.5px] font-medium text-white/70 capitalize">
              {pulse.mainBranchCI.state}
            </span>
          </div>
        </div>
      </div>

      {/* ── Vertical Divider ── */}
      <div className="h-full w-px bg-white/[0.08] shrink-0" />

      {/* ── Right Column: 23-Week Activity Heatmap (Width: 215px) ── */}
      <div className="flex w-[215px] shrink-0 flex-col justify-between h-full pl-2.5">
        {/* Heatmap Header */}
        <div className="flex items-center justify-between h-[20px] shrink-0">
          <div className="flex items-center gap-1 text-[10.5px] text-white/80">
            <Calendar className="w-3 h-3 text-[#30D158]" />
            <span className="font-semibold text-white tabular-nums">
              {activity?.totalContributions || 0}
            </span>
            <span className="text-[9.5px] text-white/45">in 23 wks</span>
          </div>

          {hoveredDay ? (
            <motion.span
              initial={{ scale: 0.9, opacity: 0 }}
              animate={{ scale: 1, opacity: 1 }}
              className="text-[9px] font-mono font-medium text-[#30D158] bg-[#30D158]/10 px-1.5 py-0.2 rounded-full border border-[#30D158]/20"
            >
              {hoveredDay.date.slice(5)}: {hoveredDay.count}
            </motion.span>
          ) : (
            <span className="text-[9.5px] text-white/40">Contributions</span>
          )}
        </div>

        {/* 23-week Heatmap Grid (7 rows x 23 columns) */}
        <div className="p-1 rounded-[8px] bg-black/25 border border-white/[0.05] overflow-hidden">
          <div className="grid grid-flow-col grid-rows-7 gap-[2px] w-full">
            {(activity?.days || []).map((day, idx) => (
              <motion.div
                key={idx}
                whileHover={{ scale: 1.45, zIndex: 30 }}
                transition={{ type: 'spring', stiffness: 500, damping: 25 }}
                onMouseEnter={() => setHoveredDay({ date: day.date, count: day.count })}
                onMouseLeave={() => setHoveredDay(null)}
                className="w-[7px] h-[7px] rounded-[1.5px] cursor-pointer"
                style={{
                  backgroundColor: LEVEL_COLORS[day.level],
                  boxShadow: LEVEL_GLOW[day.level],
                }}
                title={`${day.date}: ${day.count} contributions`}
              />
            ))}
          </div>
        </div>

        {/* Heatmap Footer Legend */}
        <div className="flex items-center justify-between text-[9px] text-white/35 h-[12px] shrink-0 px-0.5">
          <span>Less</span>
          <div className="flex items-center gap-[3px]">
            {[0, 1, 2, 3, 4].map((lvl) => (
              <div
                key={lvl}
                className="w-[6px] h-[6px] rounded-[1px]"
                style={{ backgroundColor: LEVEL_COLORS[lvl] }}
              />
            ))}
          </div>
          <span>More</span>
        </div>
      </div>
    </div>
  )
}
