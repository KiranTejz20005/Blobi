export interface Box {
  x: number
  y: number
  width: number
  height: number
}

/**
 * A short string that is the same for the same boxes: positions to a tenth of a
 * pixel, in order. Lets the notch tell main its bounds only when they changed,
 * where a spring settling or a popover moving makes the numbers differ in the
 * sixth decimal place for no reason anyone can see.
 */
export const rectsKey = (rects: readonly Box[]) =>
  rects.map((r) => [r.x, r.y, r.width, r.height].map((n) => Math.round(n * 10) / 10).join(',')).join('|')
