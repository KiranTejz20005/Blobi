import type { NextApiRequest, NextApiResponse } from 'next'
import { monetizationService } from '../../../../server/services/monetizationService'

// Disable automatic body parsing to preserve raw buffer for HMAC signature verification
export const config = {
  api: {
    bodyParser: false,
  },
}

function buffer(readable: NodeJS.ReadableStream): Promise<Buffer> {
  return new Promise((resolve, reject) => {
    const chunks: Buffer[] = []
    readable.on('data', (chunk) => chunks.push(typeof chunk === 'string' ? Buffer.from(chunk) : chunk))
    readable.on('end', () => resolve(Buffer.concat(chunks)))
    readable.on('error', reject)
  })
}

export default async function handler(req: NextApiRequest, res: NextApiResponse) {
  if (req.method !== 'POST') {
    res.setHeader('Allow', 'POST')
    return res.status(405).json({ error: 'Method not allowed' })
  }

  try {
    const rawBody = await buffer(req)
    const result = await monetizationService.processWebhook(rawBody, req.headers)

    if (!result.success) {
      console.warn('[webhook:dodo] Rejected webhook:', result.error)
      return res.status(400).json({ error: result.error })
    }

    return res.status(200).json({ received: true, eventId: result.eventId, type: result.eventType })
  } catch (err) {
    console.error('[webhook:dodo] Unhandled webhook error:', err)
    return res.status(500).json({ error: 'Webhook processing failed' })
  }
}
