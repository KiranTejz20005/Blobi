import assert from 'node:assert/strict'
import { test } from 'node:test'
import { contributionStats, heatmapCells, sumLast, weeksThatFit } from '../renderer/lib/githubGrid.ts'
import type { GitHubActivityDay } from '../shared/types/github.ts'

/** `n` days ending on a given weekday (0 = Sunday), oldest first, each with `count`. */
const run = (n: number, lastWeekday: number, count = (i: number) => (i % 3 === 0 ? 0 : 2)): GitHubActivityDay[] =>
  Array.from({ length: n }, (_, i) => {
    const back = n - 1 - i
    return { date: `d${i}`, count: count(i), level: 0, weekday: (((lastWeekday - back) % 7) + 7) % 7 } as GitHubActivityDay
  })

test('every day lands in the row of its own weekday', () => {
  for (const cell of heatmapCells(run(100, 3), 20)) assert.equal(cell.row, cell.day.weekday)
})

test('the last day is in the last column, and no column holds two days of the same weekday', () => {
  const days = run(100, 3)
  const cells = heatmapCells(days, 20)
  assert.equal(cells.find((c) => c.day === days[99])!.col, 19)
  const seen = new Set<string>()
  for (const c of cells) {
    const key = `${c.col},${c.row}`
    assert.ok(!seen.has(key), `two days share ${key}`)
    seen.add(key)
  }
})

test('a week ends on Saturday: the day after it starts the next column', () => {
  // 10 days ending Wednesday: ... Sat | Sun Mon Tue Wed
  const days = run(10, 3)
  const cells = heatmapCells(days, 5)
  const byDate = (d: string) => cells.find((c) => c.day.date === d)!
  assert.equal(byDate('d9').col, 4) // Wednesday, the last day
  assert.equal(byDate('d6').col, 4) // Sunday of that week
  assert.equal(byDate('d5').col, 3) // the Saturday before it
})

test('days older than the grid are left out, and a short history leaves empty columns on the left', () => {
  assert.ok(heatmapCells(run(400, 6), 10).every((c) => c.col >= 0 && c.col < 10))
  assert.equal(Math.min(...heatmapCells(run(5, 6), 10).map((c) => c.col)), 9)
})

test('no data, no cells', () => {
  assert.deepEqual(heatmapCells([], 10), [])
})

test('how many weeks fit a width', () => {
  assert.equal(weeksThatFit(254, 6, 2), 32)
  assert.equal(weeksThatFit(254, 8, 3), 23)
  assert.equal(weeksThatFit(1, 8, 3), 1)
})

test('streaks: today with nothing yet keeps the run, a gap ends it, best is the longest', () => {
  const c = (counts: number[]) => counts.map((count, i) => ({ date: `d${i}`, count, level: 0, weekday: i % 7 }) as GitHubActivityDay)
  assert.deepEqual(contributionStats(c([1, 1, 1, 0, 2, 2, 0])), { current: 2, best: 3, today: 0 })
  assert.deepEqual(contributionStats(c([1, 0, 0, 3])), { current: 1, best: 1, today: 3 })
  assert.deepEqual(contributionStats([]), { current: 0, best: 0, today: 0 })
  assert.equal(sumLast(c([1, 2, 3, 4]), 2), 7)
})
