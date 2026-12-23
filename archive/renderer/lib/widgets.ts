/** The widget grid. One unit is a quarter of a small widget's side, so a half-height
 *  widget (a timer bar, a toggle row) fits where a Mac's small and medium sizes do. */
export const UNIT = 63
export const GAP = 10
/** The pixels across `n` units, gaps included: 2 → 136 (small), 4 → 282 (medium). */
export const span = (n: number) => n * UNIT + (n - 1) * GAP

/** The widgets on offer. `w` and `h` are in units: small is 2×2, medium 4×2, a bar 4×1. */
export const WIDGETS = [
  { id: 'calendar', label: 'Calendar', w: 4, h: 2 },
  { id: 'agenda', label: 'Agenda', w: 4, h: 1 },
  { id: 'clock', label: 'Clock', w: 2, h: 2 },
  { id: 'worldclock', label: 'World clock', w: 4, h: 2 },
  { id: 'weather', label: 'Weather', w: 4, h: 2 },
  { id: 'wind', label: 'Wind', w: 4, h: 1 },
  { id: 'batteries', label: 'Batteries', w: 2, h: 2 },
  { id: 'system', label: 'CPU', w: 2, h: 2 },
  { id: 'storage', label: 'Storage', w: 2, h: 2 },
  { id: 'notes', label: 'Notes', w: 2, h: 2 },
  { id: 'reminders', label: 'Reminders & todos', w: 4, h: 2 },
  { id: 'tasks', label: 'Tasks', w: 2, h: 2 },
  { id: 'timer', label: 'Timer', w: 4, h: 2 },
  { id: 'stopwatch', label: 'Stopwatch', w: 4, h: 2 },
  { id: 'progress', label: 'Progress', w: 4, h: 1 },
  { id: 'nowplaying', label: 'Now playing', w: 4, h: 1 },
  { id: 'toggles', label: 'Quick toggles', w: 4, h: 1 },
  { id: 'calculator', label: 'Calculator', w: 4, h: 2 },
  { id: 'converter', label: 'Converter', w: 4, h: 1 },
  { id: 'search', label: 'Search web', w: 4, h: 1 },
  { id: 'countdown', label: 'Countdown', w: 2, h: 2 },
  { id: 'screen', label: 'Screen time', w: 2, h: 2 },
  { id: 'screenweek', label: 'Screen time · week', w: 4, h: 2 },
  { id: 'github', label: 'GitHub Pulse', w: 6, h: 2 },
  { id: 'githubgraph', label: 'GitHub Activity Graph', w: 4, h: 2 },
  { id: 'gitrepo', label: 'Local Git Repo', w: 4, h: 2 },
  { id: 'agents', label: 'Agents', w: 4, h: 2 },
  { id: 'clipboard', label: 'Clipboard', w: 4, h: 2 },
  { id: 'claudetasks', label: 'Claude tasks', w: 4, h: 2 },
  { id: 'cursor', label: 'Cursor', w: 4, h: 2 },
  { id: 'downloads', label: 'Downloads', w: 4, h: 2 },
  { id: 'brightness', label: 'Brightness', w: 4, h: 1 },
  { id: 'network', label: 'Network speed', w: 4, h: 1 },
  { id: 'volume', label: 'Volume', w: 4, h: 1 },
  { id: 'events', label: 'Events', w: 4, h: 2 },
  { id: 'air', label: 'Air quality', w: 2, h: 2 },
  { id: 'sun', label: 'Sunrise & sunset', w: 2, h: 2 },
  { id: 'crypto', label: 'Crypto', w: 4, h: 2 },
  { id: 'news', label: 'News', w: 4, h: 2 },
  { id: 'focusstats', label: 'Focus', w: 2, h: 2 },
  { id: 'habits', label: 'Habits', w: 4, h: 2 },
  { id: 'water', label: 'Water', w: 2, h: 2 },
  { id: 'nextup', label: 'Next up', w: 4, h: 2 },
  { id: 'tip', label: 'Tip calculator', w: 4, h: 2 },
  { id: 'week', label: 'This week', w: 4, h: 2 },
  { id: 'quickapps', label: 'Quick apps', w: 4, h: 2 },
] as const

export type WidgetId = (typeof WIDGETS)[number]['id']

/** Every widget is on offer in the Widgets tab, in the order the user arranged them in Settings. */
export const orderedWidgets = (order: readonly WidgetId[] = []): WidgetId[] => {
  const known = order.filter((id, i) => WIDGETS.some((w) => w.id === id) && order.indexOf(id) === i)
  return [...known, ...WIDGETS.map((w) => w.id as WidgetId).filter((id) => !known.includes(id))]
}
export const DEFAULT_WIDGETS: WidgetId[] = orderedWidgets()

/**
 * Sizes, as on an iPhone: Small 2×2, Medium 4×2, Large 4×4, plus the two the
 * widgets started with (a Bar, 4×1, and a Wide, 6×2). Every widget has the one
 * it was drawn at (its native size) and may offer more; the user picks.
 */
export type SizeKey = 'S' | 'B' | 'M' | 'W' | 'L'
export const SIZE_DIMS: Record<SizeKey, { w: number; h: number }> = {
  S: { w: 2, h: 2 },
  B: { w: 4, h: 1 },
  M: { w: 4, h: 2 },
  W: { w: 6, h: 2 },
  L: { w: 4, h: 4 },
}
export const SIZE_NAMES: Record<SizeKey, string> = { S: 'Small', B: 'Bar', M: 'Medium', W: 'Wide', L: 'Large' }
const SIZE_ORDER: SizeKey[] = ['S', 'B', 'M', 'W', 'L']

const keyOf = (w: number, h: number): SizeKey => (SIZE_ORDER.find((k) => SIZE_DIMS[k].w === w && SIZE_DIMS[k].h === h) ?? 'S')

/** The sizes a widget draws besides its native one. Only widgets whose layout
 *  really changes at that size are listed: a bigger box is never just a stretch. */
const EXTRA_SIZES: Partial<Record<WidgetId, SizeKey[]>> = {
  clock: ['M', 'L'],
  calendar: ['S', 'L'],
  weather: ['S', 'L'],
  system: ['M', 'L'],
  batteries: ['M', 'L'],
  storage: ['M', 'L'],
  notes: ['M', 'L'],
  events: ['S', 'L'],
  githubgraph: ['L'],
  air: ['M'],
  sun: ['M'],
  crypto: ['S', 'L'],
  news: ['L'],
  focusstats: ['M', 'L'],
  habits: ['S', 'L'],
  water: ['M'],
  timer: ['B', 'L'],
  stopwatch: ['B', 'L'],
  nextup: ['B'],
  tip: ['S'],
  week: ['B'],
  quickapps: ['S', 'B'],
}

/** The widget's own size: what it was drawn at before sizes could be chosen. */
export const nativeSize = (id: WidgetId): SizeKey => {
  const widget = WIDGETS.find((w) => w.id === id)
  return keyOf(widget?.w ?? 2, widget?.h ?? 2)
}

/** Every size on offer for a widget, smallest first. */
export const sizesOf = (id: WidgetId): SizeKey[] => {
  const all = new Set<SizeKey>([nativeSize(id), ...(EXTRA_SIZES[id] ?? [])])
  return SIZE_ORDER.filter((k) => all.has(k))
}

/** The size the user picked for each widget; absent means native. */
export type WidgetSizes = Partial<Record<WidgetId, SizeKey>>

/** The size a widget is shown at: the user's pick if the widget still offers it, else native. */
export const sizeFor = (id: WidgetId, chosen?: WidgetSizes): SizeKey => {
  const pick = chosen?.[id]
  return pick && sizesOf(id).includes(pick) ? pick : nativeSize(id)
}

export const widgetSize = (id: WidgetId, chosen?: WidgetSizes) => SIZE_DIMS[sizeFor(id, chosen)]
export const widgetLabel = (id: WidgetId) => WIDGETS.find((widget) => widget.id === id)?.label ?? id
/** The Smart Stack holds the small ones. */
export const isSmallWidget = (id: WidgetId, chosen?: WidgetSizes) => sizeFor(id, chosen) === 'S'

/** Any widget can be a Home card; a bar (one unit high) sits centred in the card's height. */
export const canGoHome = (_id: WidgetId) => true

/** The cities the World clock can show. */
export const WORLD_CITIES = [
  { zone: 'America/Los_Angeles', label: 'Cupertino' },
  { zone: 'America/New_York', label: 'New York' },
  { zone: 'America/Toronto', label: 'Toronto' },
  { zone: 'America/Sao_Paulo', label: 'São Paulo' },
  { zone: 'Europe/London', label: 'London' },
  { zone: 'Europe/Paris', label: 'Paris' },
  { zone: 'Europe/Berlin', label: 'Berlin' },
  { zone: 'Asia/Dubai', label: 'Dubai' },
  { zone: 'Asia/Kolkata', label: 'Mumbai' },
  { zone: 'Asia/Singapore', label: 'Singapore' },
  { zone: 'Asia/Tokyo', label: 'Tokyo' },
  { zone: 'Australia/Sydney', label: 'Sydney' },
] as const

/** Coins on offer for the Crypto widget: CoinGecko's id, and the ticker to show. */
export const COINS = [
  { id: 'bitcoin', label: 'Bitcoin' },
  { id: 'ethereum', label: 'Ethereum' },
  { id: 'solana', label: 'Solana' },
  { id: 'ripple', label: 'XRP' },
  { id: 'dogecoin', label: 'Dogecoin' },
  { id: 'cardano', label: 'Cardano' },
  { id: 'the-open-network', label: 'Toncoin' },
  { id: 'litecoin', label: 'Litecoin' },
  { id: 'chainlink', label: 'Chainlink' },
  { id: 'polkadot', label: 'Polkadot' },
] as const
export const MAX_COINS = 6
export const CURRENCIES = [
  { id: 'usd', label: 'USD' },
  { id: 'eur', label: 'EUR' },
  { id: 'gbp', label: 'GBP' },
  { id: 'inr', label: 'INR' },
] as const

/** News sources the user can pick without finding a feed address. Each is the publisher's own public RSS. */
export const NEWS_SOURCES = [
  { id: 'https://feeds.bbci.co.uk/news/world/rss.xml', label: 'BBC World' },
  { id: 'https://feeds.npr.org/1001/rss.xml', label: 'NPR' },
  { id: 'https://www.theguardian.com/world/rss', label: 'The Guardian' },
  { id: 'https://hnrss.org/frontpage', label: 'Hacker News' },
  { id: 'https://feeds.arstechnica.com/arstechnica/index', label: 'Ars Technica' },
  { id: 'https://www.theverge.com/rss/index.xml', label: 'The Verge' },
] as const

/** The coins the Crypto widget follows until the user picks others. */
export const DEFAULT_COINS = ['bitcoin', 'ethereum', 'solana']

/** As many dials as fit a medium widget. */
export const MAX_CITIES = 4
export const DEFAULT_CITIES = ['America/Los_Angeles', 'America/New_York', 'Europe/London', 'Asia/Tokyo']

/** The widgets to show, in the order the user put them. Screen time is counted here, so it is always on offer;
 *  Agents shows only when turned on; a saved id that no longer exists is dropped. */
export const availableWidgets = (ids: WidgetId[], machine: { screenTime: boolean; agents?: boolean }): WidgetId[] =>
  ids.filter((id) => WIDGETS.some((widget) => widget.id === id) && (id !== 'screen' || machine.screenTime) && (id !== 'agents' || machine.agents === true))

/** The cards these widgets take on Home: bars share a card two at a time. */
export const homeCardCount = (ids: readonly WidgetId[]) => {
  const bars = ids.filter((id) => widgetSize(id).h === 1).length
  return ids.length - bars + Math.ceil(bars / 2)
}
