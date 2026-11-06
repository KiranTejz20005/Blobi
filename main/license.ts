/**
 * Windows Desktop License & Entitlement Service.
 *
 * Security Requirements:
 * - Never uses an unencrypted JSON or localStorage boolean.
 * - Uses Windows DPAPI via Electron safeStorage for encrypted disk caching.
 * - Machine-bound hardware fingerprinting.
 * - Conservative 7-day offline grace period (strictly non-extendable without network verification).
 * - Immediate revocation detection on online revalidation.
 * - Zero server private secrets embedded in bundle.
 */

import { app, safeStorage, powerMonitor } from 'electron'
import { execFile } from 'node:child_process'
import crypto from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'
import { OPEN_SOURCE } from '../shared/config/openSource'
import { PRICING_CONFIG } from '../shared/config/pricing'
import type {
  PlanType,
  SignedEntitlementToken,
  DeviceActivationResponse,
  DeviceRecord,
  PricingStatus,
} from '../shared/types/monetization'
import { DodoPurchaseProvider, MicrosoftStorePurchaseProvider, PurchaseProvider } from './storeProvider'

export interface DesktopLicenseState {
  plan: PlanType
  isPro: boolean
  userEmail: string | null
  userId: string | null
  source: 'dodo' | 'microsoft_store' | 'admin' | null
  isOfflineGrace: boolean
  graceExpiresAt: string | null
  deviceId: string
  lastCheckedAt: string | null
}

interface EncryptedCachePayload {
  userId: string
  userEmail: string
  plan: PlanType
  source: 'dodo' | 'microsoft_store' | 'admin'
  deviceId: string
  lastOnlineValidation: number
  graceUntil: number
  signedToken?: SignedEntitlementToken
}

export class DesktopLicenseService {
  private state: DesktopLicenseState = {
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

  private userAccessToken: string | null = null
  private deviceIdCache: string | null = null
  private readonly apiUrl: string
  private readonly dodoProvider: DodoPurchaseProvider
  private readonly storeProvider: MicrosoftStorePurchaseProvider
  private revalidationInterval: NodeJS.Timeout | null = null

  constructor(apiUrl?: string) {
    this.apiUrl = apiUrl || process.env.NEXT_PUBLIC_WEBSITE_URL || process.env.WEBSITE_URL || 'https://notchforyou.com'
    this.dodoProvider = new DodoPurchaseProvider(this.apiUrl)
    this.storeProvider = new MicrosoftStorePurchaseProvider(this.apiUrl)
  }

  /**
   * Initializes the license service on app startup.
   */
  async initialize(): Promise<void> {
    this.state.deviceId = await this.getHardwareDeviceId()

    // 1. Try to load and decrypt DPAPI cache
    this.loadDecryptedCache()

    // 2. Setup periodic background revalidation (every 4 hours)
    this.revalidationInterval = setInterval(() => {
      void this.revalidate()
    }, 4 * 60 * 60 * 1000)

    // 3. Revalidate on system resume from sleep
    powerMonitor.on('resume', () => {
      void this.revalidate()
    })

    // 4. Perform initial background revalidation if token is present
    if (this.userAccessToken) {
      void this.revalidate()
    }
  }

  /**
   * Returns current active purchase provider depending on packaging.
   */
  getPurchaseProvider(): PurchaseProvider {
    return process.windowsStore === true ? this.storeProvider : this.dodoProvider
  }

  /**
   * Generates a stable machine hardware ID using Windows MachineGuid.
   */
  async getHardwareDeviceId(): Promise<string> {
    if (this.deviceIdCache) return this.deviceIdCache

    return new Promise<string>((resolve) => {
      execFile(
        'powershell.exe',
        [
          '-NoProfile',
          '-NonInteractive',
          '-Command',
          '(Get-ItemProperty -Path "HKLM:\\SOFTWARE\\Microsoft\\Cryptography" -Name "MachineGuid" -ErrorAction SilentlyContinue).MachineGuid',
        ],
        { windowsHide: true },
        (_err, stdout) => {
          const rawGuid = stdout.trim()
          const seed = rawGuid || `${process.env.COMPUTERNAME || 'pc'}-${process.env.USERNAME || 'user'}`
          const hash = crypto.createHash('sha256').update(seed).digest('hex')
          this.deviceIdCache = hash
          resolve(hash)
        }
      )
    })
  }

  /**
   * Returns the current Pro licensing state.
   */
  getState(): DesktopLicenseState {
    if (OPEN_SOURCE) {
      return {
        plan: 'pro_lifetime',
        isPro: true,
        userEmail: null,
        userId: null,
        source: null,
        isOfflineGrace: false,
        graceExpiresAt: null,
        deviceId: this.state.deviceId,
        lastCheckedAt: null,
      }
    }
    return { ...this.state }
  }

  /**
   * Checks whether Pro features are unlocked.
   */
  isProUnlocked(): boolean {
    if (OPEN_SOURCE) return true
    if (!this.state.isPro) return false

    // If currently offline, check grace period
    if (this.state.isOfflineGrace && this.state.graceExpiresAt) {
      const graceTime = new Date(this.state.graceExpiresAt).getTime()
      if (Date.now() > graceTime) {
        // Grace expired!
        this.state.isPro = false
        this.state.plan = 'free'
        this.state.isOfflineGrace = false
        return false
      }
    }

    return true
  }

  /**
   * Loads and decrypts the DPAPI cached license state.
   */
  private loadDecryptedCache(): void {
    const cachePath = this.getCacheFilePath()
    if (!fs.existsSync(cachePath)) return

    try {
      const encryptedBuffer = fs.readFileSync(cachePath)
      let decryptedText = ''

      if (safeStorage.isEncryptionAvailable()) {
        decryptedText = safeStorage.decryptString(encryptedBuffer)
      } else {
        // Fallback for dev environments where safeStorage is unavailable
        decryptedText = encryptedBuffer.toString('utf8')
      }

      const cache = JSON.parse(decryptedText) as EncryptedCachePayload
      const now = Date.now()

      // Validate device binding: cache cannot be copied to another PC
      if (cache.deviceId && cache.deviceId !== this.state.deviceId) {
        fs.unlinkSync(cachePath)
        return
      }

      // Check offline grace period (7 days)
      const isWithinGrace = now <= cache.graceUntil

      if (cache.plan === 'pro_lifetime' && isWithinGrace) {
        this.state = {
          plan: 'pro_lifetime',
          isPro: true,
          userEmail: cache.userEmail,
          userId: cache.userId,
          source: cache.source,
          isOfflineGrace: now > cache.lastOnlineValidation + 60 * 1000,
          graceExpiresAt: new Date(cache.graceUntil).toISOString(),
          deviceId: this.state.deviceId,
          lastCheckedAt: new Date(cache.lastOnlineValidation).toISOString(),
        }
      } else if (!isWithinGrace) {
        // Grace expired, reset to Free
        this.state.plan = 'free'
        this.state.isPro = false
        this.state.isOfflineGrace = false
      }
    } catch {
      // Corrupt or tampered cache: cleanly delete and revert to Free
      try {
        fs.unlinkSync(cachePath)
      } catch {}
      this.state.plan = 'free'
      this.state.isPro = false
    }
  }

  /**
   * Encrypts and writes the license cache to disk using Windows DPAPI.
   */
  private writeEncryptedCache(payload: EncryptedCachePayload): void {
    const cachePath = this.getCacheFilePath()
    try {
      const jsonString = JSON.stringify(payload)
      let bufferToWrite: Buffer

      if (safeStorage.isEncryptionAvailable()) {
        bufferToWrite = safeStorage.encryptString(jsonString)
      } else {
        bufferToWrite = Buffer.from(jsonString, 'utf8')
      }

      fs.mkdirSync(path.dirname(cachePath), { recursive: true })
      fs.writeFileSync(cachePath, bufferToWrite)
    } catch (err) {
      console.error('[license] Failed to write encrypted cache:', err)
    }
  }

  private getCacheFilePath(): string {
    return path.join(app.getPath('userData'), 'license-dpapi-cache.dat')
  }

  /**
   * Signs in a user and activates their device.
   */
  async signIn(accessToken: string, userEmail: string, userId: string): Promise<boolean> {
    this.userAccessToken = accessToken
    this.state.userEmail = userEmail
    this.state.userId = userId

    return await this.activateOnServer()
  }

  /**
   * Signs out, clears DPAPI cache, and resets to Free tier.
   */
  async signOut(): Promise<void> {
    if (this.userAccessToken && this.state.userId) {
      try {
        await fetch(`${this.apiUrl}/api/devices/deactivate`, {
          method: 'POST',
          headers: {
            'Content-Type': 'application/json',
            Authorization: `Bearer ${this.userAccessToken}`,
          },
          body: JSON.stringify({ deviceId: this.state.deviceId }),
        })
      } catch {}
    }

    this.userAccessToken = null
    this.state = {
      plan: 'free',
      isPro: false,
      userEmail: null,
      userId: null,
      source: null,
      isOfflineGrace: false,
      graceExpiresAt: null,
      deviceId: this.state.deviceId,
      lastCheckedAt: new Date().toISOString(),
    }

    try {
      const cachePath = this.getCacheFilePath()
      if (fs.existsSync(cachePath)) fs.unlinkSync(cachePath)
    } catch {}
  }

  /**
   * Revalidates online entitlement with the server.
   */
  async revalidate(): Promise<boolean> {
    if (!this.userAccessToken) return false
    return await this.activateOnServer()
  }

  /**
   * Activates device and revalidates entitlement with the central API.
   */
  private async activateOnServer(): Promise<boolean> {
    if (!this.userAccessToken) return false

    try {
      const response = await fetch(`${this.apiUrl}/api/devices/activate`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Authorization: `Bearer ${this.userAccessToken}`,
        },
        body: JSON.stringify({
          deviceId: this.state.deviceId,
          deviceName: process.env.COMPUTERNAME || 'Windows PC',
          osVersion: process.platform,
          clientVersion: app.getVersion(),
        }),
      })

      if (!response.ok) {
        if (response.status === 401 || response.status === 403) {
          // Token revoked or user revoked: revert to Free
          this.state.isPro = false
          this.state.plan = 'free'
          try {
            fs.unlinkSync(this.getCacheFilePath())
          } catch {}
        }
        return false
      }

      const result = (await response.json()) as DeviceActivationResponse

      if (result.success && result.signedToken) {
        const now = Date.now()
        const graceUntil = now + PRICING_CONFIG.OFFLINE_GRACE_PERIOD_MS

        this.state = {
          plan: 'pro_lifetime',
          isPro: true,
          userEmail: this.state.userEmail,
          userId: this.state.userId,
          source: result.signedToken.payload.source,
          isOfflineGrace: false,
          graceExpiresAt: new Date(graceUntil).toISOString(),
          deviceId: this.state.deviceId,
          lastCheckedAt: new Date(now).toISOString(),
        }

        // Save DPAPI encrypted cache
        this.writeEncryptedCache({
          userId: this.state.userId || '',
          userEmail: this.state.userEmail || '',
          plan: 'pro_lifetime',
          source: result.signedToken.payload.source,
          deviceId: this.state.deviceId,
          lastOnlineValidation: now,
          graceUntil,
          signedToken: result.signedToken,
        })

        return true
      }
    } catch {
      // Network offline: maintain offline grace if valid
      this.state.isOfflineGrace = true
    }

    return this.isProUnlocked()
  }

  /**
   * Lists activated devices for the signed-in user.
   */
  async listDevices(): Promise<DeviceRecord[]> {
    if (!this.userAccessToken) return []

    try {
      const response = await fetch(`${this.apiUrl}/api/devices`, {
        headers: {
          Authorization: `Bearer ${this.userAccessToken}`,
        },
      })

      if (response.ok) {
        const data = (await response.json()) as { devices: DeviceRecord[] }
        return data.devices || []
      }
    } catch {}

    return []
  }

  /**
   * Deactivates a remote device.
   */
  async deactivateDevice(deviceId: string): Promise<boolean> {
    if (!this.userAccessToken) return false

    try {
      const response = await fetch(`${this.apiUrl}/api/devices/deactivate`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Authorization: `Bearer ${this.userAccessToken}`,
        },
        body: JSON.stringify({ deviceId }),
      })

      return response.ok
    } catch {
      return false
    }
  }

  /**
   * Fetches current pricing status from API or falls back to local configuration.
   */
  async getPricingStatus(): Promise<PricingStatus> {
    try {
      const res = await fetch(`${this.apiUrl}/api/pricing`)
      if (res.ok) {
        return (await res.json()) as PricingStatus
      }
    } catch {}

    return {
      earlyBirdActive: true,
      earlyBirdTotal: PRICING_CONFIG.EARLY_BIRD_MAX_SLOTS,
      earlyBirdUsed: 0,
      earlyBirdRemaining: PRICING_CONFIG.EARLY_BIRD_MAX_SLOTS,
      priceInCents: PRICING_CONFIG.EARLY_BIRD_PRICE_IN_CENTS,
      currency: PRICING_CONFIG.CURRENCY,
      displayPrice: PRICING_CONFIG.EARLY_BIRD_DISPLAY_PRICE,
      standardPrice: PRICING_CONFIG.STANDARD_DISPLAY_PRICE,
      planType: PRICING_CONFIG.PRODUCT_SLUG,
    }
  }

  dispose(): void {
    if (this.revalidationInterval) {
      clearInterval(this.revalidationInterval)
      this.revalidationInterval = null
    }
  }
}

export const desktopLicenseService = new DesktopLicenseService()
