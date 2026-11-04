/**
 * Centralized Server-Side Pricing & Product Configuration for NotchForYou.
 *
 * Rules:
 * - First 25 successfully paid lifetime Pro purchases: ₹99 each.
 * - After 25 successful qualifying purchases: ₹399 lifetime Pro.
 * - Enforced server-side; client cannot manipulate price or slot count.
 * - Product IDs are configurable via environment variables.
 */

export const PRICING_CONFIG = {
  // Early bird tier
  EARLY_BIRD_MAX_SLOTS: 25,
  EARLY_BIRD_PRICE_IN_CENTS: 9900, // ₹99 in paise
  EARLY_BIRD_DISPLAY_PRICE: '₹99',

  // Standard lifetime Pro tier
  STANDARD_PRICE_IN_CENTS: 39900, // ₹399 in paise
  STANDARD_DISPLAY_PRICE: '₹399',

  // Currency
  CURRENCY: 'INR' as const,

  // Reservation window: 15 minutes before slot returns to pool if unpaid
  RESERVATION_TIMEOUT_MS: 15 * 60 * 1000,
  RESERVATION_TIMEOUT_MINUTES: 15,

  // Product slugs & names
  PRODUCT_SLUG: 'pro_lifetime' as const,
  PRODUCT_NAME: 'Blobi Pro (Lifetime License)',

  // Dodo Product IDs from environment or fallback
  DODO_PRODUCT_ID_EARLY_BIRD: process.env.DODO_PRODUCT_ID_EARLY_BIRD || 'p_pro_lifetime_early_99',
  DODO_PRODUCT_ID_STANDARD: process.env.DODO_PRODUCT_ID_STANDARD || 'p_pro_lifetime_standard_399',

  // Microsoft Store Product ID
  MS_STORE_PRODUCT_ID: process.env.MS_STORE_PRODUCT_ID || '9N0TCHF0RY0U',

  // Device limits
  MAX_DEVICES_PER_LICENSE: 3,

  // Offline grace period (7 days)
  OFFLINE_GRACE_PERIOD_MS: 7 * 24 * 60 * 60 * 1000,
} as const

export function getDodoProductId(isEarlyBird: boolean): string {
  return isEarlyBird ? PRICING_CONFIG.DODO_PRODUCT_ID_EARLY_BIRD : PRICING_CONFIG.DODO_PRODUCT_ID_STANDARD
}
