import React, { useRef, useState } from 'react'
import { AnimatePresence, Reorder, motion, useReducedMotion } from 'motion/react'
import { GripVertical, Minus } from 'lucide-react'
import { SIZE_NAMES, WIDGETS, sizeFor, sizesOf, type SizeKey, type WidgetId, type WidgetSizes } from '../../lib/widgets'
import { WidgetGlyph } from './widgetIcons'

const SPRING = { type: 'spring' as const, stiffness: 420, damping: 34 }

const labelOf = (id: WidgetId) => WIDGETS.find((w) => w.id === id)?.label ?? id

interface Props {
  /** The widgets on Home, in order. */
  home: WidgetId[]
  /** Every widget on offer, in the order the user keeps them. */
  all: WidgetId[]
  /** Home has no room for another card. */
  full: (id: WidgetId) => boolean
  unavailable: (id: WidgetId) => boolean
  detail: (id: WidgetId) => string | undefined
  onHome: (ids: WidgetId[]) => void
  onAll: (ids: WidgetId[]) => void
  /** The size picked for each widget in the Widgets tab. */
  sizes?: WidgetSizes
  onSize: (id: WidgetId, size: SizeKey) => void
}

const Handle = () => <GripVertical size={14} strokeWidth={2} className="shrink-0 text-white/35" aria-hidden />

/**
 * The Widgets page: the widgets on Home above, every widget below. Drag a row from the
 * lower list up into Home to put it there; drag rows within either list to reorder.
 */
export const WidgetArranger: React.FC<Props> = ({ home, all, full, unavailable, detail, onHome, onAll, sizes, onSize }) => {
  const calm = useReducedMotion()
  const zone = useRef<HTMLDivElement>(null)
  const [hot, setHot] = useState(false)

  const inside = (event: MouseEvent | PointerEvent | TouchEvent) => {
    const box = zone.current?.getBoundingClientRect()
    const point = 'changedTouches' in event ? event.changedTouches[0] : (event as MouseEvent)
    return !!box && point.clientX >= box.left && point.clientX <= box.right && point.clientY >= box.top - 12 && point.clientY <= box.bottom + 12
  }

  const add = (id: WidgetId) => {
    if (!full(id) && !unavailable(id) && !home.includes(id)) onHome([...home, id])
  }

  const rowClass = 'squircle flex min-h-[40px] items-center gap-2.5 rounded-[12px] bg-white/[0.1] px-3 py-2 text-[12.5px] text-white/90'
  const lift = { scale: 1.03, zIndex: 30, boxShadow: '0 12px 28px rgba(0,0,0,0.45)', backgroundColor: 'rgba(255,255,255,0.18)' }
  const pool = all.filter((id) => !home.includes(id))

  return (
    <>
      <h3 className="mb-1.5 px-1 text-[11.5px] font-medium text-white/50">On Home</h3>
      <div
        ref={zone}
        className={`squircle mb-4 min-h-[56px] rounded-[14px] p-1.5 transition-[background-color,box-shadow] duration-200 ${hot ? 'bg-white/[0.12] shadow-[inset_0_0_0_1.5px_rgba(255,255,255,0.55)]' : 'bg-white/[0.05] shadow-[inset_0_0_0_1px_rgba(255,255,255,0.08)]'}`}
      >
        {home.length === 0 && <p className="px-2 py-3.5 text-center text-[12px] text-white/50">Drag widgets here to put them on Home.</p>}
        <Reorder.Group as="div" axis="y" values={home} onReorder={onHome} className="flex flex-col gap-1.5">
          {/* Presence is what lets a row that leaves play its exit; without it rows just vanish. */}
          <AnimatePresence initial={false}>
          {home.map((id) => (
            <Reorder.Item
              key={id}
              as="div"
              value={id}
              className={`${rowClass} cursor-grab active:cursor-grabbing`}
              initial={{ opacity: 0, scale: 0.94 }}
              animate={{ opacity: 1, scale: 1 }}
              exit={{ opacity: 0, scale: 0.94 }}
              whileDrag={lift}
              transition={calm ? { type: 'spring' as const, stiffness: 1000, damping: 50 } : SPRING}
            >
              <Handle />
              <WidgetGlyph id={id} />
              <span className="min-w-0 flex-1 truncate text-balance">{labelOf(id)}</span>
              <button
                type="button"
                aria-label={`Remove ${labelOf(id)} from Home`}
                onPointerDown={(event) => event.stopPropagation()}
                onClick={() => onHome(home.filter((x) => x !== id))}
                className="grid h-7 w-7 shrink-0 place-items-center rounded-full bg-white/[0.14] text-white transition-transform hover:scale-105 active:scale-[0.96]"
              >
                <Minus size={12} strokeWidth={3} />
              </button>
            </Reorder.Item>
          ))}
          </AnimatePresence>
        </Reorder.Group>
        {home.length > 0 && all.some((id) => !home.includes(id) && full(id)) && <p className="px-2 pb-1 pt-2 text-[11px] text-white/50">Home holds four cards. Remove one to add another.</p>}
      </div>

      <h3 className="mb-1.5 px-1 text-[11.5px] font-medium text-white/50">All widgets</h3>
      <Reorder.Group as="div" axis="y" values={pool} onReorder={(next) => onAll([...next, ...all.filter((id) => home.includes(id))])} className="mb-3 flex flex-col gap-1.5">
        <AnimatePresence initial={false}>
        {pool.map((id) => {
          const off = unavailable(id)
          return (
            <Reorder.Item
              key={id}
              as="div"
              value={id}
              drag={off ? false : 'y'}
              className={`${rowClass} ${off ? 'opacity-50' : 'cursor-grab active:cursor-grabbing'}`}
              initial={{ opacity: 0, scale: 0.94 }}
              animate={{ opacity: off ? 0.5 : 1, scale: 1 }}
              exit={{ opacity: 0, scale: 0.94 }}
              whileDrag={lift}
              transition={calm ? { type: 'spring' as const, stiffness: 1000, damping: 50 } : SPRING}
              onDrag={(event) => setHot(inside(event as PointerEvent))}
              onDragEnd={(event) => {
                if (inside(event as PointerEvent)) add(id)
                setHot(false)
              }}
            >
              <Handle />
              <WidgetGlyph id={id} />
              <div className="min-w-0 flex-1">
                <div className="truncate text-balance">{labelOf(id)}</div>
                {(off || detail(id)) && <div className="mt-0.5 text-[11px] leading-snug text-white/50 text-pretty">{detail(id)}</div>}
              </div>
              {/* The sizes it draws: the one in use is lit. Only widgets with a choice show it. */}
              {sizesOf(id).length > 1 && (
                <div role="group" aria-label={`${labelOf(id)} size`} className="flex shrink-0 gap-0.5 rounded-full bg-black/30 p-0.5" onPointerDown={(event) => event.stopPropagation()}>
                  {sizesOf(id).map((size) => (
                    <button
                      key={size}
                      type="button"
                      aria-label={SIZE_NAMES[size]}
                      aria-pressed={sizeFor(id, sizes) === size}
                      title={SIZE_NAMES[size]}
                      onClick={() => onSize(id, size)}
                      className={`grid h-[20px] min-w-[22px] place-items-center rounded-full px-1.5 text-[10.5px] font-semibold leading-none transition-colors duration-150 ${sizeFor(id, sizes) === size ? 'bg-white text-black' : 'text-white/60 hover:text-white'}`}
                    >
                      {size === 'B' ? 'Bar' : size}
                    </button>
                  ))}
                </div>
              )}
              <motion.button
                type="button"
                aria-label={`Add ${labelOf(id)} to Home`}
                disabled={off || full(id)}
                onPointerDown={(event) => event.stopPropagation()}
                onClick={() => add(id)}
                whileTap={{ scale: 0.96 }}
                className="shrink-0 rounded-full bg-white/[0.14] px-2.5 py-1.5 text-[11px] font-medium text-white transition-opacity disabled:opacity-35"
              >
                Add
              </motion.button>
            </Reorder.Item>
          )
        })}
        </AnimatePresence>
      </Reorder.Group>
    </>
  )
}
