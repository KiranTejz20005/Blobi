import type { SectionId } from './nav'

/**
 * What the settings search knows about. `id` is the row's `data-setting` attribute,
 * so a result can scroll to it and light it; a page with no single row (Account,
 * Phone Remote) has none and simply opens. Keywords are the words people use for a
 * setting that are not in its name.
 */
export interface SettingEntry {
  id?: string
  title: string
  section: SectionId
  keywords?: string
}

export const SETTINGS_INDEX: SettingEntry[] = [
  // Home
  { id: 'card-companion', title: 'Companion card', section: 'notch', keywords: 'home glance avatar bot pet' },
  { id: 'card-music', title: 'Now playing card', section: 'notch', keywords: 'home glance music media song spotify player' },
  { id: 'card-tasks', title: 'Tasks card', section: 'notch', keywords: 'home glance todo list' },
  { id: 'card-status', title: 'Status card', section: 'notch', keywords: 'home glance microphone camera battery privacy usage' },
  { id: 'home-widgets', title: 'Widgets on Home', section: 'notch', keywords: 'cards glance pick show' },
  { id: 'claude-sessions', title: 'Claude sessions', section: 'notch', keywords: 'agents terminal code ai' },
  { id: 'smart-stack', title: 'Smart Stack', section: 'notch', keywords: 'small widgets scroll flip' },
  { id: 'ai-usage', title: 'AI usage', section: 'notch', keywords: 'claude codex cursor limits quota' },
  { id: 'closed-right', title: 'Closed notch: right side', section: 'notch', keywords: 'time clock screen time collapsed bar' },
  { id: 'catch-screenshots', title: 'Open on screenshot', section: 'notch', keywords: 'capture catch shutter' },
  { id: 'clipboard-history', title: 'Clipboard history', section: 'notch', keywords: 'copy paste flyout retention privacy local' },
  { id: 'clipboard-retention', title: 'Clipboard history size', section: 'notch', keywords: 'clipboard count entries' },

  // Widgets
  { title: 'Widget sizes', section: 'widgets', keywords: 'small medium large resize S M L bar' },
  { title: 'Widget order', section: 'widgets', keywords: 'arrange drag reorder' },
  { id: 'opt-weather', title: 'Weather city and units', section: 'widgets', keywords: 'temperature celsius fahrenheit location air quality sun sunrise sunset' },
  { id: 'opt-events', title: 'Calendar link (Events)', section: 'widgets', keywords: 'ics google outlook icloud agenda calendar events url' },
  { id: 'opt-github', title: 'GitHub token and local repository', section: 'widgets', keywords: 'pull requests reviews contributions git repo folder pat access token' },
  { id: 'opt-news', title: 'News source', section: 'widgets', keywords: 'rss feed headlines bbc npr guardian' },
  { id: 'opt-crypto', title: 'Crypto coins and currency', section: 'widgets', keywords: 'bitcoin ethereum prices usd eur coingecko' },
  { id: 'opt-world', title: 'World clock cities', section: 'widgets', keywords: 'time zones' },
  { id: 'opt-countdown', title: 'Countdown', section: 'widgets', keywords: 'date birthday days left event' },
  { id: 'opt-water', title: 'Water goal', section: 'widgets', keywords: 'glasses drink hydration' },

  // Companion
  { id: 'companion-character', title: 'Companion character', section: 'companion', keywords: 'avatar bot photo pal' },
  { id: 'companion-mode', title: 'Companion mode', section: 'companion', keywords: 'focus reminder time screen time' },
  { id: 'companion-sleep', title: 'Companion sleep', section: 'companion', keywords: 'night idle' },

  // Phone, Account, Screen time
  { title: 'Phone Remote', section: 'phone', keywords: 'mobile browser qr approve permissions terminal' },
  { title: 'About Blobi', section: 'account', keywords: 'open source github contributors local' },
  { title: 'Screen time', section: 'usage', keywords: 'apps usage report week' },

  // Look
  { id: 'theme', title: 'Theme', section: 'layout', keywords: 'color palette catppuccin tokyo night nord dracula rose pine apple dark' },
  { id: 'notch-position', title: 'Notch position', section: 'layout', keywords: 'left center right align' },
  { id: 'notch-style', title: 'Notch style', section: 'layout', keywords: 'glass blur default black material' },
  { id: 'text-size', title: 'Text size', section: 'layout', keywords: 'scale font zoom large dpi' },
  { id: 'music-glow', title: 'Music glow', section: 'layout', keywords: 'ambient light video' },
  { id: 'tabs-size', title: 'Tabs size', section: 'layout', keywords: 'dock buttons large bigger icons' },
  { id: 'tabs-position', title: 'Tabs position', section: 'layout', keywords: 'dock left bottom right' },
  { id: 'apps-show', title: 'Apps bar', section: 'layout', keywords: 'most used favourites favorites tray launcher' },
  { id: 'apps-position', title: 'Apps bar position', section: 'layout', keywords: 'side left bottom right' },
  { id: 'apps-on', title: 'Apps bar: show on', section: 'layout', keywords: 'views tabs home widgets files' },

  // General
  { id: 'keyboard-shortcut', title: 'Open with keyboard', section: 'general', keywords: 'shortcut hotkey ctrl alt space' },
  { id: 'control-center-shortcut', title: 'Control Center shortcut', section: 'general', keywords: 'volume brightness hud ctrl alt h' },
  { id: 'hide-notch-shortcut', title: 'Hide notch shortcut', section: 'general', keywords: 'tray hide show visible ctrl alt b' },
  { id: 'layout-file', title: 'Export or import layout', section: 'general', keywords: 'backup json save restore' },
  { id: 'screentime-track', title: 'Count screen time', section: 'general', keywords: 'track usage privacy' },
  { id: 'screentime-clear', title: 'Clear screen time', section: 'general', keywords: 'delete reset privacy' },
  { id: 'start-with-windows', title: 'Start with Windows', section: 'general', keywords: 'startup boot login autostart' },
  { id: 'display', title: 'Display', section: 'general', keywords: 'monitor screen multi' },
  { id: 'hide-fullscreen', title: 'Hide in fullscreen', section: 'general', keywords: 'games video f11' },
  { id: 'hide-screenshots', title: 'Hide in screenshots', section: 'general', keywords: 'recording sharing capture' },
  { id: 'shrink-browsers', title: 'Shrink over browsers', section: 'general', keywords: 'tuck tabs chrome edge firefox' },
  { id: 'menu-bar-strip', title: 'Menu bar on the right', section: 'general', keywords: 'control center wifi focus clock status icons strip' },
  { id: 'menu-bar-inset', title: 'Avoid window buttons', section: 'general', keywords: 'chrome edge cursor close minimize maximize gutter' },
  { title: 'Updates', section: 'general', keywords: 'version check upgrade' },
]

/** Lower case, accents off, so "rosé" finds "rose". */
const fold = (text: string) => text.normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase()

/**
 * The entries that match every word typed, best first: a title that starts with the
 * query, then a title that has it, then a keyword. `sectionLabel` lets the section's
 * name count too ("look theme").
 */
export function searchSettings(query: string, sectionLabel: (id: SectionId) => string): SettingEntry[] {
  const words = fold(query).split(/\s+/).filter(Boolean)
  if (words.length === 0) return []
  const scored: { entry: SettingEntry; score: number }[] = []
  for (const entry of SETTINGS_INDEX) {
    const title = fold(entry.title)
    const rest = fold(`${entry.keywords ?? ''} ${sectionLabel(entry.section)}`)
    let score = 0
    let all = true
    for (const word of words) {
      if (title.startsWith(word)) score += 4
      else if (title.split(/[\s:]+/).some((t) => t.startsWith(word))) score += 3
      else if (title.includes(word)) score += 2
      else if (rest.split(/\s+/).some((t) => t.startsWith(word))) score += 1
      else {
        all = false
        break
      }
    }
    if (all) scored.push({ entry, score })
  }
  return scored.sort((a, b) => b.score - a.score).map((s) => s.entry)
}
