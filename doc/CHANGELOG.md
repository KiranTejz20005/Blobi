# Changelog

Meaningful changes made during V1 hardening. Newest first.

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
