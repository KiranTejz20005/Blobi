/**
 * SF Symbols–aligned glyphs for every widget (Lucide stand-ins on Windows).
 * One visual language: 14pt optical size, stroke 2.2, currentColor.
 * Mapping follows Apple HIG icons.md common actions where a match exists.
 *
 * Callers: WidgetArranger.tsx (Home / All lists), WidgetsSection.tsx (optional).
 * No prior shared glyph map existed (Glob: zero matches for widgetIcons.*).
 */
import React from 'react'
import {
  Activity,
  AirVent,
  AppWindow,
  BatteryMedium,
  Bell,
  Calendar,
  CalendarDays,
  CalendarRange,
  CircleDollarSign,
  ClipboardList,
  Clock,
  CloudSun,
  Code2,
  Cpu,
  Download,
  Droplet,
  FolderGit2,
  Gauge,
  GitBranch,
  Globe,
  HardDrive,
  Hash,
  Headphones,
  LayoutGrid,
  ListTodo,
  Moon,
  Newspaper,
  Percent,
  Search,
  Sparkles,
  StickyNote,
  Sun,
  Sunrise,
  Timer,
  ToggleLeft,
  Trophy,
  Wind,
  type LucideIcon,
} from 'lucide-react'
import type { WidgetId } from '../../lib/widgets'

/** SF Symbol name (for docs) → Lucide stand-in used in the product. */
export const WIDGET_ICON: Record<WidgetId, LucideIcon> = {
  calendar: Calendar,
  agenda: CalendarDays,
  clock: Clock,
  worldclock: Globe,
  weather: CloudSun,
  wind: Wind,
  batteries: BatteryMedium,
  system: Cpu,
  storage: HardDrive,
  notes: StickyNote,
  reminders: Bell,
  tasks: ListTodo,
  timer: Timer,
  stopwatch: Timer,
  progress: Trophy,
  nowplaying: Headphones,
  toggles: ToggleLeft,
  calculator: Hash,
  converter: Percent,
  search: Search,
  countdown: Timer,
  screen: Gauge,
  screenweek: Activity,
  github: GitBranch,
  githubgraph: GitBranch,
  gitrepo: FolderGit2,
  agents: Sparkles,
  clipboard: ClipboardList,
  claudetasks: Sparkles,
  cursor: Code2,
  downloads: Download,
  brightness: Sun,
  network: Activity,
  volume: Headphones,
  events: CalendarRange,
  air: AirVent,
  sun: Sunrise,
  crypto: CircleDollarSign,
  news: Newspaper,
  focusstats: Moon,
  habits: Trophy,
  water: Droplet,
  nextup: Bell,
  tip: Percent,
  week: CalendarDays,
  quickapps: AppWindow,
}

/** Accent tint for the icon chip in Settings (matches each widget's Title color family). */
export const WIDGET_TINT: Record<WidgetId, string> = {
  calendar: 'var(--color-ios-red)',
  agenda: 'var(--color-ios-red)',
  clock: 'var(--color-ios-orange)',
  worldclock: 'var(--color-ios-blue)',
  weather: 'var(--color-ios-teal)',
  wind: 'var(--color-ios-teal)',
  batteries: 'var(--color-ios-green)',
  system: 'var(--color-ios-purple)',
  storage: 'var(--color-ios-indigo)',
  notes: 'var(--color-ios-yellow)',
  reminders: 'var(--color-ios-orange)',
  tasks: 'var(--color-ios-blue)',
  timer: 'var(--color-ios-orange)',
  stopwatch: 'var(--color-ios-orange)',
  progress: 'var(--color-ios-green)',
  nowplaying: 'var(--color-ios-pink)',
  toggles: 'var(--color-ios-blue)',
  calculator: 'var(--color-ios-orange)',
  converter: 'var(--color-ios-teal)',
  search: 'var(--color-ios-gray)',
  countdown: 'var(--color-ios-purple)',
  screen: 'var(--color-ios-purple)',
  screenweek: 'var(--color-ios-purple)',
  github: '#ffffff',
  githubgraph: '#ffffff',
  gitrepo: 'var(--color-ios-green)',
  agents: 'var(--color-ios-orange)',
  clipboard: 'var(--color-ios-orange)',
  claudetasks: 'var(--color-ios-orange)',
  cursor: 'var(--color-ios-blue)',
  downloads: 'var(--color-ios-blue)',
  brightness: 'var(--color-ios-yellow)',
  network: 'var(--color-ios-blue)',
  volume: 'var(--color-ios-pink)',
  events: 'var(--color-ios-red)',
  air: 'var(--color-ios-teal)',
  sun: 'var(--color-ios-orange)',
  crypto: 'var(--color-ios-orange)',
  news: 'var(--color-ios-pink)',
  focusstats: 'var(--color-ios-indigo)',
  habits: 'var(--color-ios-green)',
  water: 'var(--color-ios-blue)',
  nextup: 'var(--color-ios-orange)',
  tip: 'var(--color-ios-green)',
  week: 'var(--color-ios-blue)',
  quickapps: 'var(--color-ios-indigo)',
}

export const WidgetGlyph: React.FC<{ id: WidgetId; size?: number; className?: string }> = ({ id, size = 14, className = '' }) => {
  const Icon = WIDGET_ICON[id] ?? LayoutGrid
  const tint = WIDGET_TINT[id] ?? 'var(--color-ios-blue)'
  return (
    <span
      className={`grid shrink-0 place-items-center rounded-[8px] ${className}`}
      style={{ width: size + 12, height: size + 12, background: `color-mix(in srgb, ${tint} 22%, transparent)`, color: tint }}
      aria-hidden
    >
      <Icon size={size} strokeWidth={2.2} />
    </span>
  )
}
