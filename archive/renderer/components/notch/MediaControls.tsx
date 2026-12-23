import React from 'react'
import { AnimatePresence, motion, useReducedMotion } from 'motion/react'
import { Pause, Play, SkipBack, SkipForward } from 'lucide-react'
import { easeOut, press } from '../../lib/motion'

/** Filled, not stroked: at this size a stroked play triangle reads as a wire. */
const glyph = { fill: 'currentColor', strokeWidth: 0 } as const

interface ControlButtonProps {
  label: string
  /** The main control: a filled disc rather than a bare glyph. */
  solid?: boolean
  onClick?: () => void
  children: React.ReactNode
}

const ControlButton: React.FC<ControlButtonProps> = ({ label, solid, onClick, children }) => {
  const calm = useReducedMotion()
  return (
    <motion.button
      type="button"
      aria-label={label}
      onClick={(event) => {
        event.stopPropagation()
        onClick?.()
      }}
      whileTap={calm ? undefined : { scale: 0.96 }}
      transition={press}
      className={`grid place-items-center rounded-full transition-colors ${
        solid ? 'w-10 h-10 bg-white text-black hover:bg-white/90' : 'w-9 h-9 text-white/60 hover:text-white'
      } focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-2`}
    >
      {children}
    </motion.button>
  )
}

interface MediaControlsProps {
  isPlaying: boolean
  onPrevious?: () => void
  onPlayPause?: () => void
  onNext?: () => void
}

export const MediaControls: React.FC<MediaControlsProps> = ({
  isPlaying,
  onPrevious,
  onPlayPause,
  onNext,
}) => {
  const calm = useReducedMotion()
  return (
    <div className="flex items-center gap-0.5">
      <ControlButton label="Previous track" onClick={onPrevious}>
        <SkipBack size={17} {...glyph} />
      </ControlButton>

      <ControlButton label={isPlaying ? 'Pause' : 'Play'} solid onClick={onPlayPause}>
        {calm ? (
          isPlaying ? (
            <Pause size={19} {...glyph} />
          ) : (
            <Play size={19} {...glyph} className="translate-x-[1px]" />
          )
        ) : (
          <AnimatePresence mode="popLayout" initial={false}>
            <motion.span
              key={isPlaying ? 'pause' : 'play'}
              initial={{ opacity: 0 }}
              animate={{ opacity: 1 }}
              exit={{ opacity: 0 }}
              transition={{ duration: 0.12, ease: easeOut }}
              className="grid place-items-center"
            >
              {isPlaying ? (
                <Pause size={19} {...glyph} />
              ) : (
                <Play size={19} {...glyph} className="translate-x-[1px]" />
              )}
            </motion.span>
          </AnimatePresence>
        )}
      </ControlButton>

      <ControlButton label="Next track" onClick={onNext}>
        <SkipForward size={17} {...glyph} />
      </ControlButton>
    </div>
  )
}
