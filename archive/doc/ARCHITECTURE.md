# Architecture

The production architecture and the runtime lifecycle. The developer-level Windows API detail is in [HowItWorks.md](HowItWorks.md), and the feature list is in [Functionality.md](Functionality.md). This file does not repeat them.

## Processes

| Process | Code | Role |
|---|---|---|
| Electron main | `main/` | Owns the notch window, system integration, IPC handlers, and the timers that sample the system. |
| Preload | `main/preload.ts` | Exposes `window.bridge` (`invoke`, `send`, `on`, `pathOf`) to the page. The only bridge to the main process. |
| Renderer | `renderer/` (Next.js, static export into `app/`) | The notch UI: React 19, Motion, Tailwind v4. |
| SMTC worker | `main/smtc-worker.ts` | Reads Windows media session state (copied to `app/` at dev start). |

The notch window is a single transparent, always-on-top, full-width strip. Its geometry and motion live in the renderer, so the window itself doesn't resize for each view.

## Window security

- `contextIsolation: true`, `nodeIntegration: false`, `sandbox: true`.
- Navigation away from the app's pages is refused (`will-navigate`), and `window.open` is denied.
- The preload bridge is generic. It is listed as a known limitation in [KNOWN_LIMITATIONS.md](KNOWN_LIMITATIONS.md).

## Runtime lifecycle

1. **Start:** `main/main.ts` creates the notch window, registers IPC handlers (`main/ipc/index.ts`), and starts the updater, text-scale watcher, and hit test.
2. **Closed:** the notch shows the collapsed bar: clock, focus countdown, media, AI limits, and privacy dots. Widgets in the closed bar keep their own timers.
3. **Open:** hover, pin, or keyboard opens the notch. The expanded views mount, and their polling hooks start.
4. **Close:** the views unmount, and their timers stop with them.
5. **Quit:** the Power button sends `app:quit`.

## Timers in the main process

| Timer | Interval | File | Purpose |
|---|---|---|---|
| Hit test | 60 ms | `main.ts` | Click-through: decides when the notch takes pointer input. |
| Clipboard poll | 1 s | `ipc/clipboard.ts` | Records copied text for the Clipboard widget. |
| Usage sampler | on demand | `ipc/usage.ts` | Runs while the renderer asks for usage, and stops when it stops. |
| Screen time save | periodic | `ipc/screentime.ts` | Writes the day's counts to disk. |
| Updater check | periodic | `updater.ts` | Checks for a new release. |

## Persistence

- Settings, notes, todos and reminders: `desknotch-store.json`, with a `.bak` copy.
- Screen time: `screentime.json`, with a `.bak` copy.
- Clipboard history is kept in memory only and is never written to disk.
