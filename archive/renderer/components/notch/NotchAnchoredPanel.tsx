import React, { useLayoutEffect, useState } from 'react'
import { AnimatePresence, motion, useReducedMotion } from 'motion/react'
import { calmTween, contentReveal, easeOut } from '../../lib/motion'
import type { DockSide } from './ViewSwitcher'

const MARGIN = 10

export interface AnchorRect {
  top: number
  left: number
  right: number
  bottom: number
  width: number
  height: number
}

/** Fixed panel positioned from an anchor, opened away from notch card content. */
export const NotchAnchoredPanel: React.FC<{
  open: boolean
  onClose: () => void
  anchorRect: AnchorRect | null
  dockSide?: DockSide
  width?: number
  children: React.ReactNode
  /** Accessible name for the dialog surface. */
  label: string
  /** Wider frosted panel anchored under the menu-strip Control Center trigger. */
  variant?: 'default' | 'controlCenter'
}> = ({ open, onClose, anchorRect, dockSide = 'bottom', width = 320, children, label, variant = 'default' }) => {
  const calm = useReducedMotion()
  const reveal = calm ? calmTween : contentReveal
  const frame = (() => {
    if (!open) return null
    const vw = window.innerWidth
    const vh = window.innerHeight
    const panelW = Math.min(variant === 'controlCenter' ? Math.max(width, 360) : width, vw - 24)
    // Until the trigger is measured, anchor top-right so the panel is not stuck invisible.
    if (!anchorRect) {
      return {
        top: variant === 'controlCenter' ? 36 : 40,
        left: Math.max(12, vw - panelW - 12),
        width: panelW,
        maxHeight: variant === 'controlCenter' ? 520 : 400,
        transformOrigin: 'top right',
      }
    }
    let left = anchorRect.right - panelW
    left = Math.max(12, Math.min(left, vw - panelW - 12))

    const spaceBelow = vh - anchorRect.bottom - MARGIN
    const spaceAbove = anchorRect.top - MARGIN
    // Dock under the notch: open downward so home cards stay clear.
    const openDown = dockSide === 'bottom' ? spaceBelow >= 120 || spaceBelow >= spaceAbove : dockSide === 'left' || dockSide === 'right'

    if (openDown) {
      const cap = variant === 'controlCenter' ? 560 : 420
      const maxHeight = Math.max(160, Math.min(cap, spaceBelow - MARGIN))
      return {
        top: anchorRect.bottom + MARGIN,
        left,
        width: panelW,
        maxHeight,
        transformOrigin: 'top right',
      }
    }
    const maxHeight = Math.max(160, Math.min(420, spaceAbove - MARGIN))
    return {
      top: Math.max(MARGIN, anchorRect.top - maxHeight - MARGIN),
      left,
      width: panelW,
      maxHeight,
      transformOrigin: 'bottom right',
    }
  })()

  return (
    <AnimatePresence>
      {open && frame && (
        <>
          <motion.button
            type="button"
            aria-label="Close panel"
            data-notch-part
            className="fixed inset-0 z-[9998] cursor-default bg-black/20"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.12, ease: easeOut }}
            onClick={onClose}
          />
          <motion.aside
            role="dialog"
            aria-label={label}
            data-notch-part
            initial={{
              opacity: 0,
              y: variant === 'controlCenter' ? -10 : dockSide === 'bottom' ? -6 : 6,
              scale: variant === 'controlCenter' ? 0.94 : 0.97,
            }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{
              opacity: 0,
              y: variant === 'controlCenter' ? -6 : dockSide === 'bottom' ? -4 : 4,
              scale: 0.97,
              transition: { duration: 0.14, ease: easeOut },
            }}
            transition={reveal}
            className={`pointer-events-auto fixed z-[9999] flex flex-col overflow-hidden border shadow-[0_28px_80px_-16px_rgba(0,0,0,0.88)] backdrop-blur-2xl ${
              variant === 'controlCenter'
                ? 'rounded-[20px] border-white/[0.18] bg-[rgba(46,46,50,0.72)] shadow-[0_32px_90px_-20px_rgba(0,0,0,0.75),inset_0_1px_0_rgba(255,255,255,0.12)] saturate-150'
                : 'rounded-2xl border-white/[0.1] bg-[#121214]/95'
            }`}
            style={{
              top: frame.top,
              left: frame.left,
              width: frame.width,
              maxHeight: frame.maxHeight,
              transformOrigin: frame.transformOrigin,
            }}
            onClick={(event) => event.stopPropagation()}
          >
            {children}
          </motion.aside>
        </>
      )}
    </AnimatePresence>
  )
}

/** Measure a ref when `open` toggles and on resize. */
export function useAnchorRect(open: boolean, ref: React.RefObject<HTMLElement | null>): AnchorRect | null {
  const [rect, setRect] = useState<AnchorRect | null>(null)

  useLayoutEffect(() => {
    if (!open) {
      setRect(null)
      return
    }
    const measure = () => {
      const el = ref.current
      if (!el) return
      const r = el.getBoundingClientRect()
      setRect({ top: r.top, left: r.left, right: r.right, bottom: r.bottom, width: r.width, height: r.height })
    }
    measure()
    const retry = requestAnimationFrame(measure)
    window.dispatchEvent(new Event('notch:report-bounds'))
    window.addEventListener('resize', measure)
    window.addEventListener('scroll', measure, true)
    const t = window.setInterval(measure, 250)
    return () => {
      cancelAnimationFrame(retry)
      window.removeEventListener('resize', measure)
      window.removeEventListener('scroll', measure, true)
      window.clearInterval(t)
    }
  }, [open, ref])

  return rect
}
