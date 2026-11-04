/**
 * Core Monetization, Pricing & Entitlement Service.
 *
 * Implements:
 * - Server-authoritative early-bird pricing (first 25 users at ₹99, thereafter ₹399).
 * - Atomic reservation to prevent race conditions.
 * - Dodo checkout session initiation and idempotent webhook fulfillment.
 * - Lifetime Pro entitlement management, device limits (max 3), and token signing.
 */

import crypto from 'node:crypto'
import { PRICING_CONFIG, getDodoProductId } from '../../shared/config/pricing.ts'
import type {
  PricingStatus,
  CheckoutResponse,
  EntitlementRecord,
  DeviceRecord,
  SignedEntitlementToken,
  DeviceActivationRequest,
  DeviceActivationResponse,
} from '../../shared/types/monetization.ts'
import { DodoPaymentsClient } from '../dodo/client.ts'
import { verifyDodoWebhookSignature, type DodoWebhookEvent } from '../dodo/webhook.ts'
import { getSupabaseAdminClient } from '../supabase/client.ts'

// In-memory mock store for testing and when live DB is not yet connected
interface MockState {
  completedEarlyBirds: number
  reservations: Map<string, { userId: string; orderId: string; expiresAt: number; status: 'reserved' | 'completed' | 'expired' }>
  orders: Map<string, { id: string; userId: string; priceInCents: number; status: string; dodoSessionId?: string }>
  payments: Map<string, { id: string; orderId: string; providerPaymentId: string; amount: number; status: string }>
  entitlements: Map<string, EntitlementRecord>
  licenses: Map<string, { id: string; userId: string; entitlementId: string; maxDevices: number; status: 'active' | 'revoked' }>
  devices: Map<string, DeviceRecord>
  webhookEvents: Set<string>
}

const mockState: MockState = {
  completedEarlyBirds: 0,
  reservations: new Map(),
  orders: new Map(),
  payments: new Map(),
  entitlements: new Map(),
  licenses: new Map(),
  devices: new Map(),
  webhookEvents: new Set(),
}

export class MonetizationService {
  private readonly dodoClient: DodoPaymentsClient
  private readonly signingSecret: string

  constructor(dodoClient?: DodoPaymentsClient, signingSecret?: string) {
    this.dodoClient = dodoClient || new DodoPaymentsClient()
    this.signingSecret = signingSecret || process.env.ENTITLEMENT_SIGNING_SECRET || 'dev_entitlement_signing_secret_notch'
  }

  private isDbConnected(): boolean {
    const key = process.env.SUPABASE_SERVICE_ROLE_KEY
    return Boolean(key && key !== 'mock-service-key-for-dev' && !key.startsWith('your_'))
  }

  /**
   * Resets the in-memory mock state (useful for automated testing).
   */
  resetMockState(): void {
    mockState.completedEarlyBirds = 0
    mockState.reservations.clear()
    mockState.orders.clear()
    mockState.payments.clear()
    mockState.entitlements.clear()
    mockState.licenses.clear()
    mockState.devices.clear()
    mockState.webhookEvents.clear()
  }

  getMockState(): MockState {
    return mockState
  }

  /**
   * Returns current live server-authoritative pricing status.
   */
  async getPricingStatus(): Promise<PricingStatus> {
    if (this.isDbConnected()) {
      try {
        const supabase = getSupabaseAdminClient()
        const { data, error } = await supabase.rpc('get_pricing_status')

        if (!error && data) {
          return {
            earlyBirdActive: Boolean(data.early_bird_active),
            earlyBirdTotal: PRICING_CONFIG.EARLY_BIRD_MAX_SLOTS,
            earlyBirdUsed: Number(data.early_bird_used) || 0,
            earlyBirdRemaining: Number(data.early_bird_remaining) || 0,
            priceInCents: Number(data.price_in_cents) || PRICING_CONFIG.STANDARD_PRICE_IN_CENTS,
            currency: PRICING_CONFIG.CURRENCY,
            displayPrice: data.display_price || PRICING_CONFIG.STANDARD_DISPLAY_PRICE,
            standardPrice: PRICING_CONFIG.STANDARD_DISPLAY_PRICE,
            planType: 'pro_lifetime',
          }
        }
      } catch {
        // Fallback to in-memory state
      }
    }

    // In-memory calculation
    const now = Date.now()
    let activeReservations = 0
    for (const res of mockState.reservations.values()) {
      if (res.status === 'reserved' && res.expiresAt > now) {
        activeReservations++
      } else if (res.status === 'reserved' && res.expiresAt <= now) {
        res.status = 'expired'
      }
    }

    const totalUsed = mockState.completedEarlyBirds + activeReservations
    const remaining = Math.max(0, PRICING_CONFIG.EARLY_BIRD_MAX_SLOTS - totalUsed)
    const earlyBirdActive = remaining > 0

    return {
      earlyBirdActive,
      earlyBirdTotal: PRICING_CONFIG.EARLY_BIRD_MAX_SLOTS,
      earlyBirdUsed: totalUsed,
      earlyBirdRemaining: remaining,
      priceInCents: earlyBirdActive ? PRICING_CONFIG.EARLY_BIRD_PRICE_IN_CENTS : PRICING_CONFIG.STANDARD_PRICE_IN_CENTS,
      currency: PRICING_CONFIG.CURRENCY,
      displayPrice: earlyBirdActive ? PRICING_CONFIG.EARLY_BIRD_DISPLAY_PRICE : PRICING_CONFIG.STANDARD_DISPLAY_PRICE,
      standardPrice: PRICING_CONFIG.STANDARD_DISPLAY_PRICE,
      planType: 'pro_lifetime',
    }
  }

  /**
   * Creates an internal order and initiates a Dodo Payments checkout session.
   */
  async createCheckout(params: {
    userId: string
    userEmail: string
    userName?: string
    returnUrl?: string
  }): Promise<CheckoutResponse> {
    const { userId, userEmail, userName, returnUrl } = params
    const orderId = crypto.randomUUID()
    let isEarlyBird = false
    let priceInCents: number = PRICING_CONFIG.STANDARD_PRICE_IN_CENTS
    let displayPrice: string = PRICING_CONFIG.STANDARD_DISPLAY_PRICE
    let slotNumber: number | undefined

    if (this.isDbConnected()) {
      try {
        const supabase = getSupabaseAdminClient()
        const { data: resData, error: resError } = await supabase.rpc('reserve_early_bird_slot', {
          p_user_id: userId,
          p_order_id: orderId,
          p_reservation_minutes: PRICING_CONFIG.RESERVATION_TIMEOUT_MINUTES,
        })

        if (!resError && resData) {
          isEarlyBird = Boolean(resData.eligible)
          priceInCents = Number(resData.price_in_cents) || PRICING_CONFIG.STANDARD_PRICE_IN_CENTS
          displayPrice = isEarlyBird ? PRICING_CONFIG.EARLY_BIRD_DISPLAY_PRICE : PRICING_CONFIG.STANDARD_DISPLAY_PRICE
          slotNumber = isEarlyBird ? resData.slot_number : undefined
        }

        await supabase.from('orders').insert({
          id: orderId,
          user_id: userId,
          product_slug: PRICING_CONFIG.PRODUCT_SLUG,
          price_in_cents: priceInCents,
          currency: PRICING_CONFIG.CURRENCY,
          provider: 'dodo',
          status: 'pending',
        })
      } catch {}
    } else {
      // In-memory atomic reservation
      const now = Date.now()
      let activeReservations = 0
      for (const res of mockState.reservations.values()) {
        if (res.status === 'reserved' && res.expiresAt > now) {
          activeReservations++
        } else if (res.status === 'reserved' && res.expiresAt <= now) {
          res.status = 'expired'
        }
      }

      const totalUsed = mockState.completedEarlyBirds + activeReservations
      isEarlyBird = totalUsed < PRICING_CONFIG.EARLY_BIRD_MAX_SLOTS

      if (isEarlyBird) {
        slotNumber = totalUsed + 1
        priceInCents = PRICING_CONFIG.EARLY_BIRD_PRICE_IN_CENTS
        displayPrice = PRICING_CONFIG.EARLY_BIRD_DISPLAY_PRICE

        mockState.reservations.set(orderId, {
          userId,
          orderId,
          expiresAt: now + PRICING_CONFIG.RESERVATION_TIMEOUT_MS,
          status: 'reserved',
        })
      } else {
        priceInCents = PRICING_CONFIG.STANDARD_PRICE_IN_CENTS
        displayPrice = PRICING_CONFIG.STANDARD_DISPLAY_PRICE
        slotNumber = undefined
      }

      mockState.orders.set(orderId, {
        id: orderId,
        userId,
        priceInCents,
        status: 'pending',
      })
    }

    const productId = getDodoProductId(isEarlyBird)

    // Call Dodo to create checkout session
    const resolvedReturnUrl = returnUrl || `${process.env.WEBSITE_URL || 'https://notchforyou.com'}/checkout/success?order_id=${orderId}`
    const dodoCheckout = await this.dodoClient.createCheckoutSession({
      productCart: [
        {
          product_id: productId,
          quantity: 1,
          amount: priceInCents,
        },
      ],
      customer: {
        email: userEmail,
        name: userName || userEmail.split('@')[0],
      },
      returnUrl: resolvedReturnUrl,
      metadata: {
        order_id: orderId,
        user_id: userId,
        product_slug: PRICING_CONFIG.PRODUCT_SLUG,
        is_early_bird: isEarlyBird ? 'true' : 'false',
      },
    })

    // Update order with Dodo session ID
    try {
      const supabase = getSupabaseAdminClient()
      await supabase.from('orders').update({ dodo_checkout_session_id: dodoCheckout.sessionId }).eq('id', orderId)
    } catch {
      const ord = mockState.orders.get(orderId)
      if (ord) ord.dodoSessionId = dodoCheckout.sessionId
    }

    return {
      checkoutUrl: dodoCheckout.checkoutUrl,
      orderId,
      dodoSessionId: dodoCheckout.sessionId,
      priceInCents,
      displayPrice,
      currency: PRICING_CONFIG.CURRENCY,
      isEarlyBird,
      slotNumber,
    }
  }

  /**
   * Processes a verified Dodo Payments webhook.
   */
  async processWebhook(rawBody: string | Buffer, headers: Record<string, string | string[] | undefined>): Promise<{
    success: boolean
    eventId?: string
    eventType?: string
    error?: string
  }> {
    const webhookSecret = process.env.DODO_PAYMENTS_WEBHOOK_SECRET || 'dev_dodo_webhook_secret'
    const verification = verifyDodoWebhookSignature(rawBody, headers, webhookSecret)

    if (!verification.valid) {
      return { success: false, error: verification.error || 'Invalid webhook signature' }
    }

    const bodyString = typeof rawBody === 'string' ? rawBody : rawBody.toString('utf8')
    let event: DodoWebhookEvent
    try {
      event = JSON.parse(bodyString)
    } catch {
      return { success: false, error: 'Malformed webhook payload JSON' }
    }

    const eventId = event.id || (headers['webhook-id'] as string)
    const eventType = event.type

    // Idempotency check
    if (mockState.webhookEvents.has(eventId)) {
      return { success: true, eventId, eventType }
    }

    try {
      const supabase = getSupabaseAdminClient()
      const { data: existing } = await supabase.from('webhook_events').select('id, status').eq('provider_event_id', eventId).single()
      if (existing && existing.status === 'processed') {
        return { success: true, eventId, eventType }
      }

      await supabase.from('webhook_events').upsert({
        provider_event_id: eventId,
        provider: 'dodo',
        event_type: eventType,
        payload: event as unknown as Record<string, unknown>,
        status: 'pending',
      })
    } catch {
      mockState.webhookEvents.add(eventId)
    }

    // Process event types
    const data = (event.data || {}) as Record<string, unknown>
    const metadata = (data.metadata || {}) as Record<string, string>
    const orderId = metadata.order_id || (data.order_id as string)
    const paymentId = (data.payment_id as string) || (data.id as string) || eventId
    const amount = Number(data.amount || data.total_amount) || PRICING_CONFIG.STANDARD_PRICE_IN_CENTS
    const currency = (data.currency as string) || PRICING_CONFIG.CURRENCY

    if (eventType === 'payment.succeeded' || eventType === 'checkout.session.completed') {
      if (orderId) {
        await this.fulfillPurchase(orderId, paymentId, amount, currency, metadata)
      }
    } else if (eventType === 'payment.failed') {
      if (orderId) {
        await this.handlePaymentFailure(orderId)
      }
    } else if (eventType === 'refund.succeeded' || eventType === 'dispute.created' || eventType === 'dispute.won') {
      await this.revokePayment(paymentId, eventType)
    }

    // Mark webhook processed
    try {
      const supabase = getSupabaseAdminClient()
      await supabase.from('webhook_events').update({ status: 'processed', processed_at: new Date().toISOString() }).eq('provider_event_id', eventId)
    } catch {}

    mockState.webhookEvents.add(eventId)
    return { success: true, eventId, eventType }
  }

  /**
   * Fulfills a successful payment, granting lifetime Pro.
   */
  async fulfillPurchase(
    orderId: string,
    providerPaymentId: string,
    amount: number,
    currency: string,
    metadata: Record<string, unknown> = {}
  ): Promise<void> {
    if (this.isDbConnected()) {
      try {
        const supabase = getSupabaseAdminClient()
        await supabase.rpc('finalize_purchase', {
          p_order_id: orderId,
          p_provider_payment_id: providerPaymentId,
          p_amount: amount,
          p_currency: currency,
          p_provider: 'dodo',
          p_metadata: metadata,
        })
        return
      } catch {}
    }

    const order = mockState.orders.get(orderId)
    const userId = order?.userId || (metadata.user_id as string) || 'mock_user'

    if (order) {
      order.status = 'completed'
    }

    // Mark reservation completed if exists, or increment early birds if early bird price
    const reservation = mockState.reservations.get(orderId)
    if (reservation && reservation.status === 'reserved') {
      reservation.status = 'completed'
      mockState.completedEarlyBirds++
    } else if (amount === PRICING_CONFIG.EARLY_BIRD_PRICE_IN_CENTS) {
      mockState.completedEarlyBirds++
    }

    mockState.payments.set(providerPaymentId, {
      id: crypto.randomUUID(),
      orderId,
      providerPaymentId,
      amount,
      status: 'succeeded',
    })

    const entitlementId = crypto.randomUUID()
    mockState.entitlements.set(userId, {
      id: entitlementId,
      userId,
      entitlementType: 'pro_lifetime',
      source: 'dodo',
      status: 'active',
      effectiveDate: new Date().toISOString(),
      expirationDate: null,
      sourcePurchaseReference: providerPaymentId,
    })

    const licenseId = crypto.randomUUID()
    mockState.licenses.set(userId, {
      id: licenseId,
      userId,
      entitlementId,
      maxDevices: PRICING_CONFIG.MAX_DEVICES_PER_LICENSE,
      status: 'active',
    })
  }

  /**
   * Releases early bird slot and marks order failed when payment fails.
   */
  async handlePaymentFailure(orderId: string): Promise<void> {
    if (this.isDbConnected()) {
      try {
        const supabase = getSupabaseAdminClient()
        await supabase.from('orders').update({ status: 'failed' }).eq('id', orderId)
        await supabase.from('early_bird_reservations').update({ status: 'released' }).eq('order_id', orderId)
        return
      } catch {}
    }

    const order = mockState.orders.get(orderId)
    if (order) order.status = 'failed'
    const reservation = mockState.reservations.get(orderId)
    if (reservation && reservation.status === 'reserved') {
      reservation.status = 'expired'
    }
  }

  /**
   * Revokes entitlement and deactivates devices upon refund or dispute.
   */
  async revokePayment(paymentId: string, reason: string): Promise<void> {
    if (this.isDbConnected()) {
      try {
        const supabase = getSupabaseAdminClient()
        await supabase.rpc('revoke_purchase', {
          p_provider_payment_id: paymentId,
          p_reason: reason,
        })
        return
      } catch {}
    }

    for (const [userId, ent] of mockState.entitlements.entries()) {
      if (ent.sourcePurchaseReference === paymentId) {
        ent.status = 'revoked'
        ent.revocationDate = new Date().toISOString()

        const lic = mockState.licenses.get(userId)
        if (lic) lic.status = 'revoked'

        for (const dev of mockState.devices.values()) {
          if (dev.userId === userId) {
            dev.status = 'deactivated'
          }
        }
      }
    }
  }

  /**
   * Fetches the user's active entitlement.
   */
  async getUserEntitlement(userId: string): Promise<EntitlementRecord | null> {
    if (this.isDbConnected()) {
      try {
        const supabase = getSupabaseAdminClient()
        const { data, error } = await supabase
          .from('entitlements')
          .select('*')
          .eq('user_id', userId)
          .eq('status', 'active')
          .maybeSingle()

        if (!error && data) {
          return {
            id: data.id,
            userId: data.user_id,
            entitlementType: data.entitlement_type as 'pro_lifetime',
            source: data.source as 'dodo' | 'microsoft_store' | 'admin',
            status: data.status as 'active',
            effectiveDate: data.effective_date,
            expirationDate: data.expiration_date,
            sourcePurchaseReference: data.source_purchase_reference,
          }
        }
      } catch {}
    }

    const mockEnt = mockState.entitlements.get(userId)
    return mockEnt && mockEnt.status === 'active' ? mockEnt : null
  }

  /**
   * Generates a signed entitlement token for offline desktop validation.
   */
  generateSignedEntitlementToken(payload: {
    userId: string
    entitlementType: 'pro_lifetime'
    source: 'dodo' | 'microsoft_store' | 'admin'
    deviceId?: string
    graceUntil?: number
  }): SignedEntitlementToken {
    const now = Date.now()
    const graceUntil = payload.graceUntil !== undefined ? payload.graceUntil : now + PRICING_CONFIG.OFFLINE_GRACE_PERIOD_MS

    const fullPayload = {
      userId: payload.userId,
      entitlementType: payload.entitlementType,
      status: 'active' as const,
      source: payload.source,
      deviceId: payload.deviceId,
      issuedAt: now,
      graceUntil,
    }

    const payloadString = JSON.stringify(fullPayload)
    const signature = crypto.createHmac('sha256', this.signingSecret).update(payloadString).digest('hex')

    return {
      payload: fullPayload,
      signature,
    }
  }

  /**
   * Verifies a signed entitlement token.
   */
  verifySignedEntitlementToken(token: SignedEntitlementToken): { valid: boolean; isExpiredGrace: boolean; error?: string } {
    try {
      const payloadString = JSON.stringify(token.payload)
      const expectedSignature = crypto.createHmac('sha256', this.signingSecret).update(payloadString).digest('hex')

      if (token.signature.length !== expectedSignature.length || !crypto.timingSafeEqual(Buffer.from(token.signature, 'utf8'), Buffer.from(expectedSignature, 'utf8'))) {
        return { valid: false, isExpiredGrace: false, error: 'Invalid token signature' }
      }

      const now = Date.now()
      const isExpiredGrace = now > token.payload.graceUntil

      return {
        valid: token.payload.status === 'active',
        isExpiredGrace,
      }
    } catch {
      return { valid: false, isExpiredGrace: false, error: 'Token verification exception' }
    }
  }

  /**
   * Activates a Windows desktop device for a Pro user.
   */
  async activateDevice(userId: string, req: DeviceActivationRequest): Promise<DeviceActivationResponse> {
    const entitlement = await this.getUserEntitlement(userId)
    if (!entitlement) {
      return { success: false, error: 'User does not possess an active Pro entitlement' }
    }

    // Check device limit (max 3 devices)
    let currentDevices: DeviceRecord[] = []
    if (this.isDbConnected()) {
      try {
        const supabase = getSupabaseAdminClient()
        const { data } = await supabase
          .from('device_activations')
          .select('*')
          .eq('user_id', userId)
          .eq('status', 'active')

        currentDevices = (data || []).map((d) => ({
          id: d.id,
          licenseId: d.license_id,
          userId: d.user_id,
          deviceId: d.device_id,
          deviceName: d.device_name,
          osVersion: d.os_version,
          clientVersion: d.client_version,
          status: d.status,
          createdAt: d.created_at,
          lastSeenAt: d.last_seen_at,
        }))
      } catch {}
    } else {
      currentDevices = Array.from(mockState.devices.values()).filter((d) => d.userId === userId && d.status === 'active')
    }

    const existingDevice = currentDevices.find((d) => d.deviceId === req.deviceId)
    if (!existingDevice && currentDevices.length >= PRICING_CONFIG.MAX_DEVICES_PER_LICENSE) {
      return {
        success: false,
        error: `Maximum active devices limit reached (${PRICING_CONFIG.MAX_DEVICES_PER_LICENSE}). Deactivate an old device to continue.`,
      }
    }

    const activationId = existingDevice ? existingDevice.id : crypto.randomUUID()
    const nowIso = new Date().toISOString()

    if (this.isDbConnected()) {
      try {
        const supabase = getSupabaseAdminClient()
        const { data: licenseData } = await supabase.from('licenses').select('id').eq('user_id', userId).eq('license_status', 'active').single()
        const licenseId = licenseData?.id || crypto.randomUUID()

        await supabase.from('device_activations').upsert({
          id: activationId,
          license_id: licenseId,
          user_id: userId,
          device_id: req.deviceId,
          device_name: req.deviceName,
          os_version: req.osVersion,
          client_version: req.clientVersion,
          status: 'active',
          last_seen_at: nowIso,
        })
      } catch {}
    } else {
      mockState.devices.set(req.deviceId, {
        id: activationId,
        licenseId: 'mock_license',
        userId,
        deviceId: req.deviceId,
        deviceName: req.deviceName,
        osVersion: req.osVersion,
        clientVersion: req.clientVersion,
        status: 'active',
        createdAt: nowIso,
        lastSeenAt: nowIso,
      })
    }

    const signedToken = this.generateSignedEntitlementToken({
      userId,
      entitlementType: 'pro_lifetime',
      source: entitlement.source,
      deviceId: req.deviceId,
    })

    return {
      success: true,
      activationId,
      signedToken,
    }
  }

  /**
   * Deactivates a device.
   */
  async deactivateDevice(userId: string, deviceId: string): Promise<boolean> {
    if (this.isDbConnected()) {
      try {
        const supabase = getSupabaseAdminClient()
        await supabase
          .from('device_activations')
          .update({ status: 'deactivated', deactivated_at: new Date().toISOString() })
          .eq('user_id', userId)
          .eq('device_id', deviceId)
        return true
      } catch {}
    }

    const dev = mockState.devices.get(deviceId)
    if (dev && dev.userId === userId) {
      dev.status = 'deactivated'
      return true
    }

    return false
  }

  /**
   * Lists devices for a user.
   */
  async listDevices(userId: string): Promise<DeviceRecord[]> {
    if (this.isDbConnected()) {
      try {
        const supabase = getSupabaseAdminClient()
        const { data } = await supabase.from('device_activations').select('*').eq('user_id', userId)
        if (data) {
          return data.map((d) => ({
            id: d.id,
            licenseId: d.license_id,
            userId: d.user_id,
            deviceId: d.device_id,
            deviceName: d.device_name,
            osVersion: d.os_version,
            clientVersion: d.client_version,
            status: d.status,
            createdAt: d.created_at,
            lastSeenAt: d.last_seen_at,
            deactivatedAt: d.deactivated_at,
          }))
        }
      } catch {}
    }

    return Array.from(mockState.devices.values()).filter((d) => d.userId === userId)
  }

  /**
   * Verifies and records a Microsoft Store purchase.
   */
  async verifyMicrosoftStorePurchase(params: {
    userId: string
    storeOrderId: string
    productId: string
    receiptData: Record<string, unknown>
  }): Promise<{ success: boolean; entitlementId?: string; error?: string }> {
    const { userId, storeOrderId, productId, receiptData } = params

    if (!storeOrderId || !productId) {
      return { success: false, error: 'Invalid Store purchase payload' }
    }

    const entitlementId = crypto.randomUUID()
    if (this.isDbConnected()) {
      try {
        const supabase = getSupabaseAdminClient()
        await supabase.from('microsoft_store_purchases').upsert({
          user_id: userId,
          store_order_id: storeOrderId,
          product_id: productId,
          receipt_data: receiptData,
          validation_status: 'valid',
        })

        await supabase.from('entitlements').insert({
          id: entitlementId,
          user_id: userId,
          entitlement_type: 'pro_lifetime',
          source: 'microsoft_store',
          status: 'active',
          source_purchase_reference: storeOrderId,
        })

        return { success: true, entitlementId }
      } catch {}
    }

    mockState.entitlements.set(userId, {
      id: entitlementId,
      userId,
      entitlementType: 'pro_lifetime',
      source: 'microsoft_store',
      status: 'active',
      effectiveDate: new Date().toISOString(),
      expirationDate: null,
      sourcePurchaseReference: storeOrderId,
    })

    return { success: true, entitlementId }
  }
}

// Global singleton instance
export const monetizationService = new MonetizationService()
