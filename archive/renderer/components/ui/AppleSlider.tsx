import React, { useRef, useState } from 'react'
import { motion } from 'motion/react'

interface AppleSliderProps {
  value: number // 0 to 1
  onChange: (value: number) => void
  onCommit?: (value: number) => void
  disabled?: boolean
  icon?: React.ReactNode
  ariaLabel: string
  className?: string
}

/**
 * An Apple Control Center capsule slider.
 * Features a thick tactile pill track, continuous progress fill,
 * embedded icon, and smooth scrubbing.
 */
export const AppleSlider: React.FC<AppleSliderProps> = ({
  value,
  onChange,
  onCommit,
  disabled = false,
  icon,
  ariaLabel,
  className = '',
}) => {
  const trackRef = useRef<HTMLDivElement>(null)
  const [dragging, setDragging] = useState(false)

  const compute = (clientX: number) => {
    if (!trackRef.current) return value
    const rect = trackRef.current.getBoundingClientRect()
    const x = Math.max(0, Math.min(rect.width, clientX - rect.left))
    return Math.max(0, Math.min(1, x / rect.width))
  }

  const handlePointerDown = (e: React.PointerEvent) => {
    if (disabled) return
    e.preventDefault()
    e.stopPropagation()
    trackRef.current?.setPointerCapture(e.pointerId)
    setDragging(true)
    const next = compute(e.clientX)
    onChange(next)
  }

  const handlePointerMove = (e: React.PointerEvent) => {
    if (!dragging || disabled) return
    e.preventDefault()
    e.stopPropagation()
    const next = compute(e.clientX)
    onChange(next)
  }

  const handlePointerUp = (e: React.PointerEvent) => {
    if (!dragging) return
    e.preventDefault()
    e.stopPropagation()
    setDragging(false)
    trackRef.current?.releasePointerCapture(e.pointerId)
    const next = compute(e.clientX)
    onCommit?.(next)
  }

  const pct = Math.round(value * 100)

  return (
    <div
      ref={trackRef}
      role="slider"
      aria-label={ariaLabel}
      aria-valuenow={pct}
      aria-valuemin={0}
      aria-valuemax={100}
      tabIndex={disabled ? -1 : 0}
      onPointerDown={handlePointerDown}
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerUp}
      onPointerCancel={handlePointerUp}
      onKeyDown={(e) => {
        if (disabled) return
        if (e.key === 'ArrowRight' || e.key === 'ArrowUp') {
          e.preventDefault()
          const next = Math.min(1, value + 0.05)
          onChange(next)
          onCommit?.(next)
        } else if (e.key === 'ArrowLeft' || e.key === 'ArrowDown') {
          e.preventDefault()
          const next = Math.max(0, value - 0.05)
          onChange(next)
          onCommit?.(next)
        }
      }}
      className={`group relative h-[22px] min-w-0 flex-1 select-none overflow-hidden rounded-full bg-white/[0.12] border border-white/[0.08] shadow-inner transition-opacity ${
        disabled ? 'opacity-40 cursor-not-allowed' : 'cursor-pointer active:scale-[0.99]'
      } ${className}`}
    >
      {/* Fill track */}
      <motion.div
        className="absolute inset-y-0 left-0 rounded-full bg-white shadow-sm"
        animate={{ width: `${pct}%` }}
        transition={{
          type: 'spring',
          stiffness: dragging ? 1000 : 450,
          damping: dragging ? 50 : 35,
        }}
      />

      {/* Embedded icon (left-aligned) */}
      {icon && (
        <span
          className={`pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 transition-colors ${
            pct > 12 ? 'text-black' : 'text-white/60'
          }`}
        >
          {icon}
        </span>
      )}
    </div>
  )
}

