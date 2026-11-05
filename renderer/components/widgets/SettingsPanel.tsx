import React, { useEffect, useMemo, useRef, useState } from 'react'
import { AnimatePresence, motion, useReducedMotion } from 'motion/react'
import { ChevronRight, Search, X } from 'lucide-react'
import { HeartIcon } from '../ui/DockIcons'
import { ScreenTimePanel } from './ScreenTimePanel'
import { AccountPanel } from './AccountPanel'
import { PhoneRemoteSection } from './PhoneRemoteSection'
import { CompanionHero, HomePreview } from './SettingsPreview'
import { usePhoto } from '../../hooks/usePhoto'
import { orderedWidgets, DEFAULT_CITIES } from '../../lib/widgets'
import type { ProviderLimits } from '../../hooks/useAiLimits'
import { limitChoices, limitProvider, MAX_AI_PROVIDERS, visibleLimits } from './AiOrbs'
import { cardCount, MAX_CARDS } from '../../lib/glance'
import { More, Switch, halt, spring } from '../settings/controls'
import { SECTIONS, type PartId, type SectionId } from '../settings/nav'
import { searchSettings, type SettingEntry } from '../settings/search'
import type { SettingsCtx } from '../settings/context'
import type { DisplayInfo, Settings } from '../settings/types'
import { GlanceSection } from '../settings/sections/GlanceSection'
import { ClosedSection } from '../settings/sections/ClosedSection'
import { WidgetsSection } from '../settings/sections/WidgetsSection'
import { CompanionSection } from '../settings/sections/CompanionSection'
import { AppsSection } from '../settings/sections/AppsSection'
import { TabsSection } from '../settings/sections/TabsSection'
import { LookSection } from '../settings/sections/LookSection'
import { GeneralSection } from '../settings/sections/GeneralSection'

// Everything that used to live in this file is still importable from here.
export * from '../settings/types'
export type { SettingsCtx }

export interface SettingsPanelProps {
  settings: Settings
  onChange: (next: Settings) => void
  /** The AI limits found, to offer them one by one. */
  aiLimits: ProviderLimits[] | null
  /** Kept for old callers: screen time is always available now. */
  desktimeInstalled: boolean
  isStandalone?: boolean
}

const SECTION_KEY = 'settings-section'
const sectionLabel = (id: SectionId) => SECTIONS.find((s) => s.id === id)?.label ?? ''

/**
 * Settings, the way System Settings does it: a short list of sections on the
 * left, one section at a time on the right as grouped rows, and every row
 * saying in plain words what it changes. In its own window it also has a search
 * (Ctrl+K) that finds a setting by name or by what it does, opens its section,
 * and lights the row.
 */
export const SettingsPanel: React.FC<SettingsPanelProps> = ({ settings, onChange, aiLimits, desktimeInstalled, isStandalone = false }) => {
  const set = <K extends keyof Settings>(key: K, value: Settings[K]) => onChange({ ...settings, [key]: value })
  const calm = useReducedMotion()
  const { photo, pick } = usePhoto()
  const [section, setSection] = useState<SectionId>('notch')
  const [displays, setDisplays] = useState<DisplayInfo[]>([])
  // The Store build starts with Windows through Windows' own Startup page.
  const [store, setStore] = useState(false)
  const [shortcut, setShortcut] = useState<{ label: string; active: boolean } | null>(null)
  const [query, setQuery] = useState('')
  const [active, setActive] = useState(0)
  const searchRef = useRef<HTMLInputElement>(null)
  const contentRef = useRef<HTMLDivElement>(null)

  // Back where you were: Settings opens on the section it was last left on.
  useEffect(() => {
    try {
      const saved = localStorage.getItem(SECTION_KEY)
      if (saved && SECTIONS.some((s) => s.id === saved)) setSection(saved as SectionId)
    } catch {
      // Storage can be unavailable; the first section is a fine place to start.
    }
  }, [])
  const choose = (id: SectionId) => {
    setSection(id)
    try {
      localStorage.setItem(SECTION_KEY, id)
    } catch {
      // Nothing lost: it just will not be remembered.
    }
  }

  useEffect(() => {
    void window.bridge?.invoke<boolean>('app:is-store').then((s) => setStore(Boolean(s)))
  }, [])

  useEffect(() => {
    window.bridge?.invoke<DisplayInfo[]>('display:get-all').then((list) => {
      if (Array.isArray(list)) setDisplays(list)
    })
    const unsub = window.bridge?.on<DisplayInfo[]>('display:changed', (list) => {
      if (Array.isArray(list)) setDisplays(list)
    })
    return () => unsub?.()
  }, [])

  useEffect(() => {
    void window.bridge?.invoke<{ label: string; active: boolean }>('shortcut:state').then(setShortcut)
  }, [settings.keyboardShortcut])

  // One per display connected, numbered, the primary starred, then All.
  const displayOptions = [
    ...displays.map((d, i) => ({ id: d.id, label: d.isPrimary ? `${i + 1} (main)` : `${i + 1}` })),
    { id: 'all', label: 'All' },
  ]
  // Unset, or a display since unplugged, means the primary.
  const displayValue = displayOptions.some((o) => o.id === settings.selectedDisplayId) ? settings.selectedDisplayId! : (displays.find((d) => d.isPrimary)?.id ?? 'all')

  const hidden = settings.hiddenLimits ?? []
  const choices = limitChoices(aiLimits)
  const selectedLimits = choices.map((c) => c.key).filter((k) => !hidden.includes(k))
  const selectedProviders = new Set(selectedLimits.map(limitProvider))
  const aiCards = visibleLimits(aiLimits, hidden).length
  const count = cardCount(settings, aiCards)
  /** Whether switching this on still fits the glance. */
  const fits = (key: keyof Settings) => cardCount({ ...settings, [key]: true }, aiCards) <= MAX_CARDS
  const card: SettingsCtx['card'] = (key, label) => <Switch label={label} on={settings[key] ?? false} disabled={!settings[key] && !fits(key)} onChange={(v) => set(key, v)} />
  /** A hidden chip can turn on if it belongs to a tool already picked, or if a free tool slot remains. */
  const limitBlocked = (key: string) => hidden.includes(key) && !selectedProviders.has(limitProvider(key)) && selectedProviders.size >= MAX_AI_PROVIDERS
  const toggleLimit = (key: string) => {
    if (hidden.includes(key)) {
      if (limitBlocked(key)) return
      set('hiddenLimits', hidden.filter((k) => k !== key))
      return
    }
    set('hiddenLimits', [...hidden, key])
  }
  // Against a screen edge (notch left or right) that side has no room for the dock or apps bar.
  const edge = settings.notchAlign ?? 'center'
  const dockNow = (settings.dockSide ?? 'bottom') === edge ? 'bottom' : (settings.dockSide ?? 'bottom')
  const appsPicked = settings.appsSide ?? 'auto'
  const appsShown = appsPicked === dockNow || appsPicked === edge ? 'auto' : appsPicked

  const ctx: SettingsCtx = {
    settings,
    set,
    onChange,
    aiLimits,
    desktimeInstalled,
    isStandalone,
    photo,
    pick,
    store,
    displays,
    displayOptions,
    displayValue,
    choices,
    selectedLimits,
    aiCards,
    count,
    card,
    limitBlocked,
    toggleLimit,
    shortcut,
    widgetsOn: orderedWidgets(settings.widgetOrder),
    allWidgets: orderedWidgets(settings.widgetOrder),
    citiesOn: settings.worldClocks ?? DEFAULT_CITIES,
    hiddenViews: settings.hiddenViews ?? [],
    edge,
    dockNow,
    appsShown,
  }

  const parts: Record<PartId, React.ReactNode> = {
    account: <AccountPanel isStandalone={isStandalone} />,
    phone: <PhoneRemoteSection />,
    glance: <GlanceSection ctx={ctx} />,
    widgets: <WidgetsSection ctx={ctx} />,
    companion: <CompanionSection ctx={ctx} />,
    closed: <ClosedSection ctx={ctx} />,
    apps: <AppsSection ctx={ctx} />,
    tabs: <TabsSection ctx={ctx} />,
    look: <LookSection ctx={ctx} />,
    usage: <ScreenTimePanel />,
    general: <GeneralSection ctx={ctx} />,
  }

  // ── Search ────────────────────────────────────────────────────────────────

  const searching = query.trim().length > 0
  const results = useMemo(() => searchSettings(query, sectionLabel), [query])
  useEffect(() => setActive(0), [query])

  // Ctrl+K (or Ctrl+F) goes to the search, as in most settings windows.
  useEffect(() => {
    if (!isStandalone) return
    const onKey = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && (event.key.toLowerCase() === 'k' || event.key.toLowerCase() === 'f')) {
        event.preventDefault()
        searchRef.current?.focus()
        searchRef.current?.select()
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [isStandalone])

  /** Brings a row into view and lights it. A folded card is opened first; a row inside a folded block, by opening what is folded. */
  const reveal = (id: string, attempt = 0) => {
    const root = contentRef.current
    if (!root) return
    const target = root.querySelector<HTMLElement>(`[data-setting="${id}"]`)
    if (!target) {
      if (attempt === 0) {
        root.querySelectorAll<HTMLElement>('[aria-expanded="false"]').forEach((button) => button.click())
        window.setTimeout(() => reveal(id, 1), 280)
      }
      return
    }
    target.querySelector<HTMLElement>(':scope > button[aria-expanded="false"]')?.click()
    target.scrollIntoView({ block: 'center', behavior: calm ? 'auto' : 'smooth' })
    target.animate?.([{ backgroundColor: 'rgba(10, 132, 255, 0.3)' }, { backgroundColor: 'rgba(10, 132, 255, 0)' }], { duration: 1500, easing: 'cubic-bezier(0.23, 1, 0.32, 1)' })
  }

  const open = (entry: SettingEntry) => {
    setQuery('')
    choose(entry.section)
    // After the section has swapped in.
    if (entry.id) window.setTimeout(() => reveal(entry.id!), calm ? 60 : 340)
  }

  const currentSection = SECTIONS.find((s) => s.id === section)!

  return (
    <div className={`flex h-full ${isStandalone ? 'gap-7' : 'gap-4'}`} onClick={halt}>
      {/* The sections. */}
      <nav
        aria-label="Settings"
        className={`flex ${isStandalone ? 'w-[210px] gap-1 pr-4 py-1' : 'w-[148px] gap-0.5 pr-3'} shrink-0 flex-col border-r border-white/[0.08]`}
        onKeyDown={(event) => {
          if (event.target instanceof HTMLInputElement) return
          if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return
          event.preventDefault()
          const i = SECTIONS.findIndex((x) => x.id === section)
          choose(SECTIONS[(i + (event.key === 'ArrowDown' ? 1 : SECTIONS.length - 1)) % SECTIONS.length].id)
        }}
      >
        {isStandalone && (
          <div className="relative mb-2">
            <Search size={13} strokeWidth={2.4} aria-hidden className="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-white/45" />
            <input
              ref={searchRef}
              type="search"
              role="combobox"
              aria-label="Search settings"
              aria-expanded={searching}
              aria-controls="settings-results"
              aria-activedescendant={searching && results[active] ? `result-${active}` : undefined}
              value={query}
              placeholder="Search"
              spellCheck={false}
              onClick={halt}
              onChange={(event) => setQuery(event.target.value)}
              onKeyDown={(event) => {
                event.stopPropagation()
                if (event.key === 'Escape') {
                  setQuery('')
                  searchRef.current?.blur()
                } else if (event.key === 'ArrowDown' && results.length) {
                  event.preventDefault()
                  setActive((a) => (a + 1) % results.length)
                } else if (event.key === 'ArrowUp' && results.length) {
                  event.preventDefault()
                  setActive((a) => (a + results.length - 1) % results.length)
                } else if (event.key === 'Enter' && results[active]) {
                  open(results[active])
                }
              }}
              className="t-callout h-[30px] w-full appearance-none rounded-[9px] bg-white/[0.08] pl-8 pr-7 !font-normal text-white outline-none placeholder:text-white/45 focus:bg-white/[0.12] focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] [&::-webkit-search-cancel-button]:hidden"
            />
            {query && (
              <button type="button" aria-label="Clear search" onClick={(event) => { halt(event); setQuery(''); searchRef.current?.focus() }} className="absolute right-1.5 top-1/2 grid h-[18px] w-[18px] -translate-y-1/2 place-items-center rounded-full bg-white/[0.18] text-white/80 hover:bg-white/[0.3]">
                <X size={10} strokeWidth={3} />
              </button>
            )}
          </div>
        )}
        {SECTIONS.map((s) => {
          const on = s.id === section && !searching
          return (
            <React.Fragment key={s.id}>
              {s.id === 'usage' && <div role="separator" className="mx-2.5 my-1.5 h-px bg-white/[0.08]" />}
              <button
                type="button"
                aria-current={on}
                onClick={(event) => {
                  halt(event)
                  setQuery('')
                  choose(s.id)
                }}
                className={`relative flex ${isStandalone ? 'h-[40px] px-3 gap-3 rounded-[11px]' : 'h-[36px] px-2 gap-2.5 rounded-[10px]'} items-center text-left outline-none transition-colors hover:bg-white/[0.06] focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-1`}
              >
                {on && <motion.span layoutId="settings-section" transition={spring} className="absolute inset-0 rounded-[10px] bg-white/[0.12] shadow-[inset_0_1px_0_rgba(255,255,255,0.18),0_1px_3px_rgba(0,0,0,0.3)]" />}
                <span className={`squircle relative grid h-[26px] w-[26px] shrink-0 place-items-center rounded-[8px] text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.35),0_1px_3px_rgba(0,0,0,0.4)] ${s.tint}`}>{s.icon}</span>
                <span className={`t-body relative transition-colors ${on ? '!font-semibold text-white' : '!font-medium text-white/70'}`}>{s.label}</span>
              </button>
            </React.Fragment>
          )
        })}
        {/* Sponsoring: not in the Store build, which keeps to the Store's own payment rules. */}
        {!store && (
          <button
            type="button"
            onClick={(event) => {
              halt(event)
              void window.bridge?.invoke('app:open-support')
            }}
            className="t-callout mt-auto flex h-[34px] items-center gap-2.5 rounded-[10px] px-2.5 !font-medium text-white/55 transition-colors hover:bg-white/[0.06] hover:text-white outline-none focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)]"
          >
            <span className="grid h-[24px] w-[24px] place-items-center text-pink-400"><HeartIcon solid size={14} /></span>
            Support
          </button>
        )}
      </nav>

      {/* One section at a time, or the search's results. */}
      <div ref={contentRef} className={`min-w-0 flex-1 overflow-y-auto ${isStandalone ? 'px-3 py-1 [scrollbar-gutter:stable]' : 'pr-1'}`}>
        <AnimatePresence mode="wait" initial={false}>
          {searching ? (
            <motion.div key="search" initial={calm ? false : { opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }} transition={{ duration: 0.14, ease: [0.23, 1, 0.32, 1] }} className={isStandalone ? 'max-w-[780px] pb-8' : ''}>
              <h2 className="t-headline mb-4 px-1 !text-[20px]">{results.length ? `${results.length} ${results.length === 1 ? 'result' : 'results'}` : 'No settings match'}</h2>
              {results.length === 0 && <p className="t-body px-1 text-white/60">Try a different word, like “theme”, “startup” or “calendar”.</p>}
              <ul id="settings-results" role="listbox" aria-label="Search results" className="flex flex-col gap-1.5">
                {results.map((entry, i) => {
                  const s = SECTIONS.find((x) => x.id === entry.section)!
                  return (
                    <li key={`${entry.section}-${entry.id ?? entry.title}`} role="option" id={`result-${i}`} aria-selected={i === active}>
                      <button
                        type="button"
                        onMouseEnter={() => setActive(i)}
                        onClick={(event) => {
                          halt(event)
                          open(entry)
                        }}
                        className={`squircle flex min-h-[46px] w-full items-center gap-3 rounded-[13px] border px-3.5 py-2 text-left outline-none transition-colors ${i === active ? 'border-white/[0.18] bg-white/[0.1]' : 'border-white/[0.06] bg-white/[0.04] hover:bg-white/[0.08]'}`}
                      >
                        <span className={`squircle grid h-[26px] w-[26px] shrink-0 place-items-center rounded-[8px] text-white ${s.tint}`}>{s.icon}</span>
                        <span className="min-w-0 flex-1">
                          <span className="t-body block truncate !font-medium text-white">{entry.title}</span>
                          <span className="t-caption block truncate">{s.label}</span>
                        </span>
                        <ChevronRight size={14} strokeWidth={2.2} className="shrink-0 text-white/40" />
                      </button>
                    </li>
                  )
                })}
              </ul>
            </motion.div>
          ) : (
            <motion.div
              key={section}
              initial={calm ? false : { opacity: 0, y: 6 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -4 }}
              transition={{ duration: 0.16, ease: [0.23, 1, 0.32, 1] }}
              className={isStandalone ? 'max-w-[780px] pb-8' : ''}
            >
              {section !== 'account' && (
                <header className={`flex items-center gap-3.5 px-1 ${isStandalone ? 'mb-5 pb-4 border-b border-white/[0.06]' : 'mb-4'}`}>
                  <span className={`squircle grid ${isStandalone ? 'h-[38px] w-[38px] rounded-[11px]' : 'h-[34px] w-[34px] rounded-[10px]'} shrink-0 place-items-center text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.28)] ${currentSection.tint}`}>{React.cloneElement(currentSection.icon as React.ReactElement<{ size: number }>, { size: isStandalone ? 19 : 17 })}</span>
                  <div className="min-w-0">
                    <h2 className={`${isStandalone ? 't-headline !text-[21px]' : 't-title !text-[18px]'} text-white`}>{currentSection.label}</h2>
                    <p className={`t-caption mt-1 ${isStandalone ? '!text-[12.5px]' : ''} leading-snug !text-white/65`}>{currentSection.blurb}</p>
                  </div>
                </header>
              )}
              {section === 'notch' && <HomePreview settings={settings} onReorder={(keys) => set('cardOrder', [...keys, ...(settings.cardOrder ?? []).filter((k) => !keys.includes(k))])} />}
              {section === 'companion' && <CompanionHero settings={settings} photo={photo} />}
              {currentSection.parts.map((part) => (
                <React.Fragment key={part.id}>
                  {part.more ? (
                    <More label={part.title}>{parts[part.id]}</More>
                  ) : (
                    <>
                      {part.title && <h3 className="t-eyebrow mb-2 mt-2 px-1">{part.title}</h3>}
                      {parts[part.id]}
                    </>
                  )}
                </React.Fragment>
              ))}
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    </div>
  )
}
