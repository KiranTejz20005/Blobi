# NotchForYou Payments, Licensing & Monetization — Implementation Plan

## 1. Executive Summary & Architecture Overview
This plan defines the end-to-end architecture and implementation for NotchForYou's monetization and licensing system:
- **Merchant of Record & Payments**: Dodo Payments (hosted checkout sessions, HMAC-verified webhooks, refunds, disputes).
- **Database & Auth**: Supabase PostgreSQL with strict Row Level Security (RLS), atomic RPC early-bird reservation, and Supabase Auth.
- **Pricing Strategy**: Early access (first 25 successful purchases at ₹99, thereafter ₹399 lifetime Pro) enforced server-side.
- **Windows Desktop License & Entitlements**: Account-based activation with hardware ID, device management (max 3 devices), Windows DPAPI (`safeStorage`) encrypted caching, conservative 7-day offline grace period.
- **Store Distribution**: Provider abstraction (`DodoPurchaseProvider`, `MicrosoftStorePurchaseProvider`, `EntitlementService`) complying with Microsoft Store policies for non-game PC apps.
- **Design & Experience**: Apple Human Interface Guidelines aesthetic (translucent glass, smooth spring animations with `motion/react`, gold Pro badge, refined micro-interactions).

---

## 2. System Architecture Diagram

```
┌──────────────────────────────────────────────────────────────────────────────────┐
│                             NotchForYou Monetization                             │
├────────────────────────────────────────┬─────────────────────────────────────────┤
│             Web & Backend              │             Windows Desktop             │
│            (Next.js + Node)            │           (Electron + Nextron)          │
├────────────────────────────────────────┼─────────────────────────────────────────┤
│ • /pricing, /account, /checkout/*      │ • Settings → Account / Pro section      │
│ • Supabase Auth (Sign in/Magic link)   │ • License & Entitlement Service (main)  │
│ • Server-authoritative Pricing Engine  │ • Windows DPAPI safeStorage cache       │
│ • Atomic Early-Bird Reservation RPC    │ • 7-Day Offline Grace & Hardware ID     │
│ • Dodo Payments Checkout & Webhook API │ • Device Activation & Management        │
│ • Entitlement & Device Activation API  │ • Pro Feature Access Gate               │
│ • Store Receipt Verification API       │ • Microsoft Store / Web Abstraction     │
└────────────────────────────────────────┴─────────────────────────────────────────┘
                                   │
                                   ▼
             ┌──────────────────────────────────────────┐
             │            Supabase Database             │
             │   PostgreSQL + Strict RLS + Atomic RPC   │
             │  orders, entitlements, licenses, devices │
             └──────────────────────────────────────────┘
                                   │
                                   ▼
             ┌──────────────────────────────────────────┐
             │              Dodo Payments               │
             │      Hosted Checkout & Webhooks (HMAC)   │
             └──────────────────────────────────────────┘
```

---

## 3. Database Schema & Supabase Architecture
Created in `supabase/migrations/20261102_monetization_schema.sql`:
1. `user_profiles`: Links to `auth.users(id)` with email, display name, created_at.
2. `orders`: Internal order ID, user_id, product_slug, price_in_cents (9900 or 39900 INR), currency, checkout session ID, status (`pending`, `completed`, `failed`, `cancelled`).
3. `payments`: Payment records from Dodo, payment ID, amount, status, refund tracking.
4. `early_bird_reservations`: Atomic reservations with `expires_at` (15 min window), user_id, order_id, status (`reserved`, `completed`, `expired`).
5. `entitlements`: Entitlement records (`pro_lifetime`), source (`dodo`, `microsoft_store`, `admin`), status (`active`, `revoked`, `expired`), effective_date, revocation_date.
6. `licenses`: License identifier, user_id, entitlement_id, license_key_hash, max_devices (default 3), status (`active`, `revoked`).
7. `device_activations`: License ID, user_id, device_id (SHA-256 hardware hash), device_name, os_version, client_version, status (`active`, `deactivated`), last_seen_at.
8. `webhook_events`: Idempotency log for Dodo webhook events (`provider_event_id`, `event_type`, `payload`, `status`, `error`).
9. `microsoft_store_purchases`: Store purchase receipts, order IDs, validation status.
10. `audit_events`: Security and operational audit log.

### Concurrency-Safe Early Bird Pricing RPC
`reserve_early_bird_slot(p_user_id, p_order_id, p_reservation_minutes)`:
- Acquires an exclusive advisory lock or row-level lock on the reservation counter.
- Counts `active_entitlements + active_unexpired_reservations`.
- If `< 25`: reserves slot at ₹99 (`price_in_cents = 9900`).
- If `>= 25`: sets standard price ₹399 (`price_in_cents = 39900`).
- Prevents race conditions where two simultaneous checkouts could be promised slot #25.

---

## 4. Dodo Payments Integration
- Official SDK & REST API integration.
- Server-side checkout session creation:
  - Generates internal order and reserves early-bird slot atomically.
  - Sends customer email, metadata (`order_id`, `user_id`, `product: pro_lifetime`).
  - Sets return URLs: `/checkout/success?order_id={id}` and `/checkout/cancel`.
- Webhook Handler (`/api/webhooks/dodo`):
  - HMAC SHA-256 signature verification over raw request body with `DODO_PAYMENTS_WEBHOOK_SECRET`.
  - Idempotency check against `webhook_events`.
  - Events handled:
    - `payment.succeeded`: Marks order paid, marks reservation completed, grants `pro_lifetime` entitlement, provisions license.
    - `payment.failed`: Marks order failed, releases early-bird slot immediately.
    - `refund.succeeded` & `dispute.created`: Marks entitlement `revoked` and revokes associated licenses.

---

## 5. Web Application (`web/`)
A Next.js full-stack application featuring:
1. **Pricing & Checkout (`/pricing` & `/`)**:
   - Apple HIG aesthetic with frosted glass, squircle cards, and smooth spring physics.
   - Live early-bird availability meter backed by authoritative server endpoint `/api/pricing`.
   - Feature comparison: Free vs Lifetime Pro.
   - 1-click checkout with authentication safeguard.
2. **Checkout Flow Pages**:
   - `/checkout/success`: Verified payment celebration with confetti, license key / account confirmation, instructions to launch Windows app.
   - `/checkout/pending`: Settlement polling.
   - `/checkout/cancel`: Graceful cancellation handling.
3. **Account & Devices Dashboard (`/account`)**:
   - Sign in via Supabase Auth (magic link / password).
   - View Pro lifetime license, active activations, and 1-click device deactivation.
   - View order and invoice history.
4. **Backend API Endpoints**:
   - `POST /api/checkout`
   - `GET /api/pricing`
   - `POST /api/webhooks/dodo`
   - `GET /api/entitlements`
   - `POST /api/devices/activate`
   - `POST /api/devices/deactivate`
   - `GET /api/devices`
   - `POST /api/store/verify`

---

## 6. Windows Desktop Application Integration
1. **Main Process (`main/license.ts` & `main/ipc/license.ts`)**:
   - Hardware identifier: SHA-256 fingerprint generated from Windows BIOS UUID & Machine GUID.
   - Secure Cache: Encrypted using Electron `safeStorage` (Windows DPAPI).
   - 7-Day Offline Grace: Validates cache signature and checks `Date.now() < lastOnlineValidation + 7 days`.
   - Automatic background revalidation and immediate revalidation on wake / network online.
2. **Settings UI (`AccountPanel.tsx` in `SettingsPanel.tsx`)**:
   - Apple-style Account section with gold Pro badge.
   - License state (Lifetime Pro / Free).
   - Device activation status.
   - Sign in / Sign out / Restore purchase.
   - Direct button to upgrade to Pro on website.
3. **Feature Gates (`renderer/lib/pro.ts`)**:
   - Free tier: Default theme, standard companion, up to 3 home cards.
   - Pro tier: Live blurred Glass theme, custom ambient videos, unlimited home widgets, multi-agent live monitor, line-synced lyrics, and satellite islands.
4. **Microsoft Store Abstraction (`main/storeProvider.ts`)**:
   - `DodoPurchaseProvider` for direct website installer.
   - `MicrosoftStorePurchaseProvider` for Store distribution.
   - Store compliance: In the Store build, external purchase redirects are guarded and Store IAP / account linking is used.

---

## 7. Automated Test Suite
- `tests/pricing.test.ts`: Early-bird reservation, boundary at 25 vs 26, reservation expiration, concurrency mock.
- `tests/webhooks.test.ts`: HMAC signature verification, duplicate webhook idempotency, payment success fulfillment, refund revocation.
- `tests/license.test.ts`: Entitlement verification, device activation limits, offline grace period logic, tamper resistance.
- `tests/store.test.ts`: Microsoft Store vs Dodo provider independence.

---

## 8. Verification & Delivery Checklist
- [x] Inspection of codebase complete.
- [ ] Create Supabase migration with schema, RLS, and atomic reservation RPC.
- [ ] Create web application & API backend (`web/`).
- [ ] Implement Dodo Payments client and webhook processor.
- [ ] Implement desktop license service with Windows DPAPI `safeStorage`.
- [ ] Implement desktop Account & Pro UI in Settings with Apple design.
- [ ] Implement Microsoft Store provider abstraction.
- [ ] Write and execute automated test suite.
- [ ] Create environment configuration template (`.env.example`) and comprehensive documentation (`doc/MONETIZATION.md`).
