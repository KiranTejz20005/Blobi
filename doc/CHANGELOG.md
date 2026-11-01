# Changelog

Meaningful changes made during V1 hardening. Newest first.

## Unreleased: V1 hardening

### Changed
- **Dock and sidebar icons** are now drawn in an SF Symbols style (house, grid, check-circle, folder, gear, padlock, power, pencil). The selected dock icon is filled. The Settings sidebar uses the same set, on coloured tiles, with a divider before Screen time and General.
- **Settings sidebar** is wider, with taller rows, clearer selection, and keyboard focus rings.
- **Settings sidebar** no longer shows a GitHub link. Support remains, except in the Store build.
- **Dependencies** updated with `npm audit fix`: production audit went from 3 vulnerabilities (Next.js critical, sharp and source-map-js high) to 0. Next.js moved from 16.3.5 to 16.4.3.
- **Main window security flags** are set explicitly: `contextIsolation: true`, `nodeIntegration: false`, `sandbox: true`. Navigation away from the app's own pages is refused, and `window.open` is denied.

### Removed
- The GitHub link and its logo from the Settings sidebar. The `app:open-repo` handler remains in the main process and nothing calls it.

### Version
- `package.json` is at `1.0.5`. It was set to `1.0.0` earlier and found back at `1.0.5`. Decide the V1 version number before publishing.
