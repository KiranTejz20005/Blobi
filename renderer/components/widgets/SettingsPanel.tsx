import React, { useState } from 'react'
import { AnimatePresence, motion } from 'motion/react'
import { type BotAvatarType } from 'bot-avatars'
import { Companion } from '../ui/Companion'
import { PAL_TYPES, type PalType } from '../../lib/pals'
import { Activity, Bot, ChevronDown, Crown, ImagePlus, Layers, ListTodo, Music, Smartphone, Sparkles, Terminal } from 'lucide-react'
import { CompanionIcon, HeartIcon, HomeIcon, HourglassIcon, LookIcon, SettingsIcon, WidgetsIcon } from '../ui/DockIcons'
import { ScreenTimePanel } from './ScreenTimePanel'
import { AccountPanel } from './AccountPanel'
import { PhoneRemoteSection } from './PhoneRemoteSection'
import { CompanionHero, HomePreview } from './SettingsPreview'
import { usePhoto } from '../../hooks/usePhoto'
import type { Place } from '../../hooks/useWeather'
import { orderedWidgets, DEFAULT_CITIES, DEFAULT_WIDGETS, MAX_CITIES, WIDGETS, WORLD_CITIES, canGoHome, type WidgetId } from '../../lib/widgets'
import type { ProviderLimits } from '../../hooks/useAiLimits'
import { limitChoices, limitProvider, MAX_AI_PROVIDERS, visibleLimits } from './AiOrbs'
import { WidgetArranger } from './WidgetArranger'
import { cardCount, MAX_CARDS } from '../../lib/glance'
import type { DockSide } from '../notch/ViewSwitcher'
import type { AppsSide, DeskApps } from './AppsRow'
import { COMPANION_MODES, COMPANION_SLEEPS, type CompanionMode, type CompanionSleeps } from './CompanionTile'
import { THEME_LIST, applyTheme, type ThemeId } from '../../lib/themes'

const spring = { type: 'spring' as const, stiffness: 420, damping: 34 }

/** The page's content height; the notch's Settings size follows it. */
export const SETTINGS_PANE = 312

/** Default, a soft charcoal notch; Glass, a live blur of what is behind. */
export type NotchStyle = 'black' | 'glass'

/** Left, centre or right along the top edge. */
export type NotchAlign = 'left' | 'center' | 'right'

/** A bot, or the user's own photo. */
export type Avatar = BotAvatarType | PalType | 'photo'

/** The settings a layout file carries: what is on Home and in what order. Nothing personal. */
const LAYOUT_KEYS = ['theme', 'homeWidgets', 'cardOrder', 'widgetOrder', 'showAvatar', 'showMusic', 'showTasks', 'showStatus', 'showStack', 'showFocus', 'showAiUsage', 'worldClocks', 'collapsedRight'] as const satisfies readonly (keyof Settings)[]

export interface Settings {
  /** The theme palette: Catppuccin, Tokyo Night, Nord, Dracula, Rosé Pine, Apple Dark. */
  theme?: ThemeId
  /** What the glance shows. */
  showMusic: boolean
  showTasks: boolean
  showAvatar: boolean
  showFocus: boolean
  showAiUsage: boolean
  /** The Right now card: apps on the mic or camera, and the battery, while there are any. */
  showStatus: boolean
  ambientVideo: boolean
  startOnBoot: boolean
  notchStyle: NotchStyle
  /** Where the notch sits along the top of the screen. */
  notchAlign?: NotchAlign
  /** Where the dock of views and controls sits around the notch. */
  dockSide: DockSide
  /** Views taken off the dock ('glance', 'desk', 'files'); Settings and the lock always stay. */
  hiddenViews: string[]
  /** What the closed notch shows on its right. */
  collapsedRight: 'time' | 'ai' | 'screen'
  /** Open the notch on each new screenshot. */
  catchScreenshots: boolean
  /** The apps bar under the notch: Windows' most used, your favourites, or none. */
  deskApps: DeskApps
  /** Favourite apps, by AppUserModelID, in the order they were added. */
  favoriteApps: string[]
  /** The views the apps bar floats under: 'glance', 'desk', 'files' (the Shelf). */
  appsOn: string[]
  /** Where the apps bar sits; 'auto' puts it on the right when the tabs dock is at the bottom, else under the notch. */
  appsSide: AppsSide | 'auto'
  avatar: Avatar
  /** What the companion is for: one mode at a time. */
  companionMode: CompanionMode
  /** When the companion sleeps. */
  companionSleeps: CompanionSleeps
  /** How long a focus session runs, in minutes (fractions for seconds). */
  focusMinutes: number
  /** AI limits switched off, by key ("Claude-SESSION"). Hidden rather than
   *  shown, so a limit a tool adds later appears without asking. */
  hiddenLimits: string[]
  /** The monitor NotchForYou appears on: 'primary', 'all', or a display ID string. */
  selectedDisplayId?: string
  /** Hide NotchForYou when another app enters fullscreen. */
  hideOnFullscreen?: boolean
  /** Shrink the closed notch to a sliver while a browser is in front, so it
   *  does not cover tabs; hovering opens it as usual. */
  tuckForBrowsers?: boolean
  /** Leave the notch out of screenshots and screen sharing. */
  hideInScreenshots?: boolean
  /** The dock's buttons and icons, for screens where they come out small. */
  dockSize?: DockSize
  /** The widgets switched on, for the Widgets tab and the Smart Stack. */
  widgets?: WidgetId[]
  /** A Smart Stack of the small widgets, as a card on the glance. */
  showStack?: boolean
  /** Claude Code sessions in the closed notch and the Agents widget. Off until the user turns it on. */
  showAgents?: boolean
  /** Count screen time on this PC (the foreground app's name and active minutes). On unless turned off. */
  trackScreenTime?: boolean
  /** Widgets shown as their own cards on Home, in the order picked; only ones a card tall. */
  homeWidgets?: WidgetId[]
  /** Home cards, left to right, by key: the built-in ones and widgets alike. */
  cardOrder?: string[]
  /** The order the Widgets page lists every widget in. */
  widgetOrder?: WidgetId[]
  /** The World clock's cities, by IANA time zone. */
  worldClocks?: string[]
  /** The Weather widget's city; nothing is fetched until there is one. */
  weatherPlace?: Place | null
  tempUnit?: 'c' | 'f'
  /** The Countdown widget: what it counts to, and the day (YYYY-MM-DD). */
  countdownLabel?: string
  countdownDate?: string
  /** Scales the whole notch: 'auto' follows Windows' text size. */
  textSize?: TextSize
  /** Ctrl + Alt + Space opens the notch from the keyboard. */
  keyboardShortcut?: boolean
}

export type TextSize = 'auto' | 'default' | 'large' | 'larger' | 'largest'

export type DockSize = 'default' | 'large' | 'larger'
export const DOCK_SCALE: Record<DockSize, number> = { default: 1, large: 1.25, larger: 1.5 }

export const DEFAULT_SETTINGS: Settings = {
  theme: 'apple-dark',
  showMusic: true,
  showTasks: true,
  showAvatar: true,
  showFocus: false,
  showAiUsage: true,
  showStatus: false,
  ambientVideo: true,
  startOnBoot: true,
  notchStyle: 'black',
  notchAlign: 'center',
  dockSide: 'bottom',
  hiddenViews: [],
  collapsedRight: 'time',
  catchScreenshots: true,
  deskApps: 'most',
  favoriteApps: [],
  appsOn: ['files'],
  appsSide: 'auto',
  avatar: 'mochi',
  companionMode: 'time',
  companionSleeps: 'time',
  focusMinutes: 25,
  hiddenLimits: [],
  selectedDisplayId: 'primary',
  hideOnFullscreen: true,
  tuckForBrowsers: false,
  hideInScreenshots: false,
  dockSize: 'default',
  widgets: DEFAULT_WIDGETS,
  showStack: false,
  showAgents: false,
  homeWidgets: [],
  worldClocks: DEFAULT_CITIES,
  weatherPlace: null,
  tempUnit: 'c',
  countdownLabel: '',
  countdownDate: '',
  textSize: 'auto',
  keyboardShortcut: true,
}

/** The bots on offer: all eighteen, and your own photo. */
export const BOTS: (BotAvatarType | PalType)[] = [...PAL_TYPES, 'mech']

/** The three views, by the ids the notch uses. */
const VIEWS = [
  { id: 'glance', label: 'Home' },
  { id: 'widgets', label: 'Widgets' },
  { id: 'desk', label: 'Focus & tasks' },
  { id: 'files', label: 'Files' },
] as const

const halt = (event: React.SyntheticEvent) => event.stopPropagation()

// ── Building blocks ─────────────────────────────────────────────────────────

/** A switch, iOS-style: green when on, with a white thumb that always stays white. */
const Switch: React.FC<{ on: boolean; disabled?: boolean; onChange: (on: boolean) => void; label: string }> = ({ on, disabled, onChange, label }) => (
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
    className={`relative h-[24px] w-[40px] shrink-0 rounded-full transition-all duration-200 outline-none focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-2 disabled:opacity-35 ${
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
function Segmented<T extends string>({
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
    <div className="flex shrink-0 rounded-[9px] bg-white/[0.08] p-[2px] shadow-[inset_0_1px_2px_rgba(0,0,0,0.3)]">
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
const Chips: React.FC<{ options: { id: string; label: string; disabled?: boolean; title?: string }[]; value: string[]; onToggle: (id: string) => void }> = ({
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
const Row: React.FC<{ title: string; detail?: string; children?: React.ReactNode; below?: React.ReactNode; icon?: React.ReactNode; tint?: string }> = ({ title, detail, children, below, icon, tint = 'bg-ios-gray' }) => (
  <div className="px-4 py-3.5 transition-colors hover:bg-white/[0.015]">
    <div className="flex min-h-[26px] items-center justify-between gap-4">
      <div className="flex min-w-0 items-center gap-3">
        {icon && <span className={`squircle grid h-[26px] w-[26px] shrink-0 place-items-center rounded-[8px] text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.25),0_1px_3px_rgba(0,0,0,0.3)] ${tint}`}>{icon}</span>}
        <div className="min-w-0">
          <div className="text-[13px] font-medium text-white/95">{title}</div>
          {detail && <div className="mt-0.5 text-[12px] leading-snug text-white/65">{detail}</div>}
        </div>
      </div>
      {children}
    </div>
    {below && <div className="mt-3">{below}</div>}
  </div>
)

/** Rows grouped on one card, hairlines between them, the way iOS groups settings. */
const Group: React.FC<{ children: React.ReactNode; note?: string }> = ({ children, note }) => (
  <div className="mb-4">
    <div className="squircle divide-y divide-white/[0.06] overflow-hidden rounded-[16px] bg-[#141417]/85 border border-white/[0.08] shadow-[0_4px_20px_-8px_rgba(0,0,0,0.6)] backdrop-blur-md">{children}</div>
    {note && <p className="mt-2 px-3.5 text-[11.5px] leading-snug text-white/65">{note}</p>}
  </div>
)

/** The rarely-needed settings, folded away until asked for. */
const More: React.FC<{ label: string; children: React.ReactNode }> = ({ label, children }) => {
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

/** The Weather widget's city: type, then pick. Nothing is sent until there are two letters to look up. */
const CitySearch: React.FC<{ place?: Place | null; onPick: (place: Place) => void }> = ({ place, onPick }) => {
  const [query, setQuery] = useState('')
  const [results, setResults] = useState<Place[]>([])
  React.useEffect(() => {
    const text = query.trim()
    if (text.length < 2) {
      setResults([])
      return
    }
    let cancelled = false
    const timer = setTimeout(() => {
      void window.bridge?.invoke<Place[]>('weather:search', text).then((found) => !cancelled && setResults(found ?? []))
    }, 350)
    return () => {
      cancelled = true
      clearTimeout(timer)
    }
  }, [query])
  return (
    <>
      <input
        aria-label="Search for a city"
        value={query}
        maxLength={80}
        onClick={halt}
        onChange={(event) => setQuery(event.target.value)}
        placeholder={place?.name ?? 'Search for a city'}
        className="h-[26px] w-full rounded-[8px] bg-white/[0.08] px-2.5 text-[12px] text-white outline-none placeholder:text-white/50 focus:bg-white/[0.12]"
      />
      {results.length > 0 && (
        <div className="mt-1 flex flex-col">
          {results.map((result) => (
            <button
              key={`${result.lat},${result.lon}`}
              type="button"
              onClick={(event) => {
                halt(event)
                onPick(result)
                setQuery('')
              }}
              className="truncate rounded-[7px] px-2.5 py-1.5 text-left text-[12px] text-white/85 transition-colors hover:bg-white/[0.1]"
            >
              {result.name}
            </button>
          ))}
        </div>
      )}
    </>
  )
}

// ── Sections ────────────────────────────────────────────────────────────────

/** The blocks of settings; a sidebar section shows one or more of them. */
type PartId = 'account' | 'usage' | 'glance' | 'widgets' | 'companion' | 'phone' | 'closed' | 'apps' | 'tabs' | 'look' | 'general'
type SectionId = 'account' | 'usage' | 'notch' | 'widgets' | 'companion' | 'phone' | 'layout' | 'general'

/** Few sections, enough to take in at once, each with its coloured square as in
 *  System Settings. A block marked `more` stays folded until opened, so the page
 *  opens on what most people change. */
const SECTIONS: { id: SectionId; label: string; blurb: string; tint: string; icon: React.ReactNode; parts: { id: PartId; title: string; more?: boolean }[] }[] = [
  { id: 'account', label: 'Account & Pro', blurb: 'Manage your lifetime Pro license and devices.', tint: 'bg-gradient-to-tr from-[#0A84FF] to-[#5AC8FA] text-white shadow-[0_2px_8px_rgba(10,132,255,0.3)]', icon: <Crown size={14} strokeWidth={2.4} />, parts: [{ id: 'account', title: '' }] },
  { id: 'notch', label: 'Home', blurb: 'What shows on Home and on the closed notch.', tint: 'bg-gradient-to-tr from-[#0A84FF] to-[#5AC8FA] text-white shadow-[0_2px_8px_rgba(10,132,255,0.35)]', icon: <HomeIcon solid size={14} />, parts: [{ id: 'glance', title: 'Cards' }, { id: 'closed', title: 'Closed notch' }] },
  { id: 'widgets', label: 'Widgets', blurb: 'Pick what lives on Home, and in what order.', tint: 'bg-gradient-to-tr from-[#5E5CE6] to-[#7D7AFF] text-white shadow-[0_2px_8px_rgba(94,92,230,0.35)]', icon: <WidgetsIcon solid size={14} />, parts: [{ id: 'widgets', title: '' }] },
  { id: 'companion', label: 'Companion', blurb: 'The little friend that lives in your notch.', tint: 'bg-gradient-to-tr from-[#34C759] to-[#30D158] text-white shadow-[0_2px_8px_rgba(52,199,89,0.35)]', icon: <CompanionIcon solid size={14} />, parts: [{ id: 'companion', title: '' }] },
  { id: 'phone', label: 'Phone Remote', blurb: 'Approve terminal permissions from your mobile browser.', tint: 'bg-gradient-to-tr from-[#30B0C7] to-[#00C7BE] text-white shadow-[0_2px_8px_rgba(48,176,199,0.35)]', icon: <Smartphone size={14} strokeWidth={2.4} />, parts: [{ id: 'phone', title: '' }] },
  { id: 'layout', label: 'Look', blurb: 'How the notch looks, and where it sits.', tint: 'bg-gradient-to-tr from-[#BF5AF2] to-[#DA8FFF] text-white shadow-[0_2px_8px_rgba(191,90,242,0.35)]', icon: <LookIcon solid size={14} />, parts: [{ id: 'look', title: '' }, { id: 'tabs', title: 'Tabs', more: true }, { id: 'apps', title: 'Apps bar', more: true }] },
  { id: 'usage', label: 'Screen time', blurb: 'How long you used this PC, and which apps.', tint: 'bg-gradient-to-tr from-[#64D2FF] to-[#5E5CE6] text-white shadow-[0_2px_8px_rgba(100,210,255,0.35)]', icon: <HourglassIcon solid size={14} />, parts: [{ id: 'usage', title: '' }] },
  { id: 'general', label: 'General', blurb: 'Startup, shortcuts, updates and your layout.', tint: 'bg-gradient-to-tr from-[#8E8E93] to-[#AEAEB2] text-white shadow-[0_2px_8px_rgba(142,142,147,0.35)]', icon: <SettingsIcon solid size={14} />, parts: [{ id: 'general', title: '' }] },
]

export interface SettingsPanelProps {
  settings: Settings
  onChange: (next: Settings) => void
  /** The AI limits found, to offer them one by one. */
  aiLimits: ProviderLimits[] | null
  /** Kept for old callers: screen time is always available now. */
  desktimeInstalled: boolean
  isStandalone?: boolean
}

/** The updater's state, as main/updater.ts reports it. */
type UpdateState = {
  status: 'dev' | 'store' | 'idle' | 'checking' | 'none' | 'error' | 'downloading' | 'ready'
  version: string
  next?: string
  percent?: number
}

/** Version, update status, and the one thing to do about it. */
const UpdateRow: React.FC = () => {
  const [update, setUpdate] = useState<UpdateState | null>(null)
  React.useEffect(() => {
    void window.bridge?.invoke<UpdateState>('update:get').then(setUpdate)
    return window.bridge?.on<UpdateState>('update:state', setUpdate)
  }, [])
  if (!update) return null
  const detail = {
    dev: 'Updates run in the installed app',
    store: 'Updates come from the Microsoft Store',
    idle: undefined,
    checking: 'Checking for updates…',
    none: 'Up to date',
    error: "Couldn't check for updates",
    downloading: `Downloading ${update.next ?? ''} · ${update.percent ?? 0}%`,
    // It installs itself once the PC is left alone for a minute; nothing to press.
    ready: `Version ${update.next} installs when you step away`,
  }[update.status]
  const busy = update.status === 'checking' || update.status === 'downloading' || update.status === 'dev'
  return (
    <Row title={`Version ${update.version}`} detail={detail}>
      {update.status !== 'store' && update.status !== 'ready' && (
        <button
          type="button"
          disabled={busy}
          onClick={(event) => {
            halt(event)
            void window.bridge?.invoke('update:check')
          }}
          className="h-[24px] shrink-0 rounded-full bg-white/[0.08] px-3 text-[11px] font-medium text-white/75 transition-colors hover:bg-white/[0.14] hover:text-white disabled:opacity-35"
        >
          Check for updates
        </button>
      )}
    </Row>
  )
}


export interface DisplayInfo {
  id: string
  label: string
  bounds: { x: number; y: number; width: number; height: number }
  workArea: { x: number; y: number; width: number; height: number }
  scaleFactor: number
  isPrimary: boolean
}

/**
 * Settings, the way System Settings does it: a short list of sections on the
 * left, one section at a time on the right as grouped rows, and every row
 * saying in plain words what it changes.
 */
export const SettingsPanel: React.FC<SettingsPanelProps> = ({ settings, onChange, aiLimits, desktimeInstalled, isStandalone = false }) => {
  const set = <K extends keyof Settings>(key: K, value: Settings[K]) => onChange({ ...settings, [key]: value })
  const { photo, pick } = usePhoto()
  const [section, setSection] = useState<SectionId>('notch')
  const [displays, setDisplays] = React.useState<DisplayInfo[]>([])
  // The Store build starts with Windows through Windows' own Startup page.
  const [store, setStore] = useState(false)
  React.useEffect(() => {
    void window.bridge?.invoke<boolean>('app:is-store').then((s) => setStore(Boolean(s)))
  }, [])

  React.useEffect(() => {
    window.bridge?.invoke<DisplayInfo[]>('display:get-all').then((list) => {
      if (Array.isArray(list)) setDisplays(list)
    })
    const unsub = window.bridge?.on<DisplayInfo[]>('display:changed', (list) => {
      if (Array.isArray(list)) setDisplays(list)
    })
    return () => unsub?.()
  }, [])

  // One per display connected, numbered, the primary starred, then All.
  const displayOptions = [
    ...displays.map((d, i) => ({ id: d.id, label: d.isPrimary ? `${i + 1} (main)` : `${i + 1}` })),
    { id: 'all', label: 'All' },
  ]
  // Unset, or a display since unplugged, means the primary.
  const displayValue = displayOptions.some((o) => o.id === settings.selectedDisplayId)
    ? settings.selectedDisplayId!
    : (displays.find((d) => d.isPrimary)?.id ?? 'all')

  const hidden = settings.hiddenLimits ?? []
  const choices = limitChoices(aiLimits)
  const selectedLimits = choices.map((c) => c.key).filter((k) => !hidden.includes(k))
  const selectedProviders = new Set(selectedLimits.map(limitProvider))
  const aiCards = visibleLimits(aiLimits, hidden).length
  const count = cardCount(settings, aiCards)
  /** Whether switching this on still fits the glance. */
  const fits = (key: keyof Settings) => cardCount({ ...settings, [key]: true }, aiCards) <= MAX_CARDS
  const card = (key: 'showMusic' | 'showTasks' | 'showAvatar' | 'showAiUsage' | 'showStatus' | 'showStack', label: string) => (
    <Switch label={label} on={settings[key] ?? false} disabled={!settings[key] && !fits(key)} onChange={(v) => set(key, v)} />
  )
  const [shortcut, setShortcut] = useState<{ label: string; active: boolean } | null>(null)
  React.useEffect(() => {
    void window.bridge?.invoke<{ label: string; active: boolean }>('shortcut:state').then(setShortcut)
  }, [settings.keyboardShortcut])
  const widgetsOn: WidgetId[] = orderedWidgets(settings.widgetOrder)
  const allWidgets = orderedWidgets(settings.widgetOrder)
  const citiesOn = settings.worldClocks ?? DEFAULT_CITIES
  /** A hidden chip can turn on if it belongs to a tool already picked, or if a free tool slot remains. */
  const limitBlocked = (key: string) =>
    hidden.includes(key) && !selectedProviders.has(limitProvider(key)) && selectedProviders.size >= MAX_AI_PROVIDERS
  const toggleLimit = (key: string) => {
    if (hidden.includes(key)) {
      if (limitBlocked(key)) return
      set('hiddenLimits', hidden.filter((k) => k !== key))
      return
    }
    set('hiddenLimits', [...hidden, key])
  }
  const hiddenViews = settings.hiddenViews ?? []
  // Against a screen edge (notch left or right) that side has no room for the dock or apps bar.
  const edge = settings.notchAlign ?? 'center'
  const dockNow = (settings.dockSide ?? 'bottom') === edge ? 'bottom' : (settings.dockSide ?? 'bottom')
  const appsPicked = settings.appsSide ?? 'auto'
  const appsShown = appsPicked === dockNow || appsPicked === edge ? 'auto' : appsPicked

  const content: Record<PartId, React.ReactNode> = {
    account: <AccountPanel isStandalone={isStandalone} />,
    phone: <PhoneRemoteSection />,
    glance: (
      <>
        <Group note={count > MAX_CARDS ? `Only ${MAX_CARDS} cards fit. Turn one off.` : undefined}>
          <Row title="Companion" icon={<Bot size={14} strokeWidth={2.2} />} tint="bg-ios-green">
            {card('showAvatar', 'Companion')}
          </Row>
          <Row title="Now playing" icon={<Music size={14} strokeWidth={2.2} />} tint="bg-ios-pink">
            {card('showMusic', 'Now playing')}
          </Row>
          <Row title="Tasks" icon={<ListTodo size={14} strokeWidth={2.2} />} tint="bg-ios-blue">
            {card('showTasks', 'Tasks')}
          </Row>
          <Row title="Status" detail="Mic, camera, battery and PC usage" icon={<Activity size={14} strokeWidth={2.2} />} tint="bg-ios-red">
            {card('showStatus', 'Status')}
          </Row>
          <Row
            title="Widgets on Home"
            detail="Pick the ones to show as cards"
            below={
              <Chips
                options={WIDGETS.filter((w) => canGoHome(w.id) && (w.id !== 'screen' || desktimeInstalled)).map((w) => ({
                  id: w.id,
                  label: w.label,
                  disabled: !(settings.homeWidgets ?? []).includes(w.id) && cardCount({ ...settings, homeWidgets: [...(settings.homeWidgets ?? []), w.id] }, aiCards) > MAX_CARDS,
                  title: 'Home holds four cards. Turn one off first',
                }))}
                value={settings.homeWidgets ?? []}
                onToggle={(id) => {
                  const list = settings.homeWidgets ?? []
                  set('homeWidgets', list.includes(id as WidgetId) ? list.filter((x) => x !== id) : [...list, id as WidgetId])
                }}
              />
            }
          />
          <Row title="Claude sessions" detail="Show running sessions in the closed notch, and offer the Agents widget" icon={<Terminal size={14} strokeWidth={2.2} />} tint="bg-ios-orange">
            <Switch label="Claude sessions" on={settings.showAgents ?? false} onChange={(v) => set('showAgents', v)} />
          </Row>
          <Row title="Smart Stack" detail="Your small widgets in one card; scroll to flip" icon={<Layers size={14} strokeWidth={2.2} />} tint="bg-ios-indigo">
            {card('showStack', 'Smart Stack')}
          </Row>
          <Row
            title="AI usage"
            icon={<Sparkles size={14} strokeWidth={2.2} />}
            tint="bg-ios-purple"
            detail="Claude, Codex and Cursor limits"
            below={
              settings.showAiUsage && choices.length > 0 ? (
                <Chips
                  options={choices.map(({ key, name }) => {
                    const blocked = limitBlocked(key)
                    return {
                      id: key,
                      label: name,
                      disabled: blocked,
                      title: blocked ? `Up to ${MAX_AI_PROVIDERS} AI tools` : undefined,
                    }
                  })}
                  value={selectedLimits}
                  onToggle={toggleLimit}
                />
              ) : undefined
            }
          >
            {card('showAiUsage', 'AI usage')}
          </Row>
        </Group>
      </>
    ),
    widgets: (
      <>
        <WidgetArranger
          home={settings.homeWidgets ?? []}
          all={allWidgets}
          full={(id) => cardCount({ ...settings, homeWidgets: [...(settings.homeWidgets ?? []), id] }, aiCards) > MAX_CARDS}
          unavailable={(id) => (id === 'screen' && !desktimeInstalled) || (id === 'agents' && settings.showAgents !== true)}
          detail={(id) => (id === 'agents' && settings.showAgents !== true ? 'Turn on Claude sessions in Glance settings' : undefined)}
          onHome={(ids) =>
            onChange({
              ...settings,
              homeWidgets: ids,
              // Whatever is on Home shows in the Widgets tab too; the order follows what was arranged here.
              widgets: [...new Set([...(settings.widgets ?? DEFAULT_WIDGETS), ...ids])],
              cardOrder: settings.cardOrder ? [...settings.cardOrder.filter((k) => !WIDGETS.some((w) => w.id === k)), ...ids] : settings.cardOrder,
            })
          }
          onAll={(ids) => set('widgetOrder', ids)}
        />
        {widgetsOn.includes('worldclock') && (
          <>
            <h3 className="mb-1.5 mt-1 px-1 text-[11.5px] font-medium text-white/50">World clock</h3>
            <Group note={`Up to ${MAX_CITIES} cities.`}>
              <Row
                title="Cities"
                below={
                  <Chips
                    options={WORLD_CITIES.map((city) => ({
                      id: city.zone,
                      label: city.label,
                      disabled: !citiesOn.includes(city.zone) && citiesOn.length >= MAX_CITIES,
                    }))}
                    value={citiesOn}
                    onToggle={(zone) => {
                      const next = citiesOn.includes(zone) ? citiesOn.filter((z) => z !== zone) : [...citiesOn, zone]
                      if (next.length) set('worldClocks', next)
                    }}
                  />
                }
              />
            </Group>
          </>
        )}
        {widgetsOn.includes('countdown') && (
          <>
            <h3 className="mb-1.5 mt-1 px-1 text-[11.5px] font-medium text-white/45">Countdown</h3>
            <Group>
              <Row title="Name">
                <input
                  aria-label="Countdown name"
                  value={settings.countdownLabel ?? ''}
                  maxLength={20}
                  onClick={halt}
                  onChange={(event) => set('countdownLabel', event.target.value)}
                  placeholder="Birthday"
                  className="h-[26px] w-[150px] rounded-[8px] bg-white/[0.08] px-2.5 text-right text-[12px] text-white outline-none placeholder:text-white/45 focus:bg-white/[0.12]"
                />
              </Row>
              <Row title="Date">
                <input
                  type="date"
                  aria-label="Countdown date"
                  value={settings.countdownDate ?? ''}
                  onClick={halt}
                  onChange={(event) => set('countdownDate', event.target.value)}
                  className="h-[26px] rounded-[8px] bg-white/[0.08] px-2 text-[12px] text-white outline-none [color-scheme:dark] focus:bg-white/[0.12]"
                />
              </Row>
            </Group>
          </>
        )}
        {widgetsOn.includes('weather') && (
          <>
            <h3 className="mb-1.5 mt-1 px-1 text-[11.5px] font-medium text-white/50">Weather</h3>
            <Group note="The city you search for goes to Photon (OpenStreetMap data), and its location to MET Norway for the forecast, only while this widget is on. Weather data from MET Norway (CC BY 4.0).">
              <Row title="City" below={<CitySearch place={settings.weatherPlace} onPick={(place) => set('weatherPlace', place)} />} />
              <Row title="Units">
                <Segmented
                  id="temp-unit"
                  options={[
                    { id: 'c', label: '°C' },
                    { id: 'f', label: '°F' },
                  ] as const}
                  value={settings.tempUnit ?? 'c'}
                  onChange={(v) => set('tempUnit', v)}
                />
              </Row>
            </Group>
          </>
        )}
      </>
    ),
    companion: (
      <>
        <Group>
          <Row
            title="Character"
            below={
              <div className="-ml-1 flex items-center gap-0.5">
                {BOTS.map((bot) => (
                  <button
                    key={bot}
                    type="button"
                    aria-label={bot}
                    aria-pressed={settings.avatar === bot}
                    onClick={(event) => {
                      halt(event)
                      set('avatar', bot)
                    }}
                    className="relative grid h-[32px] w-[32px] place-items-center rounded-full"
                  >
                    {settings.avatar === bot && <motion.span layoutId="avatar-choice" transition={spring} className="absolute inset-0 rounded-full bg-white/[0.14]" />}
                    <span className={`relative transition-opacity ${settings.avatar === bot ? '' : 'opacity-55 hover:opacity-100'}`}>
                      <Companion type={bot} size={22} interactive={false} paused={settings.avatar !== bot} />
                    </span>
                  </button>
                ))}
                <button
                  type="button"
                  aria-label={photo ? 'Your photo. Click again to change it' : 'Use your own photo'}
                  title={photo ? 'Your photo. Click again to change it' : 'Use your own photo'}
                  onClick={async (event) => {
                    halt(event)
                    if (!photo || settings.avatar === 'photo') {
                      if (!(await pick())) return
                    }
                    set('avatar', 'photo')
                  }}
                  className="relative grid h-[32px] w-[32px] place-items-center rounded-full"
                >
                  {settings.avatar === 'photo' && <motion.span layoutId="avatar-choice" transition={spring} className="absolute inset-0 rounded-full bg-white/[0.14]" />}
                  {photo ? (
                    <img src={photo} alt="" className="relative h-[22px] w-[22px] rounded-full object-cover" />
                  ) : (
                    <ImagePlus size={15} strokeWidth={1.8} className="relative text-white/70" />
                  )}
                </button>
              </div>
            }
          />
          <Row title="Mode">
            <Segmented
              id="mode"
              options={COMPANION_MODES}
              value={settings.companionMode === 'screen' && !desktimeInstalled ? 'focus' : settings.companionMode}
              onChange={(v) => set('companionMode', v)}
              disabled={desktimeInstalled ? [] : ['screen']}
              disabledTitle="Not available"
            />
          </Row>
          <Row title="Sleep">
            <Segmented id="sleeps" options={COMPANION_SLEEPS} value={settings.companionSleeps ?? 'time'} onChange={(v) => set('companionSleeps', v)} />
          </Row>
        </Group>
      </>
    ),
    closed: (
      <>
        <Group>
          <Row title="Right side">
            <Segmented
              id="right"
              options={[
                { id: 'time', label: 'Time' },
                { id: 'ai', label: 'AI usage' },
                { id: 'screen', label: 'Screen time' },
              ] as const}
              // Kept for safety: if the reading were ever unavailable, the clock stands in.
              value={settings.collapsedRight === 'screen' && !desktimeInstalled ? 'time' : (settings.collapsedRight ?? 'time')}
              onChange={(v) => set('collapsedRight', v)}
              disabled={desktimeInstalled ? [] : ['screen']}
              disabledTitle="Not available"
            />
          </Row>
          <Row title="Open on screenshot">
            <Switch label="Catch screenshots" on={settings.catchScreenshots ?? true} onChange={(v) => set('catchScreenshots', v)} />
          </Row>
        </Group>
      </>
    ),
    apps: (
      <>
        <Group>
          <Row title="Show">
            <Segmented
              id="apps"
              options={[
                { id: 'most', label: 'Most used' },
                { id: 'favorites', label: 'Favourites' },
                { id: 'off', label: 'Off' },
              ] as const}
              value={settings.deskApps ?? 'most'}
              onChange={(v) => set('deskApps', v)}
            />
          </Row>
          {(settings.deskApps ?? 'most') !== 'off' && (
            <Row title="Position">
              <Segmented
                id="apps-side"
                options={[
                  { id: 'auto', label: 'Auto' },
                  { id: 'left', label: 'Left' },
                  { id: 'bottom', label: 'Bottom' },
                  { id: 'right', label: 'Right' },
                ] as const}
                // A side the dock has (older settings) is really auto: show that.
                value={appsShown}
                onChange={(v) => set('appsSide', v)}
                // One side, one thing: the tabs dock's side, or the screen's edge, is taken.
                disabled={[dockNow, edge]}
                disabledTitle="Not available here"
              />
            </Row>
          )}
          {(settings.deskApps ?? 'most') !== 'off' && (
            <Row
              title="Show on"
              below={
                <Chips
                  options={VIEWS.map((v) => ({ id: v.id, label: v.label }))}
                  value={settings.appsOn ?? ['files']}
                  onToggle={(id) => {
                    const list = settings.appsOn ?? ['files']
                    const next = list.includes(id) ? list.filter((v) => v !== id) : [...list, id]
                    if (next.length) set('appsOn', next)
                  }}
                />
              }
            />
          )}
        </Group>
        {(settings.deskApps ?? 'most') === 'favorites' && (
          <p className="px-3 text-[11px] leading-snug text-white/50">Add favourites with + on the apps bar.</p>
        )}
      </>
    ),
    tabs: (
      <>
        <Group>
          {VIEWS.map((v) => (
            <Row key={v.id} title={v.label}>
              <Switch
                label={`${v.label} tab`}
                on={!hiddenViews.includes(v.id)}
                onChange={(on) => set('hiddenViews', on ? hiddenViews.filter((x) => x !== v.id) : [...hiddenViews, v.id])}
              />
            </Row>
          ))}
        </Group>
        <Group>
          <Row title="Size">
            <Segmented
              id="dock-size"
              options={[
                { id: 'default', label: 'Default' },
                { id: 'large', label: 'Large' },
                { id: 'larger', label: 'Larger' },
              ] as const}
              value={settings.dockSize ?? 'default'}
              onChange={(v) => set('dockSize', v)}
            />
          </Row>
          <Row title="Position">
            <Segmented
              id="dock"
              options={[
                { id: 'left', label: 'Left' },
                { id: 'bottom', label: 'Bottom' },
                { id: 'right', label: 'Right' },
              ] as const}
              value={dockNow}
              onChange={(v) => set('dockSide', v)}
              // One side, one thing: a side the apps bar was put on, or the screen's edge, is taken.
              disabled={[...((settings.appsSide ?? 'auto') !== 'auto' && (settings.deskApps ?? 'most') !== 'off' ? [settings.appsSide] : []), edge]}
              disabledTitle="Not available here"
            />
          </Row>
        </Group>
      </>
    ),
    look: (
      <>
        <Group>
          <Row
            title="Theme"
            detail="Catppuccin, Tokyo Night, Nord, Dracula, Rosé Pine & Apple"
            below={
              <div className="grid grid-cols-2 gap-2 pt-1 sm:grid-cols-4">
                {THEME_LIST.map((theme) => {
                  const on = (settings.theme ?? 'apple-dark') === theme.id
                  return (
                    <button
                      key={theme.id}
                      type="button"
                      aria-pressed={on}
                      onClick={(e) => {
                        halt(e)
                        set('theme', theme.id)
                        applyTheme(theme.id)
                      }}
                      className={`group relative flex flex-col items-start gap-1.5 rounded-[12px] p-2.5 text-left transition-all outline-none ${
                        on
                          ? 'bg-white/[0.14] ring-1 ring-white/40 shadow-[0_2px_12px_rgba(0,0,0,0.5)]'
                          : 'bg-white/[0.04] hover:bg-white/[0.09] ring-1 ring-white/[0.06]'
                      }`}
                    >
                      <div className="flex w-full items-center justify-between">
                        <span className="text-[12px] font-semibold leading-none text-white">
                          {theme.name}
                        </span>
                        <div className="flex items-center gap-1">
                          {theme.swatch.map((hex, i) => (
                            <span
                              key={i}
                              className="h-[8px] w-[8px] rounded-full border border-black/20"
                              style={{ background: hex }}
                            />
                          ))}
                        </div>
                      </div>
                      <span className="line-clamp-1 text-[10.5px] leading-tight text-white/50">
                        {theme.family}
                      </span>
                    </button>
                  )
                })}
              </div>
            }
          />
          <Row title="Notch position" detail="Where it sits along the top">
            <Segmented
              id="align"
              options={[
                { id: 'left', label: 'Left' },
                { id: 'center', label: 'Center' },
                { id: 'right', label: 'Right' },
              ] as const}
              value={edge}
              onChange={(v) => set('notchAlign', v)}
            />
          </Row>
          <Row title="Style">
            <Segmented
              id="style"
              options={[
                { id: 'black', label: 'Default' },
                { id: 'glass', label: 'Glass' },
              ] as const}
              value={settings.notchStyle}
              onChange={(v) => set('notchStyle', v)}
            />
          </Row>
          <Row title="Text size" detail="Scales the whole notch. Auto follows Windows">
            <Segmented
              id="text-size"
              options={[
                { id: 'auto', label: 'Auto' },
                { id: 'default', label: '100%' },
                { id: 'large', label: '115%' },
                { id: 'larger', label: '130%' },
                { id: 'largest', label: '150%' },
              ] as const}
              value={settings.textSize ?? 'auto'}
              onChange={(v) => set('textSize', v)}
            />
          </Row>
          <Row title="Music glow">
            <Switch label="Ambient glow" on={settings.ambientVideo} onChange={(v) => set('ambientVideo', v)} />
          </Row>
        </Group>
      </>
    ),
    usage: <ScreenTimePanel />,
    general: (
      <>
        <Group>
          <UpdateRow />
        </Group>
        <Group>
          <Row title="Open with keyboard" detail={shortcut && !shortcut.active && (settings.keyboardShortcut ?? true) ? 'Ctrl + Alt + Space is taken by another app' : 'Ctrl + Alt + Space. Tab moves, Esc closes'}>
            <Switch label="Open with keyboard" on={settings.keyboardShortcut ?? true} onChange={(v) => set('keyboardShortcut', v)} />
          </Row>
        </Group>
        <Group>
          <Row title="Layout" detail="Which cards are on Home, and their order">
            <span className="flex shrink-0 gap-1.5">
              {(['Export', 'Import'] as const).map((action) => (
                <button
                  key={action}
                  type="button"
                  onClick={(event) => {
                    halt(event)
                    if (action === 'Export') {
                      const layout = Object.fromEntries(LAYOUT_KEYS.filter((key) => settings[key] !== undefined).map((key) => [key, settings[key]]))
                      void window.bridge?.invoke('settings:export', JSON.stringify(layout, null, 2))
                    } else {
                      void window.bridge?.invoke<Record<string, unknown> | null>('settings:import').then((file) => {
                        if (file) onChange({ ...settings, ...Object.fromEntries(LAYOUT_KEYS.filter((key) => key in file).map((key) => [key, file[key]])) })
                      })
                    }
                  }}
                  className="h-[24px] rounded-full bg-white/[0.08] px-3 text-[11px] font-medium text-white/75 transition-colors hover:bg-white/[0.14] hover:text-white"
                >
                  {action}
                </button>
              ))}
            </span>
          </Row>
        </Group>
        <Group note="Counts the time you are using this PC, and which app is in front. Kept on this PC only, and kept until you clear it. Window titles are never read.">
          <Row title="Screen time" detail="Count your time on this PC, day by day">
            <Switch label="Count screen time" on={settings.trackScreenTime ?? true} onChange={(v) => set('trackScreenTime', v)} />
          </Row>
          <Row title="Clear screen time" detail="Permanently deletes all screen time counted so far">
            <button
              type="button"
              onClick={(event) => {
                halt(event)
                void window.bridge?.invoke('screentime:clear')
              }}
              className="h-[24px] shrink-0 rounded-full bg-white/[0.08] px-3 text-[11px] font-medium text-white/75 transition-colors hover:bg-white/[0.14] hover:text-white"
            >
              Clear
            </button>
          </Row>
        </Group>
        <Group>
          {store ? (
            <Row title="Start with Windows" detail="Managed in Windows Settings">
              <button
                type="button"
                onClick={(event) => {
                  halt(event)
                  void window.bridge?.invoke('settings:open-startup')
                }}
                className="h-[24px] shrink-0 rounded-full bg-white/[0.08] px-3 text-[11px] font-medium text-white/75 transition-colors hover:bg-white/[0.14] hover:text-white"
              >
                Open
              </button>
            </Row>
          ) : (
            <Row title="Start with Windows">
              <Switch label="Start with Windows" on={settings.startOnBoot} onChange={(v) => set('startOnBoot', v)} />
            </Row>
          )}
        </Group>
        {displays.length > 1 && (
          <Group>
            <Row title="Display">
              {displays.length <= 3 ? (
                <Segmented
                  id="display"
                  options={displayOptions}
                  value={displayValue}
                  onChange={(v) => set('selectedDisplayId', v)}
                />
              ) : (
                <select
                  value={displayValue}
                  onChange={(e) => set('selectedDisplayId', e.target.value)}
                  className="h-[24px] max-w-[190px] rounded-[7px] bg-white/[0.1] px-2 text-[11px] font-medium text-white outline-none border border-white/10"
                >
                  {displayOptions.map((option) => (
                    <option key={option.id} value={option.id} className="bg-[#141418] text-white">
                      {option.label}
                    </option>
                  ))}
                </select>
              )}
            </Row>
          </Group>
        )}
        <More label="More options">
        <Group>
          <Row title="Hide in fullscreen" detail="Videos, games and F11">
            <Switch label="Hide on Fullscreen" on={settings.hideOnFullscreen ?? true} onChange={(v) => set('hideOnFullscreen', v)} />
          </Row>
          {/* Glass needs the notch out of every capture to see what is behind it,
              so under Glass this is on and cannot be turned off. */}
          <Row
            title="Hide in screenshots"
            detail={settings.notchStyle === 'glass' ? 'Always on with Glass' : 'Also screen recordings and sharing'}
          >
            <Switch
              label="Hide in screenshots"
              on={settings.notchStyle === 'glass' || (settings.hideInScreenshots ?? false)}
              disabled={settings.notchStyle === 'glass'}
              onChange={(v) => set('hideInScreenshots', v)}
            />
          </Row>
          <Row title="Shrink over browsers" detail="Keeps browser tabs visible">
            <Switch label="Tuck behind browsers" on={settings.tuckForBrowsers ?? false} onChange={(v) => set('tuckForBrowsers', v)} />
          </Row>
        </Group>
        </More>
      </>
    ),
  }

  return (
    <div className={`flex h-full ${isStandalone ? 'gap-7' : 'gap-4'}`} onClick={halt}>
      {/* The sections. */}
      <nav
        aria-label="Settings"
        className={`flex ${isStandalone ? 'w-[210px] gap-1 pr-4 py-1' : 'w-[148px] gap-0.5 pr-3'} shrink-0 flex-col border-r border-white/[0.08]`}
        onKeyDown={(event) => {
          if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return
          event.preventDefault()
          const i = SECTIONS.findIndex((x) => x.id === section)
          setSection(SECTIONS[(i + (event.key === 'ArrowDown' ? 1 : SECTIONS.length - 1)) % SECTIONS.length].id)
        }}
      >
        {SECTIONS.map((s) => {
          const on = s.id === section
          return (
            <React.Fragment key={s.id}>
            {s.id === 'usage' && <div role="separator" className="mx-2.5 my-1.5 h-px bg-white/[0.08]" />}
            <button
              type="button"
              aria-current={on}
              onClick={(event) => {
                halt(event)
                setSection(s.id)
              }}
              className={`relative flex ${isStandalone ? 'h-[40px] px-3 gap-3 rounded-[11px]' : 'h-[36px] px-2 gap-2.5 rounded-[10px]'} items-center text-left outline-none transition-colors hover:bg-white/[0.06] focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)] focus-visible:outline-offset-1`}
            >
              {on && <motion.span layoutId="settings-section" transition={spring} className="absolute inset-0 rounded-[10px] bg-white/[0.12] shadow-[inset_0_1px_0_rgba(255,255,255,0.18),0_1px_3px_rgba(0,0,0,0.3)]" />}
              <span className={`squircle relative grid h-[26px] w-[26px] shrink-0 place-items-center rounded-[8px] text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.35),0_1px_3px_rgba(0,0,0,0.4)] ${s.tint}`}>{s.icon}</span>
              <span className={`relative text-[13px] tracking-tight transition-colors ${on ? 'font-semibold text-white' : 'font-medium text-white/70'}`}>{s.label}</span>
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
            className="mt-auto flex h-[34px] items-center gap-2.5 rounded-[10px] px-2.5 text-[12.5px] font-medium text-white/55 transition-colors hover:bg-white/[0.06] hover:text-white outline-none focus-visible:outline-2 focus-visible:outline-[var(--color-ios-blue)]"
          >
            <span className="grid h-[24px] w-[24px] place-items-center text-pink-400"><HeartIcon solid size={14} /></span>
            Support
          </button>
        )}
      </nav>

      {/* One section at a time. */}
      <div className={`min-w-0 flex-1 overflow-y-auto ${isStandalone ? 'px-3 py-1 [scrollbar-gutter:stable]' : 'pr-1'}`}>
        <AnimatePresence mode="wait" initial={false}>
          <motion.div
            key={section}
            initial={{ opacity: 0, y: 6 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -4 }}
            transition={{ duration: 0.16 }}
            className={isStandalone ? 'max-w-[780px] pb-8' : ''}
          >
            {section !== 'account' && (() => {
              const current = SECTIONS.find((s) => s.id === section)!
              return (
                <header className={`flex items-center gap-3.5 px-1 ${isStandalone ? 'mb-5 pb-4 border-b border-white/[0.06]' : 'mb-4'}`}>
                  <span className={`squircle grid ${isStandalone ? 'h-[38px] w-[38px] rounded-[11px]' : 'h-[34px] w-[34px] rounded-[10px]'} shrink-0 place-items-center text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.28)] ${current.tint}`}>{React.cloneElement(current.icon as React.ReactElement<{ size: number }>, { size: isStandalone ? 19 : 17 })}</span>
                  <div className="min-w-0">
                    <h2 className={`${isStandalone ? 'text-[20px]' : 'text-[18px]'} font-semibold leading-tight tracking-tight text-white`}>{current.label}</h2>
                    <p className={`mt-0.5 ${isStandalone ? 'text-[12.5px]' : 'text-[11.5px]'} leading-snug text-white/65`}>{current.blurb}</p>
                  </div>
                </header>
              )
            })()}
            {section === 'notch' && <HomePreview settings={settings} onReorder={(keys) => set('cardOrder', [...keys, ...(settings.cardOrder ?? []).filter((k) => !keys.includes(k))])} />}
            {section === 'companion' && <CompanionHero settings={settings} photo={photo} />}
            {SECTIONS.find((s) => s.id === section)?.parts.map((part) => (
              <React.Fragment key={part.id}>
                {part.more ? (
                  <More label={part.title}>{content[part.id]}</More>
                ) : (
                  <>
                    {part.title && <h3 className="mb-2 mt-2 px-1 text-[11px] font-semibold uppercase tracking-[0.08em] text-white/50">{part.title}</h3>}
                    {content[part.id]}
                  </>
                )}
              </React.Fragment>
            ))}
          </motion.div>
        </AnimatePresence>
      </div>
    </div>
  )
}
