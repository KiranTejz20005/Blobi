import assert from 'node:assert/strict'
import { test } from 'node:test'
import { sunTimes } from '../renderer/lib/sun.ts'
import { SIZE_DIMS, nativeSize, sizeFor, sizesOf, widgetSize } from '../renderer/lib/widgets.ts'

const minutes = (ms: number | null) => (ms === null ? NaN : Math.floor(ms / 60_000))
const near = (actualMs: number | null, expectedUtc: [number, number, number, number, number], tolMin = 6) =>
  Math.abs(minutes(actualMs) - Math.floor(Date.UTC(...expectedUtc) / 60_000)) <= tolMin

/** Compare UTC clock time only — sunrise can fall on adjacent UTC dates depending on runner TZ. */
const nearUtcClock = (actualMs: number | null, hour: number, minute: number, tolMin = 8) => {
  if (actualMs === null) return false
  const d = new Date(actualMs)
  const actual = d.getUTCHours() * 60 + d.getUTCMinutes()
  const expected = hour * 60 + minute
  const wrap = 24 * 60
  const diff = Math.abs(actual - expected)
  return Math.min(diff, wrap - diff) <= tolMin
}

// The timezone this runs in must not change the answer, so dates are made at local noon from UTC parts.
const noon = (y: number, m: number, d: number) => new Date(y, m - 1, d, 12)

test('London midsummer: up about 03:43 UTC, down about 20:21 UTC', () => {
  const s = sunTimes(noon(2030, 6, 21), 51.5074, -0.1278)
  assert.ok(nearUtcClock(s.sunrise, 3, 43), `sunrise was ${s.sunrise && new Date(s.sunrise).toISOString()}`)
  assert.ok(nearUtcClock(s.sunset, 20, 21), `sunset was ${s.sunset && new Date(s.sunset).toISOString()}`)
})

test('the equator at an equinox is about twelve hours of day', () => {
  const s = sunTimes(noon(2030, 3, 20), 0, 0)
  const hours = ((s.sunset as number) - (s.sunrise as number)) / 3_600_000
  assert.ok(Math.abs(hours - 12.1) < 0.2, `day was ${hours} h`)
})

test('far north at midwinter the sun does not rise; at midsummer it does not set', () => {
  assert.equal(sunTimes(noon(2030, 12, 21), 78.2, 15.6).polar, 'night')
  assert.equal(sunTimes(noon(2030, 6, 21), 78.2, 15.6).polar, 'day')
})

test('noon falls between sunrise and sunset', () => {
  const s = sunTimes(noon(2030, 9, 1), 19.076, 72.8777)
  assert.ok((s.sunrise as number) < s.noon && s.noon < (s.sunset as number))
})

test('a widget with no pick draws at its own size; a pick it does not offer is ignored', () => {
  assert.equal(sizeFor('clock'), nativeSize('clock'))
  assert.equal(sizeFor('clock', { clock: 'L' }), 'L')
  assert.equal(sizeFor('clock', { clock: 'W' }), nativeSize('clock'))
  assert.deepEqual(widgetSize('clock', { clock: 'L' }), SIZE_DIMS.L)
})

test('every widget offers its own size, smallest first, with no repeats', () => {
  for (const id of ['clock', 'calendar', 'weather', 'system', 'batteries', 'storage', 'notes', 'timer'] as const) {
    const sizes = sizesOf(id)
    assert.ok(sizes.includes(nativeSize(id)), `${id} lost its native size`)
    assert.equal(new Set(sizes).size, sizes.length)
  }
})

import { dayKey, lastDays, streak, toggleDay, type Habit } from '../renderer/lib/habits.ts'

test('a streak counts days in a row, and today not yet done does not break it', () => {
  const today = new Date(2030, 0, 10, 15)
  const habit: Habit = { id: 'h', name: 'Read', days: ['2030-01-07', '2030-01-08', '2030-01-09'] }
  assert.equal(streak(habit, today), 3)
  assert.equal(streak(toggleDay(habit, dayKey(today)), today), 4)
  assert.equal(streak({ ...habit, days: ['2030-01-05'] }, today), 0)
})

test('last days run oldest to today and mark what was done', () => {
  const today = new Date(2030, 0, 10, 15)
  const days = lastDays({ id: 'h', name: 'x', days: ['2030-01-10', '2030-01-08'] }, today, 4)
  assert.deepEqual(days.map((d) => d.key), ['2030-01-07', '2030-01-08', '2030-01-09', '2030-01-10'])
  assert.deepEqual(days.map((d) => d.done), [false, true, false, true])
})

test('toggling a day twice leaves the habit as it was', () => {
  const habit: Habit = { id: 'h', name: 'x', days: ['2030-01-01'] }
  assert.deepEqual(toggleDay(toggleDay(habit, '2030-01-02'), '2030-01-02').days, ['2030-01-01'])
})
