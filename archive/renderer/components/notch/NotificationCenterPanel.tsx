import React from 'react'
import { AnimatePresence, motion, useReducedMotion } from 'motion/react'
import { Bell, Trash2, X } from 'lucide-react'
import { calmTween, contentReveal, easeOut, pop } from '../../lib/motion'
import type { NotificationItem } from '../../hooks/useNotificationHistory'

const when = (at: number) => {
  const diff = Date.now() - at
  if (diff < 60_000) return 'now'
  if (diff < 3600_000) return `${Math.floor(diff / 60_000)}m`
  if (diff < 86400_000) return `${Math.floor(diff / 3600_000)}h`
  return new Date(at).toLocaleDateString(undefined, { month: 'short', day: 'numeric' })
}

interface NotificationCenterPanelProps {
  open: boolean
  onClose: () => void
  items: NotificationItem[]
  onDismiss: (id: string) => void
  onClear: () => void
}

/**
 * Stack of recent Windows toasts, anchored beside the notch rail.
 */
export const NotificationCenterPanel: React.FC<NotificationCenterPanelProps> = ({ open, onClose, items, onDismiss, onClear }) => {
  const calm = useReducedMotion()
  return (
  <AnimatePresence>
    {open && (
      <>
        <motion.button
          type="button"
          aria-label="Close notifications"
          data-notch-part
          className="fixed inset-0 z-[60] cursor-default bg-transparent"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          onClick={onClose}
        />
        <motion.aside
          role="dialog"
          aria-label="Notification center"
          data-notch-part
          initial={calm ? { opacity: 0 } : { opacity: 0, y: 8, scale: 0.96 }}
          animate={{ opacity: 1, y: 0, scale: 1 }}
          exit={calm ? { opacity: 0, transition: calmTween } : { opacity: 0, y: 6, scale: 0.97, transition: { duration: 0.12, ease: easeOut } }}
          transition={calm ? calmTween : contentReveal}
          className="pointer-events-auto absolute bottom-full right-0 z-[70] mb-2 w-[min(340px,calc(100vw-24px))] overflow-hidden rounded-2xl border border-[color:var(--card-border)] bg-[color:var(--card-bg)]/95 shadow-[0_24px_64px_-12px_rgba(0,0,0,0.85)] backdrop-blur-xl overscroll-contain"
        >
          <div className="flex items-center justify-between border-b border-white/[0.06] px-4 py-3">
            <span className="flex items-center gap-2 text-[13px] font-semibold text-white">
              <Bell size={15} className="text-white/60" />
              Notifications
            </span>
            <div className="flex items-center gap-1">
              {items.length > 0 && (
                <button
                  type="button"
                  onClick={onClear}
                  className="rounded-lg px-2 py-1 text-[11px] font-medium text-white/45 transition-colors hover:bg-white/[0.06] hover:text-white/70"
                >
                  Clear all
                </button>
              )}
              <button type="button" aria-label="Close" onClick={onClose} className="grid h-7 w-7 place-items-center rounded-lg text-white/45 hover:bg-white/[0.06] hover:text-white/80">
                <X size={14} />
              </button>
            </div>
          </div>
          <ul className="max-h-[min(360px,50vh)] overflow-y-auto p-2 [scrollbar-width:thin]">
            {items.length === 0 ? (
              <li className="px-3 py-8 text-center text-[12px] text-white/40">No recent notifications</li>
            ) : (
              items.map((item) => (
                <li key={item.id}>
                  <div className="group flex gap-3 rounded-xl px-3 py-2.5 transition-colors hover:bg-white/[0.05]">
                    <div className="mt-0.5 grid h-8 w-8 shrink-0 place-items-center rounded-full bg-white/[0.08] text-[11px] font-bold text-white/70">
                      {(item.app || item.title)[0]?.toUpperCase() ?? '•'}
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-baseline justify-between gap-2">
                        <p className="truncate text-[12.5px] font-semibold text-white">{item.title}</p>
                        <span className="shrink-0 text-[10px] font-medium text-white/35">{when(item.at)}</span>
                      </div>
                      {item.app && <p className="truncate text-[10.5px] font-medium text-white/35">{item.app}</p>}
                      {item.body && <p className="mt-0.5 line-clamp-2 text-[11.5px] leading-snug text-white/65">{item.body}</p>}
                    </div>
                    <button
                      type="button"
                      aria-label="Dismiss"
                      onClick={() => onDismiss(item.id)}
                      className="grid h-7 w-7 shrink-0 place-items-center self-start rounded-lg text-white/30 opacity-0 transition-opacity group-hover:opacity-100 hover:bg-white/[0.08] hover:text-white/70"
                    >
                      <Trash2 size={13} />
                    </button>
                  </div>
                </li>
              ))
            )}
          </ul>
        </motion.aside>
      </>
    )}
  </AnimatePresence>
  )
}

/** Badge count for the rail bell. */
export const NotificationBadge: React.FC<{ count: number }> = ({ count }) =>
  count > 0 ? (
    <motion.span
      layout
      initial={{ scale: 0.85, opacity: 0 }}
      animate={{ scale: 1, opacity: 1 }}
      transition={pop}
      className="absolute -right-0.5 -top-0.5 grid min-h-[14px] min-w-[14px] place-items-center rounded-full bg-[var(--color-ios-red-fill)] px-1 text-[9px] font-bold text-white ring-2 ring-[var(--notch-bg)]"
    >
      {count > 9 ? '9+' : count}
    </motion.span>
  ) : null
