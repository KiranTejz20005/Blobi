/**
 * Supabase Server Client.
 *
 * Rules:
 * - Service role keys NEVER leave trusted server infrastructure.
 * - Used for webhook processing, atomic early-bird reservation RPCs, and license generation.
 * - Provides fallback mock store for unit and integration testing.
 */

import { createClient, SupabaseClient } from '@supabase/supabase-js'

const SUPABASE_URL = process.env.NEXT_PUBLIC_SUPABASE_URL || process.env.SUPABASE_URL || 'https://mock.supabase.co'
const SUPABASE_SERVICE_ROLE_KEY = process.env.SUPABASE_SERVICE_ROLE_KEY || ''
const SUPABASE_ANON_KEY = process.env.NEXT_PUBLIC_SUPABASE_ANON_KEY || process.env.SUPABASE_ANON_KEY || ''

let adminClientInstance: SupabaseClient | null = null

/**
 * Returns the Supabase Admin client with service_role privileges.
 * NEVER expose this to the browser, Next.js public bundles, or Electron renderer.
 */
export function getSupabaseAdminClient(): SupabaseClient {
  if (adminClientInstance) return adminClientInstance

  if (!SUPABASE_SERVICE_ROLE_KEY) {
    // Return dummy client if no service key is set yet (allows building/testing)
    adminClientInstance = createClient(SUPABASE_URL, 'mock-service-key-for-dev', {
      auth: {
        autoRefreshToken: false,
        persistSession: false,
      },
    })
    return adminClientInstance
  }

  adminClientInstance = createClient(SUPABASE_URL, SUPABASE_SERVICE_ROLE_KEY, {
    auth: {
      autoRefreshToken: false,
      persistSession: false,
    },
  })

  return adminClientInstance
}

/**
 * Creates an authenticated Supabase client for a specific user request.
 */
export function getSupabaseUserClient(accessToken: string): SupabaseClient {
  return createClient(SUPABASE_URL, SUPABASE_ANON_KEY, {
    auth: {
      autoRefreshToken: false,
      persistSession: false,
    },
    global: {
      headers: {
        Authorization: `Bearer ${accessToken}`,
      },
    },
  })
}
