import React, { useEffect, useState } from 'react'
import { AlertCircle, CheckCircle2, Clock, Eye, GitBranch, GitPullRequest, Star } from 'lucide-react'
import type { CIState, GitHubActivity, GitHubActivityDay, GitHubPulse } from '../../../shared/types/github'
import { heatmapCells } from '../../lib/githubGrid'
import { GitHeader, GitMark, GitNeeds, GitPill, HeatLegend, Heatmap, dayLabel, openGitHub } from './GitParts'

/** Twenty weeks of seven-pixel squares, two pixels apart: 178 × 61. */
const WEEKS = 20
const CELL = 7
const GAP = 2

const CI: Record<CIState, { label: string; icon: React.ReactNode }> = {
  success: { label: 'Passing', icon: <CheckCircle2 size={13} strokeWidth={2.4} className="text-ios-green" /> },
  failure: { label: 'Failing', icon: <AlertCircle size={13} strokeWidth={2.4} className="text-ios-red" /> },
  pending: { label: 'Running', icon: <Clock size={13} strokeWidth={2.4} className="text-ios-blue" /> },
  unknown: { label: 'No checks', icon: <span className="h-[7px] w-[7px] rounded-full bg-white/30" /> },
}

/** One line of the list: an icon, what it is about, and a count or state at the end. All the same height. */
const Line: React.FC<{ icon: React.ReactNode; label: string; end: React.ReactNode; mono?: boolean; onClick?: () => void }> = ({ icon, label, end, mono, onClick }) => (
  <button
    type="button"
    disabled={!onClick}
    onClick={onClick}
    className="flex min-h-0 flex-1 items-center justify-between gap-2 rounded-[8px] bg-white/[0.05] px-2 text-left outline-none transition-colors enabled:hover:bg-white/[0.1] focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-1 disabled:cursor-default"
  >
    <span className="flex min-w-0 items-center gap-1.5">
      <span className="grid h-[14px] w-[14px] shrink-0 place-items-center">{icon}</span>
      <span className={`t-callout truncate !font-medium text-white/90 ${mono ? 't-mono' : ''}`}>{label}</span>
    </span>
    {end}
  </button>
)

/**
 * GitHub at a glance, 6 × 2. The left column is what needs you (your open pull requests,
 * reviews waiting on you, the default branch's checks); the right is the last twenty
 * weeks of contributions. Both columns share the box's top and bottom edge.
 */
export const GitHubPulseWidget: React.FC = () => {
  const [pulse, setPulse] = useState<GitHubPulse | null>(null)
  const [activity, setActivity] = useState<GitHubActivity | null>(null)
  const [hovered, setHovered] = useState<GitHubActivityDay | null>(null)

  useEffect(() => {
    let active = true
    const load = () => {
      void window.bridge?.invoke<GitHubPulse>('github:get-pulse').then((p) => active && p && setPulse(p))
      void window.bridge?.invoke<GitHubActivity>('github:get-activity').then((a) => active && a && setActivity(a))
    }
    load()
    const timer = setInterval(load, 30_000)
    return () => {
      active = false
      clearInterval(timer)
    }
  }, [])

  const mark = <GitMark />
  if (!pulse) return <GitNeeds busy icon={mark} title="GitHub">Reading GitHub…</GitNeeds>
  if (!pulse.configured) return <GitNeeds icon={mark} title="GitHub">Add a GitHub token in Settings to see your pull requests, reviews and contributions.</GitNeeds>
  if (pulse.failed) return <GitNeeds icon={mark} title="GitHub">Can't read GitHub. Check your token in Settings, or your connection.</GitNeeds>

  const pr = pulse.myPRs[0]
  const review = pulse.toReview[0]
  const ci = CI[pulse.mainBranchCI.state]
  const days = activity?.days ?? []
  const shown = heatmapCells(days, WEEKS)
  const total = shown.reduce((sum, c) => sum + c.day.count, 0)

  return (
    <div className="flex h-full select-none gap-3.5 text-white">
      {/* Left: what needs you. */}
      <div className="flex min-w-0 flex-1 flex-col gap-2">
        <GitHeader
          icon={mark}
          title="GitHub"
          subtitle={pulse.login ? `@${pulse.login}` : undefined}
          onClick={pulse.login ? () => openGitHub(`https://github.com/${pulse.login}`) : undefined}
          trailing={
            <GitPill title="Stars across your repositories">
              <Star size={11} strokeWidth={2.4} className="fill-white/60 text-white/60" />
              {pulse.totalStars}
            </GitPill>
          }
        />
        <div className="flex min-h-0 flex-1 flex-col gap-1">
          <Line
            icon={<GitPullRequest size={13} strokeWidth={2.2} className="text-ios-blue" />}
            label={pr ? `#${pr.number} ${pr.title}` : 'No open pull requests'}
            end={<GitPill tone="blue">{pulse.myPRs.length}</GitPill>}
            onClick={pr ? () => openGitHub(pr.url) : undefined}
          />
          <Line
            icon={<Eye size={13} strokeWidth={2.2} className="text-ios-purple" />}
            label={review ? `${review.repo.split('/').pop()}#${review.number}` : 'Nothing to review'}
            end={<GitPill tone="purple">{pulse.toReview.length}</GitPill>}
            onClick={review ? () => openGitHub(review.url) : undefined}
          />
          <Line
            icon={<GitBranch size={13} strokeWidth={2.2} className="text-ios-green" />}
            label={pulse.mainBranchCI.branch || 'main'}
            mono
            end={
              <span className="t-caption flex shrink-0 items-center gap-1 !leading-none !text-white/75">
                {ci.icon}
                {ci.label}
              </span>
            }
          />
        </div>
      </div>

      <div className="w-px shrink-0 self-stretch bg-white/[0.08]" />

      {/* Right: the last twenty weeks. Its three rows share the box with the left column's. */}
      <div className="flex shrink-0 flex-col justify-between" style={{ width: WEEKS * CELL + (WEEKS - 1) * GAP }}>
        <div className="flex h-5 items-center">
          {hovered ? (
            <span className="t-callout truncate !font-semibold text-ios-green">
              {dayLabel(hovered)} · {hovered.count}
            </span>
          ) : (
            <span className="t-callout truncate !leading-none">
              <span className="font-semibold tabular-nums text-white">{activity ? total : '—'}</span>
              <span className="t-caption"> in {WEEKS} weeks</span>
            </span>
          )}
        </div>
        <Heatmap days={days} weeks={WEEKS} cell={CELL} gap={GAP} onHover={setHovered} />
        <HeatLegend />
      </div>
    </div>
  )
}
