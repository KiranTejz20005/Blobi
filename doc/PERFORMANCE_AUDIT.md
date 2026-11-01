# Performance audit

Measurements for the V1 hardening pass. Only numbers that were actually taken are listed. Anything else is marked **Not measured** with the reason.

## Measurements

### Development build (`npm run dev`), idle

Taken from the Electron processes while the notch sat closed for about a minute. No pointer input.

| Metric | Result | Notes |
|---|---|---|
| Idle CPU (60 s) | about 12% of one core | Includes the Next.js dev server's file watching and the inspector. Not representative of users. |
| Working set, all Electron processes | 624 MB across 6 processes | Dev build with DevTools and inspector. Not representative. |
| Private memory | 338 MB | Same caveat. |

These numbers are noise for the release budget. They are kept so a later comparison has a starting point.

### Production build (`nextron build`), idle

**Not measured.** The build succeeded and the unpacked app (`dist/win-unpacked/NotchForYou.exe`) starts, then exits on its own with code 0 within seconds, with no output. The packaged app's window loads `app://./home` correctly, so the cause is somewhere else in startup. Until that is fixed, idle CPU and memory for the release build cannot be measured.

## Budget against the brief

| State | Target (brief) | Result |
|---|---|---|
| Idle after startup, RAM | 50–100 MB | Not measured (production) |
| Normal use, RAM | 80–150 MB | Not measured |
| Idle CPU | below 0.5% average | Not measured (production) |
| Memory growth over extended idle | none | Not measured |

## Known idle costs (from code reading, not measured)

These are the likely contributors to idle CPU in production. They need measuring before they are changed.

- `useUsage` polls every 2 s while the closed bar is mounted (`renderer/hooks/useUsage.ts`).
- `SystemWidgets` polls every 1.5 s and 2 s, `DevWidgets` every 3 s, `useFiles` every 15 s. These are inside the expanded views, so they should stop when the notch closes. Confirm that.
- The clipboard poll in `main/ipc/clipboard.ts` reads the clipboard every second. The history needs it.
- The main-process hit test runs every 60 ms (`main/main.ts`).
- `useNow` ticks once a minute while the clock is shown. Cheap.

## Not measured, and why

- **100 open/close cycles and 100 widget switches:** need pointer input on the real desktop. Not done, to avoid moving the user's cursor.
- **2-hour continuous run, 30-minute idle memory growth:** need a working production build that stays running (see above).
- **GPU usage:** needs a profiler on the target machine.
- **Startup time, cold and warm:** needs the production build to run.
- **Sleep and resume, display changes:** needs the user's hardware.

## Next steps

1. Find out why the packaged app exits on launch. Check the Windows event log for the exit, and run the app from the installed copy as well.
2. Measure idle CPU and memory for the production build over 5 and 30 minutes.
3. Gate the expanded views' timers on whether the notch is open, and measure again.
