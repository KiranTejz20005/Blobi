import assert from 'node:assert/strict'
import { test } from 'node:test'
import { WIDGETS, availableWidgets, homeCardCount, orderedWidgets } from '../renderer/lib/widgets.ts'

test('every widget is on offer by default', () => {
  assert.equal(orderedWidgets().length, WIDGETS.length)
})

test('a saved order comes first, then the rest, with no repeats or unknown ids', () => {
  const order = orderedWidgets(['notes', 'clock', 'notes', 'nope' as never])
  assert.deepEqual(order.slice(0, 2), ['notes', 'clock'])
  assert.equal(new Set(order).size, order.length)
  assert.equal(order.length, WIDGETS.length)
})

test('two bars share one Home card', () => {
  assert.equal(homeCardCount(['timer', 'stopwatch']), 1)
  assert.equal(homeCardCount(['timer', 'stopwatch', 'search']), 2)
  assert.equal(homeCardCount(['calendar', 'timer']), 2)
})

test('screen time needs ScreenWise', () => {
  assert.ok(!availableWidgets(['screen', 'clock'], { screenTime: false }).includes('screen'))
  assert.ok(availableWidgets(['screen', 'clock'], { screenTime: true }).includes('screen'))
})
