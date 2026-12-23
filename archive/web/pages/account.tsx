import React, { useEffect, useState } from 'react'
import Head from 'next/head'
import Link from 'next/link'
import { motion, AnimatePresence } from 'motion/react'
import {
  Crown,
  Laptop,
  LogOut,
  ShieldCheck,
  ArrowLeft,
  RefreshCw,
  Zap,
  Check,
  Monitor,
  AlertCircle,
} from 'lucide-react'
import type { DeviceRecord, EntitlementRecord } from '../../shared/types/monetization'

const appleSpring = { type: 'spring' as const, stiffness: 440, damping: 28, mass: 0.75 }
const appleSheetSpring = { type: 'spring' as const, stiffness: 360, damping: 30 }

export default function AccountDashboardPage() {
  const [userEmail, setUserEmail] = useState<string>('')
  const [userId, setUserId] = useState<string>('')
  const [entitlement, setEntitlement] = useState<EntitlementRecord | null>(null)
  const [devices, setDevices] = useState<DeviceRecord[]>([])
  const [loading, setLoading] = useState(true)
  const [signInEmail, setSignInEmail] = useState('')
  const [deactivatingId, setDeactivatingId] = useState<string | null>(null)

  const loadAccount = async (targetId: string) => {
    try {
      const entRes = await fetch(`/api/entitlements?userId=${targetId}`)
      if (entRes.ok) {
        const data = await entRes.json()
        setEntitlement(data.entitlement)
      }

      const devRes = await fetch(`/api/devices?userId=${targetId}`)
      if (devRes.ok) {
        const data = await devRes.json()
        setDevices(data.devices || [])
      }
    } catch {
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => {
    const savedEmail = localStorage.getItem('notch_user_email')
    const savedId = localStorage.getItem('notch_user_id')
    if (savedEmail && savedId) {
      setUserEmail(savedEmail)
      setUserId(savedId)
      void loadAccount(savedId)
    } else {
      setLoading(false)
    }
  }, [])

  const handleManualLogin = (e: React.FormEvent) => {
    e.preventDefault()
    if (!signInEmail) return
    const id = `usr_${Buffer.from(signInEmail).toString('hex').slice(0, 16)}`
    localStorage.setItem('notch_user_email', signInEmail)
    localStorage.setItem('notch_user_id', id)
    setUserEmail(signInEmail)
    setUserId(id)
    setLoading(true)
    void loadAccount(id)
  }

  const handleSignOut = () => {
    localStorage.removeItem('notch_user_email')
    localStorage.removeItem('notch_user_id')
    setUserEmail('')
    setUserId('')
    setEntitlement(null)
    setDevices([])
  }

  const handleDeactivateDevice = async (deviceId: string) => {
    setDeactivatingId(deviceId)
    try {
      await fetch('/api/devices/deactivate', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ userId, deviceId }),
      })
      await loadAccount(userId)
    } finally {
      setDeactivatingId(null)
    }
  }

  return (
    <div className="min-h-screen bg-[#000000] text-white selection:bg-amber-500 selection:text-black">
      <Head>
        <title>Account & Devices — Blobi</title>
        <meta name="description" content="Manage your Blobi Pro license and authorized Windows devices." />
      </Head>

      <header className="sticky top-0 z-40 flex h-[64px] items-center justify-between border-b border-white/[0.08] bg-[#000000]/80 px-6 sm:px-12 backdrop-blur-2xl">
        <Link href="/" className="flex items-center gap-2 text-sm text-white/70 hover:text-white transition-colors">
          <ArrowLeft size={15} />
          <span>Back to Home</span>
        </Link>
        <div className="flex items-center gap-2 text-sm font-semibold text-white tracking-tight">
          <span className="squircle grid h-7 w-7 place-items-center rounded-[8px] bg-white/[0.08] text-white text-xs">
            B
          </span>
          <span>Account Dashboard</span>
        </div>
      </header>

      <main className="max-w-3xl mx-auto px-6 py-12">
        {!userEmail ? (
          <motion.div
            initial={{ opacity: 0, scale: 0.94, y: 16 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            transition={appleSheetSpring}
            className="mx-auto max-w-sm rounded-[28px] border border-white/[0.12] bg-[#141418]/90 p-8 backdrop-blur-2xl text-center shadow-[0_20px_50px_rgba(0,0,0,0.7),inset_0_1px_0_rgba(255,255,255,0.15)]"
          >
            <div className="squircle mx-auto mb-4 grid h-12 w-12 place-items-center rounded-[14px] bg-blue-500/20 text-blue-400 shadow-[inset_0_1px_0_rgba(255,255,255,0.2)]">
              <ShieldCheck size={26} />
            </div>
            <h2 className="text-xl font-bold tracking-tight mb-2 text-white">Sign In to Blobi</h2>
            <p className="text-xs text-white/60 mb-6 leading-relaxed">
              Enter the email address you used during purchase to manage your lifetime Pro license and linked Windows PCs.
            </p>

            <form onSubmit={handleManualLogin} className="space-y-3.5">
              <input
                type="email"
                required
                value={signInEmail}
                onChange={(e) => setSignInEmail(e.target.value)}
                placeholder="you@example.com"
                className="h-[40px] w-full rounded-[12px] border border-white/[0.1] bg-white/[0.07] px-3.5 text-sm text-white placeholder-white/35 outline-none transition-all focus:border-blue-500/60 focus:bg-white/[0.1] focus:ring-2 focus:ring-blue-500/20"
              />
              <motion.button
                type="submit"
                whileTap={{ scale: 0.96 }}
                className="h-[42px] w-full rounded-full bg-gradient-to-r from-blue-500 to-blue-600 font-semibold text-sm text-white shadow-[0_4px_16px_rgba(10,132,255,0.35),inset_0_1px_0_rgba(255,255,255,0.25)] transition-opacity hover:opacity-95"
              >
                Sign In
              </motion.button>
            </form>
          </motion.div>
        ) : (
          <div className="space-y-6">
            {/* User Profile Bar */}
            <div className="flex items-center justify-between rounded-[24px] border border-white/[0.08] bg-[#121216]/80 p-5 backdrop-blur-2xl shadow-[inset_0_1px_0_rgba(255,255,255,0.1)]">
              <div>
                <span className="text-[11px] font-medium text-white/50 block mb-0.5">Signed in as</span>
                <span className="text-[14px] font-bold text-white tracking-tight">{userEmail}</span>
              </div>
              <motion.button
                type="button"
                whileTap={{ scale: 0.95 }}
                onClick={handleSignOut}
                className="flex items-center gap-1.5 rounded-full border border-white/[0.08] bg-white/[0.07] px-3.5 py-1.5 text-xs font-medium text-white/70 hover:bg-white/[0.12] hover:text-white transition-colors"
              >
                <LogOut size={12} />
                <span>Sign Out</span>
              </motion.button>
            </div>

            {/* License Status Hero Card */}
            <motion.div
              layout
              transition={appleSpring}
              className={`rounded-[26px] border p-6 backdrop-blur-2xl shadow-xl ${
                entitlement?.status === 'active'
                  ? 'border-amber-500/30 bg-gradient-to-br from-[#1b150e]/95 via-[#131216]/90 to-[#0e0e11]/95 shadow-[inset_0_1px_0_rgba(255,214,10,0.25),0_16px_40px_-10px_rgba(245,158,11,0.22)]'
                  : 'border-white/[0.08] bg-[#121216]/80 shadow-[inset_0_1px_0_rgba(255,255,255,0.1)]'
              }`}
            >
              <div className="flex items-center justify-between mb-2">
                <div className="flex items-center gap-3">
                  <div
                    className={`squircle grid h-10 w-10 place-items-center rounded-[12px] ${
                      entitlement?.status === 'active'
                        ? 'bg-gradient-to-tr from-[#FF9F0A] to-[#FFD60A] text-black shadow-md'
                        : 'bg-white/[0.08] text-white/60 shadow-[inset_0_1px_0_rgba(255,255,255,0.15)]'
                    }`}
                  >
                    <Crown size={22} strokeWidth={2.4} />
                  </div>
                  <div>
                    <h3 className="text-[17px] font-bold text-white tracking-tight">
                      {entitlement?.status === 'active' ? 'Blobi Lifetime Pro' : 'Free Edition'}
                    </h3>
                    <p className="text-xs text-white/60">
                      {entitlement?.status === 'active'
                        ? 'Perpetual lifetime license active on your account'
                        : 'No active Pro license detected for this email'}
                    </p>
                  </div>
                </div>

                {entitlement?.status === 'active' ? (
                  <span className="flex items-center gap-1 rounded-full bg-amber-500/20 px-3 py-1 text-xs font-bold text-amber-300 border border-amber-500/35">
                    <Check size={12} strokeWidth={3} />
                    <span>LIFETIME</span>
                  </span>
                ) : (
                  <Link
                    href="/#pricing"
                    className="flex items-center gap-1.5 rounded-full bg-gradient-to-r from-[#FF9F0A] to-[#FFD60A] px-4 py-1.5 text-xs font-bold text-black shadow-md transition-transform hover:scale-105"
                  >
                    <Zap size={12} fill="currentColor" />
                    <span>Upgrade to Pro</span>
                  </Link>
                )}
              </div>
            </motion.div>

            {/* Registered Devices List */}
            <div className="rounded-[24px] border border-white/[0.08] bg-[#121216]/80 backdrop-blur-2xl overflow-hidden shadow-xl">
              <div className="flex items-center justify-between border-b border-white/[0.06] p-4.5">
                <div className="flex items-center gap-2">
                  <Monitor size={16} className="text-white/60" />
                  <h4 className="text-[14px] font-semibold text-white tracking-tight">Authorized Windows Devices</h4>
                </div>
                <span className="text-xs font-medium text-white/50">
                  {devices.filter((d) => d.status === 'active').length} of 3 active
                </span>
              </div>

              <div className="divide-y divide-white/[0.05]">
                {devices
                  .filter((d) => d.status === 'active')
                  .map((dev) => (
                    <div key={dev.id} className="flex items-center justify-between p-4.5 text-xs hover:bg-white/[0.02] transition-colors">
                      <div className="flex items-center gap-3">
                        <span className="grid h-8 w-8 place-items-center rounded-[9px] bg-white/[0.08] text-white/80">
                          <Laptop size={15} />
                        </span>
                        <div>
                          <span className="font-semibold text-white text-sm block">{dev.deviceName}</span>
                          <span className="text-white/45">
                            ID: {dev.deviceId.slice(0, 10)}…{dev.deviceId.slice(-6)} · Last seen: {new Date(dev.lastSeenAt).toLocaleDateString()}
                          </span>
                        </div>
                      </div>

                      <motion.button
                        type="button"
                        whileTap={{ scale: 0.94 }}
                        disabled={deactivatingId === dev.deviceId}
                        onClick={() => handleDeactivateDevice(dev.deviceId)}
                        className="rounded-full bg-white/[0.06] px-3.5 py-1 text-xs font-medium text-white/70 hover:bg-red-500/20 hover:text-red-300 transition-colors disabled:opacity-50"
                      >
                        {deactivatingId === dev.deviceId ? 'Deactivating…' : 'Deactivate'}
                      </motion.button>
                    </div>
                  ))}

                {devices.filter((d) => d.status === 'active').length === 0 && (
                  <div className="p-8 text-center text-xs text-white/45">
                    No active devices. Sign in within the Blobi desktop app on your PC to register hardware.
                  </div>
                )}
              </div>
            </div>
          </div>
        )}
      </main>
    </div>
  )
}
