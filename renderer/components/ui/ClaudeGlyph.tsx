import React from 'react'
import { motion, useReducedMotion } from 'motion/react'

/** Claude's own colour: vibrant warm coral. */
export const CLAUDE = '#FF8A65'
/** An agent that needs an answer: high-contrast bright amber. */
export const ASKING = '#FFB800'

/** Ray lengths, as a share of the radius: uneven on purpose, as the mark's are. */
const RAYS = [1, 0.74, 0.92, 0.68, 1, 0.78, 0.94, 0.7, 0.98, 0.76]

/**
 * Claude's burst, alive. Working, it turns slowly and each ray shimmers in turn, as if the
 * light passes round it: thought under way. Asking, it stops turning and the whole burst swells
 * and settles on a held beat, the way a person leans in: attention, not alarm.
 */
export const ClaudeGlyph: React.FC<{ size?: number; state: 'working' | 'asking'; color?: string }> = ({ size = 20, state, color }) => {
  const calm = useReducedMotion()
  const asking = state === 'asking'
  const tint = color ?? (asking ? ASKING : CLAUDE)
  const r = 12
  return (
    <motion.span
      aria-hidden
      className="inline-grid place-items-center"
      style={{ width: size, height: size, filter: `drop-shadow(0 0 5px ${tint}88)` }}
      animate={calm ? undefined : asking ? { scale: [1, 1.16, 1, 1.1, 1] } : { rotate: 360 }}
      transition={asking ? { duration: 1.5, repeat: Infinity, ease: 'easeInOut', times: [0, 0.2, 0.4, 0.6, 1] } : { duration: 8, repeat: Infinity, ease: 'linear' }}
    >
      <svg viewBox="0 0 24 24" width={size} height={size}>
        {RAYS.map((length, i) => (
          <g key={i} transform={`rotate(${(360 / RAYS.length) * i} 12 12)`}>
            <motion.rect
              x={10.9}
              y={12 - r * length}
              width={2.2}
              height={r * length * 0.65}
              rx={1.1}
              fill={tint}
              initial={false}
              animate={calm ? { opacity: 1 } : asking ? { opacity: 1 } : { opacity: [0.85, 1, 0.85] }}
              transition={{ duration: 1.6, repeat: Infinity, ease: 'easeInOut', delay: i * 0.16 }}
            />
          </g>
        ))}
      </svg>
    </motion.span>
  )
}
