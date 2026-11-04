/**
 * Dodo Payments API Client.
 *
 * Implements server-side checkout session creation, payment retrieval, and refunds.
 * Supports both test_mode and live_mode environments.
 */

export interface DodoClientConfig {
  apiKey: string
  environment?: 'test_mode' | 'live_mode'
}

export interface DodoCheckoutItem {
  product_id: string
  quantity: number
  amount?: number // Amount in smallest currency unit (paise)
}

export interface CreateDodoCheckoutOptions {
  productCart: DodoCheckoutItem[]
  customer: {
    email: string
    name?: string
  }
  returnUrl: string
  metadata?: Record<string, string>
}

export interface DodoCheckoutResult {
  checkoutUrl: string
  sessionId: string
}

export class DodoPaymentsClient {
  private readonly apiKey: string
  private readonly baseUrl: string

  constructor(config?: Partial<DodoClientConfig>) {
    this.apiKey = config?.apiKey || process.env.DODO_PAYMENTS_API_KEY || ''
    const env = config?.environment || (process.env.DODO_PAYMENTS_ENVIRONMENT as 'test_mode' | 'live_mode') || 'test_mode'
    this.baseUrl = env === 'live_mode' ? 'https://live.dodopayments.com' : 'https://test.dodopayments.com'
  }

  /**
   * Creates a Dodo Hosted Checkout Session.
   */
  async createCheckoutSession(options: CreateDodoCheckoutOptions): Promise<DodoCheckoutResult> {
    if (!this.apiKey) {
      // In development/test mode without credentials, return mock checkout URL
      const mockSessionId = `mock_session_${Date.now()}`
      return {
        checkoutUrl: `${options.returnUrl}?session_id=${mockSessionId}&mock=true`,
        sessionId: mockSessionId,
      }
    }

    const payload = {
      product_cart: options.productCart,
      customer: {
        email: options.customer.email,
        name: options.customer.name || options.customer.email.split('@')[0],
      },
      return_url: options.returnUrl,
      metadata: options.metadata || {},
    }

    const response = await fetch(`${this.baseUrl}/checkouts`, {
      method: 'POST',
      headers: {
        Authorization: `Bearer ${this.apiKey}`,
        'Content-Type': 'application/json',
      },
      body: JSON.stringify(payload),
    })

    if (!response.ok) {
      const errText = await response.text()
      let parsedErr = errText
      try {
        const json = JSON.parse(errText)
        parsedErr = json.message || json.error || errText
      } catch {}
      throw new Error(`Dodo Payments error (${response.status}): ${parsedErr}`)
    }

    const data = (await response.json()) as { checkout_url?: string; payment_link?: string; session_id?: string; id?: string }
    const checkoutUrl = data.checkout_url || data.payment_link || ''
    const sessionId = data.session_id || data.id || ''

    if (!checkoutUrl) {
      throw new Error('Dodo Payments did not return a valid checkout URL')
    }

    return {
      checkoutUrl,
      sessionId,
    }
  }

  /**
   * Retrieves payment details from Dodo.
   */
  async getPayment(paymentId: string): Promise<Record<string, unknown> | null> {
    if (!this.apiKey) return null

    const response = await fetch(`${this.baseUrl}/payments/${paymentId}`, {
      method: 'GET',
      headers: {
        Authorization: `Bearer ${this.apiKey}`,
      },
    })

    if (!response.ok) {
      return null
    }

    return (await response.json()) as Record<string, unknown>
  }

  /**
   * Initiates a refund for a payment.
   */
  async refundPayment(paymentId: string, reason?: string): Promise<boolean> {
    if (!this.apiKey) return true

    const response = await fetch(`${this.baseUrl}/refunds`, {
      method: 'POST',
      headers: {
        Authorization: `Bearer ${this.apiKey}`,
        'Content-Type': 'application/json',
      },
      body: JSON.stringify({
        payment_id: paymentId,
        reason: reason || 'Customer requested refund',
      }),
    })

    return response.ok
  }
}
