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
  { id: 'timer', label: 'Pomodoro', w: 4, h: 1 },
  { id: 'stopwatch', label: 'Stopwatch', w: 4, h: 1 },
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
] as const

export type WidgetId = (typeof WIDGETS)[number]['id']

/** Every widget is on offer in the Widgets tab, in the order the user arranged them in Settings. */
export const orderedWidgets = (order: readonly WidgetId[] = []): WidgetId[] => {
  const known = order.filter((id, i) => WIDGETS.some((w) => w.id === id) && order.indexOf(id) === i)
  return [...known, ...WIDGETS.map((w) => w.id as WidgetId).filter((id) => !known.includes(id))]
}
export const DEFAULT_WIDGETS: WidgetId[] = orderedWidgets()

export const widgetSize = (id: WidgetId) => {
  const widget = WIDGETS.find((w) => w.id === id)
  return { w: widget?.w ?? 2, h: widget?.h ?? 2 }
}
export const widgetLabel = (id: WidgetId) => WIDGETS.find((widget) => widget.id === id)?.label ?? id
/** The Smart Stack holds the small ones. */
export const isSmallWidget = (id: WidgetId) => {
  const { w, h } = widgetSize(id)
  return w === 2 && h === 2
}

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
