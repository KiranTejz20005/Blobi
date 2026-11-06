import React from 'react'
import { ExternalLink, Github, Heart, Shield } from 'lucide-react'
import { motion } from 'motion/react'

const REPO = 'https://github.com/KiranTejz20005/NotchForYou'

/**
 * About the app — open source, local-first, no account required.
 */
export const AccountPanel: React.FC<{ isStandalone?: boolean }> = ({ isStandalone = false }) => {
  const open = (url: string) => void window.open(url, '_blank', 'noopener,noreferrer')

  return (
    <div className={`flex flex-col gap-5 ${isStandalone ? 'px-1' : ''}`}>
      <motion.div
        initial={{ opacity: 0, y: 6 }}
        animate={{ opacity: 1, y: 0 }}
        className="rounded-2xl border border-white/[0.08] bg-white/[0.04] p-5"
      >
        <div className="flex items-start gap-4">
          <div className="grid h-12 w-12 shrink-0 place-items-center rounded-2xl bg-gradient-to-br from-[#0A84FF] to-[#5E5CE6] text-white shadow-lg shadow-[#0A84FF]/25">
            <span className="text-lg font-bold tracking-tight">B</span>
          </div>
          <div className="min-w-0 flex-1">
            <h2 className="text-[17px] font-semibold text-white">Blobi</h2>
            <p className="mt-1 text-[13px] leading-relaxed text-white/55">
              Dynamic Island for Windows — 100% free and open source. Everything runs on your PC; no account required.
            </p>
          </div>
        </div>
      </motion.div>

      <div className="grid gap-2">
        <button
          type="button"
          onClick={() => open(REPO)}
          className="flex items-center justify-between rounded-xl border border-white/[0.08] bg-white/[0.03] px-4 py-3 text-left transition-colors hover:bg-white/[0.06]"
        >
          <span className="flex items-center gap-3 text-[13px] font-medium text-white">
            <Github size={18} className="text-white/70" />
            Source on GitHub
          </span>
          <ExternalLink size={14} className="text-white/35" />
        </button>
        <div className="flex items-start gap-3 rounded-xl border border-white/[0.06] bg-white/[0.02] px-4 py-3">
          <Shield size={18} className="mt-0.5 shrink-0 text-[#34C759]" />
          <div>
            <p className="text-[13px] font-medium text-white/85">Local-first</p>
            <p className="mt-0.5 text-[12px] leading-relaxed text-white/45">
              Clipboard history, notifications, and settings stay on this device. Nothing is sold or synced to a cloud account for Pro.
            </p>
          </div>
        </div>
        <div className="flex items-start gap-3 rounded-xl border border-white/[0.06] bg-white/[0.02] px-4 py-3">
          <Heart size={18} className="mt-0.5 shrink-0 text-[#FF375F]" />
          <div>
            <p className="text-[13px] font-medium text-white/85">Contributors welcome</p>
            <p className="mt-0.5 text-[12px] leading-relaxed text-white/45">
              Issues and pull requests help shape the notch. Star the repo if Blobi earns a place on your taskbar.
            </p>
          </div>
        </div>
      </div>
    </div>
  )
}
