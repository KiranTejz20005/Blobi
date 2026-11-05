# Changelog

Meaningful changes made during V1 hardening. Newest first.

## Unreleased: design revamp

### Added
- **Geist and Geist Mono**, bundled (variable fonts, work offline), with a type scale (`t-display` … `t-eyebrow`) that sets size, weight, leading and tracking together.
- **Widget sizes**: Small, Medium and Large (plus the original Bar and Wide) per widget. Right-click a widget in the Widgets tab, or use the chips in Settings → Widgets. Clock, Calendar, Weather, Batteries, CPU, Storage and Notes redraw for each size.
- **Eight widgets with real data**: Events (any calendar's private ICS link), Air quality and UV, Sunrise & sunset (computed locally), Crypto (CoinGecko), News (a publisher's own RSS), Focus stats, Habits and Water. Each says what it needs instead of showing placeholder values, and nothing touches the network until you set it up.
- **Calendar and Agenda** now merge calendar events with reminders; the large Calendar marks days that have events.
- **Settings search** (Ctrl+K in the Settings window): finds a setting by name or by what it does, opens its section and lights the row.
- **Widget options** in Settings are folded cards that show what still needs setting up (a city, a link, a date).

### Changed
- `SettingsPanel.tsx` (1,300 lines) split into `components/settings/`: types, controls, fields, search, and one file per section.
- Notch: the shell, its corners and its bar share one spring and cannot drift apart; a fast flick away closes with a little overshoot; the dock and tray leave by the way they came, quickly and without taking clicks.
- Keyboard actions (the shortcut, Esc) open and close the notch at once. Reduced motion gives a short even tween, not a spring.
- Bounds are sent to the main process only when they change, instead of four times a second.
- Glass falls back to a solid surface, and stops capturing the screen, when Windows' Transparency effects are off.
- Clearing screen time takes a second tap.

## 1.0.6: Testing release

### Added
- **Dynamic Satellite Islands**: Companion activities, timer progress, downloads, and agent status live in interactive satellite orbs beside the notch.
- **Claude Agent interactive prompts**: Direct permissions and questions (`AskUserQuestion`) displayed in the notch with one-click responses sent back to Claude Code.
- **Line-synced and plain lyrics**: Real-time LRCLIB integration in the media tile with animated line tracking.

### Fixed
- **Runtime single-instance lock**: Added `app.requestSingleInstanceLock` in main process to prevent multi-process startup conflicts and file locking issues.
- **Client hydration error**: Guarded home page renderer with client-mount check to eliminate React 19 hydration mismatch (#418).
- **Download placeholder filtering**: Prevented unconfirmed Chrome temporary download filenames from polluting the activity display.

### Version
- Bumped `package.json` to `1.0.6`.
