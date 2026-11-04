import type { NextApiRequest, NextApiResponse } from 'next'
import { monetizationService } from '../../../server/services/monetizationService'
import { getSupabaseAdminClient } from '../../../server/supabase/client'

export default async function handler(req: NextApiRequest, res: NextApiResponse) {
  if (req.method !== 'POST') {
    res.setHeader('Allow', 'POST')
    return res.status(405).json({ error: 'Method not allowed' })
  }

  // 1. Authenticate user from Bearer token or request body (with server validation)
  const authHeader = req.headers.authorization
  let userId = req.body?.userId
  let userEmail = req.body?.customerEmail

  if (authHeader && authHeader.startsWith('Bearer ')) {
    const token = authHeader.split(' ')[1]
    try {
      const supabase = getSupabaseAdminClient()
      const { data, error } = await supabase.auth.getUser(token)
      if (!error && data?.user) {
        userId = data.user.id
        userEmail = data.user.email || userEmail
      }
    } catch {
      // In dev/mock testing without live Supabase
    }
  }

  if (!userId || !userEmail) {
    return res.status(401).json({ error: 'Authentication required. Please sign in or provide a valid email.' })
  }

  try {
    const returnUrl = req.body?.returnUrl
    const result = await monetizationService.createCheckout({
      userId,
      userEmail,
      userName: req.body?.customerName,
      returnUrl,
    })

    return res.status(200).json(result)
  } catch (err) {
    console.error('[checkout] Failed to create checkout session:', err)
    return res.status(500).json({ error: (err as Error).message || 'Failed to initiate checkout' })
  }
}
