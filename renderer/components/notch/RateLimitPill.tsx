import React, { useState, useRef, useEffect } from 'react'
import { motion, AnimatePresence } from 'motion/react'
import { RotateCw, Sparkles, AlertCircle, CheckCircle2 } from 'lucide-react'
import { type ProviderLimits, formatReset, refreshAiLimits } from '../../hooks/useAiLimits'
import { quotaColor, windowName, windowBadge } from '../../../shared/rateLimit'
import { glide, pop, press } from '../../lib/motion'
import { Rolling } from '../ui/widgetParts'

interface RateLimitPillProps {
  limits: ProviderLimits[]
  className?: string
}

export const RateLimitPill: React.FC<RateLimitPillProps> = ({ limits, className = '' }) => {
  const [isOpen, setIsOpen] = useState(false)
  const [refreshing, setRefreshing] = useState(false)
  const leaveTimerRef = useRef<NodeJS.Timeout | null>(null)
  const containerRef = useRef<HTMLDivElement>(null)

  // Find active limits
  const activeProviders = limits.filter((p): p is Extract<ProviderLimits, { limits: any[] }> => 'limits' in p && p.limits.length > 0)
  const errorProviders = limits.filter((p): p is Extract<ProviderLimits, { error: any }> => 'error' in p)

  const primaryLimits = activeProviders[0]?.limits ?? []
  const sessionLimit = primaryLimits.find((l) => l.label === 'SESSION')
  const rollingLimit = primaryLimits.find((l) => l.label !== 'SESSION')

  // Overall highest usage for the pill pulse indicator
  const allUsed = activeProviders.flatMap((p) => p.limits.map((l) => l.used))
  const maxUsed = allUsed.length > 0 ? Math.max(...allUsed) : 0
  const highestColor = quotaColor(maxUsed)

  const handleMouseEnter = () => {
    if (leaveTimerRef.current) {
      clearTimeout(leaveTimerRef.current)
      leaveTimerRef.current = null
    }
    setIsOpen(true)
  }

  const handleMouseLeave = () => {
    leaveTimerRef.current = setTimeout(() => {
      setIsOpen(false)
    }, 280)
  }

  const handleRefresh = async (e: React.MouseEvent) => {
    e.stopPropagation()
    if (refreshing) return
    setRefreshing(true)
    try {
      await Promise.all([refreshAiLimits(), new Promise((r) => setTimeout(r, 650))])
    } finally {
      setRefreshing(false)
    }
  }

  useEffect(() => {
    return () => {
      if (leaveTimerRef.current) clearTimeout(leaveTimerRef.current)
    }
  }, [])

  if (activeProviders.length === 0 && errorProviders.length === 0) {
    return null
  }

  return (
    <div
      ref={containerRef}
      className={`relative inline-flex items-center pointer-events-auto ${className}`}
      onMouseEnter={handleMouseEnter}
      onMouseLeave={handleMouseLeave}
    >
      {/* Pill Capsule Button */}
      <motion.button
        type="button"
        onClick={() => setIsOpen((prev) => !prev)}
        className="group relative flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-white/[0.07] [@media(hover:hover)]:hover:bg-white/[0.14] border border-white/10 backdrop-blur-md transition-[background-color,transform] duration-150 ease-out cursor-pointer select-none"
        whileTap={{ scale: 0.96 }}
        transition={press}
      >
        {/* Pulsing indicator dot */}
        <span className="relative flex h-2 w-2 items-center justify-center">
          <span
            className="animate-ping absolute inline-flex h-full w-full rounded-full opacity-60"
            style={{ backgroundColor: highestColor }}
          />
          <span
            className="relative inline-flex rounded-full h-1.5 w-1.5"
            style={{ backgroundColor: highestColor }}
          />
        </span>

        {/* Capsule Labels */}
        <div className="flex items-center gap-1.5 text-[11px] font-semibold tabular-nums leading-none">
          {sessionLimit ? (
            <span className="flex items-center gap-0.5">
              <span className="text-white/50 text-[10px] font-medium">{windowBadge(sessionLimit.label)}</span>
              <Rolling value={`${Math.round(sessionLimit.used)}%`} style={{ color: quotaColor(sessionLimit.used) }} />
            </span>
          ) : null}

          {sessionLimit && rollingLimit && <span className="text-white/20">·</span>}

          {rollingLimit ? (
            <span className="flex items-center gap-0.5">
              <span className="text-white/50 text-[10px] font-medium">{windowBadge(rollingLimit.label)}</span>
              <Rolling value={`${Math.round(rollingLimit.used)}%`} style={{ color: quotaColor(rollingLimit.used) }} />
            </span>
          ) : null}

          {!sessionLimit && !rollingLimit && (
            <span className="text-white/60 text-[10px]">AI Limits</span>
          )}
        </div>
      </motion.button>

      {/* Floating Apple-grade Frosted Glass Detail Popover */}
      <AnimatePresence>
        {isOpen && (
          <motion.div
            initial={{ opacity: 0, y: 6, scale: 0.96 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 4, scale: 0.97, transition: { duration: 0.12 } }}
            transition={pop}
            style={{ transformOrigin: 'top right' }}
            className="absolute top-full right-0 mt-2 z-50 w-72 rounded-2xl p-3.5 bg-[#121214]/92 backdrop-blur-2xl border border-white/15 shadow-[0_16px_40px_rgba(0,0,0,0.65)] text-left select-none pointer-events-auto"
            onMouseEnter={handleMouseEnter}
            onMouseLeave={handleMouseLeave}
          >
            {/* Header */}
            <div className="flex items-center justify-between pb-2.5 mb-2.5 border-b border-white/[0.08]">
              <div className="flex items-center gap-1.5">
                <Sparkles size={13} className="text-amber-400" />
                <span className="text-[12px] font-semibold text-white/90">Agent Rate Limits & Quotas</span>
              </div>
              <button
                type="button"
                onClick={handleRefresh}
                title="Refresh limits now"
                className="p-1 rounded-full text-white/50 hover:text-white hover:bg-white/10 transition-colors cursor-pointer"
              >
                <RotateCw
                  size={12}
                  className={refreshing ? 'animate-spin text-white' : ''}
                />
              </button>
            </div>

            {/* Providers Breakdown */}
            <div className="flex flex-col gap-3">
              {activeProviders.map((provider) => (
                <div key={provider.name} className="flex flex-col gap-1.5">
                  <div className="flex items-center justify-between text-[11px]">
                    <span className="font-medium text-white/85 flex items-center gap-1">
                      <CheckCircle2 size={11} className="text-emerald-400" />
                      {provider.name}
                    </span>
                    <span className="text-[10px] text-white/40">Active</span>
                  </div>

                  {provider.limits.map((limit) => {
                    const used = Math.round(limit.used)
                    const color = quotaColor(used)
                    const resetText = formatReset(limit.resetsAt)

                    return (
                      <div key={limit.label} className="bg-white/[0.04] rounded-xl p-2 border border-white/[0.06]">
                        <div className="flex items-center justify-between text-[11px] mb-1.5">
                          <span className="text-white/60 text-[10px] font-medium">
                            {windowName(limit.label)}
                          </span>
                          <span className="font-semibold tabular-nums" style={{ color }}>
                            {used}%
                          </span>
                        </div>

                        {/* Progress Bar Track */}
                        <div className="h-1.5 w-full bg-white/[0.08] rounded-full overflow-hidden">
                          <motion.div
                            className="h-full w-full origin-left rounded-full"
                            style={{ backgroundColor: color }}
                            initial={{ scaleX: 0 }}
                            animate={{ scaleX: Math.min(1, Math.max(0.02, used / 100)) }}
                            transition={glide}
                          />
                        </div>

                        {resetText && (
                          <div className="mt-1 text-[9.5px] text-white/40 tabular-nums">
                            {resetText}
                          </div>
                        )}
                      </div>
                    )
                  })}
                </div>
              ))}

              {errorProviders.map((provider) => (
                <div key={provider.name} className="flex items-center justify-between p-2 rounded-xl bg-amber-500/[0.07] border border-amber-500/20 text-[11px]">
                  <span className="text-amber-200/80 flex items-center gap-1.5">
                    <AlertCircle size={12} className="text-amber-400" />
                    {provider.name}
                  </span>
                  <span className="text-[10px] text-amber-300/60 font-medium">
                    {provider.error === 'expired' ? 'Token expired' : 'Rate-limited'}
                  </span>
                </div>
              ))}
            </div>

            {/* Popover Footer Info */}
            <div className="mt-3 pt-2 border-t border-white/[0.06] flex items-center justify-between text-[9.5px] text-white/35">
              <span>Auto-refreshes every 2 min</span>
              <button
                type="button"
                onClick={handleRefresh}
                className="hover:text-white/70 underline underline-offset-2 transition-colors cursor-pointer"
              >
                Sync now
              </button>
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  )
}
