import { describe, it } from 'node:test'
import assert from 'node:assert'
import { quotaColor, windowBadge, windowName } from '../shared/rateLimit.ts'
import { formatReset } from '../renderer/hooks/useAiLimits.ts'

describe('Rate Limit & Quota Logic Suite', () => {
  it('1. quotaColor maps usage thresholds correctly', () => {
    assert.strictEqual(quotaColor(0), '#34C759')
    assert.strictEqual(quotaColor(49.9), '#34C759')
    assert.strictEqual(quotaColor(50), '#FF9F0A')
    assert.strictEqual(quotaColor(79), '#FF9F0A')
    assert.strictEqual(quotaColor(80), '#FF453A')
    assert.strictEqual(quotaColor(100), '#FF453A')
  })

  it('2. windowBadge and windowName translate labels properly', () => {
    assert.strictEqual(windowBadge('SESSION'), '5h')
    assert.strictEqual(windowBadge('WEEK'), '7d')
    assert.strictEqual(windowBadge('MONTH'), '30d')
    assert.strictEqual(windowName('SESSION'), 'Session (5h)')
    assert.strictEqual(windowName('WEEK'), 'Rolling (7d)')
  })

  it('3. formatReset outputs human-friendly countdown strings', () => {
    assert.strictEqual(formatReset(null), '')

    const now = Date.now()
    // 30 minutes in future
    const in30m = new Date(now + 30 * 60 * 1000).toISOString()
    assert.match(formatReset(in30m), /resets in (29|30)m/)

    // 2 hours 15 mins in future
    const in2h15m = new Date(now + 135 * 60 * 1000).toISOString()
    assert.match(formatReset(in2h15m), /resets in 2h (14|15)m/)

    // 3 days 4 hours in future
    const in3d4h = new Date(now + (3 * 24 + 4) * 3600 * 1000).toISOString()
    assert.match(formatReset(in3d4h), /resets in 3d (3|4)h/)
  })
})
