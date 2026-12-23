import assert from 'node:assert/strict'
import { test } from 'node:test'
import { rectsKey } from '../renderer/lib/geometry.ts'

test('the same boxes give the same key, even with noise past a tenth of a pixel', () => {
  const a = [{ x: 100.00001, y: 0, width: 240.04, height: 30 }]
  const b = [{ x: 100, y: 0.00002, width: 240.0399, height: 30.0001 }]
  assert.equal(rectsKey(a), rectsKey(b))
})

test('a box that moved or grew gives a different key', () => {
  const base = [{ x: 0, y: 0, width: 240, height: 30 }]
  assert.notEqual(rectsKey(base), rectsKey([{ x: 0, y: 0, width: 340, height: 30 }]))
  assert.notEqual(rectsKey(base), rectsKey([{ x: 0.2, y: 0, width: 240, height: 30 }]))
})

test('an extra box, or the same boxes in another order, is a change', () => {
  const one = { x: 0, y: 0, width: 10, height: 10 }
  const two = { x: 20, y: 0, width: 10, height: 10 }
  assert.notEqual(rectsKey([one]), rectsKey([one, two]))
  assert.notEqual(rectsKey([one, two]), rectsKey([two, one]))
})
