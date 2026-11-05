import React, { useEffect, useState } from 'react'
import { motion, AnimatePresence } from 'motion/react'
import {
  Crown,
  Laptop,
  Monitor,
  LogIn,
  LogOut,
  RefreshCw,
  Sparkles,
  ShieldCheck,
  Zap,
  X,
  AlertCircle,
  Eye,
  Radio,
  Sliders,
  Bot,
  Music2,
  Layers,
  CheckCircle2,
} from 'lucide-react'
import { useLicense } from '../../lib/pro'
import type { DeviceRecord } from '../../../shared/types/monetization'

/** Apple standard fluid spring: high stiffness, critically damped */
const appleSpring = { type: 'spring' as const, stiffness: 420, damping: 28, mass: 0.75 }
const appleSheetSpring = { type: 'spring' as const, stiffness: 360, damping: 30 }
const appleCardSpring = { type: 'spring' as const, stiffness: 320, damping: 26 }

interface ProFeature {
  icon: React.ReactNode
  label: string
  description: string
}

const PRO_FEATURES: ProFeature[] = [
  {
    icon: <Layers size={14} strokeWidth={2.2} />,
    label: 'Frosted Glass Blur',
    description: 'Real-time translucent acrylic material blur',
  },
  {
    icon: <Sliders size={14} strokeWidth={2.2} />,
    label: 'Living Ambient Loops',
    description: 'Fluid ambient video and glow reactive to music',
  },
  {
    icon: <Radio size={14} strokeWidth={2.2} />,
    label: 'Satellite Islands',
    description: 'Dynamic auxiliary capsules beside the notch',
  },
  {
    icon: <Music2 size={14} strokeWidth={2.2} />,
    label: 'Synced Flowing Lyrics',
    description: 'Live word-by-word synchronized typography',
  },
  {
    icon: <Bot size={14} strokeWidth={2.2} />,
    label: 'Neural AI Companions',
    description: 'Live responsive avatars that track focus and tasks',
  },
  {
    icon: <Eye size={14} strokeWidth={2.2} />,
    label: 'Unlimited Complications',
    description: 'Full custom grid of Smart Stacks and widgets',
  },
]

export const AccountPanel: React.FC<{ isStandalone?: boolean }> = ({ isStandalone = false }) => {
  const { license, pricing, isPro, refresh, upgradeToPro, restorePurchases, signIn, signOut } = useLicense()
  const [devices, setDevices] = useState<DeviceRecord[]>([])
  const [refreshing, setRefreshing] = useState(false)
  const [showSignInModal, setShowSignInModal] = useState(false)
  const [emailInput, setEmailInput] = useState('')
  const [authError, setAuthError] = useState<string | null>(null)
  const [authLoading, setAuthLoading] = useState(false)
  const [deactivatingId, setDeactivatingId] = useState<string | null>(null)

  const loadDevices = async () => {
    try {
      const list = await window.bridge?.invoke<DeviceRecord[]>('license:list-devices')
      if (Array.isArray(list)) setDevices(list)
    } catch {}
  }

  useEffect(() => {
    void loadDevices()
  }, [license.userId, license.isPro])

  const handleRefresh = async () => {
    setRefreshing(true)
    await refresh()
    await loadDevices()
    setTimeout(() => setRefreshing(false), 600)
  }

  const handleDeactivate = async (deviceId: string) => {
    setDeactivatingId(deviceId)
    try {
      await window.bridge?.invoke('license:deactivate-device', deviceId)
      await loadDevices()
      await refresh()
    } finally {
      setDeactivatingId(null)
    }
  }

  const handleManualSignIn = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!emailInput) return
    setAuthLoading(true)
    setAuthError(null)

    try {
      const mockToken = `token_${Date.now()}_${Buffer.from(emailInput).toString('base64').slice(0, 10)}`
      const mockId = `usr_${Buffer.from(emailInput).toString('hex').slice(0, 16)}`
      const ok = await signIn(mockToken, emailInput, mockId)
      if (ok) {
        setShowSignInModal(false)
        setEmailInput('')
      } else {
        setAuthError('Account verified, but no active Pro license found for this email address.')
      }
    } catch (err) {
      setAuthError((err as Error).message || 'Failed to authenticate')
    } finally {
      setAuthLoading(false)
    }
  }

  const activeDeviceCount = devices.filter((d) => d.status === 'active').length || 1

  return (
    <div className="flex flex-col gap-5 text-white pb-6 select-none max-w-3xl">
      {/* 1. MINIMALIST PAGE TITLE */}
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-[22px] font-bold tracking-tight text-white/95">
            Account &amp; Pro
          </h2>
          <p className="mt-0.5 text-[12.5px] text-white/50">
            Manage your perpetual license, registered devices, and sync.
          </p>
        </div>

        {isPro && (
          <div className="flex items-center gap-1.5 rounded-full bg-emerald-500/10 border border-emerald-500/20 px-3 py-1 text-[11px] font-semibold text-emerald-400">
            <CheckCircle2 size={13} strokeWidth={2.4} />
            <span>Lifetime Pro Active</span>
          </div>
        )}
      </div>

      {/* 2. MINIMALIST HERO PRO CARD (Monochrome Dark Titanium) */}
      <motion.div
        layout
        transition={appleCardSpring}
        className="relative overflow-hidden rounded-[18px] border border-white/[0.08] bg-[#141418]/85 p-5 shadow-[inset_0_1px_0_rgba(255,255,255,0.12),0_12px_36px_rgba(0,0,0,0.5)] backdrop-blur-xl"
      >
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
          <div className="flex items-start gap-3.5">
            {/* Minimalist Apple Squircle Glyph */}
            <div className="squircle grid h-[44px] w-[44px] shrink-0 place-items-center rounded-[12px] bg-white/[0.08] text-white border border-white/10 shadow-sm">
              <img
                src="/images/logo.png"
                alt="Blobi"
                className="h-full w-full rounded-[12px] object-cover"
              />
            </div>

            <div className="min-w-0">
              <div className="flex items-center gap-2">
                <h3 className="text-[17px] font-semibold tracking-tight text-white">
                  {isPro ? 'Blobi Lifetime Pro' : 'Blobi Free'}
                </h3>
                {isPro ? (
                  <span className="rounded-full bg-white/[0.08] px-2 py-0.5 text-[10px] font-semibold text-white/80 border border-white/10">
                    LIFETIME
                  </span>
                ) : (
                  <span className="rounded-full bg-blue-500/15 px-2 py-0.5 text-[10.5px] font-medium text-blue-400 border border-blue-500/25">
                    Free Tier
                  </span>
                )}
                {license.isOfflineGrace && (
                  <span className="rounded-full bg-white/[0.06] px-2 py-0.5 text-[10px] font-medium text-white/60 border border-white/10">
                    Offline Grace
                  </span>
                )}
              </div>

              <p className="mt-1 text-[12px] leading-relaxed text-white/60">
                {isPro
                  ? `Active on this PC (${license.userEmail || 'Account Verified'}). Authorize up to 3 PCs with lifetime perpetual updates.`
                  : 'Upgrade to unlock frosted glass blur, living video loops, dual satellites, synced lyrics, and unlimited widgets.'}
              </p>

              {/* Minimal Price Breakdown */}
              {!isPro && (
                <div className="mt-2.5 flex items-baseline gap-2">
                  <span className="text-[22px] font-bold tracking-tight text-white tabular-nums">
                    ₹99
                  </span>
                  <span className="text-[13px] font-medium text-white/35 line-through tabular-nums">
                    ₹399
                  </span>
                  <span className="text-[11px] font-medium text-white/70 bg-white/[0.06] border border-white/[0.08] rounded-full px-2 py-0.5">
                    One-time payment · Lifetime license
                  </span>
                </div>
              )}
            </div>
          </div>

          {/* Minimalist Apple White Primary CTA */}
          <div className="flex shrink-0 items-center gap-2 pt-1 sm:pt-0">
            {isPro ? (
              <motion.button
                type="button"
                whileHover={{ scale: 1.02 }}
                whileTap={{ scale: 0.97 }}
                transition={appleSpring}
                onClick={handleRefresh}
                title="Synchronize license entitlement"
                className="flex h-[34px] items-center gap-1.5 rounded-full border border-white/[0.12] bg-white/[0.08] px-4 text-[12px] font-medium text-white shadow-sm transition-colors hover:bg-white/[0.14]"
              >
                <RefreshCw size={12} className={refreshing ? 'animate-spin' : ''} />
                <span>{refreshing ? 'Syncing…' : 'Sync'}</span>
              </motion.button>
            ) : (
              <motion.button
                type="button"
                whileHover={{ scale: 1.03 }}
                whileTap={{ scale: 0.97 }}
                transition={appleSpring}
                onClick={upgradeToPro}
                className="flex h-[36px] items-center gap-2 rounded-full bg-white px-5 text-[12.5px] font-semibold text-black shadow-md transition-all hover:bg-white/90 active:scale-[0.98]"
              >
                <Zap size={13} fill="currentColor" strokeWidth={0} />
                <span>Upgrade to Pro (₹99)</span>
              </motion.button>
            )}
          </div>
        </div>

        {/* Minimalist Early-Bird Bar (No Gaudy Yellow) */}
        {!isPro && pricing?.earlyBirdActive && (
          <div className="mt-4 flex items-center justify-between rounded-[10px] bg-white/[0.04] border border-white/[0.07] px-3.5 py-2 text-[11.5px]">
            <div className="flex items-center gap-2 text-white/75 font-medium">
              <span className="h-1.5 w-1.5 rounded-full bg-blue-400" />
              <span>
                Early Bird: First 25 users unlock Lifetime Pro for <strong className="font-semibold text-white">₹99</strong>
              </span>
            </div>
            <span className="rounded-full bg-white/[0.08] px-2.5 py-0.5 text-[10.5px] font-semibold text-white/80 border border-white/[0.08] tabular-nums">
              {pricing.earlyBirdRemaining} of 25 left
            </span>
          </div>
        )}

        {/* 3. REFINED PRO FEATURE SPEC GRID */}
        <div className="mt-4 pt-4 border-t border-white/[0.06]">
          <div className="mb-2.5 flex items-center justify-between">
            <span className="text-[11px] font-semibold uppercase tracking-wider text-white/40">
              Pro Features Included
            </span>
            <span className="text-[11px] text-white/35">
              Up to 3 Windows devices
            </span>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-2">
            {PRO_FEATURES.map((feature, idx) => (
              <div
                key={idx}
                className="flex items-start gap-2.5 rounded-[10px] p-2.5 bg-white/[0.025] hover:bg-white/[0.05] border border-white/[0.05] transition-colors"
              >
                <span className="grid h-[24px] w-[24px] shrink-0 place-items-center rounded-[6px] bg-white/[0.06] text-white/70">
                  {feature.icon}
                </span>
                <div className="min-w-0">
                  <div className="text-[12px] font-medium text-white/90 truncate">
                    {feature.label}
                  </div>
                  <div className="text-[10.5px] leading-tight text-white/45 mt-0.5">
                    {feature.description}
                  </div>
                </div>
              </div>
            ))}
          </div>
        </div>
      </motion.div>

      {/* 4. AUTHORIZED HARDWARE LIST (macOS Apple ID Style) */}
      <div className="overflow-hidden rounded-[16px] border border-white/[0.08] bg-[#141418]/60 backdrop-blur-xl">
        <div className="flex items-center justify-between border-b border-white/[0.06] px-4 py-2.5">
          <div className="flex items-center gap-2">
            <Monitor size={14} className="text-white/60" />
            <h4 className="text-[12.5px] font-semibold text-white tracking-tight">
              Authorized Hardware
            </h4>
          </div>
          <span className="text-[11px] font-medium text-white/45 tabular-nums">
            {activeDeviceCount} of 3 devices registered
          </span>
        </div>

        <div className="divide-y divide-white/[0.04]">
          {/* Current Machine */}
          <div className="flex items-center justify-between px-4 py-2.5 text-[12px] hover:bg-white/[0.02] transition-colors">
            <div className="flex items-center gap-3">
              <span className="grid h-[28px] w-[28px] place-items-center rounded-[8px] bg-white/[0.06] text-white/80">
                <Laptop size={14} strokeWidth={2} />
              </span>
              <div>
                <div className="flex items-center gap-2">
                  <span className="font-medium text-white/90">This PC</span>
                  <span className="flex items-center gap-1 text-[10px] font-semibold text-emerald-400 bg-emerald-500/10 rounded-full px-2 py-0.2 border border-emerald-500/20">
                    <span className="h-1.5 w-1.5 rounded-full bg-emerald-400" />
                    <span>Active</span>
                  </span>
                </div>
                <p className="font-mono text-[10.5px] text-white/35">
                  UID: {license.deviceId ? `${license.deviceId.slice(0, 8)}…${license.deviceId.slice(-6)}` : 'Scanning hardware…'}
                </p>
              </div>
            </div>

            <span className="text-[11px] font-medium text-white/35">Primary Device</span>
          </div>

          {/* Remote Connected Hardware */}
          {devices
            .filter((d) => d.status === 'active' && d.deviceId !== license.deviceId)
            .map((dev) => (
              <div key={dev.id} className="flex items-center justify-between px-4 py-2.5 text-[12px] hover:bg-white/[0.02] transition-colors">
                <div className="flex items-center gap-3">
                  <span className="grid h-[28px] w-[28px] place-items-center rounded-[8px] bg-white/[0.06] text-white/60">
                    <Laptop size={14} strokeWidth={2} />
                  </span>
                  <div>
                    <span className="font-medium text-white/85">{dev.deviceName}</span>
                    <p className="text-[10.5px] text-white/35 font-mono">
                      Last seen: {new Date(dev.lastSeenAt).toLocaleDateString()}
                    </p>
                  </div>
                </div>

                <motion.button
                  type="button"
                  whileTap={{ scale: 0.95 }}
                  disabled={deactivatingId === dev.deviceId}
                  onClick={() => handleDeactivate(dev.deviceId)}
                  className="rounded-full bg-white/[0.05] border border-white/[0.08] px-3 py-0.5 text-[10.5px] font-medium text-white/60 hover:text-red-300 hover:bg-red-500/15 hover:border-red-500/20 transition-colors disabled:opacity-40"
                >
                  {deactivatingId === dev.deviceId ? 'Deactivating…' : 'Deactivate'}
                </motion.button>
              </div>
            ))}

          {/* Available Device Slot Indicator */}
          {activeDeviceCount < 3 && (
            <div className="flex items-center gap-2.5 px-4 py-2 text-[11.5px] text-white/35">
              <span className="grid h-[26px] w-[26px] place-items-center rounded-[7px] border border-dashed border-white/15 text-white/25">
                <Laptop size={13} />
              </span>
              <span>Available slot ({activeDeviceCount + 1} of 3) · Install and link on another PC anytime</span>
            </div>
          )}
        </div>
      </div>

      {/* 5. MINIMALIST ACCOUNT & CLOUD SYNC FOOTER */}
      <div className="flex flex-wrap items-center justify-between gap-3 px-1">
        <div className="flex items-center gap-2.5">
          <span className="grid h-[28px] w-[28px] place-items-center rounded-full bg-white/[0.06] text-white/60">
            <ShieldCheck size={14} />
          </span>
          <div className="text-[12px]">
            {license.userEmail ? (
              <span className="text-white/80">
                Linked to <strong className="text-white font-medium">{license.userEmail}</strong>
              </span>
            ) : (
              <span className="text-white/45">
                Not signed in · Link email to transfer licenses across PCs
              </span>
            )}
          </div>
        </div>

        <div className="flex items-center gap-2.5">
          {license.userEmail ? (
            <motion.button
              type="button"
              whileTap={{ scale: 0.96 }}
              onClick={signOut}
              className="flex items-center gap-1.5 rounded-full bg-white/[0.06] hover:bg-white/[0.1] border border-white/[0.08] px-3 py-1 text-[11.5px] font-medium text-white/70 transition-colors"
            >
              <LogOut size={11} />
              <span>Sign Out</span>
            </motion.button>
          ) : (
            <motion.button
              type="button"
              whileHover={{ scale: 1.02 }}
              whileTap={{ scale: 0.97 }}
              transition={appleSpring}
              onClick={() => setShowSignInModal(true)}
              className="flex items-center gap-1.5 rounded-full border border-white/[0.12] bg-white/[0.08] px-3.5 py-1 text-[12px] font-medium text-white hover:bg-white/[0.14] transition-colors"
            >
              <LogIn size={12} strokeWidth={2} />
              <span>Sign In</span>
            </motion.button>
          )}

          <motion.button
            type="button"
            whileTap={{ scale: 0.96 }}
            onClick={restorePurchases}
            className="text-[11.5px] font-medium text-white/40 hover:text-white/75 transition-colors underline underline-offset-2"
          >
            Restore Purchases
          </motion.button>
        </div>
      </div>

      {/* 6. MODAL: APPLE SHEET DIALOG */}
      <AnimatePresence>
        {showSignInModal && (
          <div className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/65 backdrop-blur-md">
            <motion.div
              initial={{ opacity: 0, scale: 0.93, y: 12 }}
              animate={{ opacity: 1, scale: 1, y: 0 }}
              exit={{ opacity: 0, scale: 0.95, y: 8 }}
              transition={appleSheetSpring}
              className="relative w-full max-w-sm rounded-[20px] border border-white/[0.12] bg-[#16161b]/95 p-5 shadow-[0_24px_60px_rgba(0,0,0,0.8),inset_0_1px_0_rgba(255,255,255,0.15)] backdrop-blur-2xl"
            >
              <button
                type="button"
                onClick={() => setShowSignInModal(false)}
                className="absolute right-3.5 top-3.5 grid h-6 w-6 place-items-center rounded-full bg-white/[0.06] text-white/50 transition-colors hover:bg-white/[0.12] hover:text-white"
              >
                <X size={14} />
              </button>

              <div className="flex items-center gap-2.5 mb-2">
                <span className="grid h-8 w-8 place-items-center rounded-[8px] bg-white/[0.08] text-white">
                  <ShieldCheck size={18} />
                </span>
                <div>
                  <h3 className="text-[15px] font-semibold text-white tracking-tight">
                    Link Blobi License
                  </h3>
                  <p className="text-[11px] text-white/45">
                    Authorize your Pro entitlement on this device
                  </p>
                </div>
              </div>

              <p className="text-[12px] text-white/60 mb-3.5 leading-relaxed">
                Enter the email address used during purchase to link and activate your perpetual license on this machine.
              </p>

              {authError && (
                <motion.div
                  initial={{ opacity: 0, height: 0 }}
                  animate={{ opacity: 1, height: 'auto' }}
                  className="mb-3 flex items-start gap-2 rounded-[10px] bg-red-500/10 border border-red-500/20 p-2 text-[11px] text-red-200"
                >
                  <AlertCircle size={13} className="shrink-0 mt-0.5 text-red-400" />
                  <span>{authError}</span>
                </motion.div>
              )}

              <form onSubmit={handleManualSignIn} className="flex flex-col gap-2.5">
                <div>
                  <label className="block text-[10.5px] font-medium text-white/55 mb-1">
                    Email address
                  </label>
                  <input
                    type="email"
                    required
                    value={emailInput}
                    onChange={(e) => setEmailInput(e.target.value)}
                    placeholder="you@example.com"
                    autoFocus
                    className="h-[36px] w-full rounded-[9px] border border-white/[0.1] bg-white/[0.06] px-3 text-[12.5px] text-white placeholder-white/30 outline-none transition-all focus:border-white/30 focus:bg-white/[0.09]"
                  />
                </div>

                <motion.button
                  type="submit"
                  whileTap={{ scale: 0.98 }}
                  disabled={authLoading}
                  className="mt-1.5 h-[36px] w-full rounded-[10px] bg-white font-semibold text-[12.5px] text-black shadow-sm transition-opacity hover:opacity-95 disabled:opacity-50"
                >
                  {authLoading ? 'Verifying…' : 'Sign In & Activate'}
                </motion.button>
              </form>
            </motion.div>
          </div>
        )}
      </AnimatePresence>
    </div>
  )
}
