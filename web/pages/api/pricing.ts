import type { NextApiRequest, NextApiResponse } from 'next'
import { monetizationService } from '../../../server/services/monetizationService'

export default async function handler(req: NextApiRequest, res: NextApiResponse) {
  if (req.method !== 'GET') {
    res.setHeader('Allow', 'GET')
    return res.status(405).json({ error: 'Method not allowed' })
  }

  try {
    const pricing = await monetizationService.getPricingStatus()
    // Cache for 15 seconds to ease DB load while keeping slot count near real-time
    res.setHeader('Cache-Control', 'public, s-maxage=15, stale-while-revalidate=30')
    return res.status(200).json(pricing)
  } catch (err) {
    return res.status(500).json({ error: (err as Error).message })
  }
}
