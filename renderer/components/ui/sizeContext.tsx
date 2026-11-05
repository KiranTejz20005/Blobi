import { createContext, useContext } from 'react'
import { SIZE_DIMS, span, type SizeKey } from '../../lib/widgets'

/**
 * The size a widget is being drawn at. `fit` is set where the widget sits in a
 * grid cell of that size (the Widgets tab): its Tile then fills the whole cell.
 * Without it (Home cards) a widget keeps the width and height it always had.
 */
export interface WidgetBox {
  size: SizeKey
  fit: boolean
}

export const SizeContext = createContext<WidgetBox | null>(null)

/** The size this widget is drawn at, so it can lay itself out for it. */
export const useWidgetSize = (fallback: SizeKey): SizeKey => useContext(SizeContext)?.size ?? fallback

/** The cell's pixels, when the widget is told to fill it. */
export const useFitBox = (): { width: number; height: number } | null => {
  const box = useContext(SizeContext)
  if (!box?.fit) return null
  const { w, h } = SIZE_DIMS[box.size]
  return { width: span(w), height: span(h) }
}
