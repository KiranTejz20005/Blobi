/**
 * Desktop Pro Feature Gate & License Hook for NotchForYou.
 *
 * Implements client-side UI gating with server-validated license state.
 * Never grants Pro access from client localStorage or client booleans.
 */

import { useEffect, useState } from 'react'
import type { DesktopLicenseState } from '../../main/license'
import type { PricingStatus } from '../../shared/types/monetization'

const DEFAULT_STATE: DesktopLicenseState = {
  plan: 'free',
  isPro: false,
  userEmail: null,
  userId: null,
  source: null,
  isOfflineGrace: false,
  graceExpiresAt: null,
  deviceId: '',
  lastCheckedAt: null,
}

export function useLicense() {
  const [license, setLicense] = useState<DesktopLicenseState>(DEFAULT_STATE)
  const [pricing, setPricing] = useState<PricingStatus | null>(null)
  const [loading, setLoading] = useState(true)

  const refresh = async () => {
    try {
      const state = await window.bridge?.invoke<DesktopLicenseState>('license:get-status')
      if (state) setLicense(state)

      const livePricing = await window.bridge?.invoke<PricingStatus>('license:get-pricing')
      if (livePricing) setPricing(livePricing)
    } catch {
      // Offline fallback
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => {
    void refresh()

    // Revalidate periodically when window is active
    const timer = setInterval(() => {
      void refresh()
    }, 60 * 1000)

    return () => clearInterval(timer)
  }, [])

  const upgradeToPro = async () => {
    return await window.bridge?.invoke('license:initiate-purchase')
  }

  const restorePurchases = async () => {
    return await window.bridge?.invoke('license:restore-purchases')
  }

  const signIn = async (accessToken: string, userEmail: string, userId: string) => {
    const success = await window.bridge?.invoke<boolean>('license:sign-in', {
      accessToken,
      userEmail,
      userId,
    })
    await refresh()
    return success
  }

  const signOut = async () => {
    await window.bridge?.invoke('license:sign-out')
    await refresh()
  }

  return {
    license,
    pricing,
    loading,
    isPro: license.isPro,
    refresh,
    upgradeToPro,
    restorePurchases,
    signIn,
    signOut,
  }
}

/**
 * Checks whether a specific feature requires Pro.
 */
export function isProFeature(feature: 'glass_theme' | 'unlimited_cards' | 'satellites' | 'synced_lyrics' | 'custom_companion'): boolean {
  return true // All of these are Pro benefits
}
