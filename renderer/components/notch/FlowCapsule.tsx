import React, { useEffect } from 'react'
import { motion } from 'motion/react'
import { Check, X, Mic, Loader2 } from 'lucide-react'
import type { FlowPhase } from '../../../shared/types/flow'

const spring = { type: 'spring' as const, stiffness: 420, damping: 30 }

interface FlowCapsuleProps {
  phase: FlowPhase
  transcript: string
  audioLevel: number
  error?: string | null
  onDone: () => void
  onCancel: () => void
}

export const FlowCapsule: React.FC<FlowCapsuleProps> = ({
  phase,
  transcript,
  audioLevel,
  error,
  onDone,
  onCancel,
}) => {
  // Listen for Esc and Enter keys
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault()
        onCancel()
      } else if (e.key === 'Enter' && (e.ctrlKey || e.metaKey || phase === 'listening')) {
        e.preventDefault()
        onDone()
      }
    }

    window.addEventListener('keydown', handleKeyDown)
    return () => window.removeEventListener('keydown', handleKeyDown)
  }, [onCancel, onDone, phase])

  return (
    <motion.div
      initial={{ opacity: 0, scale: 0.94, y: -6 }}
      animate={{ opacity: 1, scale: 1, y: 0 }}
      exit={{ opacity: 0, scale: 0.94, y: -6 }}
      transition={spring}
      className="relative flex items-center justify-between w-full h-full px-3 py-1 select-none pointer-events-auto"
    >
      {/* Left indicator + Audio Waveform */}
      <div className="flex items-center gap-2 min-w-0">
        {phase === 'listening' ? (
          <div className="flex items-center gap-1">
            <span className="relative flex h-2.5 w-2.5 items-center justify-center">
              <span className="animate-ping absolute inline-flex h-full w-full rounded-full bg-purple-400 opacity-75" />
              <span className="relative inline-flex rounded-full h-2 w-2 bg-purple-500" />
            </span>
            {/* Waveform bars */}
            <div className="flex items-center gap-[2.5px] h-3.5 px-1" aria-hidden>
              {[0.4, 0.8, 1.2, 0.7, 0.9, 0.5].map((multiplier, i) => {
                const height = Math.max(3, Math.min(14, audioLevel * 14 * multiplier))
                return (
                  <motion.span
                    key={i}
                    className="w-[2px] rounded-full bg-gradient-to-t from-purple-500 to-indigo-400"
                    animate={{ height: `${height}px` }}
                    transition={{ duration: 0.08, ease: 'linear' }}
                  />
                )
              })}
            </div>
          </div>
        ) : phase === 'transcribing' ? (
          <div className="flex items-center gap-1.5 text-indigo-400">
            <Loader2 size={13} className="animate-spin" />
          </div>
        ) : phase === 'done' ? (
          <div className="flex items-center gap-1.5 text-emerald-400">
            <div className="h-4 w-4 rounded-full bg-emerald-500/20 flex items-center justify-center border border-emerald-500/40">
              <Check size={10} strokeWidth={3} />
            </div>
          </div>
        ) : (
          <Mic size={13} className="text-white/50" />
        )}

        {/* Phase Text & Live Transcript */}
        <div className="flex items-center gap-2 min-w-0 overflow-hidden">
          <span className="text-[11.5px] font-semibold text-white/90 whitespace-nowrap">
            {phase === 'listening' ? 'Flow Voice' : phase === 'transcribing' ? 'Transcribing…' : phase === 'done' ? 'Pasted!' : 'Dictation'}
          </span>

          <span className="text-[11px] text-white/50 truncate max-w-[280px]">
            {error ? (
              <span className="text-amber-400">{error}</span>
            ) : transcript ? (
              `"${transcript}"`
            ) : phase === 'listening' ? (
              'Speak now… (Ctrl+Shift+Space to finish)'
            ) : (
              ''
            )}
          </span>
        </div>
      </div>

      {/* Right Action Buttons */}
      <div className="flex items-center gap-1 shrink-0 ml-2">
        {phase === 'listening' && (
          <>
            <button
              type="button"
              onClick={onDone}
              title="Finish & Paste (Enter)"
              className="p-1 rounded-full text-emerald-400 hover:bg-emerald-500/20 hover:text-emerald-300 transition-colors cursor-pointer"
            >
              <Check size={13} strokeWidth={2.5} />
            </button>
            <button
              type="button"
              onClick={onCancel}
              title="Cancel (Esc)"
              className="p-1 rounded-full text-white/40 hover:bg-white/10 hover:text-white transition-colors cursor-pointer"
            >
              <X size={13} strokeWidth={2.5} />
            </button>
          </>
        )}
      </div>
    </motion.div>
  )
}
