/**
 * The notch's motion language, in one place. Every pill, card and control
 * draws its springs from here so the whole app moves with one voice: a snappy
 * body, a livelier pop for small glyphs, a slow glide for readings.
 */

/** The pill's own body: the notch resizing, a card growing. Barely overshoots. */
export const body = { type: 'spring' as const, stiffness: 400, damping: 30 }

/** Small glyphs and labels arriving: a little overshoot, the Island's pop. */
export const pop = { type: 'spring' as const, stiffness: 520, damping: 22 }

/** A reading settling on a new value: a bar, a ring. Slow enough to see. */
export const glide = { type: 'spring' as const, stiffness: 140, damping: 22 }

/** A press: fast and stiff, so it feels pushed rather than animated. */
export const press = { type: 'spring' as const, stiffness: 600, damping: 32 }

/** How a slot enters from the edge it belongs to. */
export const fromEdge = (side: 'left' | 'right', travel = 14) => ({
  initial: { opacity: 0, scale: 0.6, x: side === 'left' ? -travel : travel },
  animate: { opacity: 1, scale: 1, x: 0 },
})

/** Stagger for a row of cards or items entering together. */
export const stagger = (index: number, step = 0.035) => index * step
