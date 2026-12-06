import React, { createContext, useContext } from 'react'
import { motion, useReducedMotion } from 'motion/react'
import { notch as spring, press } from '../../lib/motion'

export interface ViewDefinition {
  id: string
  label: string
  icon: React.ReactNode
}

/** Where the dock sits: beside the notch on either side, or under it. */
export type DockSide = 'left' | 'right' | 'bottom'
export const DockSideContext = createContext<DockSide>('bottom')

const LABEL_BASE =
  'pointer-events-none absolute whitespace-nowrap rounded-full bg-[#16161a]/95 backdrop-blur-xl px-2.5 py-[3.5px] text-[11px] font-semibold tracking-[0.01em] text-white/95 opacity-0 border border-white/15 shadow-[0_8px_24px_rgba(0,0,0,0.75)] transition-[opacity,transform] duration-[140ms] ease-[cubic-bezier(0.23,1,0.32,1)] [@media(hover:hover)_and_(pointer:fine)]:group-hover/rail:opacity-100 [@media(hover:hover)_and_(pointer:fine)]:group-hover/rail:delay-150 group-focus-visible/rail:opacity-100 group-focus-visible/rail:delay-0 group-focus-visible/rail:translate-x-0 group-focus-visible/rail:translate-y-0 z-50'

/** A circle's name, shown on the dock's open side after a short hover, the way
 *  macOS tooltips wait. */
export const railLabel = (side: DockSide) =>
  `${LABEL_BASE} ${
    side === 'bottom'
      ? 'left-1/2 top-[calc(100%+10px)] -translate-x-1/2 translate-y-1 [@media(hover:hover)_and_(pointer:fine)]:group-hover/rail:translate-y-0'
      : side === 'right'
        ? 'left-[calc(100%+12px)] top-1/2 -translate-y-1/2 -translate-x-1 [@media(hover:hover)_and_(pointer:fine)]:group-hover/rail:translate-x-0'
        : 'right-[calc(100%+12px)] top-1/2 -translate-y-1/2 translate-x-1 [@media(hover:hover)_and_(pointer:fine)]:group-hover/rail:translate-x-0'
  }`

/** One circle on the dock. Its name slides out beside it on hover, so an icon
 *  never has to be guessed. */
export const RailButton = React.forwardRef<
  HTMLButtonElement,
  {
    label: string
    active?: boolean
    /** The highlight slides between views on a shared id; controls get their own. */
    layoutId?: string
    onClick: () => void
    children: React.ReactNode
    className?: string
  }
>(({ label, active, layoutId, onClick, children, className = '' }, ref) => {
  const side = useContext(DockSideContext)
  const calm = useReducedMotion()
  return (
  <motion.button
    ref={ref}
    type="button"
    aria-label={label}
    aria-pressed={active}
    whileTap={calm ? undefined : { scale: 0.96 }}
    transition={press}
    onClick={(event) => {
      event.stopPropagation()
      onClick()
    }}
    className={`group/rail relative grid h-[var(--dock-btn,24px)] w-[var(--dock-btn,24px)] shrink-0 place-items-center rounded-full outline-none focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-2 transition-[transform,background-color,color] duration-150 ease-out ${
      calm ? '' : '[@media(hover:hover)_and_(pointer:fine)]:hover:scale-[1.06] active:scale-[0.96]'
    } cursor-pointer ${
      active ? 'text-[var(--dock-active-text)]' : 'text-white/50 hover:bg-white/[0.12] hover:text-white'
    } ${className}`}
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
})
RailButton.displayName = 'RailButton'

/** Agent chat entry — distinct ring and tint so it reads as its own destination. */
export const AgentChatRailButton = React.forwardRef<
  HTMLButtonElement,
  {
    active: boolean
    waiting: boolean
    onClick: () => void
    children: React.ReactNode
  }
>(({ active, waiting, onClick, children }, ref) => {
  const side = useContext(DockSideContext)
  const calm = useReducedMotion()
  return (
    <motion.button
      ref={ref}
      type="button"
      aria-label="Agent chat"
      aria-pressed={active}
      whileTap={calm ? undefined : { scale: 0.96 }}
      transition={press}
      onClick={(event) => {
        event.stopPropagation()
        onClick()
      }}
      className={`group/rail relative grid h-[var(--dock-btn,24px)] w-[var(--dock-btn,24px)] shrink-0 place-items-center rounded-full outline-none focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-2 transition-[transform,background-color,box-shadow,color] duration-150 ease-out ${
        calm ? '' : '[@media(hover:hover)_and_(pointer:fine)]:hover:scale-[1.08] active:scale-[0.96]'
      } cursor-pointer ${
        active
          ? 'text-[var(--dock-active-text)] shadow-[0_0_0_1px_rgba(255,255,255,0.35)]'
          : waiting
            ? 'text-[#FFB800] shadow-[0_0_0_1px_rgba(255,184,0,0.45)] hover:bg-[#FFB800]/15'
            : 'text-[#D97757] hover:bg-[#D97757]/15 hover:text-[#E8956F]'
      }`}
    >
      {active && (
        <motion.span
          layoutId={`rail-agent-chat-${side}`}
          transition={spring}
          className="absolute inset-0 rounded-full bg-white shadow-[0_2px_12px_rgba(255,255,255,0.45),inset_0_1px_0_rgba(255,255,255,0.7)]"
        />
      )}
      {!active && (
        <span
          className={`absolute inset-0 rounded-full ${waiting ? 'bg-[#FFB800]/12' : 'bg-[#D97757]/10'}`}
          aria-hidden
        />
      )}
      <span className="relative z-10 [transform:scale(1.08)]">{children}</span>
      <span className={railLabel(side)}>Agent chat</span>
    </motion.button>
  )
})
AgentChatRailButton.displayName = 'AgentChatRailButton'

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
