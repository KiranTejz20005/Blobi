import React, { createContext, useContext } from 'react'
import { motion } from 'motion/react'

const spring = { type: 'spring' as const, stiffness: 400, damping: 32 }

export interface ViewDefinition {
  id: string
  label: string
  icon: React.ReactNode
}

/** Where the dock sits: beside the notch on either side, or under it. */
export type DockSide = 'left' | 'right' | 'bottom'
export const DockSideContext = createContext<DockSide>('bottom')

const LABEL_BASE =
  'pointer-events-none absolute whitespace-nowrap rounded-full bg-[#16161a]/95 backdrop-blur-xl px-2.5 py-[3.5px] text-[11px] font-semibold text-white/95 opacity-0 border border-white/15 shadow-[0_8px_24px_rgba(0,0,0,0.75)] transition-[opacity,transform] duration-150 group-hover/rail:opacity-100 group-hover/rail:delay-200 group-focus-visible/rail:opacity-100 group-focus-visible/rail:delay-0 z-50'

/** A circle's name, shown on the dock's open side after a short hover, the way
 *  macOS tooltips wait. */
export const railLabel = (side: DockSide) =>
  `${LABEL_BASE} ${
    side === 'bottom'
      ? 'left-1/2 top-[calc(100%+10px)] -translate-x-1/2 -translate-y-1 group-hover/rail:translate-y-0 group-focus-visible/rail:translate-y-0'
      : side === 'right'
        ? 'left-[calc(100%+12px)] top-1/2 -translate-y-1/2 -translate-x-1 group-hover/rail:translate-x-0 group-focus-visible/rail:translate-x-0'
        : 'right-[calc(100%+12px)] top-1/2 -translate-y-1/2 translate-x-1 group-hover/rail:translate-x-0 group-focus-visible/rail:translate-x-0'
  }`

/** One circle on the dock. Its name slides out beside it on hover, so an icon
 *  never has to be guessed. */
export const RailButton: React.FC<{
  label: string
  active?: boolean
  /** The highlight slides between views on a shared id; controls get their own. */
  layoutId?: string
  onClick: () => void
  children: React.ReactNode
}> = ({ label, active, layoutId, onClick, children }) => {
  const side = useContext(DockSideContext)
  return (
  <motion.button
    type="button"
    aria-label={label}
    aria-pressed={active}
    whileHover={{ scale: 1.08 }}
    whileTap={{ scale: 0.88 }}
    transition={spring}
    onClick={(event) => {
      event.stopPropagation()
      onClick()
    }}
    className={`group/rail relative grid h-[var(--dock-btn,24px)] w-[var(--dock-btn,24px)] shrink-0 place-items-center rounded-full outline-none focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-2 transition-colors duration-200 cursor-pointer ${
      active ? 'text-[#000000]' : 'text-white/50 hover:bg-white/[0.12] hover:text-white'
    }`}
  >
    {active && (
      <motion.span
        layoutId={layoutId ? `${layoutId}-${side}` : undefined}
        transition={spring}
        className="absolute inset-0 rounded-full bg-white shadow-[0_2px_12px_rgba(255,255,255,0.45),inset_0_1px_0_rgba(255,255,255,0.7)]"
      />
    )}
    <span className="relative z-10 [transform:scale(var(--dock-icon,1))]">{children}</span>
    <span className={railLabel(side)}>{label}</span>
  </motion.button>
  )
}

/**
 * The places to go, as circles on the dock beside or under the notch: out of
 * the notch, so the notch is all content.
 */
export const ViewRail: React.FC<{ views: ViewDefinition[]; active: string; onChange: (id: string) => void }> = ({ views, active, onChange }) => (
  <>
    {views.map((view) => (
      <RailButton key={view.id} label={view.label} active={view.id === active} layoutId="rail-active" onClick={() => onChange(view.id)}>
        {view.icon}
      </RailButton>
    ))}
  </>
)
