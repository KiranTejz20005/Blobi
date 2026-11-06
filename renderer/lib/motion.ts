/**
 * The notch's motion language, in one place. Every pill, card and control
 * draws its springs from here so the whole app moves with one voice: a snappy
 * body, a livelier pop for small glyphs, a slow glide for readings.
 */

/** The pill's own body: the notch resizing, a card growing. Snappy, barely overshoots. */
export const body = { type: 'spring' as const, stiffness: 400, damping: 32 }

/** Small glyphs and labels arriving: a little overshoot, the Island's pop. */
export const pop = { type: 'spring' as const, stiffness: 480, damping: 26 }

/** A reading settling on a new value: a bar, a ring. Slow enough to see. */
export const glide = { type: 'spring' as const, stiffness: 160, damping: 24 }

/** A press: fast and stiff, so it feels pushed rather than animated. */
export const press = { type: 'spring' as const, stiffness: 600, damping: 32 }

/** Apple Dynamic Island fluid morph: natural mass with organic liquid feel. */
export const fluid = { type: 'spring' as const, stiffness: 380, damping: 30, mass: 0.8 }

/**
 * The notch shell and everything that travels with it (dock, tray, radius, bar).
 * Critically damped (ratio ~0.95): a resize should settle, not wobble.
 */
export const notch = { type: 'spring' as const, stiffness: 400, damping: 38 }

/**
 * Same spring, under-damped (ratio ~0.65, about 7% overshoot: visible, not
 * wobbly). Used only when the pointer left with momentum, a flick away:
 * overshoot belongs to gestures that carried speed.
 */
export const notchMomentum = { type: 'spring' as const, stiffness: 400, damping: 26 }

/**
 * A surface hanging off the notch leaving: it retraces its entry path but snaps
 * (system response), and stops taking the pointer at once. Faster than it came.
 */
export const dockExit = {
  opacity: { duration: 0.1, ease: [0.23, 1, 0.32, 1] as const },
  default: { duration: 0.16, ease: [0.23, 1, 0.32, 1] as const },
}

/** Reduced motion: the shell still changes size, but as a short, even tween, with no spring and no overshoot. */
export const calmTween = { duration: 0.15, ease: [0.23, 1, 0.32, 1] as const }

/** A keyboard action (the shortcut, Esc) lands at once: it is repeated hundreds of times a day, and animation only slows it. */
export const instant = { duration: 0 }

/** Pointer speed (px/ms) above which leaving counts as a flick. */
export const FLICK_SPEED = 1.2

/** Where a surface hanging off the notch starts and returns to: the edge it grew from. */
export const dockOffset = (side: 'left' | 'right' | 'bottom') =>
  side === 'bottom' ? { y: -10 } : { x: side === 'right' ? -10 : 10 }

/** How a slot enters from the edge it belongs to. */
export const fromEdge = (side: 'left' | 'right', travel = 10) => ({
  initial: { opacity: 0, scale: 0.92, x: side === 'left' ? -travel : travel },
  animate: { opacity: 1, scale: 1, x: 0 },
})

/** Stagger for a row of cards or items entering together. */
export const stagger = (index: number, step = 0.035) => index * step

/** Strong ease-out for opacity-only exits (Island banner dismiss). */
export const easeOut = [0.23, 1, 0.32, 1] as const

/**
 * Short label or digit swap: critically damped, under 300ms perceived settle.
 * Maps to Apple's response ~0.28s, damping 1.0.
 */
export const textSwap = { type: 'spring' as const, bounce: 0, duration: 0.28 }

/** Glyphs and icons swapping in place (play/pause, phase pills). */
export const glyphSwap = { type: 'spring' as const, bounce: 0, duration: 0.22 }

/** Content under the notch shell: arrives just after the morph begins. */
export const contentReveal = { type: 'spring' as const, bounce: 0, duration: 0.32 }

/** Dock / tray circles: slight delay so the shell leads, attachments follow. */
export const dockEnter = (delay = 0.04) => ({ ...notch, delay })

/** Collapsed bar slots: no width animation — opacity + small horizontal slide only. */
export const barSlot = (calm: boolean) => ({
  initial: calm ? { opacity: 0 } : { opacity: 0, transform: 'translateX(-8px)' },
  animate: { opacity: 1, transform: 'translateX(0)' },
  exit: calm ? { opacity: 0 } : { opacity: 0, transform: 'translateX(-8px)' },
  transition: calm ? calmTween : pop,
})
