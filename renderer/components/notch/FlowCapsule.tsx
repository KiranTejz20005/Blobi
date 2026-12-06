import React, { useEffect } from 'react'
import { AnimatePresence, motion, useReducedMotion } from 'motion/react'
import { Check, X, Mic, Loader2 } from 'lucide-react'
import type { FlowPhase } from '../../../shared/types/flow'
import { AnimatedPhrase } from './AnimatedPhrase'
import { calmTween, contentReveal, glyphSwap, press, textSwap } from '../../lib/motion'

interface FlowCapsuleProps {
  phase: FlowPhase
  transcript: string
  audioLevel: number
  error?: string | null
  onDone: () => void
  onCancel: () => void
}

const phaseLabel = (phase: FlowPhase) =>
  phase === 'listening' ? 'Flow Voice' : phase === 'transcribing' ? 'Transcribing…' : phase === 'done' ? 'Pasted!' : 'Dictation'

const phaseHint = (phase: FlowPhase, transcript: string, error?: string | null) => {
  if (error) return error
  if (transcript) return `"${transcript}"`
  if (phase === 'listening') return 'Speak now… (Ctrl+Shift+Space to finish)'
  return ''
}

export const FlowCapsule: React.FC<FlowCapsuleProps> = ({
  phase,
  transcript,
  audioLevel,
  error,
  onDone,
  onCancel,
}) => {
  const calm = useReducedMotion()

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

  const label = phaseLabel(phase)
  const hint = phaseHint(phase, transcript, error)

  return (
    <motion.div
      initial={{ opacity: 0, y: -6, scale: 0.94 }}
      animate={{ opacity: 1, y: 0, scale: 1 }}
      exit={{ opacity: 0, y: -4, scale: 0.96, transition: { duration: 0.12 } }}
      transition={contentReveal}
      className="relative flex h-full w-full select-none items-center justify-between px-3 py-1 pointer-events-auto"
    >
      <div className="flex min-w-0 items-center gap-2">
        <AnimatePresence mode="wait" initial={false}>
          <motion.div
            key={phase}
            initial={calm ? { opacity: 0 } : { opacity: 0, scale: 0.88 }}
            animate={{ opacity: 1, scale: 1 }}
            exit={calm ? { opacity: 0 } : { opacity: 0, scale: 0.92 }}
            transition={glyphSwap}
            className="flex shrink-0 items-center"
          >
            {phase === 'listening' ? (
              <div className="flex items-center gap-1">
                <span className="relative flex h-2.5 w-2.5 items-center justify-center">
                  {!calm && (
                    <motion.span
                      className="absolute inline-flex h-full w-full rounded-full bg-purple-400/70"
                      animate={{ scale: [1, 1.55], opacity: [0.55, 0] }}
                      transition={{ duration: 1.2, repeat: Infinity, ease: 'easeOut' }}
                    />
                  )}
                  <span className="relative inline-flex h-2 w-2 rounded-full bg-purple-500" />
                </span>
                <div className="flex h-3.5 items-center gap-[2.5px] px-1" aria-hidden>
                  {[0.4, 0.8, 1.2, 0.7, 0.9, 0.5].map((multiplier, i) => {
                    const level = Math.max(0.22, Math.min(1, (audioLevel * multiplier) / 1.2))
                    return (
                      <motion.span
                        key={i}
                        className="h-[14px] w-[2px] origin-bottom rounded-full bg-gradient-to-t from-purple-500 to-indigo-400"
                        animate={{ transform: `scaleY(${level})` }}
                        transition={{ duration: 0.07, ease: 'linear' }}
                      />
                    )
                  })}
                </div>
              </div>
            ) : phase === 'transcribing' ? (
              <Loader2 size={13} className="animate-spin text-indigo-400" />
            ) : phase === 'done' ? (
              <motion.div
                initial={calm ? false : { scale: 0.85, opacity: 0 }}
                animate={{ scale: 1, opacity: 1 }}
                transition={glyphSwap}
                className="flex h-4 w-4 items-center justify-center rounded-full border border-emerald-500/40 bg-emerald-500/20"
              >
                <Check size={10} strokeWidth={3} className="text-emerald-400" />
              </motion.div>
            ) : (
              <Mic size={13} className="text-white/50" />
            )}
          </motion.div>
        </AnimatePresence>

        <div className="flex min-w-0 items-center gap-2 overflow-hidden">
          <AnimatedPhrase phrase={label} className="whitespace-nowrap text-[11.5px] font-semibold text-white/90" />
          {hint ? (
            <AnimatedPhrase
              phrase={hint}
              className={`max-w-[280px] truncate text-[11px] ${error ? 'text-amber-400' : 'text-white/50'}`}
            />
          ) : null}
        </div>
      </div>

      <div className="ml-2 flex shrink-0 items-center gap-1">
        <AnimatePresence initial={false}>
          {phase === 'listening' && (
            <motion.div
              key="actions"
              initial={{ opacity: 0, transform: 'translateX(6px)' }}
              animate={{ opacity: 1, transform: 'translateX(0)' }}
              exit={{ opacity: 0, transform: 'translateX(6px)' }}
              transition={calm ? calmTween : textSwap}
              className="flex items-center gap-1"
            >
              <motion.button
                type="button"
                onClick={onDone}
                title="Finish & Paste (Enter)"
                whileTap={{ scale: 0.96 }}
                transition={press}
                className="cursor-pointer rounded-full p-1 text-emerald-400 transition-[background-color,color,transform] duration-150 ease-out [@media(hover:hover)]:hover:bg-emerald-500/20 [@media(hover:hover)]:hover:text-emerald-300"
              >
                <Check size={13} strokeWidth={2.5} />
              </motion.button>
              <motion.button
                type="button"
                onClick={onCancel}
                title="Cancel (Esc)"
                whileTap={{ scale: 0.96 }}
                transition={press}
                className="cursor-pointer rounded-full p-1 text-white/40 transition-[background-color,color,transform] duration-150 ease-out [@media(hover:hover)]:hover:bg-white/10 [@media(hover:hover)]:hover:text-white"
              >
                <X size={13} strokeWidth={2.5} />
              </motion.button>
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    </motion.div>
  )
}
