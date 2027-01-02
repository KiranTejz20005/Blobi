# Remaining issues

What is not finished, not tested, or different from the Electron app. For whoever decides whether the native app can ship.

## Before a release

1. **The real installer has only been run silently.** `build.ps1` makes `target/dist/Blobi-Setup-2.0.0.exe` (19.6 MB). What was tried: a silent install beside an Electron Blobi that was not running, which left that one in place; a silent update over a running native Blobi, which it quit first; silent install, update and uninstall of the test build (`-Test`), and the step that removes the Electron version, against a stand-in for its uninstaller. Still to try, on a PC or account that can spare its Blobi: removing a real Electron Blobi (one installed for everyone needs an administrator), taking the hooks out of Claude Code and Cursor on uninstall, the installer's pages, and deleting the user's data on uninstall.
2. **Updates cannot install.** There is no signing key: `PUBLIC_KEY` in `blobi-shell/src/updater.rs` is a placeholder. Until then Blobi only says that a newer version exists. Make a minisign key, put its public half there, and sign releases: the release workflow writes `latest.json` with an empty `signature`, which then has to hold the installer's signature.
   - Blobi looks at `releases/latest/download/latest.json` of this repository, as often as "Check automatically" in Settings says (daily by default). While the repository is private, GitHub does not serve that file to the app, so the check fails until the releases are public.
3. **The exe is not signed**, so Windows SmartScreen may warn about it.
4. **Try these by hand.** None of them could be tested here:
   - dragging files out of the shelf, and in from Explorer (dropping was only tested by script)
   - typing Chinese, Japanese or Korean
   - dictation with a real microphone, and unplugging it meanwhile
   - headphones connecting
   - two or more displays with different scaling
   - sleep and resume
   - pulling the companion out to the desktop
   - tooltips
   - the banners for an agent and its subagents finishing, which have no reference picture yet
   - smoothness on displays other than the 165 Hz one it was measured on

## Looks

326 pictures were compared with the original; 310 match. The other 16:

| Pictures | Why |
|---|---|
| card-reminder-open, card-reminder-open-none, home-lyrics, settings-phone-history, settings-widgets, settings-widgets-set, widget-system-none | The picture matches; the check of text positions reports differences that cannot be seen |
| home-tasks-done, widget-crypto-S, widget-crypto-native, widget-weather-native | Slightly different smoothing of edges |
| desktop-note | A doubled glow is about 5 of 255 levels off |
| settings-general, settings-displays, settings-search | On purpose: the settings of the strip and of Control Center are gone |
| home-edit-row | On purpose: Electron dims the widgets that can be added and not the ones that cannot |

The notch in the Glass style has no reference picture, because what is behind it changes. Compare that one by eye.

## Differences from the Electron app

**On purpose**

- The strip at the top right (battery, Wi-Fi, Control Center, Focus, clock) and Control Center are gone, with Ctrl+Alt+H and their three settings. The reference pictures were taken again from the original with its strip switched off. What was saved for those settings stays in the settings file and does nothing.
- The phone server starts when the pairing view in Settings opens. Electron started it at launch, so after a restart a paired phone has to wait for that.
- Dictation uses Windows' offline speech recognition. Expect it to be less accurate than Chrome's.
- A click on the notch takes the keyboard only when something in it is typed in, or it is pinned. The keyboard goes back afterwards.
- The clipboard is watched by event, no longer by polling.
- Autostart respects being switched off in Task Manager.
- "Open file" on a script or program opens Notepad when VS Code is missing. Electron ran it.
- The time field is always 24-hour.
- The badge for an alert goes away once it is dealt with.
- Coding agents have a design of their own. Each tool is a small creature (`companion/blobling.rs`) that is met in the pill beside the notch, its card, its chat, the dock and the notch when it asks for something. The pill shows one for every running session (three, then a number) and speaks only when it has something to say. A request reads as a question ("Can I run this?"). The pictures of these views in `parity/ref` show Electron's design, so they no longer match.
- One-line text that ends in an ellipsis keeps the tails of its letters where its line is tight.
- A hint that would only repeat what can be read in full is not shown.
- A card without a frame (the only one on Home, or in the stack) has no border either.

**Side effects**

- Windows 11's snap layouts do not appear over the maximise button in Settings.
- The graphics card stays ready while the notch is closed, so that opening does not stutter. That keeps about 50 MB more reserved, most of it not in RAM.
- What moves for ever costs processor time for as long as it is on show, such as music and the badge of a working agent: see [performance.md](performance.md).
- What grows under the pointer grows smoothly. In Electron it jumps to its new size.
- The Settings page that was open last is forgotten once, at the upgrade.

## Known faults

Kept from Electron unless it says otherwise. [feature-matrix.md](feature-matrix.md) lists the smaller ones per feature.

| Fault | Effect |
|---|---|
| Desktop companions do not come back after a restart | They have to be pulled out again |
| `git status` failing looks like a clean repository | The Local Git widget can be wrong |
| Repeating calendar events stop after 2,000 steps | Very old daily events vanish |
| Antigravity's list of changes stays at the first edit | Later edits are missing |
| Every agent event sends all stored changes again | Wasted work with long sessions |
| Downloads on the phone that stall hold one of 8 threads each (Rust only) | Eight of them block further downloads |
| The fallback tunnel over SSH does not check the server's key | Someone on the network path could pose as it |
| A panic ends the app (Rust only) | Windows starts it again |

## In the repository

- The Electron app, the website, the Android remote and the Tauri shell are in `archive/`. The Tauri shell does not build from there.
- **Workflows.** `.github/workflows/ci.yml` builds and tests on Windows for every push and pull request. `release.yml` builds the installer for a `v*` tag and puts it on a draft release, which is published by hand. The old Electron workflow is in `archive/.github`, where GitHub does not run it.
- Faults B13 and B20 to B22 of the [audit](audit-backend.md) are only in the Tauri shell and were left alone.
- `npm ci` reports 17 known vulnerabilities in the Electron app's packages. The native app uses none of them.

## To try by hand (Files, screenshots, dock)

Checked by unit tests and on Windows CI, not yet on a screen:

- Hover each dock circle (Home, Agent chat, Edit Home, Keep open, Close Blobi) with the dock at the bottom, left and right: the name sits inside its pill.
- Win+PrtScn and Win+Shift+S on a PC that has never taken a screenshot: the capture card opens within about 15 seconds of the Screenshots folder appearing, and only on the display under the pointer.
- Move the Screenshots folder (its Properties > Location) and take another: it is still caught.
- Files page: a screen recording from Snipping Tool shows with "Recording"; Ctrl and Shift clicks, Select all, Copy (paste into a chat or a folder), Save to Shelf, Pin, Remove from list, Move to Recycle Bin.
- Shelf: pin a file, Clear keeps it; set "Clear the shelf after" to 1 day and check an older file leaves while the pinned one stays.
- Settings > Look > Tabs: the arrows reorder the dock at once.
