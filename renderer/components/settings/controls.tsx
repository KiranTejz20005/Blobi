import React, { useEffect, useState } from 'react'
import { AnimatePresence, motion, useReducedMotion } from 'motion/react'
import { ChevronDown } from 'lucide-react'

export const spring = { type: 'spring' as const, stiffness: 420, damping: 34 }
const press = { type: 'spring' as const, stiffness: 600, damping: 32 }

/** Clicks inside Settings stay inside it: the notch behind would take them for a click on itself. */
export const halt = (event: React.SyntheticEvent) => event.stopPropagation()

/** A switch, iOS-style: green when on, with a white thumb that always stays white. */
export const Switch: React.FC<{ on: boolean; disabled?: boolean; onChange: (on: boolean) => void; label: string }> = ({ on, disabled, onChange, label }) => (
  <motion.button
    type="button"
    role="switch"
    aria-checked={on}
    aria-label={label}
    disabled={disabled}
    onClick={(event) => {
      halt(event)
      onChange(!on)
    }}
    whileTap="press"
    className={`relative h-[24px] w-[40px] shrink-0 rounded-full transition-[background-color,box-shadow] duration-200 ease-out outline-none focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-2 disabled:opacity-35 ${
      on ? 'bg-ios-green shadow-[0_0_12px_rgba(52,199,89,0.35)]' : 'bg-white/[0.16] hover:bg-white/[0.22]'
    }`}
  >
    <motion.span
      layout
      variants={{ press: { width: 24 } }}
      initial={false}
      animate={{ width: 20 }}
      transition={spring}
      className={`absolute top-[2px] h-[20px] rounded-full bg-white shadow-[0_2px_5px_rgba(0,0,0,0.4)] ${on ? 'right-[2px]' : 'left-[2px]'}`}
    />
  </motion.button>
)

/** One choice out of a few, as a segmented control with a sliding highlight. */
export function Segmented<T extends string>({
  options,
  value,
  onChange,
  id,
  disabled = [],
  disabledTitle,
}: {
  options: readonly { id: T; label: string }[]
  value: T
  onChange: (v: T) => void
  id: string
  /** Options that cannot be picked right now (taken by something else). */
  disabled?: readonly string[]
  disabledTitle?: string
}) {
  return (
    <div
      role="group"
      className="flex shrink-0 rounded-[9px] bg-white/[0.08] p-[2px] shadow-[inset_0_1px_2px_rgba(0,0,0,0.3)]"
      onKeyDown={(event) => {
        if (event.key !== 'ArrowRight' && event.key !== 'ArrowLeft') return
        const enabled = options.filter((o) => !disabled.includes(o.id))
        const at = enabled.findIndex((o) => o.id === value)
        if (at < 0) return
        event.preventDefault()
        event.stopPropagation()
        onChange(enabled[(at + (event.key === 'ArrowRight' ? 1 : enabled.length - 1)) % enabled.length].id)
      }}
    >
      {options.map((option) => {
        const on = option.id === value
        const off = disabled.includes(option.id)
        return (
          <button
            key={option.id}
            type="button"
            aria-pressed={on}
            disabled={off}
            title={off ? disabledTitle : undefined}
            onClick={(event) => {
              halt(event)
              onChange(option.id)
            }}
            className="relative h-[24px] whitespace-nowrap rounded-[7px] px-2.5 text-[11.5px] font-medium outline-none transition-colors focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] disabled:cursor-default disabled:opacity-30"
          >
            {on && <motion.span layoutId={`seg-${id}`} transition={spring} className="absolute inset-0 rounded-[7px] bg-[#5a5a5e] shadow-[0_1px_3px_rgba(0,0,0,0.35)]" />}
            <span className={`relative transition-colors ${on ? 'font-semibold text-white' : 'text-white/60 hover:text-white/85'}`}>{option.label}</span>
          </button>
        )
      })}
    </div>
  )
}

/** Several of a few, as chips. */
export const Chips: React.FC<{ options: { id: string; label: string; disabled?: boolean; title?: string }[]; value: string[]; onToggle: (id: string) => void }> = ({
  options,
  value,
  onToggle,
}) => (
  <div className="flex flex-wrap gap-1.5">
    {options.map((option) => {
      const on = value.includes(option.id)
      return (
        <button
          key={option.id}
          type="button"
          aria-pressed={on}
          disabled={option.disabled}
          title={option.title}
          onClick={(event) => {
            halt(event)
            onToggle(option.id)
          }}
          className={`h-[24px] rounded-full px-3 text-[11px] font-medium transition-all outline-none focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-1 disabled:opacity-30 ${
            on ? 'bg-white font-semibold text-black shadow-[0_1px_4px_rgba(0,0,0,0.3)]' : 'bg-white/[0.08] text-white/65 hover:bg-white/[0.14] hover:text-white'
          }`}
        >
          {option.label}
        </button>
      )
    })}
  </div>
)

/** One setting: what it is, a line on what it does, and its control. An icon gives it a tinted tile, as in Settings on iOS. */
export const Row: React.FC<{ id?: string; title: string; detail?: string; children?: React.ReactNode; below?: React.ReactNode; icon?: React.ReactNode; tint?: string }> = ({ id, title, detail, children, below, icon, tint = 'bg-ios-gray' }) => (
  <div data-setting={id} className="px-4 py-3.5 transition-colors hover:bg-white/[0.015]">
    <div className="flex min-h-[26px] items-center justify-between gap-4">
      <div className="flex min-w-0 items-center gap-3">
        {icon && <span className={`squircle grid h-[26px] w-[26px] shrink-0 place-items-center rounded-[8px] text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.25),0_1px_3px_rgba(0,0,0,0.3)] ${tint}`}>{icon}</span>}
        <div className="min-w-0">
          <div className="t-body !font-medium text-white/95">{title}</div>
          {detail && <div className="mt-0.5 text-[12px] leading-snug text-white/65">{detail}</div>}
        </div>
      </div>
      {children}
    </div>
    {below && <div className="mt-3">{below}</div>}
  </div>
)

/** Rows grouped on one card, hairlines between them, the way iOS groups settings. */
export const Group: React.FC<{ children: React.ReactNode; note?: string }> = ({ children, note }) => (
  <div className="mb-4">
    <div className="squircle divide-y divide-white/[0.06] overflow-hidden rounded-[16px] bg-[#141417]/85 border border-white/[0.08] shadow-[0_4px_20px_-8px_rgba(0,0,0,0.6)] backdrop-blur-md">{children}</div>
    {note && <p className="t-caption mt-2 px-3.5 !text-[11.5px] leading-snug">{note}</p>}
  </div>
)

/** The rarely-needed settings, folded away until asked for. */
export const More: React.FC<{ label: string; children: React.ReactNode }> = ({ label, children }) => {
  const [open, setOpen] = useState(false)
  return (
    <div className="mb-3">
      <button
        type="button"
        aria-expanded={open}
        onClick={(event) => {
          halt(event)
          setOpen((o) => !o)
        }}
        className="squircle flex h-[34px] w-full items-center justify-between rounded-[14px] bg-white/[0.08] px-3.5 text-[12.5px] font-medium text-white/90 transition-all hover:bg-white/[0.12] focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-1"
      >
        <span>{label}</span>
        <ChevronDown size={14} strokeWidth={2.2} className={`text-white/60 transition-transform duration-200 ${open ? 'rotate-180 text-white' : ''}`} />
      </button>
      <AnimatePresence initial={false}>
        {open && (
          <motion.div
            initial={{ opacity: 0, height: 0 }}
            animate={{ opacity: 1, height: 'auto' }}
            exit={{ opacity: 0, height: 0 }}
            transition={{ duration: 0.2 }}
            className="overflow-hidden"
          >
            <div className="mt-2.5">{children}</div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  )
}

// ── Newer building blocks ───────────────────────────────────────────────────

/** A small pill button, the way a row offers an action (Export, Clear, Check for updates). */
export const PillButton: React.FC<{ children: React.ReactNode; onClick: () => void; disabled?: boolean; tone?: 'plain' | 'danger'; label?: string }> = ({ children, onClick, disabled, tone = 'plain', label }) => (
  <motion.button
    type="button"
    aria-label={label}
    disabled={disabled}
    whileTap={{ scale: 0.96 }}
    transition={press}
    onClick={(event) => {
      halt(event)
      onClick()
    }}
    className={`t-callout h-[26px] shrink-0 rounded-full px-3.5 transition-colors outline-none focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-1 disabled:opacity-35 ${
      tone === 'danger' ? 'bg-ios-red/15 text-ios-red hover:bg-ios-red/25' : 'bg-white/[0.08] text-white/80 hover:bg-white/[0.14] hover:text-white'
    }`}
  >
    {children}
  </motion.button>
)

/** A number with a minus and a plus either side, held between `min` and `max`. */
export const Stepper: React.FC<{ value: number; min: number; max: number; step?: number; onChange: (value: number) => void; label: string; format?: (value: number) => string }> = ({
  value,
  min,
  max,
  step = 1,
  onChange,
  label,
  format = String,
}) => {
  const button = (delta: number, text: string, name: string) => (
    <motion.button
      type="button"
      aria-label={`${name} ${label}`}
      disabled={delta < 0 ? value <= min : value >= max}
      whileTap={{ scale: 0.9 }}
      transition={press}
      onClick={(event) => {
        halt(event)
        onChange(Math.min(max, Math.max(min, value + delta * step)))
      }}
      className="grid h-[26px] w-[26px] place-items-center rounded-full bg-white/[0.12] text-[15px] leading-none text-white outline-none transition-opacity hover:bg-white/[0.2] focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] disabled:opacity-30"
    >
      {text}
    </motion.button>
  )
  return (
    <div className="flex items-center gap-2" role="group" aria-label={label}>
      {button(-1, '−', 'Decrease')}
      <span className="min-w-[30px] text-center text-[13px] font-semibold tabular-nums text-white" aria-live="polite">{format(value)}</span>
      {button(1, '+', 'Increase')}
    </div>
  )
}

/** A line of text, saved when you leave it or press Enter (never per keystroke), so nothing half-typed is acted on. */
export const TextField: React.FC<{ value?: string; label: string; placeholder?: string; maxLength?: number; align?: 'left' | 'right'; width?: string; type?: 'text' | 'password'; onCommit: (value: string) => void }> = ({
  value = '',
  label,
  placeholder,
  maxLength,
  align = 'left',
  width = 'w-full',
  type = 'text',
  onCommit,
}) => {
  const [draft, setDraft] = useState(value)
  useEffect(() => setDraft(value), [value])
  const commit = () => {
    if (draft !== value) onCommit(draft)
  }
  return (
    <input
      type={type}
      autoComplete="off"
      aria-label={label}
      value={draft}
      maxLength={maxLength}
      spellCheck={false}
      onClick={halt}
      onKeyDown={(event) => {
        event.stopPropagation()
        if (event.key === 'Enter') commit()
      }}
      onChange={(event) => setDraft(event.target.value)}
      onBlur={commit}
      placeholder={placeholder}
      className={`t-callout h-[28px] ${width} rounded-[8px] bg-white/[0.08] px-2.5 !font-normal text-white outline-none placeholder:text-white/45 focus:bg-white/[0.12] focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] ${align === 'right' ? 'text-right' : ''}`}
    />
  )
}

/** A note that says something the user should not miss: a plain tip, or a heads-up. */
export const Callout: React.FC<{ tone?: 'info' | 'warn'; children: React.ReactNode }> = ({ tone = 'info', children }) => (
  <p className={`t-caption squircle mb-4 rounded-[12px] px-3.5 py-2.5 !text-[11.5px] leading-snug ${tone === 'warn' ? 'bg-ios-orange/10 !text-ios-orange' : 'bg-white/[0.05] !text-white/65'}`}>{children}</p>
)

/** A small heading above a block of rows. */
export const SubHeading: React.FC<{ children: React.ReactNode }> = ({ children }) => <h3 className="t-eyebrow mb-2 mt-2 px-1">{children}</h3>

/**
 * One widget's options, folded into a card: its name, whether it has what it needs
 * (a city, a link) at a glance, and the rows when opened. A card that still needs
 * setting up says so in orange, so the page shows what is left to do.
 */
export const Disclosure: React.FC<{ id: string; title: string; icon: React.ReactNode; tint: string; status?: string; todo?: boolean; children: React.ReactNode }> = ({ id, title, icon, tint, status, todo, children }) => {
  const [open, setOpen] = useState(false)
  const calm = useReducedMotion()
  return (
    <div className="mb-2.5" data-setting={id}>
      <button
        type="button"
        aria-expanded={open}
        onClick={(event) => {
          halt(event)
          setOpen((o) => !o)
        }}
        className="squircle flex min-h-[44px] w-full items-center gap-3 rounded-[14px] border border-white/[0.08] bg-[#141417]/85 px-3.5 py-2 text-left outline-none transition-colors hover:bg-[#1a1a1e] focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-1"
      >
        <span className={`squircle grid h-[26px] w-[26px] shrink-0 place-items-center rounded-[8px] text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.25)] ${tint}`}>{icon}</span>
        <span className="t-body min-w-0 flex-1 truncate !font-medium text-white/95">{title}</span>
        {status && (
          <span className={`t-caption flex shrink-0 items-center gap-1.5 ${todo ? '!text-ios-orange' : ''}`}>
            {todo && <span aria-hidden className="h-[6px] w-[6px] rounded-full bg-ios-orange" />}
            {status}
          </span>
        )}
        <ChevronDown size={14} strokeWidth={2.2} className={`shrink-0 text-white/55 transition-transform duration-200 ease-out ${open ? 'rotate-180 text-white' : ''}`} />
      </button>
      <AnimatePresence initial={false}>
        {open && (
          <motion.div
            initial={calm ? { opacity: 0 } : { opacity: 0, height: 0 }}
            animate={calm ? { opacity: 1 } : { opacity: 1, height: 'auto' }}
            exit={calm ? { opacity: 0 } : { opacity: 0, height: 0 }}
            transition={{ duration: 0.2, ease: [0.23, 1, 0.32, 1] }}
            className="overflow-hidden"
          >
            <div className="pt-2.5">{children}</div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  )
}
