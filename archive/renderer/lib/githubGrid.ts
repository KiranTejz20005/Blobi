import type { GitHubActivityDay } from '../../shared/types/github'

export interface HeatCell {
  day: GitHubActivityDay
  /** 0-based: the oldest week shown is 0, the week of the last day is `weeks - 1`. */
  col: number
  /** 0 is Sunday, the way GitHub numbers it, so every row is one weekday all the way across. */
  row: number
}

/**
 * Where each day goes on a contribution grid of `weeks` columns and seven rows.
 * Days are placed by the weekday they carry and counted back from the last one, so
 * a partly finished current week sits in its own column and every row lines up,
 * instead of the grid assuming the data starts on a Sunday. Days older than the
 * grid are left out.
 */
export function heatmapCells(days: readonly GitHubActivityDay[], weeks: number): HeatCell[] {
  const last = days[days.length - 1]
  if (!last) return []
  const cells: HeatCell[] = []
  for (let i = 0; i < days.length; i++) {
    const back = days.length - 1 - i
    // Days since the last day, then whole weeks since that day's week.
    const weeksBack = back <= last.weekday ? 0 : Math.floor((back - last.weekday - 1) / 7) + 1
    const col = weeks - 1 - weeksBack
    if (col >= 0) cells.push({ day: days[i], col, row: days[i].weekday })
  }
  return cells
}

/** How many columns of `cell`px squares with `gap`px between them fit in `width`px. */
export const weeksThatFit = (width: number, cell: number, gap: number) => Math.max(1, Math.floor((width + gap) / (cell + gap)))

/** Current and best run of days with contributions, and today's count. Today with none yet does not end a run. */
export function contributionStats(days: readonly GitHubActivityDay[]) {
  let current = 0
  for (let i = days.length - 1; i >= 0; i--) {
    if (days[i].count > 0) current++
    else if (i === days.length - 1) continue
    else break
  }
  let best = 0
  let run = 0
  for (const d of days) {
    run = d.count > 0 ? run + 1 : 0
    best = Math.max(best, run)
  }
  const last = days[days.length - 1]
  return { current, best: Math.max(best, current), today: last ? last.count : 0 }
}

/** The contributions in the last `n` days. */
export const sumLast = (days: readonly GitHubActivityDay[], n: number) => days.slice(-n).reduce((sum, d) => sum + d.count, 0)
