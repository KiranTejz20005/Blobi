-- ==============================================================================
-- NotchForYou: Monetization, Licensing & Entitlements Schema
-- Provider: Dodo Payments (Merchant of Record) & Microsoft Store
-- Database: Supabase PostgreSQL with Strict RLS & Concurrency-Safe RPCs
-- ==============================================================================

-- 1. EXTENSIONS
create extension if not exists "uuid-ossp";
create extension if not exists "pgcrypto";

-- 2. USER PROFILES
create table if not exists public.user_profiles (
  id uuid primary key references auth.users(id) on delete cascade,
  email text not null,
  display_name text,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

-- Auto-create profile trigger on auth.users insert
create or replace function public.handle_new_user()
returns trigger as $$
begin
  insert into public.user_profiles (id, email, display_name)
  values (new.id, coalesce(new.email, ''), coalesce(new.raw_user_meta_data->>'full_name', new.raw_user_meta_data->>'name', split_part(coalesce(new.email, ''), '@', 1)))
  on conflict (id) do update
  set email = excluded.email,
      updated_at = now();
  return new;
end;
$$ language plpgsql security definer;

drop trigger if exists on_auth_user_created on auth.users;
create trigger on_auth_user_created
  after insert on auth.users
  for each row execute function public.handle_new_user();

-- 3. ORDERS
create table if not exists public.orders (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references auth.users(id) on delete cascade,
  product_slug text not null default 'pro_lifetime',
  price_in_cents integer not null, -- 9900 for ₹99, 39900 for ₹399
  currency text not null default 'INR',
  provider text not null default 'dodo', -- 'dodo' | 'microsoft_store'
  status text not null default 'pending', -- 'pending' | 'completed' | 'failed' | 'cancelled' | 'refunded'
  dodo_checkout_session_id text,
  metadata jsonb not null default '{}'::jsonb,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

create index if not exists idx_orders_user_id on public.orders(user_id);
create index if not exists idx_orders_status on public.orders(status);
create index if not exists idx_orders_dodo_session on public.orders(dodo_checkout_session_id);

-- 4. PAYMENTS
create table if not exists public.payments (
  id uuid primary key default gen_random_uuid(),
  order_id uuid not null references public.orders(id) on delete cascade,
  provider_payment_id text not null unique,
  amount integer not null,
  currency text not null default 'INR',
  status text not null, -- 'succeeded' | 'failed' | 'processing' | 'refunded' | 'disputed'
  refund_status text not null default 'none', -- 'none' | 'partial' | 'full'
  metadata jsonb not null default '{}'::jsonb,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

create index if not exists idx_payments_order_id on public.payments(order_id);
create index if not exists idx_payments_provider_id on public.payments(provider_payment_id);

-- 5. EARLY BIRD RESERVATIONS (Concurrency-safe slot reservation)
create table if not exists public.early_bird_reservations (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references auth.users(id) on delete cascade,
  order_id uuid not null references public.orders(id) on delete cascade,
  slot_number integer not null,
  expires_at timestamptz not null,
  status text not null default 'reserved', -- 'reserved' | 'completed' | 'expired' | 'released'
  created_at timestamptz not null default now()
);

create index if not exists idx_early_bird_status on public.early_bird_reservations(status);
create index if not exists idx_early_bird_expires on public.early_bird_reservations(expires_at);
create index if not exists idx_early_bird_order on public.early_bird_reservations(order_id);

-- 6. ENTITLEMENTS (Authoritative user Pro access)
create table if not exists public.entitlements (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references auth.users(id) on delete cascade,
  entitlement_type text not null default 'pro_lifetime', -- 'pro_lifetime'
  source text not null default 'dodo', -- 'dodo' | 'microsoft_store' | 'admin'
  status text not null default 'active', -- 'active' | 'revoked' | 'expired'
  effective_date timestamptz not null default now(),
  expiration_date timestamptz, -- null for lifetime
  revoked_at timestamptz,
  source_purchase_reference text, -- provider payment id or store order id
  metadata jsonb not null default '{}'::jsonb,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

create index if not exists idx_entitlements_user_id on public.entitlements(user_id);
create index if not exists idx_entitlements_status on public.entitlements(status);

-- 7. LICENSES
create table if not exists public.licenses (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references auth.users(id) on delete cascade,
  entitlement_id uuid not null references public.entitlements(id) on delete cascade,
  license_key_hash text not null,
  license_status text not null default 'active', -- 'active' | 'revoked'
  max_devices integer not null default 3,
  created_at timestamptz not null default now(),
  revoked_at timestamptz
);

create index if not exists idx_licenses_user_id on public.licenses(user_id);
create index if not exists idx_licenses_entitlement on public.licenses(entitlement_id);

-- 8. DEVICE ACTIVATIONS (Machine hardware ID bound activations)
create table if not exists public.device_activations (
  id uuid primary key default gen_random_uuid(),
  license_id uuid not null references public.licenses(id) on delete cascade,
  user_id uuid not null references auth.users(id) on delete cascade,
  device_id text not null, -- SHA-256 fingerprint from hardware UUID
  device_name text not null,
  os_version text,
  client_version text,
  status text not null default 'active', -- 'active' | 'deactivated'
  created_at timestamptz not null default now(),
  last_seen_at timestamptz not null default now(),
  deactivated_at timestamptz,
  unique (license_id, device_id)
);

create index if not exists idx_device_activations_user on public.device_activations(user_id);
create index if not exists idx_device_activations_device on public.device_activations(device_id);
create index if not exists idx_device_activations_license on public.device_activations(license_id);

-- 9. WEBHOOK EVENTS (Idempotent delivery log)
create table if not exists public.webhook_events (
  id uuid primary key default gen_random_uuid(),
  provider_event_id text not null unique,
  provider text not null default 'dodo',
  event_type text not null,
  payload jsonb not null,
  status text not null default 'pending', -- 'pending' | 'processed' | 'failed' | 'ignored'
  error_message text,
  created_at timestamptz not null default now(),
  processed_at timestamptz
);

create index if not exists idx_webhook_events_provider_id on public.webhook_events(provider_event_id);
create index if not exists idx_webhook_events_status on public.webhook_events(status);

-- 10. MICROSOFT STORE PURCHASES
create table if not exists public.microsoft_store_purchases (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references auth.users(id) on delete cascade,
  store_order_id text not null unique,
  product_id text not null,
  receipt_data jsonb not null,
  validation_status text not null default 'valid', -- 'valid' | 'invalid' | 'revoked'
  created_at timestamptz not null default now()
);

create index if not exists idx_store_purchases_user on public.microsoft_store_purchases(user_id);

-- 11. AUDIT EVENTS
create table if not exists public.audit_events (
  id uuid primary key default gen_random_uuid(),
  user_id uuid references auth.users(id) on delete set null,
  event_type text not null,
  details jsonb not null default '{}'::jsonb,
  ip_address text,
  created_at timestamptz not null default now()
);

create index if not exists idx_audit_events_user on public.audit_events(user_id);
create index if not exists idx_audit_events_type on public.audit_events(event_type);

-- ==============================================================================
-- 12. ROW LEVEL SECURITY (RLS) POLICIES
-- ==============================================================================

alter table public.user_profiles enable row level security;
alter table public.orders enable row level security;
alter table public.payments enable row level security;
alter table public.early_bird_reservations enable row level security;
alter table public.entitlements enable row level security;
alter table public.licenses enable row level security;
alter table public.device_activations enable row level security;
alter table public.webhook_events enable row level security;
alter table public.microsoft_store_purchases enable row level security;
alter table public.audit_events enable row level security;

-- user_profiles policies
create policy "Users can view own profile"
  on public.user_profiles for select
  using (auth.uid() = id);

create policy "Users can update own profile"
  on public.user_profiles for update
  using (auth.uid() = id);

-- orders policies
create policy "Users can view own orders"
  on public.orders for select
  using (auth.uid() = user_id);

-- payments policies
create policy "Users can view payments for own orders"
  on public.payments for select
  using (
    exists (
      select 1 from public.orders
      where orders.id = payments.order_id and orders.user_id = auth.uid()
    )
  );

-- entitlements policies
create policy "Users can view own entitlements"
  on public.entitlements for select
  using (auth.uid() = user_id);

-- licenses policies
create policy "Users can view own licenses"
  on public.licenses for select
  using (auth.uid() = user_id);

-- device_activations policies
create policy "Users can view own device activations"
  on public.device_activations for select
  using (auth.uid() = user_id);

create policy "Users can deactivate own devices"
  on public.device_activations for update
  using (auth.uid() = user_id)
  with check (auth.uid() = user_id);

-- early_bird_reservations, webhook_events, audit_events, store_purchases:
-- Only accessible via service_role or security definer RPCs (no direct anon/authenticated access)


-- ==============================================================================
-- 13. BUSINESS LOGIC RPCS (Concurrency-Safe Pricing & Webhooks)
-- ==============================================================================

-- A. Query Live Pricing Status
create or replace function public.get_pricing_status()
returns jsonb
language plpgsql
security definer
set search_path = public
as $$
declare
  v_active_early_bird_entitlements integer;
  v_active_reservations integer;
  v_slots_used integer;
  v_remaining integer;
  v_is_early_bird boolean;
  v_current_price integer;
begin
  -- Release expired reservations
  update public.early_bird_reservations
  set status = 'expired'
  where status = 'reserved' and expires_at < now();

  -- Count paid early-bird entitlements
  select count(*) into v_active_early_bird_entitlements
  from public.early_bird_reservations
  where status = 'completed';

  -- Count currently held unexpired reservations
  select count(*) into v_active_reservations
  from public.early_bird_reservations
  where status = 'reserved' and expires_at >= now();

  v_slots_used := v_active_early_bird_entitlements + v_active_reservations;
  v_remaining := greatest(0, 25 - v_slots_used);
  v_is_early_bird := v_remaining > 0;
  v_current_price := case when v_is_early_bird then 9900 else 39900 end;

  return jsonb_build_object(
    'early_bird_active', v_is_early_bird,
    'early_bird_total', 25,
    'early_bird_used', v_slots_used,
    'early_bird_remaining', v_remaining,
    'price_in_cents', v_current_price,
    'currency', 'INR',
    'display_price', case when v_is_early_bird then '₹99' else '₹399' end,
    'standard_price', '₹399',
    'plan_type', 'pro_lifetime'
  );
end;
$$;

-- B. Atomic Concurrency-Safe Early Bird Reservation
create or replace function public.reserve_early_bird_slot(
  p_user_id uuid,
  p_order_id uuid,
  p_reservation_minutes integer default 15
)
returns jsonb
language plpgsql
security definer
set search_path = public
as $$
declare
  v_active_completed integer;
  v_active_reserved integer;
  v_total_used integer;
  v_remaining integer;
  v_slot_number integer;
  v_expires_at timestamptz;
  v_price_cents integer;
begin
  -- Acquire exclusive transaction-scoped lock for early-bird counter
  -- Lock ID 421098 guarantees strict mutual exclusion across concurrent checkouts
  perform pg_advisory_xact_lock(421098);

  -- Clean up expired reservations first
  update public.early_bird_reservations
  set status = 'expired'
  where status = 'reserved' and expires_at < now();

  -- Count completed early bird purchases
  select count(*) into v_active_completed
  from public.early_bird_reservations
  where status = 'completed';

  -- Count currently active unexpired reservations
  select count(*) into v_active_reserved
  from public.early_bird_reservations
  where status = 'reserved' and expires_at >= now();

  v_total_used := v_active_completed + v_active_reserved;
  v_remaining := 25 - v_total_used;

  if v_remaining > 0 then
    -- Eligible for Early Bird!
    v_slot_number := v_total_used + 1;
    v_expires_at := now() + (coalesce(p_reservation_minutes, 15) || ' minutes')::interval;
    v_price_cents := 9900;

    -- Record the reservation
    insert into public.early_bird_reservations (
      user_id,
      order_id,
      slot_number,
      expires_at,
      status
    ) values (
      p_user_id,
      p_order_id,
      v_slot_number,
      v_expires_at,
      'reserved'
    );

    return jsonb_build_object(
      'eligible', true,
      'price_in_cents', v_price_cents,
      'currency', 'INR',
      'slot_number', v_slot_number,
      'remaining_slots', v_remaining - 1,
      'expires_at', v_expires_at
    );
  else
    -- Standard Lifetime Pro Price
    return jsonb_build_object(
      'eligible', false,
      'price_in_cents', 39900,
      'currency', 'INR',
      'slot_number', null,
      'remaining_slots', 0,
      'expires_at', null
    );
  end if;
end;
$$;

-- C. Finalize Successful Purchase (Idempotent Transactional Fulfillment)
create or replace function public.finalize_purchase(
  p_order_id uuid,
  p_provider_payment_id text,
  p_amount integer,
  p_currency text,
  p_provider text default 'dodo',
  p_metadata jsonb default '{}'::jsonb
)
returns jsonb
language plpgsql
security definer
set search_path = public
as $$
declare
  v_order record;
  v_entitlement_id uuid;
  v_license_id uuid;
  v_license_key_hash text;
begin
  -- Fetch order with row-level lock
  select * into v_order
  from public.orders
  where id = p_order_id
  for update;

  if not found then
    return jsonb_build_object('success', false, 'error', 'Order not found');
  end if;

  if v_order.status = 'completed' then
    -- Already fulfilled (idempotent)
    return jsonb_build_object('success', true, 'already_completed', true);
  end if;

  -- 1. Update order status
  update public.orders
  set status = 'completed',
      updated_at = now()
  where id = p_order_id;

  -- 2. Complete early bird reservation if one exists
  update public.early_bird_reservations
  set status = 'completed'
  where order_id = p_order_id and status = 'reserved';

  -- 3. Insert or update payment record
  insert into public.payments (
    order_id,
    provider_payment_id,
    amount,
    currency,
    status,
    metadata
  ) values (
    p_order_id,
    p_provider_payment_id,
    p_amount,
    p_currency,
    'succeeded',
    p_metadata
  ) on conflict (provider_payment_id) do update
  set status = 'succeeded',
      updated_at = now();

  -- 4. Grant Lifetime Pro Entitlement
  insert into public.entitlements (
    user_id,
    entitlement_type,
    source,
    status,
    effective_date,
    expiration_date,
    source_purchase_reference,
    metadata
  ) values (
    v_order.user_id,
    'pro_lifetime',
    coalesce(p_provider, 'dodo'),
    'active',
    now(),
    null, -- Lifetime!
    p_provider_payment_id,
    jsonb_build_object('order_id', p_order_id, 'price_in_cents', p_amount)
  ) returning id into v_entitlement_id;

  -- 5. Generate License
  v_license_key_hash := encode(digest(v_entitlement_id::text || ':' || v_order.user_id::text || ':' || now()::text, 'sha256'), 'hex');

  insert into public.licenses (
    user_id,
    entitlement_id,
    license_key_hash,
    license_status,
    max_devices
  ) values (
    v_order.user_id,
    v_entitlement_id,
    v_license_key_hash,
    'active',
    3
  ) returning id into v_license_id;

  -- 6. Record Audit Event
  insert into public.audit_events (
    user_id,
    event_type,
    details
  ) values (
    v_order.user_id,
    'entitlement.granted',
    jsonb_build_object(
      'order_id', p_order_id,
      'entitlement_id', v_entitlement_id,
      'amount', p_amount,
      'provider', p_provider
    )
  );

  return jsonb_build_object(
    'success', true,
    'entitlement_id', v_entitlement_id,
    'license_id', v_license_id,
    'user_id', v_order.user_id
  );
end;
$$;

-- D. Revoke Entitlement (Refund or Dispute Handling)
create or replace function public.revoke_purchase(
  p_provider_payment_id text,
  p_reason text default 'refund'
)
returns jsonb
language plpgsql
security definer
set search_path = public
as $$
declare
  v_payment record;
  v_entitlement record;
begin
  select * into v_payment
  from public.payments
  where provider_payment_id = p_provider_payment_id;

  if not found then
    return jsonb_build_object('success', false, 'error', 'Payment not found');
  end if;

  -- Update payment refund status
  update public.payments
  set status = 'refunded',
      refund_status = 'full',
      updated_at = now()
  where provider_payment_id = p_provider_payment_id;

  -- Update order status
  update public.orders
  set status = 'refunded',
      updated_at = now()
  where id = v_payment.order_id;

  -- Revoke entitlement
  update public.entitlements
  set status = 'revoked',
      revoked_at = now(),
      updated_at = now()
  where source_purchase_reference = p_provider_payment_id
  returning * into v_entitlement;

  if found then
    -- Revoke license and deactivate all devices
    update public.licenses
    set license_status = 'revoked',
        revoked_at = now()
    where entitlement_id = v_entitlement.id;

    update public.device_activations
    set status = 'deactivated',
        deactivated_at = now()
    where license_id in (select id from public.licenses where entitlement_id = v_entitlement.id);

    -- Record Audit Event
    insert into public.audit_events (
      user_id,
      event_type,
      details
    ) values (
      v_entitlement.user_id,
      'entitlement.revoked',
      jsonb_build_object(
        'payment_id', p_provider_payment_id,
        'reason', p_reason,
        'entitlement_id', v_entitlement.id
      )
    );
  end if;

  return jsonb_build_object('success', true, 'revoked', found);
end;
$$;
