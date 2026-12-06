import React, { createContext, useContext, useState } from 'react'
import { motion, useReducedMotion } from 'motion/react'
import { body, calmTween } from '../../lib/motion'
import { useFitBox } from './sizeContext'

/** Every card in the glance is this tall; widths vary by what it holds. */
export const TILE = 136
export const TILE_GAP = 10

/**
 * Solid, dark cards, the way widgets sit on a Mac desktop: near-black, a hairline
 * edge, no glass. Thin is the plain card; tinted is a shade lighter, for a card
 * with its own colour under it (the companion).
 */
const solid = (varName: string, fallback: string) => `linear-gradient(var(${varName}, ${fallback}), var(${varName}, ${fallback}))`
const THIN = solid('--card-bg', '#18181a')
const THIN_HOVER = solid('--card-hover', '#212123')
const TINTED = solid('--card-bg-tint', '#1c1c1e')
const TINTED_HOVER = solid('--card-hover-tint', '#252527')

const spring = body

/** True when a card is the only one: a frame around one thing inside the
 *  notch is a box in a box, so the card drops it and becomes the notch. */
export const AloneContext = createContext(false)

interface TileProps {
  width: number
  /** The glance's card height unless said otherwise (the desk's panes are taller). */
  height?: number
  /** A CSS background laid under the frost, for a card that takes colour
   *  from what it shows. */
  glow?: string
  /** The fuller glass, for a card with colour under it. */
  tinted?: boolean
  onClick?: () => void
  label?: string
  className?: string
  /** Off, the card lets its content spill past its edge (a ring wider than the card). */
  clip?: boolean
  children: React.ReactNode
}

/**
 * One surface for everything in the glance. A glossy bot, an album cover and
 * a dotted orb share nothing visually — the identical frame is what makes
 * them read as one set rather than things that happen to be side by side.
 * The width springs, so a card that grows pushes its neighbours smoothly.
 */
export const Tile: React.FC<TileProps> = ({ width: wantedWidth, height: wantedHeight = TILE, glow, tinted, onClick, label, className = '', clip = true, children }) => {
  // A div acting as a button, not a <button>: cards hold text fields, and a
  // Space or Enter typed in a field inside a real button clicks the button.
  const Component = motion.div
  const alone = useContext(AloneContext)
  const calm = useReducedMotion()
  // In the Widgets tab the cell decides the size, whatever the widget asked for.
  const fit = useFitBox()
  const width = fit?.width ?? wantedWidth
  const height = fit?.height ?? wantedHeight
  const [hovered, setHovered] = useState(false)

  const lit = hovered && onClick
  const face = alone ? 'transparent' : [glow, tinted ? (lit ? TINTED_HOVER : TINTED) : lit ? THIN_HOVER : THIN].filter(Boolean).join(', ')

  return (
    <Component
      role={onClick ? 'button' : undefined}
      tabIndex={onClick ? 0 : undefined}
      aria-label={onClick ? label : undefined}
      onKeyDown={
        onClick &&
        ((event: React.KeyboardEvent) => {
          // Only the card's own keys: never a key typed in something inside it.
          if (event.target !== event.currentTarget || (event.key !== 'Enter' && event.key !== ' ')) return
          event.preventDefault()
          onClick()
        })
      }
      onClick={
        onClick &&
        ((event: React.MouseEvent) => {
          event.stopPropagation()
          onClick()
        })
      }
      onMouseEnter={() => setHovered(true)}
      onMouseLeave={() => setHovered(false)}
      whileTap={onClick && !calm ? { scale: 0.97 } : undefined}
      whileHover={onClick && !calm ? { scale: 1.015 } : undefined}
      // Enters the way the Island's pills do: a small rise and settle, then width springs.
      initial={calm ? false : { opacity: 0, scale: 0.94, y: 6 }}
      animate={{ width, opacity: 1, scale: 1, y: 0 }}
      transition={calm ? { ...calmTween, width: calmTween } : { ...spring, opacity: { duration: 0.18 } }}
      className={`squircle shrink-0 ${clip ? 'overflow-hidden' : 'overflow-visible'} rounded-card p-3.5 text-left border border-[var(--card-border,rgba(255,255,255,0.08))] ${alone ? 'relative' : 'frost'}
                  ${onClick ? 'cursor-pointer' : ''} ${className}`}
      style={{ height, background: face, transitionProperty: 'background', transitionDuration: '200ms', transitionTimingFunction: 'ease' }}
    >
      {children}
    </Component>
  )
}

/** The caption every card uses: sentence case and semibold, as a widget's title is. */
export const TileLabel: React.FC<{ children: React.ReactNode; className?: string }> = ({ children, className = '' }) => (
  <span className={`t-caption block !font-semibold !leading-none ${className}`}>
    {children}
  </span>
)
