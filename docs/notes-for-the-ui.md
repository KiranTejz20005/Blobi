# What the native UI has to respect

Collected from the shell and backend work. Each point is a contract the UI relies on.

## Shell (`blobi-shell`)
- The exe needs a Common Controls 6 manifest: copy the two linker lines of `blobi-shell/build.rs`.
- `Shell::start` works once per process. `Notches` and `NotchVisible` arrive before it returns.
- On `ShellEvent::Quit`, leave the message loop, then call `shutdown()` on the UI thread.
- Call `window_closed(label)`, `companion_moved(id, x, y)` (physical pixels, at the end of a drag), `capture_excluded(window)` when making a window, `displays_changed()` on `WM_DPICHANGED`.
- Events carry physical pixels; channels carry DIPs.
- `invoke` answers each call exactly once, in order of asking.
- `glass:source` is an error: a native window captures its own display. `notch:bounds` does nothing.
- `update:get` can say `available`: newer, but it cannot be verified, so nothing is installed.
- Sandbox (`Options::sandbox`) refuses anything that reaches outside the PC or touches agent settings.

## Services
- `agents:send` returns false when a typed message cannot answer a permission request; the request stays.
- `agents:get` has `setupError` when an agent's settings file could not be read. Show it.
- `github:has-token` / `github:set-token` are the only ways to the GitHub token; settings never hold it.
- `phone:get-info` starts the phone server. Ask only while the pairing view is open.
- Exporting settings: use the `LAYOUT_KEYS` filter of `GeneralSection.tsx`; a plain export holds the private calendar link.
- Register services inside the tokio runtime, or call `blobi_services::set_runtime(handle)` first.

## Known and left
- `archive/src-tauri/shell/visibility.rs` still saves `notchHidden` through the whole settings object, which the store now ignores. That shell goes away with the rewrite.
- `blobi-net/assets/mobile_app.html` puts agent text on the page as HTML. To be fixed before release.
- Dragging files out runs on its own thread; if it does not follow the pointer, call `blobi_win::desk::files::drag(&files)` on the UI thread.
