import type React from 'react'
import type { ProviderLimits } from '../../hooks/useAiLimits'
import type { WidgetId } from '../../lib/widgets'
import type { DockSide } from '../notch/ViewSwitcher'
import type { AppsSide } from '../widgets/AppsRow'
import type { limitChoices } from '../widgets/AiOrbs'
import type { DisplayInfo, NotchAlign, Settings } from './types'

/**
 * Everything the sections share, worked out once by the panel: the settings and
 * how to change them, what the PC has (displays, the AI tools found, the photo),
 * and the few derived values more than one section needs.
 */
export interface SettingsCtx {
  settings: Settings
  set: <K extends keyof Settings>(key: K, value: Settings[K]) => void
  onChange: (next: Settings) => void
  aiLimits: ProviderLimits[] | null
  /** Screen time is always available now; kept for the code that still asks. */
  desktimeInstalled: boolean
  isStandalone: boolean

  /** The user's own photo, if any, and the picker for a new one. */
  photo: string | null
  pick: () => Promise<string | null>
  /** A Microsoft Store build: it starts with Windows through Windows' own page. */
  store: boolean
  displays: DisplayInfo[]
  displayOptions: { id: string; label: string }[]
  displayValue: string

  /** The AI limits on offer, which are picked, and how many cards they take. */
  choices: ReturnType<typeof limitChoices>
  selectedLimits: string[]
  aiCards: number
  /** How many Home cards are on, against the four that fit. */
  count: number
  /** A card's on/off switch, disabled when switching it on would pass the limit. */
  card: (key: 'showMusic' | 'showTasks' | 'showAvatar' | 'showAiUsage' | 'showStatus' | 'showStack', label: string) => React.ReactNode
  limitBlocked: (key: string) => boolean
  toggleLimit: (key: string) => void

  /** The keyboard shortcut's state, as main reports it. */
  shortcut: { label: string; active: boolean; controlCenterActive?: boolean; hideNotchActive?: boolean } | null
  widgetsOn: WidgetId[]
  allWidgets: WidgetId[]
  citiesOn: string[]

  hiddenViews: string[]
  /** Where the notch sits along the top; against an edge, that side has no room for the dock or apps bar. */
  edge: NotchAlign
  dockNow: DockSide
  /** Where the apps bar really is: 'auto' when its pick is a side the dock or the edge has taken. */
  appsShown: 'auto' | AppsSide
}
