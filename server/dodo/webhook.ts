/**
 * Dodo Payments Webhook Verification & Processing.
 *
 * Conforms to Dodo Payments & Standard Webhooks specification:
 * - Uses HMAC-SHA256 signature verification over raw request body.
 * - Protects against replay attacks with timestamp tolerance (5 minutes).
 * - Implements timing-safe signature comparison.
 * - Never logs secrets or credentials.
 */

import crypto from 'node:crypto'

export interface WebhookHeaders {
  'webhook-id'?: string | string[]
  'webhook-timestamp'?: string | string[]
  'webhook-signature'?: string | string[]
  [key: string]: string | string[] | undefined
}

export interface DodoWebhookEvent<T = Record<string, unknown>> {
  id: string
  type: string
  created_at: string
  data: T
}

/**
 * Verifies a Dodo Payments webhook signature.
 *
 * @param rawBody - The exact raw buffer or string of the webhook request body.
 * @param headers - Request headers containing webhook-id, webhook-timestamp, webhook-signature.
 * @param secret - The DODO_PAYMENTS_WEBHOOK_SECRET.
 * @param toleranceSeconds - Maximum allowed age of the webhook (default 300 seconds / 5 mins).
 */
export function verifyDodoWebhookSignature(
  rawBody: string | Buffer,
  headers: WebhookHeaders,
  secret: string,
  toleranceSeconds = 300
): { valid: boolean; error?: string } {
  if (!secret) {
    return { valid: false, error: 'Webhook secret is not configured' }
  }

  const webhookId = Array.isArray(headers['webhook-id']) ? headers['webhook-id'][0] : headers['webhook-id']
  const webhookTimestamp = Array.isArray(headers['webhook-timestamp']) ? headers['webhook-timestamp'][0] : headers['webhook-timestamp']
  const webhookSignature = Array.isArray(headers['webhook-signature']) ? headers['webhook-signature'][0] : headers['webhook-signature']

  if (!webhookId || !webhookTimestamp || !webhookSignature) {
    return { valid: false, error: 'Missing required webhook verification headers' }
  }

  // 1. Verify timestamp to prevent replay attacks
  const timestampNum = parseInt(webhookTimestamp, 10)
  if (isNaN(timestampNum)) {
    return { valid: false, error: 'Invalid webhook timestamp header' }
  }

  const nowSeconds = Math.floor(Date.now() / 1000)
  if (Math.abs(nowSeconds - timestampNum) > toleranceSeconds) {
    return { valid: false, error: 'Webhook timestamp is outside tolerance window' }
  }

  // 2. Format secret (Dodo webhook secrets may start with whsec_)
  let secretKey: Buffer
  if (secret.startsWith('whsec_')) {
    try {
      secretKey = Buffer.from(secret.slice(6), 'base64')
    } catch {
      secretKey = Buffer.from(secret, 'utf8')
    }
  } else {
    secretKey = Buffer.from(secret, 'utf8')
  }

  // 3. Construct signature payload: `${webhook_id}.${webhook_timestamp}.${body}`
  const bodyString = typeof rawBody === 'string' ? rawBody : rawBody.toString('utf8')
  const payloadToSign = `${webhookId}.${webhookTimestamp}.${bodyString}`

  // 4. Compute expected HMAC SHA-256
  const hmac = crypto.createHmac('sha256', secretKey)
  hmac.update(payloadToSign)
  const expectedSignatureHex = hmac.digest('hex')
  const expectedSignatureBase64 = crypto.createHmac('sha256', secretKey).update(payloadToSign).digest('base64')

  // 5. Compare with provided signatures (format may be "v1,signature" or "v1=signature" or raw)
  const signatures = webhookSignature.split(' ').flatMap((part) => {
    const pieces = part.split(/[,=]/)
    return pieces.length > 1 ? [pieces[pieces.length - 1]] : [part]
  })

  for (const sig of signatures) {
    try {
      // Check hex match
      if (sig.length === expectedSignatureHex.length) {
        if (crypto.timingSafeEqual(Buffer.from(sig, 'utf8'), Buffer.from(expectedSignatureHex, 'utf8'))) {
          return { valid: true }
        }
      }
      // Check base64 match
      if (sig.length === expectedSignatureBase64.length) {
        if (crypto.timingSafeEqual(Buffer.from(sig, 'utf8'), Buffer.from(expectedSignatureBase64, 'utf8'))) {
          return { valid: true }
        }
      }
    } catch {
      continue
    }
  }

  return { valid: false, error: 'Webhook signature verification failed' }
}
