import React, { useEffect, useMemo, useState } from 'react'
import { Flame } from 'lucide-react'
import type { GitHubActivity, GitHubActivityDay, GitHubPulse } from '../../../shared/types/github'
import { contributionStats, sumLast, weeksThatFit } from '../../lib/githubGrid'
import { useWidgetSize } from '../ui/sizeContext'
import { GitHeader, GitMark, GitNeeds, GitPill, HeatLegend, Heatmap, dayLabel, openGitHub } from './GitParts'

/** A Tile's content box: its width less 14px of padding and 1px of border each side. */
const INNER = 252

const fmt = (n: number) => n.toLocaleString()

/**
 * Contributions, 4 × 2 or 4 × 4. Medium is the heatmap across the full width with the year's
 * total under it; Large makes the squares bigger and adds today, the month and the streaks.
 * The grid is as wide as the box, whatever the number of weeks it fits.
 */
export const GitHubGraphWidget: React.FC = () => {
  const size = useWidgetSize('M')
  const [activity, setActivity] = useState<GitHubActivity | null>(null)
  const [pulse, setPulse] = useState<GitHubPulse | null>(null)
  const [hovered, setHovered] = useState<GitHubActivityDay | null>(null)

  useEffect(() => {
    let active = true
    const load = () => {
      void window.bridge?.invoke<GitHubActivity>('github:get-activity').then((a) => active && a && setActivity(a))
      void window.bridge?.invoke<GitHubPulse>('github:get-pulse').then((p) => active && p && setPulse(p))
    }
    load()
    const timer = setInterval(load, 30_000)
    return () => {
      active = false
      clearInterval(timer)
    }
  }, [])

  const days = activity?.days ?? []
  const stats = useMemo(() => contributionStats(days), [days])

  const mark = <GitMark />
  if (!activity) return <GitNeeds busy icon={mark} title="Contributions">Reading GitHub…</GitNeeds>
  if (!activity.configured) return <GitNeeds icon={mark} title="Contributions">Add a GitHub token in Settings to see your contribution graph.</GitNeeds>
  if (activity.failed) return <GitNeeds icon={mark} title="Contributions">Can't read GitHub. Check your token in Settings, or your connection.</GitNeeds>

  const large = size === 'L'
  const cell = large ? 8 : 6
  const gap = large ? 3 : 2
  const weeks = weeksThatFit(INNER, cell, gap)

  const header = (
    <GitHeader
      icon={mark}
      title="Contributions"
      subtitle={pulse?.login ? `@${pulse.login}` : undefined}
      onClick={() => openGitHub(pulse?.login ? `https://github.com/${pulse.login}` : 'https://github.com')}
      trailing={
        hovered ? (
          <span className="t-callout !font-semibold text-ios-green">
            {dayLabel(hovered)} · {hovered.count}
          </span>
        ) : stats.current > 0 ? (
          <GitPill tone="orange">
            <Flame size={11} strokeWidth={2.4} className="fill-current" />
            {stats.current}-day streak
          </GitPill>
        ) : null
      }
    />
  )

  // The grid fills the box edge to edge: columns spread by a pixel or so rather than leaving a ragged right edge.
  const grid = <Heatmap days={days} weeks={weeks} cell={cell} gap={gap} spread onHover={setHovered} />

  if (large) {
    const stat = (value: string, label: string) => (
      <div className="flex min-w-0 flex-col justify-center rounded-[10px] bg-white/[0.05] px-3">
        <span className="t-headline truncate">{value}</span>
        <span className="t-caption mt-1 truncate !leading-none">{label}</span>
      </div>
    )
    return (
      <div className="flex h-full select-none flex-col gap-3 text-white">
        {header}
        {grid}
        <div className="flex items-center justify-between">
          <span className="t-caption !leading-none">
            <span className="font-semibold tabular-nums text-white">{fmt(activity.totalContributions)}</span> in the last year
          </span>
          <HeatLegend />
        </div>
        <div className="grid min-h-0 flex-1 grid-cols-2 grid-rows-2 gap-2">
          {stat(fmt(stats.today), 'Today')}
          {stat(fmt(sumLast(days, 30)), 'Last 30 days')}
          {stat(`${stats.current} ${stats.current === 1 ? 'day' : 'days'}`, 'Current streak')}
          {stat(`${stats.best} ${stats.best === 1 ? 'day' : 'days'}`, 'Longest streak')}
        </div>
      </div>
    )
  }

  return (
    <div className="flex h-full select-none flex-col justify-between text-white">
      {header}
      {grid}
      <div className="flex items-center justify-between">
        <span className="t-caption !leading-none">
          <span className="font-semibold tabular-nums text-white">{fmt(activity.totalContributions)}</span> in the last year
        </span>
        <HeatLegend />
      </div>
    </div>
  )
}
