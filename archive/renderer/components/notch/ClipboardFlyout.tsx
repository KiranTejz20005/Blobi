import React, { useState } from 'react'
import { Check, ClipboardList, Pin, Trash2, X } from 'lucide-react'
import type { ClipboardEntry } from '../../hooks/useClipboardHistory'
import type { DockSide } from './ViewSwitcher'
import { NotchAnchoredPanel, useAnchorRect } from './NotchAnchoredPanel'

const preview = (text: string, max = 120) => (text.length <= max ? text : `${text.slice(0, max)}…`)

interface ClipboardFlyoutProps {
  open: boolean
  onClose: () => void
  items: ClipboardEntry[]
  onCopy: (id: string) => void
  onPin: (id: string) => void
  onRemove: (id: string) => void
  onClear: () => void
  anchorRef: React.RefObject<HTMLElement | null>
  dockSide?: DockSide
}

export const ClipboardFlyout: React.FC<ClipboardFlyoutProps> = ({
  open,
  onClose,
  items,
  onCopy,
  onPin,
  onRemove,
  onClear,
  anchorRef,
  dockSide = 'bottom',
}) => {
  const [copiedId, setCopiedId] = useState<string | null>(null)
  const anchorRect = useAnchorRect(open, anchorRef)

  const copy = (id: string) => {
    onCopy(id)
    setCopiedId(id)
    setTimeout(() => setCopiedId(null), 900)
  }

  return (
    <NotchAnchoredPanel open={open} onClose={onClose} anchorRect={anchorRect} dockSide={dockSide} width={320} label="Clipboard history">
      <div className="flex shrink-0 items-center justify-between border-b border-white/[0.06] px-4 py-3">
        <span className="flex items-center gap-2 text-[13px] font-semibold text-white">
          <ClipboardList size={15} className="text-white/60" />
          Clipboard
        </span>
        <div className="flex items-center gap-1">
          {items.some((item) => !item.pinned) && (
            <button
              type="button"
              onClick={onClear}
              className="rounded-lg px-2 py-1 text-[11px] font-medium text-white/45 transition-colors hover:bg-white/[0.06] hover:text-white/70"
            >
              Clear
            </button>
          )}
          <button type="button" aria-label="Close" onClick={onClose} className="grid h-7 w-7 place-items-center rounded-lg text-white/45 hover:bg-white/[0.06] hover:text-white/80">
            <X size={14} />
          </button>
        </div>
      </div>
      <ul className="min-h-0 flex-1 overflow-y-auto p-2 [scrollbar-width:thin]" data-no-drag>
        {items.length === 0 ? (
          <li className="px-3 py-8 text-center text-[12px] text-white/40">Nothing copied yet — history stays on this PC only.</li>
        ) : (
          items.map((item) => (
            <li key={item.id}>
              <div
                draggable
                onDragStart={(event) => {
                  event.dataTransfer.setData('text/plain', item.text)
                  event.dataTransfer.effectAllowed = 'copy'
                }}
                className="group flex gap-2 rounded-xl px-2 py-2 transition-colors hover:bg-white/[0.05]"
              >
                <button type="button" onClick={() => copy(item.id)} className="min-w-0 flex-1 text-left" title={item.text}>
                  <p className="line-clamp-2 text-[11.5px] leading-snug text-white/80">{preview(item.text)}</p>
                  {copiedId === item.id && (
                    <span className="mt-1 inline-flex items-center gap-1 text-[10px] font-semibold text-[#34C759]">
                      <Check size={11} /> Copied
                    </span>
                  )}
                </button>
                <div className="flex shrink-0 flex-col gap-0.5 opacity-0 transition-opacity group-hover:opacity-100">
                  <button
                    type="button"
                    aria-label={item.pinned ? 'Unpin' : 'Pin'}
                    onClick={() => onPin(item.id)}
                    className={`grid h-7 w-7 place-items-center rounded-lg hover:bg-white/[0.08] ${item.pinned ? 'text-[#FFD60A]' : 'text-white/40 hover:text-white/70'}`}
                  >
                    <Pin size={13} className={item.pinned ? 'fill-current' : undefined} />
                  </button>
                  <button
                    type="button"
                    aria-label="Remove"
                    onClick={() => onRemove(item.id)}
                    className="grid h-7 w-7 place-items-center rounded-lg text-white/35 hover:bg-white/[0.08] hover:text-white/70"
                  >
                    <Trash2 size={13} />
                  </button>
                </div>
              </div>
            </li>
          ))
        )}
      </ul>
    </NotchAnchoredPanel>
  )
}
