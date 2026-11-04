import React, { useEffect, useState } from 'react'
import { motion, AnimatePresence } from 'motion/react'
import {
  GitPullRequest,
  Eye,
  GitBranch,
  Star,
  CheckCircle2,
  AlertCircle,
  Clock,
  ExternalLink,
  Calendar,
} from 'lucide-react'
import type { GitHubPulse, GitHubActivity } from '../../../shared/types/github'

const LEVEL_COLORS: Record<number, string> = {
  0: 'rgba(255, 255, 255, 0.06)',
  1: '#0e4429',
  2: '#006d32',
  3: '#26a641',
  4: '#30d158',
}

const CI_ICONS = {
  success: <CheckCircle2 className="w-3 h-3 text-[#30D158]" />,
  pending: <Clock className="w-3 h-3 text-[#0A84FF] animate-spin" />,
  failure: <AlertCircle className="w-3 h-3 text-[#FF453A]" />,
  unknown: <div className="w-2 h-2 rounded-full bg-white/20" />,
}

const appleSpring = { type: 'spring' as const, stiffness: 420, damping: 30 }

export const GitHubPulseWidget: React.FC = () => {
  const [pulse, setPulse] = useState<GitHubPulse | null>(null)
  const [activity, setActivity] = useState<GitHubActivity | null>(null)
  const [tab, setTab] = useState<'pulse' | 'activity'>('pulse')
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
      <div className="flex flex-col items-center justify-center h-44 text-white/40 text-xs gap-2">
        <Clock className="w-4 h-4 animate-spin text-[#0A84FF]" />
        <span className="font-medium tracking-tight">Syncing GitHub Pulse…</span>
      </div>
    )
  }

  const handleOpenUrl = (url: string) => {
    void window.bridge?.invoke('github:open-url', url)
  }

  // 7-day mini row
  const last7Days = activity?.days.slice(-7) || []

  return (
    <div className="flex flex-col h-full w-full max-h-[380px] p-3 text-white select-none overflow-hidden">
      {/* Widget Header */}
      <div className="flex items-center justify-between gap-2 pb-2.5 border-b border-white/[0.08] shrink-0">
        <div className="flex items-center gap-2.5 min-w-0">
          <div className="w-7 h-7 rounded-xl bg-white/[0.08] border border-white/10 flex items-center justify-center shrink-0 shadow-sm">
            <svg className="w-4 h-4 fill-current text-white" viewBox="0 0 24 24">
              <path d="M12 0C5.37 0 0 5.37 0 12c0 5.31 3.435 9.795 8.205 11.385.6.105.825-.255.825-.57 0-.285-.015-1.23-.015-2.235-3.015.555-3.795-.735-4.035-1.41-.135-.345-.72-1.41-1.23-1.695-.42-.225-1.02-.78-.015-.795.945-.015 1.62.87 1.845 1.23 1.08 1.815 2.805 1.305 3.495.99.105-.78.42-1.305.765-1.605-2.67-.3-5.46-1.335-5.46-5.925 0-1.305.465-2.385 1.23-3.225-.12-.3-.54-1.53.12-3.18 0 0 1.005-.315 3.3 1.23.96-.27 1.98-.405 3-.405s2.04.135 3 .405c2.295-1.56 3.3-1.23 3.3-1.23.66 1.65.24 2.88.12 3.18.765.84 1.23 1.905 1.23 3.225 0 4.605-2.805 5.625-5.475 5.925.435.375.81 1.095.81 2.22 0 1.605-.015 2.895-.015 3.3 0 .315.225.69.825.57A12.02 12.02 0 0024 12c0-6.63-5.37-12-12-12z" />
            </svg>
          </div>
          <div className="flex flex-col min-w-0">
            <div className="flex items-center gap-1.5">
              <span className="font-semibold text-[13px] tracking-tight text-white/95">GitHub Pulse</span>
              {pulse.login && (
                <span className="text-[11px] font-medium text-white/45 truncate">
                  @{pulse.login}
                </span>
              )}
            </div>
          </div>
        </div>

        {/* Header Right: Stars and Segmented Control */}
        <div className="flex items-center gap-2 shrink-0">
          <div className="flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-white/[0.06] border border-white/[0.08] text-[11px] font-medium text-white/85">
            <Star className="w-3 h-3 fill-white/70 text-white/70" />
            <span className="tabular-nums font-semibold">{pulse.totalStars}</span>
          </div>

          {/* 7-day spark micro bar */}
          {last7Days.length > 0 && (
            <div className="flex items-center gap-0.5 p-1 rounded-md bg-white/[0.04] border border-white/[0.06]">
              {last7Days.map((d, i) => (
                <div
                  key={i}
                  className="w-1.5 h-2 rounded-[1.5px]"
                  style={{ backgroundColor: LEVEL_COLORS[d.level] }}
                  title={`${d.date}: ${d.count} commits`}
                />
              ))}
            </div>
          )}

          {/* Apple Segmented Switcher */}
          <div className="flex rounded-full bg-white/[0.08] p-0.5 border border-white/[0.08]">
            {(['pulse', 'activity'] as const).map((t) => (
              <button
                key={t}
                type="button"
                onClick={() => setTab(t)}
                className={`relative px-2.5 py-0.5 rounded-full text-[10.5px] font-medium capitalize transition-colors ${
                  tab === t ? 'text-black font-semibold' : 'text-white/60 hover:text-white'
                }`}
              >
                {tab === t && (
                  <motion.div
                    layoutId="githubTabPill"
                    transition={appleSpring}
                    className="absolute inset-0 rounded-full bg-white shadow-xs"
                  />
                )}
                <span className="relative z-10">{t}</span>
              </button>
            ))}
          </div>
        </div>
      </div>

      {/* Main Content Area */}
      <div className="flex-1 overflow-y-auto mt-2.5 pr-0.5 no-scrollbar">
        <AnimatePresence mode="wait">
          {tab === 'pulse' ? (
            <motion.div
              key="pulse"
              initial={{ opacity: 0, y: 4 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -4 }}
              transition={{ duration: 0.16 }}
              className="flex flex-col gap-2.5"
            >
              {/* Row 1: My PRs */}
              <div className="p-3 rounded-[14px] bg-white/[0.035] border border-white/[0.07] hover:border-white/12 transition-all shadow-[inset_0_1px_0_0_rgba(255,255,255,0.06)]">
                <div className="flex items-center justify-between mb-2">
                  <div className="flex items-center gap-2">
                    <GitPullRequest className="w-3.5 h-3.5 text-[#0A84FF]" />
                    <span className="text-[12px] font-semibold text-white/90">My Pull Requests</span>
                  </div>
                  <span className="text-[10.5px] font-semibold px-2 py-0.5 rounded-full bg-blue-500/15 text-blue-400 border border-blue-500/25 tabular-nums">
                    {pulse.myPRs.length}
                  </span>
                </div>

                {pulse.myPRs.length === 0 ? (
                  <p className="text-[11px] text-white/40">No open pull requests</p>
                ) : (
                  <div className="flex flex-col gap-1.5 mt-1">
                    {pulse.myPRs.slice(0, 3).map((pr) => (
                      <div
                        key={pr.id}
                        onClick={() => handleOpenUrl(pr.url)}
                        className="flex items-center justify-between p-2 rounded-[10px] bg-white/[0.03] hover:bg-white/[0.08] cursor-pointer transition-colors group border border-white/[0.04]"
                      >
                        <div className="flex items-center gap-2 min-w-0">
                          {CI_ICONS[pr.ci]}
                          <span className="text-[11.5px] text-white/80 truncate group-hover:text-white font-medium">
                            <span className="font-mono text-white/50">#{pr.number}</span> {pr.title}
                          </span>
                        </div>
                        <ExternalLink className="w-3 h-3 text-white/30 group-hover:text-white shrink-0 ml-2 transition-colors" />
                      </div>
                    ))}
                  </div>
                )}
              </div>

              {/* Row 2: To Review */}
              <div className="p-3 rounded-[14px] bg-white/[0.035] border border-white/[0.07] hover:border-white/12 transition-all shadow-[inset_0_1px_0_0_rgba(255,255,255,0.06)]">
                <div className="flex items-center justify-between mb-2">
                  <div className="flex items-center gap-2">
                    <Eye className="w-3.5 h-3.5 text-[#BF5AF2]" />
                    <span className="text-[12px] font-semibold text-white/90">Review Requests</span>
                  </div>
                  <span className="text-[10.5px] font-semibold px-2 py-0.5 rounded-full bg-purple-500/15 text-purple-400 border border-purple-500/25 tabular-nums">
                    {pulse.toReview.length}
                  </span>
                </div>

                {pulse.toReview.length === 0 ? (
                  <p className="text-[11px] text-white/40">All caught up! No reviews requested</p>
                ) : (
                  <div className="flex flex-col gap-1.5 mt-1">
                    {pulse.toReview.slice(0, 2).map((pr) => (
                      <div
                        key={pr.id}
                        onClick={() => handleOpenUrl(pr.url)}
                        className="flex items-center justify-between p-2 rounded-[10px] bg-white/[0.03] hover:bg-white/[0.08] cursor-pointer transition-colors group border border-white/[0.04]"
                      >
                        <div className="flex items-center gap-2 min-w-0">
                          <span className="text-[10px] text-purple-400 font-mono font-semibold px-1 py-0.5 rounded bg-purple-500/10">
                            REQ
                          </span>
                          <span className="text-[11.5px] text-white/80 truncate group-hover:text-white font-medium">
                            {pr.repo}#{pr.number} {pr.title}
                          </span>
                        </div>
                        <ExternalLink className="w-3 h-3 text-white/30 group-hover:text-white shrink-0 ml-2 transition-colors" />
                      </div>
                    ))}
                  </div>
                )}
              </div>

              {/* Row 3: Default Branch CI */}
              <div className="p-3 rounded-[14px] bg-white/[0.035] border border-white/[0.07] flex items-center justify-between">
                <div className="flex items-center gap-2.5 min-w-0">
                  <GitBranch className="w-3.5 h-3.5 text-[#30D158] shrink-0" />
                  <div className="flex flex-col min-w-0">
                    <span className="text-[12px] font-semibold text-white truncate">
                      {pulse.mainBranchCI.repo || 'Main Repository'}
                    </span>
                    <span className="text-[10.5px] text-white/50 truncate">
                      branch: <span className="text-white/80 font-mono font-medium">{pulse.mainBranchCI.branch}</span>
                    </span>
                  </div>
                </div>

                <div className="flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-white/[0.06] border border-white/[0.08] shrink-0">
                  {CI_ICONS[pulse.mainBranchCI.state]}
                  <span className="text-[11px] font-medium capitalize text-white/80">
                    {pulse.mainBranchCI.state}
                  </span>
                </div>
              </div>
            </motion.div>
          ) : (
            <motion.div
              key="activity"
              initial={{ opacity: 0, y: 4 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -4 }}
              transition={{ duration: 0.16 }}
              className="flex flex-col gap-2.5 p-1"
            >
              <div className="flex items-center justify-between text-xs pb-1">
                <div className="flex items-center gap-1.5 text-white/80">
                  <Calendar className="w-3.5 h-3.5 text-[#30D158]" />
                  <span className="font-semibold text-white">
                    {activity?.totalContributions || 0} contributions
                  </span>
                  <span className="text-white/40">past 23 weeks</span>
                </div>

                {hoveredDay && (
                  <span className="text-[10.5px] font-mono text-[#30D158] bg-[#30D158]/10 px-2 py-0.5 rounded-full border border-[#30D158]/20">
                    {hoveredDay.date}: {hoveredDay.count}
                  </span>
                )}
              </div>

              {/* 23-week Heatmap Grid (7 rows x 23 columns) */}
              <div className="p-3 rounded-[14px] bg-white/[0.035] border border-white/[0.07] overflow-x-auto no-scrollbar shadow-[inset_0_1px_0_0_rgba(255,255,255,0.06)]">
                <div className="grid grid-flow-col grid-rows-7 gap-1 w-max">
                  {(activity?.days || []).map((day, idx) => (
                    <div
                      key={idx}
                      onMouseEnter={() => setHoveredDay({ date: day.date, count: day.count })}
                      onMouseLeave={() => setHoveredDay(null)}
                      className="w-2.5 h-2.5 rounded-[2px] transition-transform hover:scale-125 cursor-pointer"
                      style={{ backgroundColor: LEVEL_COLORS[day.level] }}
                      title={`${day.date}: ${day.count} contributions`}
                    />
                  ))}
                </div>
              </div>

              <div className="flex items-center justify-between text-[10.5px] text-white/40 px-1 pt-0.5">
                <span>Less</span>
                <div className="flex items-center gap-1">
                  {[0, 1, 2, 3, 4].map((lvl) => (
                    <div
                      key={lvl}
                      className="w-2 h-2 rounded-[2px]"
                      style={{ backgroundColor: LEVEL_COLORS[lvl] }}
                    />
                  ))}
                </div>
                <span>More</span>
              </div>
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    </div>
  )
}
