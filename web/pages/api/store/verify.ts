import type { NextApiRequest, NextApiResponse } from 'next'
import { monetizationService } from '../../../../server/services/monetizationService'
import { getSupabaseAdminClient } from '../../../../server/supabase/client'

export default async function handler(req: NextApiRequest, res: NextApiResponse) {
  if (req.method !== 'POST') {
    res.setHeader('Allow', 'POST')
    return res.status(405).json({ error: 'Method not allowed' })
  }

  const authHeader = req.headers.authorization
  let userId: string | null = null

  if (authHeader && authHeader.startsWith('Bearer ')) {
    const token = authHeader.split(' ')[1]
    try {
      const supabase = getSupabaseAdminClient()
      const { data } = await supabase.auth.getUser(token)
      if (data?.user) userId = data.user.id
    } catch {}
  }

  if (!userId && req.body?.userId) userId = req.body.userId

  if (!userId) {
    return res.status(401).json({ error: 'Unauthorized' })
  }

  const { storeOrderId, productId, receiptData } = req.body || {}
  if (!storeOrderId || !productId) {
    return res.status(400).json({ error: 'Missing storeOrderId or productId' })
  }

  try {
    const result = await monetizationService.verifyMicrosoftStorePurchase({
      userId,
      storeOrderId,
      productId,
      receiptData: receiptData || {},
    })

    if (!result.success) {
      return res.status(400).json(result)
    }

    return res.status(200).json(result)
  } catch (err) {
    return res.status(500).json({ error: (err as Error).message })
  }
}
