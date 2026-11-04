import assert from 'node:assert/strict'
import { test, beforeEach } from 'node:test'
import { PRICING_CONFIG } from '../shared/config/pricing.ts'
import { MonetizationService } from '../server/services/monetizationService.ts'

test('Desktop Licensing & Offline Grace Suite', async (t) => {
  const service = new MonetizationService()

  beforeEach(() => {
    service.resetMockState()
  })

  await t.test('1. Free users cannot activate desktop Pro license', async () => {
    const activation = await service.activateDevice('free_user_1', {
      deviceId: 'pc_hardware_hash_1',
      deviceName: 'Gaming Rig',
    })

    assert.equal(activation.success, false)
    assert.match(activation.error || '', /does not possess an active Pro entitlement/i)
  })

  await t.test('2. Pro users can activate up to 3 desktop devices', async () => {
    const userId = 'pro_power_user'
    await service.fulfillPurchase('ord_p', 'pay_p', 9900, 'INR', { user_id: userId })

    // Device 1
    const dev1 = await service.activateDevice(userId, { deviceId: 'dev_1', deviceName: 'Desktop PC' })
    assert.equal(dev1.success, true)
    assert.ok(dev1.signedToken)

    // Device 2
    const dev2 = await service.activateDevice(userId, { deviceId: 'dev_2', deviceName: 'Surface Laptop' })
    assert.equal(dev2.success, true)

    // Device 3
    const dev3 = await service.activateDevice(userId, { deviceId: 'dev_3', deviceName: 'Office Workstation' })
    assert.equal(dev3.success, true)

    // Device 4: must be rejected with 3-device limit error
    const dev4 = await service.activateDevice(userId, { deviceId: 'dev_4', deviceName: 'Spare Laptop' })
    assert.equal(dev4.success, false)
    assert.match(dev4.error || '', /Maximum active devices limit reached \(3\)/)

    // Deactivate Device 1
    const deactivated = await service.deactivateDevice(userId, 'dev_1')
    assert.equal(deactivated, true)

    // Device 4 can now activate!
    const dev4Retry = await service.activateDevice(userId, { deviceId: 'dev_4', deviceName: 'Spare Laptop' })
    assert.equal(dev4Retry.success, true)
  })

  await t.test('3. Signed token verification enforces 7-day offline grace period', () => {
    const userId = 'usr_offline_test'
    const token = service.generateSignedEntitlementToken({
      userId,
      entitlementType: 'pro_lifetime',
      source: 'dodo',
      deviceId: 'hardware_pc_id',
    })

    // Immediate check: valid, grace is active
    const check1 = service.verifySignedEntitlementToken(token)
    assert.equal(check1.valid, true)
    assert.equal(check1.isExpiredGrace, false)

    // Simulated check with expired grace timestamp
    const expiredToken = service.generateSignedEntitlementToken({
      userId,
      entitlementType: 'pro_lifetime',
      source: 'dodo',
      graceUntil: Date.now() - 5000,
    })

    const checkExpired = service.verifySignedEntitlementToken(expiredToken)
    assert.equal(checkExpired.isExpiredGrace, true)
  })

  await t.test('4. Forged or tampered entitlement tokens are rejected', () => {
    const token = service.generateSignedEntitlementToken({
      userId: 'legit_user',
      entitlementType: 'pro_lifetime',
      source: 'dodo',
    })

    // Tamper with payload (change userId to another user)
    const forgedToken = {
      ...token,
      payload: {
        ...token.payload,
        userId: 'attacker_user',
      },
    }

    const check = service.verifySignedEntitlementToken(forgedToken)
    assert.equal(check.valid, false)
    assert.match(check.error || '', /Invalid token signature/)
  })
})
