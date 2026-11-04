import React, { useState } from 'react'
import { AnimatePresence, Reorder, motion, useReducedMotion } from 'motion/react'
import { Activity, Bot, Layers, ListTodo, Music, Shapes, Sparkles } from 'lucide-react'
import { Companion } from '../ui/Companion'
import { PAL_NAME, isPal } from '../../lib/pals'
import { WIDGETS, widgetSize } from '../../lib/widgets'
import type { Settings } from './SettingsPanel'

const spring = { type: 'spring' as const, stiffness: 420, damping: 34 }

interface Piece {
  key: string
  label: string
  /** Width in half-units: a small widget is 2, a bar 4. */
  w: number
  tint: string
  icon: React.ReactNode
}

/** The cards Home would show for these settings, in the order the notch shows them. */
const pieces = (s: Settings): Piece[] => {
  const list: Piece[] = []
  const add = (piece: Piece | false | undefined) => piece && list.push(piece)
  add(s.showAvatar && { key: 'companion', label: 'Companion', w: 3, tint: 'var(--color-ios-green)', icon: <Bot size={15} strokeWidth={2.2} /> })
  add(s.showMusic && { key: 'media', label: 'Now playing', w: 4, tint: 'var(--color-ios-pink)', icon: <Music size={15} strokeWidth={2.2} /> })
  add(s.showTasks && !s.showFocus && { key: 'tasks', label: 'Tasks', w: 2, tint: 'var(--color-ios-blue)', icon: <ListTodo size={15} strokeWidth={2.2} /> })
  add(s.showStack && { key: 'stack', label: 'Stack', w: 2, tint: 'var(--color-ios-indigo)', icon: <Layers size={15} strokeWidth={2.2} /> })
  for (const id of s.homeWidgets ?? []) {
    const widget = WIDGETS.find((w) => w.id === id)
    if (widget) add({ key: id, label: widget.label, w: widgetSize(id).w, tint: 'var(--color-ios-orange)', icon: <Shapes size={15} strokeWidth={2.2} /> })
  }
  add(s.showStatus && { key: 'status', label: 'Status', w: 2, tint: 'var(--color-ios-red)', icon: <Activity size={15} strokeWidth={2.2} /> })
  add(s.showAiUsage && { key: 'ai', label: 'AI usage', w: 2, tint: 'var(--color-ios-purple)', icon: <Sparkles size={15} strokeWidth={2.2} /> })
  const saved = s.cardOrder ?? []
  return list
    .map((piece, i) => ({ piece, i }))
    .sort((a, b) => {
      const x = saved.indexOf(a.piece.key)
      const y = saved.indexOf(b.piece.key)
      return (x < 0 ? Infinity : x) - (y < 0 ? Infinity : y) || a.i - b.i
    })
    .map(({ piece }) => piece)
}

/**
 * Home, in miniature: every card the settings turn on, in the order the notch shows them. Drag
 * a card (or focus it and press the arrow keys) to move it; the order is saved when you let go,
 * and the notch's own Home follows. Switching a card on or off adds or removes its tile.
 */
export const HomePreview: React.FC<{ settings: Settings; onReorder: (keys: string[]) => void }> = ({ settings, onReorder }) => {
  const calm = useReducedMotion()
  const cards = pieces(settings)
  const keys = cards.map((card) => card.key)
  // While a tile is held the order lives here; it is written to the settings once, on release.
  const [held, setHeld] = useState<string[] | null>(null)
  const order = held ?? keys
  const byKey = new Map(cards.map((card) => [card.key, card]))
  const move = (key: string, by: number) => {
    const at = keys.indexOf(key)
    const to = Math.max(0, Math.min(keys.length - 1, at + by))
    if (at < 0 || to === at) return
    const nextKeys = keys.filter((k) => k !== key)
    nextKeys.splice(to, 0, key)
    onReorder(nextKeys)
  }
  const motionSpring = calm ? { type: 'spring' as const, stiffness: 1000, damping: 50 } : spring

  return (
    <div className="mb-4">
      <div className="squircle rounded-[20px] bg-black p-2.5 shadow-[inset_0_0_0_1px_rgba(255,255,255,0.08),0_10px_30px_-12px_rgba(0,0,0,0.9)]">
        {cards.length === 0 ? (
          <div className="grid h-[72px] place-items-center text-[12px] text-white/50">Nothing on Home. Switch a card on below.</div>
        ) : (
          <Reorder.Group axis="x" as="div" values={order} onReorder={setHeld} role="list" aria-label="Cards on Home, in order" className="flex gap-2">
            <AnimatePresence initial={false}>
            {order.map((key) => {
              const card = byKey.get(key)
              if (!card) return null
              return (
                <Reorder.Item
                  key={key}
                  as="div"
                  value={key}
                  role="listitem"
                  tabIndex={0}
                  aria-label={`${card.label}. Drag, or press the left or right arrow, to move it.`}
                  onKeyDown={(event) => {
                    if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
                      event.preventDefault()
                      move(key, event.key === 'ArrowLeft' ? -1 : 1)
                    }
                  }}
                  onDragEnd={() => {
                    if (held) onReorder(held)
                    setHeld(null)
                  }}
                  initial={calm ? false : { opacity: 0, scale: 0.8 }}
                  animate={{ opacity: 1, scale: 1 }}
                  exit={{ opacity: 0, scale: 0.8 }}
                  whileDrag={{ scale: 1.06, zIndex: 20, boxShadow: '0 14px 30px rgba(0,0,0,0.55)' }}
                  whileTap={{ cursor: 'grabbing' }}
                  transition={motionSpring}
                  className="squircle flex h-[72px] min-w-[68px] cursor-grab flex-col items-center justify-center gap-1.5 rounded-[14px] bg-[#1c1c1e] px-2 outline-none shadow-[inset_0_0_0_1px_rgba(255,255,255,0.06)] transition-colors hover:bg-[#232326] focus-visible:shadow-[inset_0_0_0_2px_var(--color-ios-blue)]"
                  style={{ flex: `${card.w} 1 0` }}
                >
                  <span className="grid h-[28px] w-[28px] place-items-center rounded-[9px]" style={{ background: `color-mix(in srgb, ${card.tint} 22%, transparent)`, color: card.tint }}>
                    {card.icon}
                  </span>
                  <span className="w-full truncate text-center text-[10.5px] font-medium leading-none text-white/80">{card.label}</span>
                </Reorder.Item>
              )
            })}
            </AnimatePresence>
          </Reorder.Group>
        )}
      </div>
      <p className="mt-1.5 px-1 text-[11.5px] text-white/50">
        {cards.length > 1 ? 'Drag to rearrange. ' : ''}
        {cards.length} {cards.length === 1 ? 'card' : 'cards'} on Home.
      </p>
    </div>
  )
}

/** The chosen companion, large, and still poke-able: pick one below and it moves in. */
export const CompanionHero: React.FC<{ settings: Settings; photo: string | null }> = ({ settings, photo }) => {
  const avatar = settings.avatar
  const name = avatar === 'photo' ? 'Your photo' : isPal(avatar) ? PAL_NAME[avatar] : avatar
  return (
    <div className="squircle relative mb-3 flex items-center gap-4 overflow-hidden rounded-[18px] bg-black px-5 py-3.5 shadow-[inset_0_0_0_1px_rgba(255,255,255,0.08)]">
      <div className="grid h-[84px] w-[84px] shrink-0 place-items-center">
        <AnimatePresence mode="wait" initial={false}>
          <motion.div key={avatar} initial={{ opacity: 0, scale: 0.5, y: 10 }} animate={{ opacity: 1, scale: 1, y: 0 }} exit={{ opacity: 0, scale: 0.6 }} transition={spring}>
            {avatar === 'photo' ? (
              photo && <img src={photo} alt="" className="h-[68px] w-[68px] rounded-full object-cover" />
            ) : (
              <Companion type={avatar} size={78} />
            )}
          </motion.div>
        </AnimatePresence>
      </div>
      <div className="min-w-0">
        <div className="text-[17px] font-semibold capitalize leading-tight text-white">{name}</div>
        <div className="mt-1 text-[11.5px] leading-snug text-white/55">{isPal(avatar) ? 'Poke it. Poke it a few times.' : 'Your companion.'}</div>
      </div>
    </div>
  )
}
