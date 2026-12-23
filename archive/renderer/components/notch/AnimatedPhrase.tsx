import React from 'react'
import { AnimatePresence, motion, useReducedMotion } from 'motion/react'
import { calmTween, textSwap } from '../../lib/motion'

/**
 * One line of text that crossfades and rolls vertically when its content
 * changes — the Island's compact label swap, not a hard cut.
 */
export const AnimatedPhrase: React.FC<{
  phrase: string
  className?: string
  style?: React.CSSProperties
  /** Screen-reader label when phrase differs from visible truncation. */
  'aria-label'?: string
}> = ({ phrase, className = '', style, 'aria-label': ariaLabel }) => {
  const calm = useReducedMotion()
  const transition = calm ? calmTween : textSwap

  return (
    <span className={`relative inline-flex min-w-0 overflow-hidden ${className}`} style={style} aria-label={ariaLabel ?? phrase}>
      <AnimatePresence mode="wait" initial={false}>
        <motion.span
          key={phrase}
          className="inline-block max-w-full truncate"
          initial={calm ? { opacity: 0 } : { opacity: 0, transform: 'translateY(72%)' }}
          animate={{ opacity: 1, transform: 'translateY(0)' }}
          exit={calm ? { opacity: 0 } : { opacity: 0, transform: 'translateY(-72%)' }}
          transition={transition}
        >
          {phrase}
        </motion.span>
      </AnimatePresence>
    </span>
  )
}
