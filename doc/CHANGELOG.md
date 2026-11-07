# Changelog

Meaningful changes made during V1 hardening. Newest first.

## 1.2.0: Free-hand desktop companions, system tray, control center & clipboard flyout

### Added
- **Free-hand desktop companions**: drag companions anywhere across Windows and multi-monitor setups; drag down out of Notch to spawn on desktop.
- **Companion task & comment management**: assign distinct tasks per companion with completion tracking and celebration effects; pin remarks as speech bubbles floating above the pal.
- **Multi-companion support**: run multiple independent companions simultaneously (Mochi, Bun, Pip, Toasty, Jelly, Cloudy, Boba, Pengu, Waffle).
- **Windows system tray menu**: tray icon with Show/Hide Notch quick toggle, Settings, and Quit.
- **Mac-style control center**: quick audio, brightness, network, and system toggles accessible directly from the island.
- **Clipboard history flyout**: search, preview, and paste recent clips directly from the notch.
- **Rebrand to Blobi**: modernized app identity across documentation, configurations, and assets.

### Version
- Bumped `package.json` to `1.2.0`.

## 1.1.3: Production typecheck fixes for CI release

### Fixed
- Renderer build errors blocking GitHub Release (lucide icon name, unused imports, `useReducedMotion` nullability for `barSlot`).

### Version
- Bumped `package.json` to `1.1.3`.

## 1.1.2: Release build command fix

### Fixed
- **Release CI:** use `nextron build --win --publish always` (not electron-builder args after `--`); `electron-builder.release.yml` for NSIS-only GitHub artifacts.

### Version
- Bumped `package.json` to `1.1.2`.

## 1.1.1: GitHub Release installer fix

### Fixed
- **Release CI:** timezone-stable sun test; `postinstall` for native modules; NSIS-only publish (Store `.appx` stays local/Partner Center).
- **GitHub Releases:** tag push now produces `Blobi Setup *.exe` and `latest.yml`.

### Version
- Bumped `package.json` to `1.1.1`.

## 1.1.0: Open source island features

### Added
- **Notification center** on the dock rail: recent Windows toasts buffered in the main process, dismiss and clear-all, linked to the existing closed-bar notification moment.
- **Compact now playing** on the closed pill: album art, scrolling title, one LRCLIB-synced lyric line, and a thin progress readout (280px bar width while playing).
- **Open-source desktop mode** (`shared/config/openSource.ts`): all features unlocked locally; Settings **About** replaces Account & Pro (GitHub, local-first copy).
- **Motion and bar typography**: shared tokens in `renderer/lib/motion.ts`, `AnimatedPhrase`, improved `ScrollingText` and `Rolling`, reduced-motion paths.
- **GitHub Actions release** workflow: push a semver tag (e.g. `1.1.0`) to build the Windows NSIS installer and publish to GitHub Releases.
- **MIT License** at repo root.

### Changed
- Desktop companion: persistent companion store, richer desktop companion window, companion task tests.
- Settings search/nav labels for About.

### Version
- Bumped `package.json` to `1.1.0`.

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
