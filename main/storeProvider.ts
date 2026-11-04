/**
 * Provider-Independent Purchase & Entitlement Architecture.
 *
 * Implements:
 * - PurchaseProvider abstraction: DodoPurchaseProvider & MicrosoftStorePurchaseProvider
 * - Microsoft Store policy compliance for non-game PC applications
 * - Independent entitlement handling preventing cross-provider revocation
 */

import { shell } from 'electron'
import type { EntitlementRecord } from '../shared/types/monetization'

export interface PurchaseResult {
  success: boolean
  checkoutUrl?: string
  orderId?: string
  error?: string
}

export interface PurchaseProvider {
  readonly id: 'dodo' | 'microsoft_store'
  readonly displayName: string
  isAvailable(): Promise<boolean>
  initiatePurchase(userAccessToken?: string): Promise<PurchaseResult>
  restorePurchases(userAccessToken?: string): Promise<EntitlementRecord | null>
}

/**
 * Dodo Payments Provider (Used for Website / GitHub releases).
 * Opens the hosted checkout on the official NotchForYou website.
 */
export class DodoPurchaseProvider implements PurchaseProvider {
  readonly id = 'dodo' as const
  readonly displayName = 'Website Checkout (Dodo Payments)'

  private readonly websiteUrl: string

  constructor(websiteUrl?: string) {
    this.websiteUrl = websiteUrl || process.env.WEBSITE_URL || 'https://notchforyou.com'
  }

  async isAvailable(): Promise<boolean> {
    // Available in all non-store builds
    return process.windowsStore !== true
  }

  async initiatePurchase(userAccessToken?: string): Promise<PurchaseResult> {
    const targetUrl = userAccessToken
      ? `${this.websiteUrl}/pricing?token=${encodeURIComponent(userAccessToken)}&source=desktop`
      : `${this.websiteUrl}/pricing?source=desktop`

    try {
      await shell.openExternal(targetUrl)
      return { success: true, checkoutUrl: targetUrl }
    } catch (err) {
      return { success: false, error: (err as Error).message }
    }
  }

  async restorePurchases(userAccessToken?: string): Promise<EntitlementRecord | null> {
    if (!userAccessToken) return null

    try {
      const response = await fetch(`${this.websiteUrl}/api/entitlements`, {
        headers: {
          Authorization: `Bearer ${userAccessToken}`,
        },
      })

      if (!response.ok) return null
      const data = (await response.json()) as { entitlement?: EntitlementRecord }
      return data.entitlement || null
    } catch {
      return null
    }
  }
}

/**
 * Microsoft Store Purchase Provider.
 *
 * Microsoft Store Policy Note for Non-Game PC Applications:
 * Non-game PC applications published to Microsoft Store are permitted to use
 * secure third-party payment systems (such as Dodo Payments) or Microsoft Store
 * In-App Purchases (IAP). When packaged as an AppX/MSIX Store app, in-app
 * purchases must follow certification guidelines, and external redirects must
 * clearly indicate navigation outside the Store container.
 */
export class MicrosoftStorePurchaseProvider implements PurchaseProvider {
  readonly id = 'microsoft_store' as const
  readonly displayName = 'Microsoft Store'

  private readonly apiUrl: string

  constructor(apiUrl?: string) {
    this.apiUrl = apiUrl || process.env.WEBSITE_URL || 'https://notchforyou.com'
  }

  async isAvailable(): Promise<boolean> {
    return process.windowsStore === true
  }

  /**
   * Initiates purchase via Microsoft Store IAP or Store-compliant account upgrade.
   */
  async initiatePurchase(userAccessToken?: string): Promise<PurchaseResult> {
    if (process.windowsStore === true) {
      // In Store build: invoke Microsoft Store Product Purchase URI protocol
      // ms-windows-store://pdp/?ProductId=9N0TCHF0RY0U
      const storeProductId = process.env.MS_STORE_PRODUCT_ID || '9N0TCHF0RY0U'
      try {
        await shell.openExternal(`ms-windows-store://pdp/?ProductId=${storeProductId}`)
        return { success: true }
      } catch (err) {
        return { success: false, error: (err as Error).message }
      }
    }

    // In dev / uncurated testing, redirect to Store web purchase
    const fallbackUrl = 'https://apps.microsoft.com/detail/notchforyou'
    await shell.openExternal(fallbackUrl)
    return { success: true, checkoutUrl: fallbackUrl }
  }

  async restorePurchases(userAccessToken?: string): Promise<EntitlementRecord | null> {
    // In Store app, query Windows Store AppLicense via StoreContext or verify server-side
    if (!userAccessToken) return null

    try {
      const response = await fetch(`${this.apiUrl}/api/entitlements`, {
        headers: {
          Authorization: `Bearer ${userAccessToken}`,
        },
      })

      if (!response.ok) return null
      const data = (await response.json()) as { entitlement?: EntitlementRecord }
      return data.entitlement || null
    } catch {
      return null
    }
  }
}
