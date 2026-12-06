import React, { useEffect, useRef, useState } from 'react'
import { AnimatePresence, motion, useReducedMotion } from 'motion/react'
import { body, stagger } from '../../lib/motion'
import { AloneContext, TILE } from '../ui/tile'
import { CHROME_X, CHROME_Y } from '../notch/NotchChassis'
import { GAP, SIZE_DIMS, SIZE_NAMES, UNIT, WIDGETS, isSmallWidget, sizeFor, sizesOf, span, widgetLabel, widgetSize, type SizeKey, type WidgetId, type WidgetSizes } from '../../lib/widgets'
import { Widget, type WidgetData } from './DeviceWidgets'

/** The widest the view gets, in units (five small widgets); and the tallest, past which it scrolls. */
const MAX_COLUMNS = 10
const MAX_ROWS = 4

const area = (ids: WidgetId[], sizes?: WidgetSizes) => ids.reduce((sum, id) => sum + widgetSize(id, sizes).w * widgetSize(id, sizes).h, 0)

/** Columns for the widgets on: as wide as the widest needs, and wide enough that they
 *  fit in four rows of units, no wider than five small widgets. */
const columnsFor = (ids: WidgetId[], sizes?: WidgetSizes) => Math.min(MAX_COLUMNS, Math.max(2, ...ids.map((id) => widgetSize(id, sizes).w), Math.ceil(area(ids, sizes) / MAX_ROWS)))

/** Exactly as big as what is switched on, the way the glance is. */
export const widgetsSize = (ids: WidgetId[], sizes?: WidgetSizes) => {
  if (!ids.length) return { width: 320, height: CHROME_Y + TILE }
  const columns = columnsFor(ids, sizes)
  // Packing leaves some gaps, so a row more than the plain sum is allowed for.
  // A large widget is four rows tall on its own, so the view is never shorter than the tallest.
  const tallest = Math.max(...ids.map((id) => widgetSize(id, sizes).h))
  const rows = Math.min(MAX_ROWS, Math.max(2, tallest, Math.ceil((area(ids, sizes) * 1.1) / columns)))
  return { width: CHROME_X + span(columns), height: CHROME_Y + span(rows) }
}

/** The Widgets tab: a home screen's worth of small, medium and bar widgets on one grid.
 *  Every widget sits in its own cell, so none can run into another. */
export const WidgetsView: React.FC<{ ids: WidgetId[]; data: WidgetData; sizes?: WidgetSizes; onResize?: (id: WidgetId, size: SizeKey) => void }> = ({ ids, data, sizes, onResize }) => {
  const calm = useReducedMotion()
  const [atEnd, setAtEnd] = useState(false)
  /** The widget whose size picker is open (right-click). */
  const [picking, setPicking] = useState<WidgetId | null>(null)
  const columns = columnsFor(ids, sizes)
  const tallest = Math.max(2, ...ids.map((id) => widgetSize(id, sizes).h))
  const rows = Math.min(MAX_ROWS, Math.max(2, tallest, Math.ceil((area(ids, sizes) * 1.1) / columns)))
  // More than the view shows: the row at the edge fades, which is what says it scrolls.
  const scrolls = area(ids, sizes) > columns * rows
  return ids.length === 0 ? (
    <div className="grid h-full place-items-center text-center text-[13px] leading-snug text-white/60">
      No widgets on.
      <br />
      Pick some in Settings.
    </div>
  ) : (
    <div
      onScroll={(event) => {
        const { scrollTop, clientHeight, scrollHeight } = event.currentTarget
        setAtEnd(scrollTop + clientHeight >= scrollHeight - 1)
      }}
      className={`relative grid h-full justify-center overflow-y-auto [scrollbar-width:none] ${scrolls && !atEnd ? '[mask-image:linear-gradient(to_bottom,black_calc(100%-24px),transparent)]' : ''}`}
      style={{ gridTemplateColumns: `repeat(${columns}, ${UNIT}px)`, gridAutoRows: UNIT, gridAutoFlow: 'row dense', gap: GAP }}
    >
      <AnimatePresence initial={false} mode="popLayout">
        {ids.map((id, index) => {
          const { w, h } = widgetSize(id, sizes)
          const size = sizeFor(id, sizes)
          return (
            // min-w-0 and overflow hidden: whatever a widget holds stays inside its own cell.
            // The cell glides to its new place when widgets are added, removed or reordered;
            // position only, so a widget's contents are never stretched on the way.
            <motion.div
              key={id}
              layout="position"
              initial={calm ? false : { opacity: 0, scale: 0.92 }}
              animate={{ opacity: 1, scale: 1 }}
              exit={{ opacity: 0, scale: 0.92 }}
              transition={calm ? { type: 'spring' as const, stiffness: 1000, damping: 50 } : { ...body, delay: stagger(index, 0.028) }}
              className="relative min-h-0 min-w-0 overflow-hidden"
              style={{ gridColumn: `span ${w}`, gridRow: `span ${h}` }}
              onContextMenu={(event) => {
                // Right-click here, tap-and-hold on a phone. Not inside a text field, which has its own menu.
                if ((event.target as HTMLElement).closest('textarea, input')) return
                event.preventDefault()
                if (onResize && sizesOf(id).length > 1) setPicking(id)
              }}
            >
              <Widget id={id} data={data} size={size} />
              <AnimatePresence>
                {picking === id && onResize && (
                  <SizePicker
                    id={id}
                    current={size}
                    onPick={(next) => {
                      onResize(id, next)
                      setPicking(null)
                    }}
                    onClose={() => setPicking(null)}
                  />
                )}
              </AnimatePresence>
            </motion.div>
          )
        })}
      </AnimatePresence>
    </div>
  )
}


/** One size, drawn as the box it makes: wider and taller as the widget gets. */
const SizeGlyph: React.FC<{ size: SizeKey }> = ({ size }) => {
  const { w, h } = SIZE_DIMS[size]
  return <span aria-hidden className="block rounded-[3px] border-[1.5px] border-current" style={{ width: w * 5 + 2, height: h * 5 + 2 }} />
}

/**
 * Over a widget, the way iOS offers sizes: a scrim and one button per size it
 * draws, the current one lit. Picking one changes the widget at once; a click
 * elsewhere or Esc leaves it as it was.
 */
const SizePicker: React.FC<{ id: WidgetId; current: SizeKey; onPick: (size: SizeKey) => void; onClose: () => void }> = ({ id, current, onPick, onClose }) => {
  const calm = useReducedMotion()
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => event.key === 'Escape' && onClose()
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [onClose])
  return (
    <motion.div
      className="squircle absolute inset-0 z-20 flex flex-col items-center justify-center gap-2 rounded-card bg-black/80 p-2"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      exit={{ opacity: 0, transition: { duration: 0.12 } }}
      transition={{ duration: 0.16, ease: [0.23, 1, 0.32, 1] }}
      onClick={(event) => {
        event.stopPropagation()
        onClose()
      }}
      role="group"
      aria-label={`${widgetLabel(id)} size`}
    >
      <span className="t-caption max-w-full truncate">{widgetLabel(id)}</span>
      <div className="flex items-end gap-1.5">
        {sizesOf(id).map((size) => (
          <motion.button
            key={size}
            type="button"
            aria-label={SIZE_NAMES[size]}
            aria-pressed={size === current}
            title={SIZE_NAMES[size]}
            autoFocus={size === current}
            whileTap={{ scale: calm ? 1 : 0.92 }}
            transition={body}
            onClick={(event) => {
              event.stopPropagation()
              onPick(size)
            }}
            className={`flex flex-col items-center gap-1 rounded-[10px] px-2 py-1.5 transition-colors duration-150 ${size === current ? 'bg-white text-black' : 'bg-white/[0.12] text-white hover:bg-white/[0.2]'}`}
          >
            <SizeGlyph size={size} />
            <span className="text-[10px] font-semibold leading-none">{size === 'B' ? 'Bar' : size}</span>
          </motion.button>
        ))}
      </div>
    </motion.div>
  )
}

/** One tile on the glance. */
export const STACK_WIDTH = TILE

/** A gap between wheel notches this long means a new gesture, not the same flick. */
const WHEEL_REST_MS = 280

/**
 * The Smart Stack: several small widgets in the space of one, so the glance
 * keeps its few cards. The wheel moves through them, as a swipe does on a phone,
 * and the dots at the side say where you are. The dots have a strip of their own
 * beyond the widget's content, so they never sit on top of it.
 */
export const SmartStack: React.FC<{ ids: WidgetId[]; data: WidgetData; sizes?: WidgetSizes }> = ({ ids, data, sizes }) => {
  const small = ids.filter((id) => isSmallWidget(id, sizes))
  const [index, setIndex] = useState(0)
  const [direction, setDirection] = useState(1)
  const lastWheel = useRef(0)
  // A widget switched off in Settings can leave the index past the end.
  const current = Math.min(index, Math.max(0, small.length - 1))

  const go = (next: number) => {
    setDirection(next >= current ? 1 : -1)
    setIndex((next + small.length) % small.length)
  }

  const onWheel = (event: React.WheelEvent) => {
    // A long note scrolls itself first.
    const target = event.target as HTMLElement
    if (target.tagName === 'TEXTAREA' && target.scrollHeight > target.clientHeight) return
    const at = Date.now()
    const gesture = at - lastWheel.current > WHEEL_REST_MS
    lastWheel.current = at
    if (gesture && event.deltaY) go(current + Math.sign(event.deltaY))
  }

  return (
    <div className="squircle relative shrink-0 overflow-hidden rounded-card bg-[#18181a] shadow-[inset_0_0_0_1px_rgba(255,255,255,0.05)]" style={{ width: STACK_WIDTH, height: TILE }} onWheel={onWheel}>
      {/* The widget gives up its right edge to the dots, so nothing overlaps. */}
      <div className="absolute inset-y-0 left-0" style={{ right: small.length > 1 ? 12 : 0 }}>
        <AnimatePresence initial={false} custom={direction}>
          <motion.div
            key={small[current]}
            className="absolute inset-0 [&>*]:!w-full"
            custom={direction}
            variants={{
              enter: (d: number) => ({ y: d * TILE, opacity: 0.4 }),
              shown: { y: 0, opacity: 1 },
              leave: (d: number) => ({ y: -d * TILE, opacity: 0.4 }),
            }}
            initial="enter"
            animate="shown"
            exit="leave"
            transition={{ type: 'spring', stiffness: 380, damping: 36 }}
          >
            {/* One face for the whole stack: the widget inside draws none of its own. */}
            <AloneContext.Provider value>
              <Widget id={small[current]} data={data} size="S" />
            </AloneContext.Provider>
          </motion.div>
        </AnimatePresence>
      </div>
      {small.length > 1 && (
        <div className="absolute inset-y-0 right-0 flex w-[12px] flex-col justify-center py-[14px]">
          {small.map((id, i) => (
            <button
              key={id}
              type="button"
              aria-label={WIDGETS.find((w) => w.id === id)?.label}
              aria-current={i === current}
              onClick={(event) => {
                event.stopPropagation()
                go(i)
              }}
              // Each dot's target fills its share of the strip, 20px while there is room.
              className="flex min-h-0 flex-[0_1_20px] items-center justify-center"
            >
              {/* The page you are on stretches into a pill, as a page control does. */}
              <motion.span
                className="w-[5px] rounded-full"
                initial={false}
                animate={{ height: i === current ? 14 : 5, backgroundColor: i === current ? 'rgba(255,255,255,1)' : 'rgba(255,255,255,0.35)' }}
                transition={body}
              />
            </button>
          ))}
        </div>
      )}
    </div>
  )
}
