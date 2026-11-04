import React from 'react'
import Head from 'next/head'
import Link from 'next/link'
import { useRouter } from 'next/router'
import { motion } from 'motion/react'
import { Check, Crown, Laptop, ArrowRight } from 'lucide-react'

const appleSheetSpring = { type: 'spring' as const, stiffness: 360, damping: 30 }

export default function CheckoutSuccessPage() {
  const router = useRouter()
  const { order_id } = router.query

  return (
    <div className="min-h-screen bg-[#000000] text-white flex flex-col items-center justify-center p-6 text-center selection:bg-amber-500 selection:text-black">
      <Head>
        <title>Payment Successful — Blobi Pro</title>
      </Head>

      <motion.div
        initial={{ opacity: 0, scale: 0.92, y: 16 }}
        animate={{ opacity: 1, scale: 1, y: 0 }}
        transition={appleSheetSpring}
        className="relative w-full max-w-lg rounded-[32px] border border-amber-500/35 bg-gradient-to-b from-[#1b150e]/95 via-[#131216]/90 to-[#0e0e11]/95 p-8 backdrop-blur-2xl shadow-[0_24px_60px_rgba(0,0,0,0.85),inset_0_1px_0_rgba(255,214,10,0.25)]"
      >
        <div className="squircle mx-auto mb-5 grid h-16 w-16 place-items-center rounded-[18px] bg-gradient-to-tr from-[#FF9F0A] to-[#FFD60A] text-black shadow-[0_6px_20px_rgba(255,159,10,0.45)]">
          <Check size={32} strokeWidth={3} />
        </div>

        <div className="inline-flex items-center gap-1.5 rounded-full bg-amber-500/20 px-3.5 py-1 text-xs font-bold text-amber-300 border border-amber-500/35 mb-3 shadow-[0_0_12px_rgba(255,159,10,0.2)]">
          <Crown size={13} strokeWidth={2.4} />
          <span>PRO LIFETIME UNLOCKED</span>
        </div>

        <h1 className="text-3xl font-bold tracking-tight text-white mb-2">Welcome to Pro</h1>
        <p className="text-sm text-white/70 max-w-sm mx-auto leading-relaxed mb-6">
          Your payment was confirmed. Your lifetime Pro entitlement is active and linked to your purchase email.
        </p>

        {order_id && (
          <div className="mb-6 rounded-[14px] bg-white/[0.05] border border-white/[0.08] p-3 text-xs text-white/50">
            Order Reference: <code className="text-white/80 font-mono">{String(order_id).slice(0, 18)}…</code>
          </div>
        )}

        <div className="rounded-[20px] bg-black/50 border border-white/[0.08] p-5 text-left mb-6 space-y-3">
          <h4 className="text-[11px] font-bold uppercase tracking-wider text-white/50">How to activate on your PC</h4>
          <ol className="space-y-2.5 text-xs text-white/80 list-decimal list-inside leading-relaxed">
            <li>Launch <strong>Blobi</strong> on your Windows 10/11 desktop.</li>
            <li>Hover over the notch, click the gear icon to open <strong>Settings</strong>.</li>
            <li>Navigate to the <strong>Account & Pro</strong> section.</li>
            <li>Click <strong>Sign In</strong> and enter your checkout email to activate.</li>
          </ol>
        </div>

        <div className="flex flex-col sm:flex-row items-center justify-center gap-3">
          <Link
            href="/account"
            className="flex h-[44px] w-full sm:w-auto px-6 items-center justify-center gap-2 rounded-full bg-gradient-to-r from-[#FF9F0A] via-[#FFB340] to-[#FFD60A] font-bold text-sm text-black shadow-[0_4px_16px_rgba(255,159,10,0.4)] transition-all hover:brightness-105"
          >
            <span>View My Account & Devices</span>
            <ArrowRight size={14} />
          </Link>
          <Link
            href="/"
            className="flex h-[44px] w-full sm:w-auto px-5 items-center justify-center rounded-full border border-white/[0.1] bg-white/[0.08] text-sm font-medium text-white/80 transition-colors hover:bg-white/[0.14]"
          >
            Back to Home
          </Link>
        </div>
      </motion.div>
    </div>
  )
}
