import { type BotAvatarType } from 'bot-avatars'
import { PAL_TYPES, type PalType } from '../../lib/pals'
import { type Place } from '../../hooks/useWeather'
import { DEFAULT_CITIES, DEFAULT_WIDGETS, type WidgetId, type WidgetSizes } from '../../lib/widgets'
import { type DockSide } from '../notch/ViewSwitcher'
import { type AppsSide, type DeskApps } from '../widgets/AppsRow'
import { type CompanionMode, type CompanionSleeps } from '../widgets/CompanionTile'
import { type ThemeId } from '../../lib/themes'

/** The page's content height; the notch's Settings size follows it. */
export const SETTINGS_PANE = 312

/** Default, a soft charcoal notch; Glass, a live blur of what is behind. */
export type NotchStyle = 'black' | 'glass'

/** Left, centre or right along the top edge. */
export type NotchAlign = 'left' | 'center' | 'right'

/** A bot, or the user's own photo. */
export type Avatar = BotAvatarType | PalType | 'photo'

/** The settings a layout file carries: what is on Home and in what order. Nothing personal. */
export const LAYOUT_KEYS = ['theme', 'homeWidgets', 'cardOrder', 'widgetOrder', 'widgetSizes', 'showAvatar', 'showMusic', 'showTasks', 'showStatus', 'showStack', 'showFocus', 'showAiUsage', 'worldClocks', 'collapsedRight'] as const satisfies readonly (keyof Settings)[]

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
  /** The monitor Blobi appears on: 'primary', 'all', or a display ID string. */
  selectedDisplayId?: string
  /** Hide Blobi when another app enters fullscreen. */
  hideOnFullscreen?: boolean
  /** Shrink the closed notch to a sliver while a browser is in front, so it
   *  does not cover tabs; hovering opens it as usual. */
  tuckForBrowsers?: boolean
  /** Show the top-right menu strip (Wi‑Fi, Control Center, Focus, clock). Default on. */
  showMenuBarStrip?: boolean
  /** Shift menu-bar icons left when a browser/IDE is focused (avoids close/min/max). Default on. */
  menuBarAvoidControls?: boolean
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
  /** The size picked for each widget in the Widgets tab (Small, Medium, Large…); absent means its own size. */
  widgetSizes?: WidgetSizes
  /** The private .ics link the Events widget reads. Nothing is fetched without one. */
  icsUrl?: string
  /** CoinGecko ids the Crypto widget follows, and the currency it shows them in. */
  cryptoCoins?: string[]
  cryptoCurrency?: string
  /** The RSS/Atom feed the News widget reads. Nothing is fetched without one. */
  newsFeed?: string
  /** Glasses of water the Water widget aims for each day. */
  waterGoal?: number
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
  clipboardHistoryEnabled?: boolean
  clipboardHistoryMax?: number
  controlCenterShortcut?: boolean
  /** Ctrl + Alt + B hides or shows the notch windows entirely. */
  notchHideShortcut?: boolean
  notchHidden?: boolean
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
  showMenuBarStrip: true,
  menuBarAvoidControls: true,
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
  clipboardHistoryEnabled: true,
  clipboardHistoryMax: 15,
  controlCenterShortcut: true,
  notchHideShortcut: true,
}

/** The bots on offer: all eighteen, and your own photo. */
export const BOTS: (BotAvatarType | PalType)[] = [...PAL_TYPES, 'mech']

/** The three views, by the ids the notch uses. */
export const VIEWS = [
  { id: 'glance', label: 'Home' },
  { id: 'widgets', label: 'Widgets' },
  { id: 'desk', label: 'Focus & tasks' },
  { id: 'files', label: 'Files' },
] as const


export interface DisplayInfo {
  id: string
  label: string
  bounds: { x: number; y: number; width: number; height: number }
  workArea: { x: number; y: number; width: number; height: number }
  scaleFactor: number
  isPrimary: boolean
}
