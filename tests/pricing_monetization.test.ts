import assert from 'node:assert/strict'
import crypto from 'node:crypto'
import { test, beforeEach } from 'node:test'
import { PRICING_CONFIG } from '../shared/config/pricing.ts'
import { MonetizationService } from '../server/services/monetizationService.ts'
import { verifyDodoWebhookSignature } from '../server/dodo/webhook.ts'

test('Pricing & Monetization Suite', async (t) => {
  const service = new MonetizationService()

  beforeEach(() => {
    service.resetMockState()
  })

  await t.test('1. First buyer receives ₹99 early-bird pricing', async () => {
    const pricing = await service.getPricingStatus()
    assert.equal(pricing.earlyBirdActive, true)
    assert.equal(pricing.priceInCents, 9900)
    assert.equal(pricing.displayPrice, '₹99')
    assert.equal(pricing.earlyBirdRemaining, 25)

    const checkout = await service.createCheckout({
      userId: 'user_1',
      userEmail: 'user1@example.com',
    })

    assert.equal(checkout.isEarlyBird, true)
    assert.equal(checkout.priceInCents, 9900)
    assert.equal(checkout.slotNumber, 1)
  })

  await t.test('2. Buyer 25 receives ₹99; Buyer 26 receives ₹399', async () => {
    // Fill 24 slots with completed purchases
    for (let i = 1; i <= 24; i++) {
      const orderId = `order_${i}`
      await service.fulfillPurchase(orderId, `pay_${i}`, 9900, 'INR', { user_id: `user_${i}` })
    }

    // Check pricing: 1 slot remaining
    const pricing25 = await service.getPricingStatus()
    assert.equal(pricing25.earlyBirdActive, true)
    assert.equal(pricing25.earlyBirdRemaining, 1)

    // Buyer 25 purchases
    const checkout25 = await service.createCheckout({
      userId: 'user_25',
      userEmail: 'user25@example.com',
    })
    assert.equal(checkout25.isEarlyBird, true)
    assert.equal(checkout25.priceInCents, 9900)
    assert.equal(checkout25.slotNumber, 25)

    // Fulfill buyer 25
    await service.fulfillPurchase(checkout25.orderId, 'pay_25', 9900, 'INR', { user_id: 'user_25' })

    // Buyer 26 checks out: must get standard ₹399
    const pricing26 = await service.getPricingStatus()
    assert.equal(pricing26.earlyBirdActive, false)
    assert.equal(pricing26.earlyBirdRemaining, 0)
    assert.equal(pricing26.priceInCents, 39900)

    const checkout26 = await service.createCheckout({
      userId: 'user_26',
      userEmail: 'user26@example.com',
    })
    assert.equal(checkout26.isEarlyBird, false)
    assert.equal(checkout26.priceInCents, 39900)
    assert.equal(checkout26.slotNumber, undefined)
  })

  await t.test('3. Concurrent checkouts cannot overallocate early-bird slots', async () => {
    // Fill 23 slots
    for (let i = 1; i <= 23; i++) {
      await service.fulfillPurchase(`ord_${i}`, `pay_${i}`, 9900, 'INR', { user_id: `u_${i}` })
    }

    // 5 concurrent users attempt to check out simultaneously for only 2 remaining slots
    const checkouts = await Promise.all([
      service.createCheckout({ userId: 'u_a', userEmail: 'a@example.com' }),
      service.createCheckout({ userId: 'u_b', userEmail: 'b@example.com' }),
      service.createCheckout({ userId: 'u_c', userEmail: 'c@example.com' }),
      service.createCheckout({ userId: 'u_d', userEmail: 'd@example.com' }),
      service.createCheckout({ userId: 'u_e', userEmail: 'e@example.com' }),
    ])

    const earlyBirdCount = checkouts.filter((c) => c.isEarlyBird).length
    const standardCount = checkouts.filter((c) => !c.isEarlyBird).length

    // Exactly 2 early birds, 3 standard! Never overallocates.
    assert.equal(earlyBirdCount, 2)
    assert.equal(standardCount, 3)
  })

  await t.test('4. Expired reservation releases its slot back to the pool', async () => {
    // Fill 24 slots
    for (let i = 1; i <= 24; i++) {
      await service.fulfillPurchase(`ord_${i}`, `pay_${i}`, 9900, 'INR', { user_id: `u_${i}` })
    }

    // User A reserves the 25th slot
    const checkoutA = await service.createCheckout({ userId: 'u_a', userEmail: 'a@example.com' })
    assert.equal(checkoutA.isEarlyBird, true)

    // User B attempts to check out while A holds the reservation
    const checkoutB = await service.createCheckout({ userId: 'u_b', userEmail: 'b@example.com' })
    assert.equal(checkoutB.isEarlyBird, false) // 25th slot is occupied

    // Simulate expiration of User A's reservation (timeout elapsed)
    const resA = service.getMockState().reservations.get(checkoutA.orderId)
    if (resA) {
      resA.expiresAt = Date.now() - 1000 // In the past
    }

    // User C checks out after A expired: should now get the released 25th slot!
    const checkoutC = await service.createCheckout({ userId: 'u_c', userEmail: 'c@example.com' })
    assert.equal(checkoutC.isEarlyBird, true)
    assert.equal(checkoutC.priceInCents, 9900)
  })

  await t.test('5. Webhook HMAC signature verification and replay protection', () => {
    const secret = 'whsec_test_secret_1234567890abcdef'
    const payload = JSON.stringify({ id: 'evt_1', type: 'payment.succeeded' })
    const now = Math.floor(Date.now() / 1000)

    // Construct valid HMAC signature
    const hmac = crypto.createHmac('sha256', Buffer.from(secret.slice(6), 'base64'))
    hmac.update(`msg_1.${now}.${payload}`)
    const validSignature = hmac.digest('hex')

    // Valid webhook
    const validCheck = verifyDodoWebhookSignature(
      payload,
      {
        'webhook-id': 'msg_1',
        'webhook-timestamp': String(now),
        'webhook-signature': `v1,${validSignature}`,
      },
      secret
    )
    assert.equal(validCheck.valid, true)

    // Invalid signature must be rejected
    const invalidCheck = verifyDodoWebhookSignature(
      payload,
      {
        'webhook-id': 'msg_1',
        'webhook-timestamp': String(now),
        'webhook-signature': 'v1,tampered_signature_12345',
      },
      secret
    )
    assert.equal(invalidCheck.valid, false)

    // Replay attack (timestamp older than 5 minutes) must be rejected
    const replayCheck = verifyDodoWebhookSignature(
      payload,
      {
        'webhook-id': 'msg_1',
        'webhook-timestamp': String(now - 600), // 10 minutes ago
        'webhook-signature': `v1,${validSignature}`,
      },
      secret
    )
    assert.equal(replayCheck.valid, false)
  })

  await t.test('6. Webhook processing is idempotent and fulfills Pro entitlement', async () => {
    const orderId = 'ord_fulfillment_test'
    const userId = 'usr_ful_1'
    service.getMockState().orders.set(orderId, { id: orderId, userId, priceInCents: 9900, status: 'pending' })

    const secret = process.env.DODO_PAYMENTS_WEBHOOK_SECRET || 'dev_dodo_webhook_secret'
    const eventPayload = {
      id: 'evt_ful_test_1',
      type: 'payment.succeeded',
      created_at: new Date().toISOString(),
      data: {
        payment_id: 'pay_dodo_123',
        amount: 9900,
        currency: 'INR',
        metadata: { order_id: orderId, user_id: userId },
      },
    }
    const rawBody = JSON.stringify(eventPayload)
    const now = Math.floor(Date.now() / 1000)

    const hmac = crypto.createHmac('sha256', Buffer.from(secret, 'utf8'))
    hmac.update(`evt_ful_test_1.${now}.${rawBody}`)
    const sig = hmac.digest('hex')

    const headers = {
      'webhook-id': 'evt_ful_test_1',
      'webhook-timestamp': String(now),
      'webhook-signature': sig,
    }

    // 1st delivery: fulfills
    const result1 = await service.processWebhook(rawBody, headers)
    assert.equal(result1.success, true)

    const ent = await service.getUserEntitlement(userId)
    assert.ok(ent)
    assert.equal(ent.status, 'active')
    assert.equal(ent.entitlementType, 'pro_lifetime')

    // 2nd delivery of same webhook: duplicate must be handled safely
    const result2 = await service.processWebhook(rawBody, headers)
    assert.equal(result2.success, true)
  })

  await t.test('7. Refund revokes Pro entitlement and deactivates devices', async () => {
    const userId = 'usr_refund_target'
    const paymentId = 'pay_to_refund_99'
    await service.fulfillPurchase('ord_ref', paymentId, 9900, 'INR', { user_id: userId })

    // Verify active
    const activeEnt = await service.getUserEntitlement(userId)
    assert.equal(activeEnt?.status, 'active')

    // Activate a device
    await service.activateDevice(userId, { deviceId: 'dev_pc_1', deviceName: 'Workstation' })

    // Refund webhook event arrives
    await service.revokePayment(paymentId, 'refund')

    // Entitlement must now be revoked
    const revokedEnt = await service.getUserEntitlement(userId)
    assert.equal(revokedEnt, null)

    // Devices must be deactivated
    const devices = await service.listDevices(userId)
    const dev = devices.find((d) => d.deviceId === 'dev_pc_1')
    assert.equal(dev?.status, 'deactivated')
  })

  await t.test('8. Microsoft Store purchases provision independent Store entitlements', async () => {
    const userId = 'usr_ms_store'
    const result = await service.verifyMicrosoftStorePurchase({
      userId,
      storeOrderId: 'ms_order_9988',
      productId: '9N0TCHF0RY0U',
      receiptData: { signature: 'valid_ms_receipt' },
    })

    assert.equal(result.success, true)
    const ent = await service.getUserEntitlement(userId)
    assert.ok(ent)
    assert.equal(ent.source, 'microsoft_store')
    assert.equal(ent.status, 'active')
  })
})
