import React, { useEffect, useState } from 'react'
import { AnimatePresence, motion, useReducedMotion } from 'motion/react'
import { Moon, SlidersHorizontal, Sun, Volume1, Volume2, VolumeX, X } from 'lucide-react'
import { calmTween, contentReveal, easeOut } from '../../lib/motion'
import { Rolling } from '../ui/widgetParts'
import { AppleSlider } from '../ui/AppleSlider'

interface VolumeState {
  level: number
  muted: boolean
}

interface ControlCenterPanelProps {
  open: boolean
  onClose: () => void
}

/**
 * Volume and brightness sliders with live percentage readouts. Best-effort on
 * Windows: brightness needs a laptop panel; external monitors are not supported.
 */
export const ControlCenterPanel: React.FC<ControlCenterPanelProps> = ({ open, onClose }) => {
  const calm = useReducedMotion()
  const [volume, setVolume] = useState<VolumeState | null>(null)
  const [brightness, setBrightness] = useState<number | null>(null)
  const [volDrag, setVolDrag] = useState<number | null>(null)
  const [brightDrag, setBrightDrag] = useState<number | null>(null)

  const volLevel = volDrag ?? volume?.level ?? 0
  const brightLevel = brightDrag ?? brightness ?? 0

  useEffect(() => {
    if (!open) return
    let live = true
    const read = async () => {
      const [vol, bright] = await Promise.all([
        window.bridge?.invoke<VolumeState | null>('volume:get').catch(() => null),
        window.bridge?.invoke<number | null>('brightness:get').catch(() => null),
      ])
      if (!live) return
      if (vol) setVolume(vol)
      setBrightness(typeof bright === 'number' ? bright : null)
    }
    void read()
    const timer = setInterval(read, 2000)
    return () => {
      live = false
      clearInterval(timer)
    }
  }, [open])

  const volIcon =
    volume?.muted || volLevel === 0 ? (
      <VolumeX size={16} className="text-white/55" />
    ) : volLevel < 0.35 ? (
      <Volume1 size={16} className="text-white/55" />
    ) : (
      <Volume2 size={16} className="text-white/55" />
    )

  return (
    <AnimatePresence>
      {open && (
        <>
          <motion.button
            type="button"
            aria-label="Close control center"
            data-notch-part
            className="fixed inset-0 z-[60] cursor-default bg-transparent"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            onClick={onClose}
          />
          <motion.aside
            role="dialog"
            aria-label="Control center"
            data-notch-part
            initial={calm ? { opacity: 0 } : { opacity: 0, y: 8, scale: 0.96 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={calm ? { opacity: 0, transition: calmTween } : { opacity: 0, y: 6, scale: 0.97, transition: { duration: 0.12, ease: easeOut } }}
            transition={calm ? calmTween : contentReveal}
            className="pointer-events-auto absolute bottom-full right-0 z-[70] mb-2 w-[min(300px,calc(100vw-24px))] overflow-hidden rounded-2xl border border-[color:var(--card-border)] bg-[color:var(--card-bg)]/95 p-4 shadow-[0_24px_64px_-12px_rgba(0,0,0,0.85)] backdrop-blur-xl"
            onClick={(event) => event.stopPropagation()}
          >
            <div className="mb-3 flex items-center justify-between">
              <span className="flex items-center gap-2 text-[13px] font-semibold text-white">
                <SlidersHorizontal size={15} className="text-white/60" />
                Control Center
              </span>
              <button type="button" aria-label="Close" onClick={onClose} className="grid h-7 w-7 place-items-center rounded-lg text-white/45 hover:bg-white/[0.06] hover:text-white/80">
                <X size={14} />
              </button>
            </div>

            <div className="flex flex-col gap-4">
              <div>
                <div className="mb-2 flex items-center justify-between">
                  <span className="flex items-center gap-2 text-[12px] font-medium text-white/70">
                    {volIcon}
                    Volume
                  </span>
                  <Rolling value={`${Math.round(volLevel * 100)}%`} className="text-[12px] font-semibold tabular-nums text-white/80" />
                </div>
                <AppleSlider
                  value={volLevel}
                  disabled={!volume}
                  ariaLabel="Volume"
                  onChange={(v) => setVolDrag(v)}
                  onCommit={(v) => {
                    void window.bridge?.invoke('volume:set', v).then((next) => {
                      if (next) setVolume(next as VolumeState)
                      setVolDrag(null)
                    })
                  }}
                />
              </div>

              <div>
                <div className="mb-2 flex items-center justify-between">
                  <span className="flex items-center gap-2 text-[12px] font-medium text-white/70">
                    <Sun size={16} className="text-white/55" />
                    Brightness
                  </span>
                  {brightness != null ? (
                    <Rolling value={`${Math.round(brightLevel * 100)}%`} className="text-[12px] font-semibold tabular-nums text-white/80" />
                  ) : (
                    <span className="text-[11px] text-white/35">Not available</span>
                  )}
                </div>
                <AppleSlider
                  value={brightLevel}
                  disabled={brightness == null}
                  ariaLabel="Brightness"
                  onChange={(v) => setBrightDrag(v)}
                  onCommit={(v) => {
                    void window.bridge?.invoke('brightness:set', v).then((next) => {
                      if (typeof next === 'number') setBrightness(next)
                      setBrightDrag(null)
                    })
                  }}
                />
              </div>

              <button
                type="button"
                onClick={() => void window.bridge?.invoke('system:control', 'focus')}
                className="flex items-center justify-center gap-2 rounded-xl border border-white/[0.08] bg-white/[0.04] py-2.5 text-[12px] font-semibold text-white/75 transition-colors hover:bg-white/[0.08]"
              >
                <Moon size={14} />
                Focus assist settings
              </button>
            </div>
          </motion.aside>
        </>
      )}
    </AnimatePresence>
  )
}
