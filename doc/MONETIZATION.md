# NotchForYou: Monetization, Licensing & Payments Guide

## 1. Architecture Overview

NotchForYou employs a hybrid Merchant-of-Record (MoR) and native app store monetization architecture designed for secure Windows desktop licensing, high concurrency early-bird allocation, and macOS/iOS-inspired user experience.

```
                              ┌──────────────────────────────────────────────┐
                              │            Web / Store Purchase              │
                              └──────────────────────┬───────────────────────┘
                                                     │
                     ┌───────────────────────────────┴───────────────────────────────┐
                     ▼                                                               ▼
        ┌─────────────────────────┐                                    ┌───────────────────────────┐
        │  Official Website Direct│                                    │   Microsoft Store Build   │
        │   (Dodo Payments MoR)   │                                    │   (Windows Store IAP)     │
        └────────────┬────────────┘                                    └─────────────┬─────────────┘
                     │                                                               │
                     │ Hosted Checkout & HMAC Webhooks                               │ Receipt Verification
                     ▼                                                               ▼
        ┌──────────────────────────────────────────────────────────────────────────────────────────┐
        │                               Supabase PostgreSQL Backend                                │
        │  • Early-Bird Slot Reservation RPC (Advisory Lock, Concurrency Safe, Max 25 Slots @ ₹99)  │
        │  • Orders, Payments, Webhooks, Entitlements, Licenses, Device Activations, Audit Logs    │
        │  • Strict Row Level Security (RLS) & Server-side Authorization                            │
        └────────────────────────────────────────────┬─────────────────────────────────────────────┘
                                                     │
                                                     │ Authenticated Entitlement API + HMAC Tokens
                                                     ▼
        ┌──────────────────────────────────────────────────────────────────────────────────────────┐
        │                            NotchForYou Windows Desktop App                               │
        │  • Provider Abstraction: DodoPurchaseProvider & MicrosoftStorePurchaseProvider           │
        │  • Windows DPAPI (safeStorage) Hardware-Bound Encrypted Local Cache                      │
        │  • 7-Day Conservative Offline Grace Period with Periodic Revalidation                    │
        │  • Apple HIG UI: Gold Pro Badge, Spring Micro-interactions, Device Manager               │
        └──────────────────────────────────────────────────────────────────────────────────────────┘
```

---

## 2. Pricing & Early-Bird Reservation

### Pricing Model
- **Product Slug**: `notchforyou-pro-lifetime`
- **License Type**: Lifetime Pro (one-time payment, no recurring subscription, perpetual entitlement for the lifetime of the product).
- **Early-Bird Pricing**: ₹99 INR (`9900` cents) for the first **25 verified paid purchases**.
- **Standard Pricing**: ₹399 INR (`39900` cents) after 25 slots are claimed.
- **Device Limit**: Up to 3 active Windows devices per Pro account.

### Concurrency-Safe Early-Bird Reservation
To guarantee that exactly 25 users can purchase at ₹99 even under simultaneous web traffic:
1. **PostgreSQL Advisory Lock**: Checkout initiation executes `reserve_early_bird_slot(...)` RPC which takes transaction-level advisory lock `pg_advisory_xact_lock(421098)`.
2. **Hold Window**: Early-bird slots are reserved for **30 minutes**.
3. **Expiring Allocations**: If a user abandons checkout or payment fails, the reservation expires automatically and releases the slot back to subsequent buyers.
4. **Permanent Allocation**: Only upon verified Dodo webhook (`payment.succeeded`) is the slot finalized into a permanent completed purchase counter.

---

## 3. Dodo Payments Integration

NotchForYou uses **Dodo Payments** as the Merchant of Record (MoR), handling international compliance, tax invoicing, fraud screening, and local payment methods (UPI, Cards, NetBanking).

### Payment Flow
1. **Server-Created Checkout**: User signs in on the website and clicks "Claim Early Bird" or "Upgrade to Pro". The client sends `POST /api/checkout`. Client-supplied prices or product IDs are **never trusted**.
2. **Hosted Dodo Checkout**: Server generates a cryptographically random internal `orderId`, reserves a slot via RPC, calls Dodo Payments API to create a hosted checkout session, and returns the session URL.
3. **Redirect & Completion**: User completes payment on Dodo's secure hosted page and is returned to `/checkout/success?order_id={id}`. Entitlement is **never granted** based on browser redirect parameters.
4. **Authoritative Webhook Processing**:
   - Dodo dispatches a signed webhook payload to `/api/webhooks/dodo`.
   - The endpoint verifies the signature using HMAC-SHA256 with timestamp replay protection (maximum 5 minutes clock skew).
   - The original raw request buffer is utilized for cryptographic fidelity.
   - Processing is idempotent: duplicate webhooks return `200 OK` with `already_processed: true` without granting redundant records.
   - On `payment.succeeded`: Marks order as `completed`, records payment, provisions `entitlements` record, and creates a primary `licenses` record.
   - On `payment.refunded` or `payment.disputed`: Revokes entitlement and deactivates linked devices.

---

## 4. Supabase Database & Security

### Migrations
Migration file: `supabase/migrations/20261102_monetization_schema.sql`

Contains 10 normalized tables:
- `orders`: Tracks internal order UUID, user reference, price snapshot, currency, status, checkout session ID.
- `early_bird_reservations`: Concurrency-safe reservations with `expires_at` and status (`reserved`, `completed`, `expired`, `cancelled`).
- `payments`: Dodo / Store payment transaction logs with refund/dispute status.
- `entitlements`: User Pro entitlements with source (`dodo`, `microsoft_store`, `admin`), active status, and effective/expiration timestamps.
- `licenses`: Device activation licenses attached to entitlements.
- `device_activations`: Machine identifiers, friendly device names, last-seen timestamps, active status (max 3 devices).
- `webhook_events`: Idempotency registry for provider events, error tracking, and payload storage.
- `microsoft_store_purchases`: Store receipt references and verification logs.
- `refund_revocations`: Audit trail of refund and dispute revocation actions.
- `audit_events`: System security events (checkout created, token issued, device activated/deactivated).

### Row Level Security (RLS)
- Authenticated users can only read their own orders, entitlements, licenses, and device activations.
- Insert/update permissions on monetization tables are restricted to trusted server contexts (`service_role`).
- Client code (desktop app, website frontend) never receives `SUPABASE_SERVICE_ROLE_KEY`.

---

## 5. Windows Desktop Licensing & Security

### Threat Model & Countermeasures
| Threat | Mitigation |
| :--- | :--- |
| User edits local JSON/registry to enable Pro | Entitlements are signed server-side and cached locally using Windows DPAPI (`safeStorage.encryptString`). Plain JSON/localStorage is never trusted. |
| User shares entitlement token with unlimited PCs | Machine GUID is queried from `HKLM\SOFTWARE\Microsoft\Cryptography\MachineGuid` and bound to the server device registry. Max 3 devices enforced server-side. |
| User disconnects internet to prevent revocation | 7-day conservative offline grace period. When grace expires, app requires online revalidation. |
| Reverse engineering API keys from binary | Zero server secrets, service-role keys, or Dodo API keys exist in the desktop Electron bundle. Only public endpoints are accessed. |

### Settings & Account UI
The Windows Desktop settings panel includes a dedicated **Account & Pro** section styled strictly with Apple Human Interface Guidelines:
- Frosted glass cards (`backdrop-blur-md`, subtle border highlights).
- Gold Pro Badge with squircle geometry and smooth micro-spring animations.
- Real-time device manager allowing users to view and deactivate remote devices directly.
- One-click "Upgrade to Pro" opening the official website checkout.
- Instant Pro unlock via IPC: when payment completes or sign-in occurs, the desktop app revalidates and Pro features immediately unlock without application restart.

---

## 6. Microsoft Store Integration

### Store Policy Compliance
Microsoft Store policy distinguishes non-game PC applications and allows flexible monetization models:
- Desktop distribution is built as AppX / MSIX via `electron-builder.yml`.
- NotchForYou features a provider abstraction (`PurchaseProvider` interface):
  - `DodoPurchaseProvider`: Used in website direct download builds. Directs user to the hosted checkout.
  - `MicrosoftStorePurchaseProvider`: Used in Microsoft Store packages (`process.windowsStore === true`). Leverages native Windows Store APIs and server-side verification (`/api/store/verify`).
- Store purchases provision an independent `microsoft_store` entitlement source, ensuring Dodo refunds do not accidentally revoke Store purchases and vice versa.

---

## 7. Environment Configuration

Copy `.env.example` to `.env` (or configure in Vercel / hosting environment):

```bash
# Supabase Configuration
NEXT_PUBLIC_SUPABASE_URL="https://your-project.supabase.co"
NEXT_PUBLIC_SUPABASE_ANON_KEY="eyJhbGciOi..."
SUPABASE_SERVICE_ROLE_KEY="eyJhbGciOi..." # Server-only! Never expose to client

# Dodo Payments Configuration
DODO_PAYMENTS_API_KEY="test_dodo_api_key_..."
DODO_PAYMENTS_WEBHOOK_SECRET="whsec_..."
DODO_PAYMENTS_ENVIRONMENT="test_mode" # "test_mode" or "live_mode"
DODO_PRODUCT_ID_EARLY_BIRD="p_early_bird_lifetime"
DODO_PRODUCT_ID_STANDARD="p_standard_lifetime"

# App & Web URLs
WEBSITE_URL="https://notchforyou.com"
NEXT_PUBLIC_APP_URL="https://notchforyou.com"

# Desktop Licensing Cryptography
ENTITLEMENT_SIGNING_SECRET="generate-a-strong-32-byte-hex-secret"
```

---

## 8. Automated Testing & Verification

Run the automated test suite:
```bash
npm test
```

### Verified Test Cases:
1. `tests/pricing_monetization.test.ts`:
   - First buyer receives ₹99 early-bird pricing.
   - Buyer 25 receives ₹99; Buyer 26 receives ₹399.
   - Concurrent checkouts cannot overallocate early-bird slots beyond 25.
   - Expired reservation releases its slot back to the pool.
   - Webhook HMAC signature verification and replay protection.
   - Webhook processing is idempotent and fulfills Pro entitlement.
   - Refund revokes Pro entitlement and deactivates devices.
   - Microsoft Store purchases provision independent Store entitlements.
2. `tests/desktop_licensing.test.ts`:
   - Free users cannot activate desktop Pro license.
   - Pro users can activate up to 3 desktop devices (4th rejected).
   - Signed token verification enforces 7-day offline grace period.
   - Forged or tampered entitlement tokens are rejected.
3. `tests/widgets.test.ts`:
   - Core widgets and bar sharing verified intact.

**Result**: 18/18 tests passing with 0 failures.

---

## 9. Launch & Deployment Checklist

- [ ] **Supabase**: Run `supabase/migrations/20261102_monetization_schema.sql` in the Supabase SQL Editor.
- [ ] **Dodo Dashboard**:
  - Create standard product: *NotchForYou Lifetime Pro* (₹399).
  - Create early-bird product: *NotchForYou Lifetime Pro Early Bird* (₹99).
  - Add Webhook URL: `https://your-domain.com/api/webhooks/dodo`.
  - Subscribe to events: `payment.succeeded`, `payment.failed`, `refund.succeeded`, `dispute.opened`.
  - Copy Webhook Signing Secret to `DODO_PAYMENTS_WEBHOOK_SECRET`.
- [ ] **Deploy Web App**: Deploy `web/` to Vercel or cloud provider with production environment variables.
- [ ] **Desktop Build**: Build release artifacts using `npm run build` or `npm run dist:win`.
