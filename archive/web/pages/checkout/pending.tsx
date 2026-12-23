import React from 'react'
import Head from 'next/head'
import Link from 'next/link'
import { motion } from 'motion/react'
import { Hourglass, RefreshCw } from 'lucide-react'

const appleSheetSpring = { type: 'spring' as const, stiffness: 360, damping: 30 }

export default function CheckoutPendingPage() {
  return (
    <div className="min-h-screen bg-[#000000] text-white flex flex-col items-center justify-center p-6 text-center selection:bg-blue-500 selection:text-white">
      <Head>
        <title>Payment Pending — Blobi Pro</title>
      </Head>

      <motion.div
        initial={{ opacity: 0, scale: 0.92, y: 16 }}
        animate={{ opacity: 1, scale: 1, y: 0 }}
        transition={appleSheetSpring}
        className="relative w-full max-w-md rounded-[28px] border border-blue-500/30 bg-[#141418]/90 p-8 backdrop-blur-2xl shadow-[0_20px_50px_rgba(0,0,0,0.7),inset_0_1px_0_rgba(255,255,255,0.15)]"
      >
        <div className="squircle mx-auto mb-4 grid h-14 w-14 place-items-center rounded-[16px] bg-blue-500/20 text-blue-400 shadow-[inset_0_1px_0_rgba(255,255,255,0.2)]">
          <Hourglass size={28} />
        </div>

        <h1 className="text-2xl font-bold tracking-tight text-white mb-2">Payment Processing</h1>
        <p className="text-sm text-white/65 leading-relaxed mb-6">
          Your payment is currently being settled by your bank. Your Pro lifetime entitlement will automatically activate as soon as Dodo Payments confirms the transaction.
        </p>

        <div className="flex flex-col gap-3">
          <motion.button
            type="button"
            whileTap={{ scale: 0.96 }}
            onClick={() => window.location.reload()}
            className="flex h-[42px] items-center justify-center gap-2 rounded-full bg-gradient-to-r from-blue-500 to-blue-600 font-semibold text-sm text-white shadow-[0_4px_16px_rgba(10,132,255,0.35),inset_0_1px_0_rgba(255,255,255,0.25)] transition-opacity hover:opacity-95"
          >
            <RefreshCw size={13} />
            <span>Check Status</span>
          </motion.button>
          <Link
            href="/"
            className="flex h-[42px] items-center justify-center rounded-full border border-white/[0.08] bg-white/[0.08] text-sm font-medium text-white/70 hover:bg-white/[0.12] hover:text-white transition-colors"
          >
            Return to Homepage
          </Link>
        </div>
      </motion.div>
    </div>
  )
}
