import React from 'react'
import { AnimatePresence, motion } from 'motion/react'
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
  add(s.showAvatar && { key: 'companion', label: 'Companion', w: 3, tint: 'var(--color-ios-green)', icon: <Bot size={13} strokeWidth={2.2} /> })
  add(s.showMusic && { key: 'media', label: 'Now playing', w: 4, tint: 'var(--color-ios-pink)', icon: <Music size={13} strokeWidth={2.2} /> })
  add(s.showTasks && !s.showFocus && { key: 'tasks', label: 'Tasks', w: 2, tint: 'var(--color-ios-blue)', icon: <ListTodo size={13} strokeWidth={2.2} /> })
  add(s.showStack && { key: 'stack', label: 'Stack', w: 2, tint: 'var(--color-ios-indigo)', icon: <Layers size={13} strokeWidth={2.2} /> })
  for (const id of s.homeWidgets ?? []) {
    const widget = WIDGETS.find((w) => w.id === id)
    if (widget) add({ key: id, label: widget.label, w: widgetSize(id).w, tint: 'var(--color-ios-orange)', icon: <Shapes size={13} strokeWidth={2.2} /> })
  }
  add(s.showStatus && { key: 'status', label: 'Status', w: 2, tint: 'var(--color-ios-red)', icon: <Activity size={13} strokeWidth={2.2} /> })
  add(s.showAiUsage && { key: 'ai', label: 'AI usage', w: 2, tint: 'var(--color-ios-purple)', icon: <Sparkles size={13} strokeWidth={2.2} /> })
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
 * A miniature of Home, above its switches: every card the settings turn on, as a small tile in a
 * small notch, so flipping a switch visibly adds or removes it.
 */
export const HomePreview: React.FC<{ settings: Settings }> = ({ settings }) => {
  const cards = pieces(settings)
  return (
    <div className="mb-4">
      <div aria-hidden className="squircle flex min-h-[64px] items-center justify-center gap-[5px] rounded-[18px] bg-black px-2.5 py-2 shadow-[inset_0_0_0_1px_rgba(255,255,255,0.08),0_10px_30px_-12px_rgba(0,0,0,0.9)]">
        <AnimatePresence mode="popLayout" initial={false}>
          {cards.map((card) => (
            <motion.div
              key={card.key}
              layout
              initial={{ opacity: 0, scale: 0.6 }}
              animate={{ opacity: 1, scale: 1 }}
              exit={{ opacity: 0, scale: 0.6 }}
              transition={spring}
              className="squircle flex h-[44px] min-w-0 shrink items-center justify-center gap-1 rounded-[11px] px-1.5 text-white"
              style={{ flexBasis: card.w * 22, background: `color-mix(in srgb, ${card.tint} 22%, #1c1c1e)`, boxShadow: `inset 0 0 0 1px color-mix(in srgb, ${card.tint} 30%, transparent)` }}
            >
              <span style={{ color: card.tint }} className="shrink-0">
                {card.icon}
              </span>
              {card.w >= 3 && <span className="truncate text-[9.5px] font-medium text-white/80">{card.label}</span>}
            </motion.div>
          ))}
        </AnimatePresence>
        {cards.length === 0 && <span className="text-[11px] text-white/45">Nothing on Home</span>}
      </div>
      <p className="mt-1.5 px-1 text-[11px] text-white/45">Home, as it looks now. {cards.length} {cards.length === 1 ? 'card' : 'cards'}.</p>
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
