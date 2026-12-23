import React, { useEffect, useState } from 'react'
import { AnimatePresence, motion } from 'motion/react'
import { calmTween, glide, press, textSwap } from '../../lib/motion'

/** The widget's name, in the colour of the app it belongs to. */
export const Title: React.FC<{ color: string; children: React.ReactNode }> = ({ color, children }) => (
  <span className="t-body block min-w-0 truncate text-balance !font-semibold !leading-none" style={{ color }} title={typeof children === 'string' ? children : undefined}>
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
          transition={glide}
        />
      </svg>
      {children}
    </span>
  )
}

/**
 * A number that rolls when it changes, one digit at a time, the way iOS's
 * numeric text transition does: only the digits that changed move.
 */
export const Rolling: React.FC<{ value: string; className?: string; style?: React.CSSProperties }> = ({ value, className = '', style }) => {
  const [mounted, setMounted] = useState(false)
  const [calm, setCalm] = useState(false)
  useEffect(() => setMounted(true), [])
  useEffect(() => {
    const mq = window.matchMedia('(prefers-reduced-motion: reduce)')
    const apply = () => setCalm(mq.matches)
    apply()
    mq.addEventListener('change', apply)
    return () => mq.removeEventListener('change', apply)
  }, [])
  const transition = calm ? calmTween : textSwap
  const characters = [...value]
  return (
    <span className={`inline-flex overflow-hidden tabular-nums ${className}`} style={style} aria-label={value} role="text">
      {characters.map((character, i) => {
        // Slot keyed from the right so length changes (9:59 → 10:00) keep stable columns.
        const fromRight = characters.length - 1 - i
        return (
          <AnimatePresence key={`slot-${fromRight}`} mode="popLayout" initial={false}>
            <motion.span
              key={`${fromRight}-${character}`}
              aria-hidden
              className="inline-block"
              initial={mounted && !calm ? { transform: 'translateY(72%)', opacity: 0 } : false}
              animate={{ transform: 'translateY(0)', opacity: 1 }}
              exit={calm ? { opacity: 0 } : { transform: 'translateY(-72%)', opacity: 0 }}
              transition={transition}
            >
              {character}
            </motion.span>
          </AnimatePresence>
        )
      })}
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

export const spring = press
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
    whileTap={{ scale: 0.96 }}
    transition={spring}
    onClick={(event) => {
      stop(event)
      onPress()
    }}
    style={{ width: size, height: size }}
    className={`grid shrink-0 place-items-center rounded-full text-white transition-[background-color,transform,opacity] duration-150 ease-out disabled:opacity-40 ${
      {
        plain: 'bg-[#3a3a3c] [@media(hover:hover)]:hover:bg-[#48484a]',
        dark: 'bg-[#2c2c2e] [@media(hover:hover)]:hover:bg-[#3a3a3c]',
        blue: 'bg-ios-blue',
        green: 'bg-ios-green text-black',
        orange: 'bg-ios-orange',
        purple: 'bg-ios-purple text-white',
        red: 'bg-ios-red',
      }[tone]
    }`}
  >
    {children}
  </motion.button>
)
