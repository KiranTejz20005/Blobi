import React, { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { AnimatePresence, animate, motion, motionValue, useMotionValue, useReducedMotion, type MotionValue } from 'motion/react'
import { Minus } from 'lucide-react'
import { TILE } from '../ui/tile'
import { WIDGETS, type WidgetId } from '../../lib/widgets'

/** Room under the cards for the tray, in px. */
export const DOCK_HEIGHT = 64

const SPRING = { type: 'spring' as const, stiffness: 380, damping: 38, mass: 0.9 }
/** A drag starts once the pointer has moved this far; before that it is a tap. */
const DRAG_SLOP = 3

const labelOf = (id: string) => WIDGETS.find((w) => w.id === id)?.label ?? id

/** Only the grip picks a card up: a press anywhere else on it is the card's own (a button, a field, a slider). */
const onGrip = (target: EventTarget | null) => target instanceof Element && !!target.closest('[data-grip]')

const GAP = 10

/** Past an edge, the card follows less and less: real things slow before they stop. */
const rubberband = (overshoot: number, dimension = 120, constant = 0.55) => (overshoot * dimension * constant) / (dimension + constant * Math.abs(overshoot))

/** Where a release at this speed would come to rest, as a scroll view would carry it. */
const project = (velocity: number, rate = 0.99) => ((velocity / 1000) * rate) / (1 - rate)

/** Where each card would sit, in px from the row's left edge, for this order. */
const lefts = (keys: string[], widths: Map<string, number>) => {
  let at = 0
  return new Map(
    keys.map((key) => {
      const left = at
      at += (widths.get(key) ?? 0) + GAP
      return [key, left] as const
    }),
  )
}

interface Held {
  key: string
  pointer: number
  /** The card's slot when it was picked up, and the order a drop here would make. */
  left: number
  order: string[]
  moved: boolean
}

/**
 * The Home cards. Press a card anywhere and drag it sideways: the others slide aside to
 * show where it will land, and it settles there when you let go. A grip in each card's
 * corner says it can be moved, and takes the arrow keys for anyone who can't drag.
 * In edit mode the cards also jiggle and show a minus.
 */
export const CardRow: React.FC<{
  ids: string[]
  editing: boolean
  onReorder: (ids: string[]) => void
  /** Only widgets can be taken off; the built-in cards have their own switches in Settings. */
  removable: (id: string) => boolean
  onRemove: (id: string) => void
  render: (id: string) => React.ReactNode
}> = ({ ids, editing, onReorder, removable, onRemove, render }) => {
  const calm = useReducedMotion()
  const els = useRef(new Map<string, HTMLElement>())
  const xs = useRef(new Map<string, MotionValue<number>>())
  const held = useRef<Held | null>(null)
  // Where each neighbour is already heading: a spring is only restarted when its target changes.
  const aims = useRef(new Map<string, number>())
  // A running animation keeps writing to its value, so it must be stopped before the value is set by hand.
  const runs = useRef(new Map<string, { stop: () => void }>())
  const dragged = useRef(false)
  const settle = useRef<{ key: string; visual: number; velocity: number } | null>(null)
  /** Recent pointer samples, for the speed the card is let go at. */
  const trail = useRef<{ t: number; x: number }[]>([])
  /** Where each card sat after the last change, so the next one can glide from there. */
  const sat = useRef(new Map<string, number>())
  /** Cards present from the first paint do not animate in; later ones do. */
  const settled = useRef(false)
  useEffect(() => {
    settled.current = true
  }, [])
  const [lifted, setLifted] = useState<string | null>(null)
  const spring = calm ? { type: 'spring' as const, stiffness: 1000, damping: 50 } : SPRING

  const x = (key: string) => {
    let value = xs.current.get(key)
    if (!value) xs.current.set(key, (value = motionValue(0)))
    return value
  }
  const slide = (key: string, to: number, velocity = 0) => {
    runs.current.get(key)?.stop()
    runs.current.set(key, animate(x(key), to, calm ? spring : { ...SPRING, velocity }))
  }
  /** The pointer's speed over its last moments, in px/s. */
  const speed = () => {
    const samples = trail.current
    const last = samples[samples.length - 1]
    const first = samples.find((sample) => last && last.t - sample.t <= 90)
    return last && first && last.t > first.t ? ((last.x - first.x) / (last.t - first.t)) * 1000 : 0
  }
  const halt = (key: string) => runs.current.get(key)?.stop()
  const widths = () => new Map(ids.map((id) => [id, els.current.get(id)?.offsetWidth ?? 0]))

  // After a drop that changed the order, every card's slot is where it was drawn:
  // clear the offsets, and let the dropped card glide from where it was let go.
  // Any other change of order or membership (a card added or taken off, the arrow keys)
  // glides every card from where it sat to where it now is, instead of jumping.
  useLayoutEffect(() => {
    const drop = settle.current
    settle.current = null
    for (const [key, value] of xs.current) {
      if (drop) {
        halt(key)
        if (key === drop.key) {
          value.set(drop.visual - (els.current.get(key)?.offsetLeft ?? 0))
          slide(key, 0, drop.velocity)
        } else value.set(0)
        continue
      }
      const was = sat.current.get(key)
      const now = els.current.get(key)?.offsetLeft
      if (was === undefined || now === undefined || Math.abs(was - now) < 1) continue
      halt(key)
      value.set(was - now)
      slide(key, 0)
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ids.join('|')])
  // After every commit, where each card sits: the starting point of the next glide.
  useLayoutEffect(() => {
    for (const [key, el] of els.current) sat.current.set(key, el.offsetLeft)
  })

  const move = (key: string, to: number) => {
    const next = ids.filter((id) => id !== key)
    next.splice(Math.max(0, Math.min(to, next.length)), 0, key)
    if (next.join('|') !== ids.join('|')) onReorder(next)
  }

  /** The order a card dropped with its left edge here would make. A neighbour gives way as
   *  soon as the card has covered a third of it, so the two never sit on each other for long. */
  const orderFor = (key: string, left: number, w: Map<string, number>) => {
    const natural = lefts(ids, w)
    const dragIndex = ids.indexOf(key)
    const own = w.get(key) ?? 0
    // Cards ahead of the dragged one stay ahead until it has crossed back over them; cards
    // behind it move ahead once it has covered a third of them.
    const ahead = ids.filter((id, i) => {
      if (id === key) return false
      const start = natural.get(id) ?? 0
      const width = w.get(id) ?? 0
      return i < dragIndex ? left > start + width * 0.67 : left + own > start + width * 0.33
    })
    return [...ahead, key, ...ids.filter((id) => id !== key && !ahead.includes(id))]
  }

  const track = (clientX: number) => {
    const h = held.current
    if (!h) return
    const raw = clientX - h.pointer
    if (!h.moved && Math.abs(raw) < 4) return
    trail.current.push({ t: performance.now(), x: clientX })
    if (trail.current.length > 12) trail.current.shift()
    if (!h.moved) {
      h.moved = true
      aims.current.clear()
      dragged.current = true
      setLifted(h.key)
    }
    halt(h.key)
    const w = widths()
    // The row's ends resist: the card follows less the further past them it is dragged.
    const own = w.get(h.key) ?? 0
    const lastId = ids[ids.length - 1]
    const reach = Math.max(0, (lefts(ids, w).get(lastId) ?? 0) + (w.get(lastId) ?? 0) - own)
    const free = h.left + raw
    const left = free < 0 ? -rubberband(-free) : free > reach ? reach + rubberband(free - reach) : free
    x(h.key).set(left - h.left)
    h.order = orderFor(h.key, left, w)
    const others = ids.filter((id) => id !== h.key)
    const from = lefts(ids, w)
    const to = lefts(h.order, w)
    for (const id of others) {
      const aim = (to.get(id) ?? 0) - (from.get(id) ?? 0)
      if (aims.current.get(id) === aim) continue
      aims.current.set(id, aim)
      slide(id, aim)
    }
  }

  const drop = () => {
    const h = held.current
    held.current = null
    if (!h) return
    setLifted(null)
    if (!h.moved) return
    // The click that follows a drag is swallowed; clear the flag once it has passed.
    setTimeout(() => (dragged.current = false), 0)
    const velocity = speed()
    trail.current = []
    // A flick carries on: land where the card would have come to rest, not where it was let go.
    const visual = h.left + x(h.key).get()
    const order = Math.abs(velocity) > 300 ? orderFor(h.key, visual + project(velocity), widths()) : h.order
    if (order.join('|') === ids.join('|')) {
      for (const id of ids) {
        aims.current.set(id, 0)
        slide(id, 0, id === h.key ? velocity : 0)
      }
      return
    }
    aims.current.clear()
    settle.current = { key: h.key, visual, velocity }
    onReorder(order)
  }

  return (
    <div className="relative flex items-start" style={{ gap: GAP }}>
      {ids.map((id, i) => {
        const dragging = lifted === id
        return (
          <motion.div
            key={id}
            ref={(el: HTMLDivElement | null) => {
              if (el) els.current.set(id, el)
              else els.current.delete(id)
            }}
            data-home-id={id}
            onPointerDown={(event) => {
              if (event.button !== 0 || !onGrip(event.target)) return
              // No capture yet: a press that never moves is a click, and a button inside gets it.
              held.current = { key: id, pointer: event.clientX, left: event.currentTarget.offsetLeft, order: ids, moved: false }
            }}
            onPointerMove={(event) => {
              if (held.current && !held.current.moved && Math.abs(event.clientX - held.current.pointer) >= 4 && event.buttons === 1) event.currentTarget.setPointerCapture(event.pointerId)
              track(event.clientX)
            }}
            onPointerUp={drop}
            onPointerCancel={drop}
            // A card that was dragged does not also count as clicked.
            onClickCapture={(event) => {
              if (dragged.current) {
                event.stopPropagation()
                event.preventDefault()
              }
            }}
            // Joins the way a card does on a home screen: from a little smaller, settling into its place.
            initial={settled.current && !calm ? { opacity: 0, scale: 0.88 } : false}
            animate={{
              opacity: 1,
              scale: dragging ? 1.05 : 1,
              rotate: editing && !calm && !dragging ? [0, i % 2 ? -0.5 : 0.5, 0] : 0,
              boxShadow: dragging ? '0 18px 40px rgba(0,0,0,0.5)' : '0 0 0 rgba(0,0,0,0)',
            }}
            // Each card jiggles on its own beat, so the row does not move as one.
            transition={{ ...spring, rotate: editing ? { duration: 0.28, repeat: Infinity, ease: 'easeInOut', delay: (i % 3) * 0.06 } : { duration: 0.15 } }}
            style={{ x: x(id), zIndex: dragging ? 20 : 0, borderRadius: 22 }}
            className={`group/card relative shrink-0 touch-none will-change-transform ${dragging ? 'cursor-grabbing' : ''}`}
          >
            <div className={editing ? 'pointer-events-none' : undefined}>{render(id)}</div>
            <button
              type="button"
              aria-label={`Move ${labelOf(id)}. Press the left or right arrow key.`}
              onKeyDown={(event) => {
                if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
                  event.preventDefault()
                  move(id, i + (event.key === 'ArrowLeft' ? -1 : 1))
                }
              }}
              tabIndex={ids.length > 1 ? 0 : -1}
              data-grip
              title="Drag to rearrange"
              className="group/grip absolute left-1/2 top-0 z-20 grid h-[14px] w-[56px] -translate-x-1/2 cursor-grab touch-none place-items-center outline-none active:cursor-grabbing"
            >
              <span className="h-[4px] w-[26px] rounded-full bg-white/25 transition-[background-color,width] duration-150 group-hover/card:bg-white/40 group-hover/grip:w-[32px] group-hover/grip:bg-white/75 group-focus-visible/grip:bg-white" />
            </button>
            {editing && removable(id) && (
              <button
                type="button"
                aria-label={`Remove ${labelOf(id)} from Home`}
                onPointerDown={(event) => event.stopPropagation()}
                onClick={() => onRemove(id)}
                className="absolute -left-1.5 -top-1.5 z-30 grid h-5 w-5 place-items-center rounded-full bg-[#3a3a3c] text-white shadow-[0_1px_4px_rgba(0,0,0,0.5)] transition-transform hover:scale-110 active:scale-90"
              >
                <Minus size={12} strokeWidth={3} />
              </button>
            )}
          </motion.div>
        )
      })}
    </div>
  )
}

interface DockProps {
  /** The widgets not on Home yet. */
  options: WidgetId[]
  /** Whether Home has room for this widget (a bar fits beside another bar). */
  full: (id: WidgetId) => boolean
  /** The glance's box: the drag ghost and the insertion line are placed within it. */
  stage: React.RefObject<HTMLDivElement | null>
  onAdd: (id: WidgetId, index: number) => void
}

/** Where a drop at this x would land among the cards on Home. */
const slotAt = (stage: HTMLElement, x: number) => {
  const cards = [...stage.querySelectorAll<HTMLElement>('[data-home-id]')]
  const rects = cards.map((card) => card.getBoundingClientRect())
  const index = rects.filter((rect) => rect.left + rect.width / 2 < x).length
  const box = stage.getBoundingClientRect()
  // The line sits in the gap before the card the drop lands ahead of, or after the last.
  const edge = rects.length === 0 ? 0 : index < rects.length ? rects[index].left - 5 - box.left : rects[rects.length - 1].right + 5 - box.left
  return { index, edge }
}

/**
 * The tray of widgets below the cards. Press one and drag it up: a ghost follows the
 * pointer, a line shows the gap it will take, and it settles there on release. A plain
 * tap adds it at the end, for anyone who can't or won't drag.
 */
export const HomeDock: React.FC<DockProps> = ({ options, full, stage, onAdd }) => {
  const calm = useReducedMotion()
  const x = useMotionValue(0)
  const y = useMotionValue(0)
  const [dragging, setDragging] = useState<WidgetId | null>(null)
  const [slot, setSlot] = useState<{ index: number; edge: number } | null>(null)
  const start = useRef<{ id: WidgetId; px: number; py: number; moved: boolean } | null>(null)

  const over = (clientY: number) => {
    const box = stage.current?.getBoundingClientRect()
    return !!box && clientY < box.top + TILE + 8
  }

  const track = (event: React.PointerEvent) => {
    const box = stage.current?.getBoundingClientRect()
    const s = start.current
    if (!box || !s) return
    if (!s.moved && Math.hypot(event.clientX - s.px, event.clientY - s.py) < DRAG_SLOP) return
    if (!s.moved) {
      s.moved = true
      setDragging(s.id)
    }
    x.set(event.clientX - box.left)
    y.set(event.clientY - box.top)
    setSlot(full(s.id) ? null : over(event.clientY) && stage.current ? slotAt(stage.current, event.clientX) : null)
  }

  const release = (event: React.PointerEvent) => {
    const s = start.current
    start.current = null
    if (!s) return
    if (!full(s.id)) {
      if (!s.moved) onAdd(s.id, Number.MAX_SAFE_INTEGER)
      else if (over(event.clientY) && stage.current) onAdd(s.id, slotAt(stage.current, event.clientX).index)
    }
    setDragging(null)
    setSlot(null)
  }

  return (
    <>
      <motion.div
        className="absolute inset-x-0 flex items-center gap-2 overflow-x-auto [scrollbar-width:none]"
        style={{ top: TILE + 10, height: DOCK_HEIGHT - 10 }}
        role="list"
        aria-label="Widgets you can add to Home"
        initial={calm ? false : { opacity: 0, y: 10 }}
        animate={{ opacity: 1, y: 0 }}
        transition={calm ? { type: 'spring' as const, stiffness: 1000, damping: 50 } : SPRING}
      >
        {options.length === 0 && <span className="px-1 text-[12px] text-white/50">Every widget is on Home.</span>}
        <AnimatePresence initial={false} mode="popLayout">
        {options.map((id) => (
          <motion.div
            key={id}
            layout="position"
            initial={calm ? false : { opacity: 0, scale: 0.85 }}
            animate={{ opacity: dragging === id ? 0.3 : full(id) ? 0.4 : 1, scale: 1 }}
            exit={{ opacity: 0, scale: 0.85 }}
            whileTap={full(id) ? undefined : { scale: 0.95 }}
            transition={calm ? { type: 'spring' as const, stiffness: 1000, damping: 50 } : SPRING}
            role="listitem"
            tabIndex={0}
            aria-disabled={full(id)}
            title={full(id) ? 'Home holds four cards. Remove one first' : `Drag ${labelOf(id)} onto Home, or press Enter`}
            onKeyDown={(event) => {
              if (!full(id) && (event.key === 'Enter' || event.key === ' ')) {
                event.preventDefault()
                onAdd(id, Number.MAX_SAFE_INTEGER)
              }
            }}
            onPointerDown={(event) => {
              if (event.button !== 0) return
              event.currentTarget.setPointerCapture(event.pointerId)
              start.current = { id, px: event.clientX, py: event.clientY, moved: false }
            }}
            onPointerMove={track}
            onPointerUp={release}
            onPointerCancel={release}
            className={`shrink-0 touch-none select-none whitespace-nowrap rounded-full bg-[#2c2c2e] px-3 py-1.5 text-[12px] font-medium text-white/90 transition-colors duration-150
              ${full(id) ? 'cursor-not-allowed' : 'cursor-grab hover:bg-[#3a3a3c]'}`}
          >
            {labelOf(id)}
          </motion.div>
        ))}
        </AnimatePresence>
      </motion.div>

      {/* The line that says where it will land. */}
      <AnimatePresence>
        {slot && (
          <motion.div
            key="slot"
            className="pointer-events-none absolute left-0 top-1 w-[3px] rounded-full bg-white"
            style={{ height: TILE - 8 }}
            initial={{ opacity: 0, scaleY: 0.6, x: slot.edge }}
            animate={{ opacity: 1, scaleY: 1, x: slot.edge }}
            exit={{ opacity: 0 }}
            transition={calm ? { type: 'spring' as const, stiffness: 1000, damping: 50 } : SPRING}
          />
        )}
      </AnimatePresence>

      {/* The drag image: translucent, so the cards show through. */}
      <AnimatePresence>
        {dragging && (
          <motion.div key="ghost" className="pointer-events-none absolute left-0 top-0 z-50" style={{ x, y }}>
            <motion.div
              className="-translate-x-1/2 -translate-y-1/2 whitespace-nowrap rounded-[18px] bg-white/20 px-5 py-4 text-[13px] font-semibold text-white shadow-[0_18px_40px_rgba(0,0,0,0.5)] backdrop-blur-md"
              initial={{ scale: 0.85, opacity: 0 }}
              animate={{ scale: 1.06, opacity: 1 }}
              exit={{ scale: 0.9, opacity: 0 }}
              transition={calm ? { type: 'spring' as const, stiffness: 1000, damping: 50 } : SPRING}
            >
              {labelOf(dragging)}
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>
    </>
  )
}

