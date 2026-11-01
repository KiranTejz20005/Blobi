# Known limitations

What is not finished, not verified, or deliberately left for later. Each item says why.

## Security

- **The preload exposes a generic bridge.** `window.bridge.invoke` and `send` accept any channel name, so the page can call any `ipcMain.handle` channel. The fix is an allowlist of channel names in `main/preload.ts`, checked against every channel the renderer uses. Not done yet because it touches around forty channels and needs a full run of every widget to confirm nothing breaks.
- **Dependency vulnerabilities** have not been audited with `npm audit` in this pass.

## Performance

- **Timers keep running while the notch is closed.** Several hooks poll on fixed intervals with no check for visibility, for example `useUsage` every 2 s and the clipboard poll in `main/ipc/clipboard.ts` every 1 s. The clipboard poll is needed, because the history is recorded while the app runs. The rest are the next target for idle CPU.
- **The main-process hit test runs every 60 ms** (`main/main.ts`). It keeps click-through working and has not been measured.
- **The clock ticks every minute** while closed. This is cheap and is kept.
- **Idle CPU and memory** are measured only for a development build. See `PERFORMANCE_AUDIT.md`.

## Testing

- **Only four unit tests** exist (`npm test`, in `tests/widgets.test.ts`). There are no UI or integration tests.
- **No lint script** is configured in `package.json`.
- **Benchmarks that need interaction** (100 open/close cycles, 100 widget switches) have not been run. They need a real pointer, which was not used in this pass.
- **Installer, uninstaller, Store package and clean-machine tests** have not been run.

## Platform

- **Sleep and resume, display changes and multi-monitor setups** have not been tested in this pass.
- **Windows 10 support** has not been verified on a Windows 10 machine.

## Deferred features

These appear in `doc/Functionality.md` as planned and are not part of V1:

- Weather icon, battery and Bluetooth battery on the closed notch.
- Volume slider, focus / do-not-disturb toggle, notification peek and thermals.
- Calendar events source.
- Widgets for Mail, Dropbox, GitHub, Linear, Supabase, Voice Memo and Currency. These need an account or a Windows data source.
