import React from 'react'
import Head from 'next/head'
import Link from 'next/link'
import { motion } from 'motion/react'
import { AlertCircle, ArrowLeft } from 'lucide-react'

const appleSheetSpring = { type: 'spring' as const, stiffness: 360, damping: 30 }

export default function CheckoutCancelPage() {
  return (
    <div className="min-h-screen bg-[#000000] text-white flex flex-col items-center justify-center p-6 text-center selection:bg-amber-500 selection:text-black">
      <Head>
        <title>Checkout Cancelled — Blobi Pro</title>
      </Head>

      <motion.div
        initial={{ opacity: 0, scale: 0.92, y: 16 }}
        animate={{ opacity: 1, scale: 1, y: 0 }}
        transition={appleSheetSpring}
        className="relative w-full max-w-md rounded-[28px] border border-white/[0.1] bg-[#141418]/90 p-8 backdrop-blur-2xl shadow-[0_20px_50px_rgba(0,0,0,0.7),inset_0_1px_0_rgba(255,255,255,0.14)]"
      >
        <div className="squircle mx-auto mb-4 grid h-14 w-14 place-items-center rounded-[16px] bg-white/[0.08] text-white/60 shadow-[inset_0_1px_0_rgba(255,255,255,0.15)]">
          <AlertCircle size={28} />
        </div>

        <h1 className="text-2xl font-bold tracking-tight text-white mb-2">Checkout Cancelled</h1>
        <p className="text-sm text-white/65 leading-relaxed mb-6">
          No charge was made to your account. Your reservation has been safely released. You can restart checkout anytime.
        </p>

        <div className="flex flex-col gap-3">
          <Link
            href="/#pricing"
            className="flex h-[42px] items-center justify-center gap-2 rounded-full bg-gradient-to-r from-[#FF9F0A] via-[#FFB340] to-[#FFD60A] font-bold text-sm text-black shadow-[0_4px_16px_rgba(255,159,10,0.4)] transition-all hover:brightness-105"
          >
            <span>Try Again</span>
          </Link>
          <Link
            href="/"
            className="flex h-[42px] items-center justify-center gap-2 rounded-full border border-white/[0.08] bg-white/[0.08] text-sm font-medium text-white/70 hover:bg-white/[0.12] hover:text-white transition-colors"
          >
            <ArrowLeft size={13} />
            <span>Return Home</span>
          </Link>
        </div>
      </motion.div>
    </div>
  )
}
