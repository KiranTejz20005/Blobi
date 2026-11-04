/**
 * NotchForYou Monetization & Licensing Shared Types
 * Used across Web, Backend API, and Windows Desktop App.
 */

export type PlanType = 'free' | 'pro_lifetime'

export type EntitlementSource = 'dodo' | 'microsoft_store' | 'admin'

export type EntitlementStatus = 'active' | 'revoked' | 'expired'

export interface PricingStatus {
  earlyBirdActive: boolean
  earlyBirdTotal: number
  earlyBirdUsed: number
  earlyBirdRemaining: number
  priceInCents: number
  currency: 'INR'
  displayPrice: string
  standardPrice: string
  planType: PlanType
}

export interface CheckoutRequest {
  productSlug?: string
  customerEmail?: string
  customerName?: string
  returnUrl?: string
}

export interface CheckoutResponse {
  checkoutUrl: string
  orderId: string
  dodoSessionId: string
  priceInCents: number
  displayPrice: string
  currency: string
  isEarlyBird: boolean
  slotNumber?: number
}

export interface EntitlementRecord {
  id: string
  userId: string
  entitlementType: PlanType
  source: EntitlementSource
  status: EntitlementStatus
  effectiveDate: string
  expirationDate: string | null
  revocationDate?: string | null
  sourcePurchaseReference?: string
}

export interface LicenseRecord {
  id: string
  userId: string
  entitlementId: string
  licenseKeyHash: string
  licenseStatus: 'active' | 'revoked'
  maxDevices: number
  createdAt: string
}

export interface DeviceRecord {
  id: string
  licenseId: string
  userId: string
  deviceId: string
  deviceName: string
  osVersion?: string
  clientVersion?: string
  status: 'active' | 'deactivated'
  createdAt: string
  lastSeenAt: string
  deactivatedAt?: string | null
}

export interface SignedEntitlementPayload {
  userId: string
  entitlementType: PlanType
  status: EntitlementStatus
  source: EntitlementSource
  deviceId?: string
  issuedAt: number
  graceUntil: number // Milliseconds timestamp (7 days after issuedAt)
}

export interface SignedEntitlementToken {
  payload: SignedEntitlementPayload
  signature: string
}

export interface DeviceActivationRequest {
  deviceId: string
  deviceName: string
  osVersion?: string
  clientVersion?: string
}

export interface DeviceActivationResponse {
  success: boolean
  activationId?: string
  signedToken?: SignedEntitlementToken
  error?: string
}

export interface StoreVerificationRequest {
  storeOrderId: string
  productId: string
  receiptData: Record<string, unknown>
}

export interface StoreVerificationResponse {
  success: boolean
  entitlementId?: string
  error?: string
}
