import React, { useEffect, useState } from 'react'
import { AnimatePresence, motion } from 'motion/react'

/** The widget's name, in the colour of the app it belongs to. */
export const Title: React.FC<{ color: string; children: React.ReactNode }> = ({ color, children }) => (
  <span className="block truncate text-[13px] font-semibold leading-none" style={{ color }}>
    {children}
  </span>
)

/** A ring that fills on arrival and glides between readings, children in its middle. */
export const Ring: React.FC<{ size: number; share: number; color: string; stroke?: number; children?: React.ReactNode }> = ({ size, share, color, stroke: wanted, children }) => {
  const stroke = wanted ?? Math.max(4, size * 0.1)
  const r = (size - stroke) / 2
  const length = 2 * Math.PI * r
  return (
    <span className="relative grid shrink-0 place-items-center" style={{ width: size, height: size }}>
      <svg viewBox={`0 0 ${size} ${size}`} width={size} height={size} className="absolute inset-0 -rotate-90" aria-hidden>
        <circle cx={size / 2} cy={size / 2} r={r} fill="none" stroke="rgba(255,255,255,0.14)" strokeWidth={stroke} />
        <motion.circle
          cx={size / 2}
          cy={size / 2}
          r={r}
          fill="none"
          stroke={color}
          strokeWidth={stroke}
          strokeLinecap="round"
          strokeDasharray={length}
          initial={{ strokeDashoffset: length }}
          animate={{ strokeDashoffset: length * (1 - Math.min(1, Math.max(0, share))) }}
          transition={{ type: 'spring', stiffness: 90, damping: 18 }}
        />
      </svg>
      {children}
    </span>
  )
}

const digit = { type: 'spring' as const, stiffness: 420, damping: 30 }

/**
 * A number that rolls when it changes, one digit at a time, the way iOS's
 * numeric text transition does: only the digits that changed move.
 */
export const Rolling: React.FC<{ value: string; className?: string; style?: React.CSSProperties }> = ({ value, className = '', style }) => {
  const [mounted, setMounted] = useState(false)
  useEffect(() => setMounted(true), [])
  const characters = [...value]
  return (
    <span className={`inline-flex overflow-hidden tabular-nums ${className}`} style={style} aria-label={value} role="text">
      {characters.map((character, i) => (
        // Keyed from the right, so 99 → 100 slides the new digit in on the left.
        <AnimatePresence key={characters.length - i} mode="popLayout" initial={false}>
          <motion.span
            key={character}
            aria-hidden
            className="inline-block"
            initial={mounted ? { y: '70%', opacity: 0 } : false}
            animate={{ y: 0, opacity: 1 }}
            exit={{ y: '-70%', opacity: 0 }}
            transition={digit}
          >
            {character}
          </motion.span>
        </AnimatePresence>
      ))}
    </span>
  )
}

const HEART = 'M12 21s-7.5-4.7-10-9.3C.4 8.6 2 5 5.5 5c2.2 0 3.7 1.2 4.5 2.6l2 2.4 2-2.4C14.8 6.2 16.3 5 18.5 5 22 5 23.6 8.6 22 11.7 19.5 16.3 12 21 12 21z'
const CONFETTI = ['#FF453A', '#FF9F0A', '#FFD60A', '#30D158', '#40C8E0', '#BF5AF2']

/**
 * A short burst from the middle of its parent: hearts for a pet, confetti for
 * everything being done. Fire it by changing `shot`; it cleans up after itself.
 */
export const Burst: React.FC<{ shot: number; kind: 'hearts' | 'confetti'; color?: string }> = ({ shot, kind, color = '#FF375F' }) => {
  const [live, setLive] = useState(0)
  useEffect(() => {
    if (!shot) return
    setLive(shot)
    const done = setTimeout(() => setLive(0), 1400)
    return () => clearTimeout(done)
  }, [shot])
  if (!live) return null
  const count = kind === 'hearts' ? 6 : 18
  return (
    <span key={live} aria-hidden className="pointer-events-none absolute left-1/2 top-1/2 z-30">
      {Array.from({ length: count }, (_, i) => {
        // Fixed by index, so a re-render mid-flight cannot make a piece jump.
        const angle = kind === 'hearts' ? -Math.PI / 2 + ((i - (count - 1) / 2) / count) * 1.9 : (i / count) * Math.PI * 2 + (i % 3) * 0.2
        const reach = kind === 'hearts' ? 34 + (i % 3) * 8 : 42 + (i % 4) * 12
        return (
          <motion.span
            key={i}
            className="absolute"
            initial={{ x: 0, y: 0, scale: 0.3, opacity: 1, rotate: 0 }}
            animate={{
              x: Math.cos(angle) * reach,
              y: Math.sin(angle) * reach + (kind === 'confetti' ? 22 : -4),
              scale: 1,
              opacity: 0,
              rotate: kind === 'confetti' ? (i % 2 ? 220 : -220) : 0,
            }}
            transition={{ duration: 1.1 + (i % 3) * 0.1, ease: [0.16, 0.8, 0.4, 1] }}
          >
            {kind === 'hearts' ? (
              <svg viewBox="0 0 24 24" width={11} height={11} fill={color}>
                <path d={HEART} />
              </svg>
            ) : (
              <span className="block h-[6px] w-[4px] rounded-[1px]" style={{ background: CONFETTI[i % CONFETTI.length] }} />
            )}
          </motion.span>
        )
      })}
    </span>
  )
}

export const spring = { type: 'spring' as const, stiffness: 420, damping: 32 }
export const stop = (event: React.SyntheticEvent) => event.stopPropagation()

/** The system media keys, and the few Windows actions the widgets may ask for. */
export const mediaKey = (id: string) => void window.bridge?.invoke('media:key', id)
export const control = (id: string) => void window.bridge?.invoke('system:control', id)

/** A round button that gives under the finger, as the Control Center's do. */
export const Round: React.FC<{
  label: string
  size?: number
  tone?: 'plain' | 'blue' | 'green' | 'orange' | 'purple' | 'red' | 'dark'
  disabled?: boolean
  onPress: () => void
  children: React.ReactNode
}> = ({ label, size = 34, tone = 'plain', disabled, onPress, children }) => (
  <motion.button
    type="button"
    aria-label={label}
    title={label}
    disabled={disabled}
    whileTap={{ scale: 0.88 }}
    transition={spring}
    onClick={(event) => {
      stop(event)
      onPress()
    }}
    style={{ width: size, height: size }}
    className={`grid shrink-0 place-items-center rounded-full text-white transition-colors disabled:opacity-40 ${
      {
        plain: 'bg-[#3a3a3c] hover:bg-[#48484a]',
        dark: 'bg-[#2c2c2e] hover:bg-[#3a3a3c]',
        blue: 'bg-ios-blue',
        green: 'bg-ios-green',
        orange: 'bg-ios-orange',
        purple: 'bg-[#C644FC]/25 text-[#C644FC]',
        red: 'bg-ios-red',
      }[tone]
    }`}
  >
    {children}
  </motion.button>
)
