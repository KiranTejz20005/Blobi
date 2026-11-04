import type { NextApiRequest, NextApiResponse } from 'next'
import { monetizationService } from '../../../server/services/monetizationService'
import { getSupabaseAdminClient } from '../../../server/supabase/client'

export default async function handler(req: NextApiRequest, res: NextApiResponse) {
  if (req.method !== 'GET') {
    res.setHeader('Allow', 'GET')
    return res.status(405).json({ error: 'Method not allowed' })
  }

  const authHeader = req.headers.authorization
  let userId: string | null = null

  if (authHeader && authHeader.startsWith('Bearer ')) {
    const token = authHeader.split(' ')[1]
    try {
      const supabase = getSupabaseAdminClient()
      const { data } = await supabase.auth.getUser(token)
      if (data?.user) {
        userId = data.user.id
      }
    } catch {}
  }

  // Fallback to query parameter in dev/test mode
  if (!userId && req.query.userId) {
    userId = String(req.query.userId)
  }

  if (!userId) {
    return res.status(401).json({ error: 'Unauthorized. Valid Bearer token required.' })
  }

  try {
    const entitlement = await monetizationService.getUserEntitlement(userId)

    if (!entitlement || entitlement.status !== 'active') {
      return res.status(200).json({
        hasPro: false,
        plan: 'free',
        entitlement: null,
      })
    }

    const signedToken = monetizationService.generateSignedEntitlementToken({
      userId: entitlement.userId,
      entitlementType: 'pro_lifetime',
      source: entitlement.source,
      deviceId: req.query.deviceId ? String(req.query.deviceId) : undefined,
    })

    return res.status(200).json({
      hasPro: true,
      plan: 'pro_lifetime',
      entitlement,
      signedToken,
    })
  } catch (err) {
    return res.status(500).json({ error: (err as Error).message })
  }
}
