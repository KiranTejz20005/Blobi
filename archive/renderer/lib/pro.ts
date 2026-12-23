/**
 * Desktop license hook — open-source builds treat every feature as unlocked.
 */

import { useEffect, useState } from 'react'
import type { DesktopLicenseState } from '../../main/license'
import { OPEN_SOURCE } from '../../shared/config/openSource'

const OSS_STATE: DesktopLicenseState = {
  plan: 'pro_lifetime',
  isPro: true,
  userEmail: null,
  userId: null,
  source: null,
  isOfflineGrace: false,
  graceExpiresAt: null,
  deviceId: '',
  lastCheckedAt: null,
}

const DEFAULT_STATE: DesktopLicenseState = OPEN_SOURCE
  ? OSS_STATE
  : {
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
  const [loading, setLoading] = useState(!OPEN_SOURCE)

  const refresh = async () => {
    if (OPEN_SOURCE) {
      try {
        const state = await window.bridge?.invoke<DesktopLicenseState>('license:get-status')
        if (state) setLicense({ ...OSS_STATE, deviceId: state.deviceId })
      } catch {
        setLicense(OSS_STATE)
      } finally {
        setLoading(false)
      }
      return
    }
    try {
      const state = await window.bridge?.invoke<DesktopLicenseState>('license:get-status')
      if (state) setLicense(state)
    } catch {
      // Offline fallback
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => {
    void refresh()
    if (OPEN_SOURCE) return
    const timer = setInterval(() => void refresh(), 60 * 1000)
    return () => clearInterval(timer)
  }, [])

  return {
    license,
    pricing: null,
    loading,
    isPro: OPEN_SOURCE || license.isPro,
    refresh,
    upgradeToPro: async () => undefined,
    restorePurchases: async () => undefined,
    signIn: async () => true,
    signOut: async () => undefined,
  }
}

/** Open-source builds never gate features behind Pro. */
export function isProFeature(_feature: 'glass_theme' | 'unlimited_cards' | 'satellites' | 'synced_lyrics' | 'custom_companion'): boolean {
  return OPEN_SOURCE ? false : true
}
