/**
 * What the three GitHub widgets share, so they sit on one grid: the header (a 20px
 * mark, a title, whatever trails it), the pills, the contribution heatmap and the
 * "needs setting up" state. Every widget is drawn inside a Tile that already has
 * its 14px padding, so these fill the Tile's content box and add none of their own.
 */
import React from 'react'
import { heatmapCells } from '../../lib/githubGrid'
import type { GitHubActivityDay } from '../../../shared/types/github'

export const LEVEL_COLORS: Record<number, string> = {
  0: 'rgba(255, 255, 255, 0.09)',
  1: '#0e4429',
  2: '#006d32',
  3: '#26a641',
  4: '#30d158',
}

export const GitMark: React.FC = () => (
  <svg className="h-3 w-3 fill-current text-white" viewBox="0 0 24 24" aria-hidden>
    <path d="M12 0C5.37 0 0 5.37 0 12c0 5.31 3.435 9.795 8.205 11.385.6.105.825-.255.825-.57 0-.285-.015-1.23-.015-2.235-3.015.555-3.795-.735-4.035-1.41-.135-.345-.72-1.41-1.23-1.695-.42-.225-1.02-.78-.015-.795.945-.015 1.62.87 1.845 1.23 1.08 1.815 2.805 1.305 3.495.99.105-.78.42-1.305.765-1.605-2.67-.3-5.46-1.335-5.46-5.925 0-1.305.465-2.385 1.23-3.225-.12-.3-.54-1.53.12-3.18 0 0 1.005-.315 3.3 1.23.96-.27 1.98-.405 3-.405s2.04.135 3 .405c2.295-1.56 3.3-1.23 3.3-1.23.66 1.65.24 2.88.12 3.18.765.84 1.23 1.905 1.23 3.225 0 4.605-2.805 5.625-5.475 5.925.435.375.81 1.095.81 2.22 0 1.605-.015 2.895-.015 3.3 0 .315.225.69.825.57A12.02 12.02 0 0024 12c0-6.63-5.37-12-12-12z" />
  </svg>
)

export const openGitHub = (url: string) => void window.bridge?.invoke('github:open-url', url)
export const openSettings = () => void window.bridge?.invoke('settings:open')

/** "Jan 5", for a day on the heatmap. */
export const dayLabel = (day: GitHubActivityDay) => new Date(`${day.date}T12:00:00`).toLocaleDateString(undefined, { month: 'short', day: 'numeric' })

/** The title row: always 20px tall, so a widget's first line sits at the same height in every size. */
export const GitHeader: React.FC<{ icon: React.ReactNode; tint?: string; title: string; subtitle?: string; onClick?: () => void; trailing?: React.ReactNode }> = ({
  icon,
  tint = 'bg-white/[0.08]',
  title,
  subtitle,
  onClick,
  trailing,
}) => {
  const lead = (
    <>
      <span className={`grid h-5 w-5 shrink-0 place-items-center rounded-[6px] ${tint}`}>{icon}</span>
      <span className="t-body truncate !font-semibold !leading-none text-white/95">{title}</span>
      {subtitle && <span className="t-caption min-w-0 truncate !leading-none">{subtitle}</span>}
    </>
  )
  return (
    <div className="flex h-5 shrink-0 items-center justify-between gap-2">
      {onClick ? (
        <button type="button" onClick={onClick} className="flex min-w-0 items-center gap-1.5 rounded-[6px] text-left outline-none focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-2">
          {lead}
        </button>
      ) : (
        <div className="flex min-w-0 items-center gap-1.5">{lead}</div>
      )}
      {trailing && <div className="flex shrink-0 items-center gap-1.5">{trailing}</div>}
    </div>
  )
}

const TONES = {
  blue: 'bg-ios-blue/15 text-ios-blue',
  purple: 'bg-ios-purple/15 text-ios-purple',
  green: 'bg-ios-green/15 text-ios-green',
  orange: 'bg-ios-orange/15 text-ios-orange',
  gray: 'bg-white/[0.09] text-white/80',
} as const

/** A small rounded count or state: 18px tall, 11px type (nothing smaller is legible at a glance). */
export const GitPill: React.FC<{ tone?: keyof typeof TONES; mono?: boolean; title?: string; children: React.ReactNode }> = ({ tone = 'gray', mono, title, children }) => (
  <span title={title} className={`inline-flex h-[18px] shrink-0 items-center gap-1 rounded-full px-2 text-[11px] font-semibold leading-none tabular-nums ${mono ? 't-mono' : ''} ${TONES[tone]}`}>
    {children}
  </span>
)

/**
 * The contribution grid: seven rows, one per weekday, `weeks` columns, the last day in
 * the last column. Cells are fixed-size squares with one gap both ways, so rows and
 * columns line up with each other and with the edges of the box around them.
 */
export const Heatmap: React.FC<{ days: GitHubActivityDay[]; weeks: number; cell: number; gap: number; spread?: boolean; onHover?: (day: GitHubActivityDay | null) => void }> = ({ days, weeks, cell, gap, spread, onHover }) => {
  const cells = React.useMemo(() => heatmapCells(days, weeks), [days, weeks])
  const total = cells.reduce((sum, c) => sum + c.day.count, 0)
  return (
    <div
      role="img"
      aria-label={`${total} contributions in the last ${weeks} weeks`}
      className="grid shrink-0"
      // `spread` opens the columns a hair so the grid reaches both edges of its box.
      style={{ gridTemplateColumns: `repeat(${weeks}, ${cell}px)`, gridTemplateRows: `repeat(7, ${cell}px)`, gap, ...(spread ? { justifyContent: 'space-between', rowGap: gap } : null) }}
      onMouseLeave={() => onHover?.(null)}
    >
      {cells.map(({ day, col, row }) => (
        <span
          key={day.date}
          title={`${dayLabel(day)}: ${day.count} ${day.count === 1 ? 'contribution' : 'contributions'}`}
          onMouseEnter={() => onHover?.(day)}
          className="hover:outline hover:outline-1 hover:outline-white/70"
          style={{ gridColumn: col + 1, gridRow: row + 1, background: LEVEL_COLORS[day.level], borderRadius: Math.max(1.5, cell * 0.22) }}
        />
      ))}
    </div>
  )
}

/** "Less ▪▪▪▪▪ More". */
export const HeatLegend: React.FC = () => (
  <div className="t-caption flex items-center gap-1.5 !leading-none" aria-hidden>
    <span>Less</span>
    <span className="flex items-center gap-[3px]">
      {[0, 1, 2, 3, 4].map((level) => (
        <span key={level} className="h-[8px] w-[8px] rounded-[2px]" style={{ background: LEVEL_COLORS[level] }} />
      ))}
    </span>
    <span>More</span>
  </div>
)

/** The widget has nothing real to show yet: say why, and offer the one thing to do about it. */
export const GitNeeds: React.FC<{ icon: React.ReactNode; title: string; children: React.ReactNode; action?: { label: string; onClick: () => void } | null; busy?: boolean }> = ({
  icon,
  title,
  children,
  action = { label: 'Open Settings', onClick: openSettings },
  busy,
}) => (
  <div className="flex h-full flex-col">
    <GitHeader icon={icon} title={title} />
    <p className={`t-callout mt-auto !font-normal leading-snug ${busy ? 'text-white/60' : 'text-white/75'}`}>{children}</p>
    {action && !busy && (
      <button
        type="button"
        onClick={action.onClick}
        className="t-callout mt-2 h-[26px] self-start rounded-full bg-white/[0.1] px-3 !font-medium text-white outline-none transition-colors hover:bg-white/[0.16] focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-2"
      >
        {action.label}
      </button>
    )}
  </div>
)
