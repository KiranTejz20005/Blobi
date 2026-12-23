# Notch UI audit (for the native Rust rebuild)

Scope: `renderer/pages`, `renderer/components/notch`, `renderer/components/ui`, the non-grid views in `renderer/components/widgets`, their hooks and libs, `globals.css`, and the parts of `main/` that decide how the notch window behaves. The widget grid and Settings are covered by another document.

How this was made: by reading source and the images in `resources/`. **The app was not run**, so nothing here is a runtime measurement. Statements that need a run to confirm are marked **[needs run]**. Paths are relative to `Blobi/`; `home.tsx` means `renderer/pages/home.tsx`, `Chassis` means `renderer/components/notch/NotchChassis.tsx`, `Collapsed` means `renderer/components/notch/CollapsedStatus.tsx`. All sizes are logical px (before text-size zoom and DPI).

`renderer/lib/bridge.ts` is an existing Tauri shim with the same channel names as Electron's preload (`send`, `invoke`, `on`, `pathOf`). Channel names below apply to both.

---

## 1. Window and geometry model

### 1.1 The strip window

| Property | Value | Source |
|---|---|---|
| Count | One window per chosen display (`primary` default, `all`, or a display id; a missing id falls back to primary) | `main/display.ts` |
| Rect | Display **work area** x, y, width; height 640 | `main/main.ts:41`, `main/display.ts` |
| Style | Transparent, frameless, no shadow, fixed, not in taskbar, type `toolbar`, always on top at `screen-saver` level, on all workspaces, title `Blobi` | `main/main.ts:69-101` |
| Mouse | Click-through by default (`setIgnoreMouseEvents(true, {forward:true})`) | `main/main.ts:104` |
| Focus | Shown without activation. Focus is taken only when pinned or opened by keyboard | `main/main.ts:184-203` |

Consequences of using the work area: with a taskbar at the top the notch hangs under it; with a taskbar on the left the strip, and so the centred notch, shifts right.

When displays change the windows are moved, not rebuilt.

### 1.2 Hit testing

1. The renderer reports a list of rects (`notch:bounds`): every element marked `data-notch-part`, plus the shell.
2. Main polls the cursor every **60 ms**, for as long as the window is visible (`main/main.ts:146`). It converts to page coordinates: `(screen - window) / zoom`.
3. If the position changed it sends `notch:cursor {x, y}` (`:136`), **including when the cursor is far from the notch**.
4. Inside any rect: accept mouse. Outside: click-through (`:141`).

The renderer reports bounds on resize, 500 ms after a change, and every 250 ms while open, while a satellite is shown, or while a dialog is up. Reports are deduplicated to 0.1 px (`Chassis:459-498`, `lib/geometry.ts`). The event `notch:report-bounds` forces one.

A native build owns both sides and can use `WM_NCHITTEST` or a region plus mouse tracking, so the polling can go. What must survive is the *result*: transparent areas pass clicks through, and the leave logic (2.3) keeps receiving positions **outside** the notch.

### 1.3 Shell

| Item | Closed | Open | Tucked (sliver) |
|---|---|---|---|
| Height | 30 (52 file received, 64 notification) | content + 24 | 6 |
| Bottom corner radius | 15 | 36 | 15 |
| Top bar zone | = closed height | 6 | 6 |
| Ears | yes | yes | no |
| Drop shadow (`Chassis:609-611`) | `0 10 28 -6` black .8 | `0 28 64 -18` black .92 | as closed |
| Outer 1 px ring / inner top line | white .07 / .1 | white .1 / .14 | as closed |

- Constants: `Chassis:10-41`. `BAR_CLOSED 30`, `BAR_OPEN 6`, `BAR_TUCKED 6`, `PAD 12`, `PAD_TOP 6`, `CHROME_X 24`, `CHROME_Y 24`.
- `CHROME_Y` = 6 (bar) + 6 (top pad) + 12 (bottom pad) = 24. `CHROME_X` = 12 + 12 = 24.
- Only the bottom corners are rounded, with a squircle (`corner-shape`), not a circular arc.
- Ears: concave fillets joining the shell to the screen edge. SVG 11 x 10 (1 px overlap to hide the seam), `EAR 10` (`Chassis:112`). Left path: `M0 0 L w 0 L w h L10 h C (10, h*.45) (4.5, 0) (0, 0) Z`; the right one is mirrored.
- Fill: `black` is the theme's `--notch-bg` (`#000` in the default theme); `glass` is `rgb(20,20,24)` under a live blurred copy of the desktop (section 4.3).
- Closed content has 20 px side padding (`px-5`).
- Open content is absolutely placed at top 6, centred, and **laid out at its final size from the first frame**. The shell grows around it; the content never reflows while opening (`Chassis:632-661`). Keep this.

### 1.4 Closed bar sizes

| State | Width x height |
|---|---|
| Idle (date, clock/AI/screen time) | 240 x 30 |
| Music playing | 248 x 30 |
| Recording / build / download is the main thing | 300 x 30 |
| Most moments | 320 x 30 |
| Notification moment | 380 x 64 |
| File received / sent | 370 x 52 |
| Flow dictation | 380 x 30 |
| Tucked | same width x 6 |

Source: `home.tsx:858-990`, `Collapsed:71, 324, 722-726`.

### 1.5 Open sizes (shell, including chrome)

| View | Width | Height |
|---|---|---|
| Home (`glance`) | max(320, 24 + sum of card widths + 10 x (n-1)) | 24 + 136 = 160 |
| Home, editing | at least 460 | 160 + 64 = 224 |
| Widgets | `widgetsSize()` (other document) | |
| Files | n=0: 300. Else clamp(24 + 16 + 88n + (n>1 ? 42 : 0), 300, 640) | 24 + 92 = 116 |
| Desk | 24 + 696 = 720 | 24 + 136 = 160 |
| Agent chat | 620 | 24 + 460 = 484 |
| Agent question / permission | 448 | permission: 24 + 140 = 164. Question: 24 + 96 + 34 per row of options (1 row 154, 2 rows 188) |
| Capture | 404 | 24 + 96 = 120 |
| Done | 280 | 24 + 124 = 148 |
| Reminder | 392 | 24 + 112 = 136 |
| Settings (legacy, in notch) | 24 + 620 = 644 | 24 + 312 = 336 |

Files worked out: n=3 is 24+16+264+42 = 346; n=4, 434; n=5, 522; n=6, 610; n=7 would be 698, so 640.

Home card widths: companion 236 (520 with the reminder form open, 330 with the clock expanded); media 328 (596 with lyrics); time 160; tasks 200; status 186; AI limits 24 + 72 per window; widgets on a 63 px unit with a 10 px gap: 2 units 136, 4 units 282, 6 units 428. `TILE` height is 136, `TILE_GAP` 10. `MAX_CARDS` 4.

### 1.6 Dock, apps tray and satellites

All sit outside the shell, are `data-notch-part`, and appear only when `showChrome` is true: open, and (not pinned, or hovered, or opened by keyboard) (`Chassis:223`).

| Piece | Bottom | Side |
|---|---|---|
| Stack | Column under the shell, gap 6, top pad 4, tray first, then dock (`Chassis:670`) | Hangs 6 px beside the shell from the top |
| Dock (rail) | Height = button + 8, full pill, px 6, gap 3 | Width = button + 8, bottom radius 18, px 4, pb 4, pt 6 (`:719-770`) |
| Apps tray | radius 12, px 12, py 4 | bottom radius 12, px 4, pb 6, pt 8 (`:506-526`) |

- Dock button = 24 x dock scale (1 / 1.25 / 1.5); icons scale, tooltips do not. The agent-chat button ignores the icon scale (`ViewSwitcher.tsx:78`).
- Dock contents, in order: Home, Widgets, Desk, Files; Agent chat (only while a session is shown); Clipboard; Edit Home pencil (Home only); Settings; divider; **Pin ("Keep open" / "Unlock", a padlock icon)**; **Quit ("Close Blobi")** (`home.tsx:994-1044`, `Chassis:697-713, 747-763`). The padlock does not lock the PC.
- Views for transient cards (capture, done, reminder, agent ask) pass no rail (`home.tsx:994`).
- Side rules (`home.tsx:528-534`): the dock/tray cannot go on the side the notch is aligned to. Apps `auto` = right when the dock is at the bottom, else bottom.
- Notch alignment is left / centre / right, with an edge margin when not centred.

Satellites (`Satellite.tsx`): 30 px circles, top 0, 12 px from the shell, 8 px between. Hidden while open or tucked (`Chassis:580-590`). Centred notch: agents on the left, second live activity on the right. At an edge: both go inward (`home.tsx:665-666`). Entering a circle does not open the notch. Their card is 235 wide (agents 285), radius 20, padding 14, 10 px below.

### 1.7 Menu-bar strip and anchored panels

- `MacMenuBarStrip` (`MacControlCenter.tsx:135`): 22 px high, top 4, right 8. Right 140 when the foreground app has window controls there (`home.tsx:898-918`), animated over 200 ms.
- `NotchAnchoredPanel.tsx`: right-aligned to its anchor button, clamped 12 px from the edges, margin 10. Height cap 420 or 560, min 160. Opens downward if at least 120 px are free below, else up. Re-measures its anchor every 250 ms.
- Its scrim is `black/20` over the **whole 640 px strip** and is a hit rect. Clicking anywhere in the top 640 px of the screen only closes the panel; nothing underneath gets that click.
- Control Center: 360 wide, radius 20, `rgba(46,46,50,.72)`. Clipboard: 320 wide.

### 1.8 Scaling

- **Text size**: zoom of 1 / 1.15 / 1.3 / 1.5. `auto` uses Windows `TextScaleFactor` from the registry, capped at 1.5, rechecked every 60 s by running `reg` (`main/textScale.ts`). Also capped at window width / 1060, never below 1. It zooms the whole page, so shell, dock and pointer coordinates all scale.
- **Dock size** multiplies dock buttons only.
- **DPI** is handled by Electron's logical px. A native build must handle per-monitor DPI and `WM_DPICHANGED` itself, and multiply it with text size.

### 1.9 Desktop companion window

Separate always-on-top window: 170 x 190 compact, 340 x 500 expanded (sheet 330 x 480, radius 24). Remembers its position on move and is clamped to a display; the default is primary (width-200, height-220) (`main/companionWindow.ts`).

---

## 2. State machine

### 2.1 Derived state (`Chassis:218-223`)

```
open       = hovered || pinned || keepOpen || byKeyboard
sliver     = tucked && !open
showChrome = open && (!pinned || hovered || byKeyboard)
```

### 2.2 Reasons to open

| Reason | Condition / delay | Hold | Source |
|---|---|---|---|
| Hover | Pointer in the shell for **55 ms** (`OPEN_ARM_MS`); leaving first cancels | While hovered | `Chassis:410ff` |
| Drag anything over it | At once | While hovered | `Chassis:419, 537` |
| Drag of files | At once, and switches to Files | Stays on Files afterwards | `home.tsx:134-185` |
| Ctrl+Alt+Space | `notch:toggle`, display under the cursor, only if that window is visible | Until toggled or Esc | `Chassis:236-250` |
| Pin button | Click | Until unpinned, Esc or toggle | `Chassis:697` |
| Reminder due | Always, **even if already open on something else** | 60 000 ms | `home.tsx:588-601` |
| Focus timer done | Unless open on the Desk, or on Home with the companion in focus mode | 6 000 ms | `home.tsx:603-608` |
| New screenshot | Only if closed and `catchScreenshots` is on | 4 500 ms | `home.tsx:214-225` |
| Agent needs an answer | Only if closed, once per request id | 10 min, folds 900 ms after it is answered | `home.tsx:671-705` |
| Agent chat view | `keepOpen` while the view is chat | **Until Back or another dock button** | `home.tsx:951` |

Notes:
- If an agent asks while the notch is open, it never pops for that request later. The satellite is the only way back to it.
- Opening by keyboard sends `notch:keyboard true` (takes focus) and focuses the first control after 450 ms. Keyboard size changes are instant (0 ms).
- A peek's hold ending does not close a notch the pointer is on.

### 2.3 Leaving (`Chassis:362-407`)

Runs only while hovered, on every cursor report. `d` is the distance from the pointer to the nearest of: shell, dock, tray (each extended by an approach bridge) and any open dialog.

- Margin: **12** closed, **32** open.
- Bridges: 10 above the top, 36 toward the bottom dock, 28 toward a side dock.
- Speed: moving average, half old, half new, in px/ms.

| Case | Action |
|---|---|
| `d <= margin` | Stay; cancel the timer |
| First report past the margin | Start a **280 ms** timer |
| Timer running and farther than last time, closed or `d >= margin + 20` | Close now. "Flick" close if speed > **1.2 px/ms** |
| Timer running, farther, open and `d < margin + 20` (so 32 to 52) | Restart 280 ms |
| Timer running and nearer than last time | Restart 280 ms |

A DOM mouse-leave never closes the notch; it only cancels a pending open. This is what stops it closing when a view shrinks under a still pointer.

### 2.4 Closing

- Leave logic above; a peek timeout; "Done"-type buttons (these bump `closeKey`, which clears hover too); Ctrl+Alt+Space.
- **Esc** clears pin, keyboard and hover, but not `keepOpen`. So peeks and chat stay open on Esc.
- On open/close (`home.tsx:226-236`): the previous view is restored after a transient one, lyrics go off, the capture is cleared, and the clipboard flyout closes with the notch (`:544`).

### 2.5 Hiding and shrinking

| State | Trigger | Effect |
|---|---|---|
| Hidden | Ctrl+Alt+B, tray item, tray double-click. Persisted as `settings.notchHidden` | All strips hidden |
| Fullscreen | `hideOnFullscreen` (default on): foreground window covers its monitor within 2 px and is not maximized or the shell | Only that monitor's strip hides |
| Tucked | `tuckForBrowsers` (default **off**): chrome, msedge, firefox, brave, opera, vivaldi in front | 6 px sliver; hovering opens it |
| Chrome gutter | `menuBarAvoidControls` (default on): the browsers above plus cursor, code, electron, windowsterminal, applicationframehost | Menu strip moves left |

The watcher is one PowerShell process polling every 300 ms (`main/fullscreen.ts`). The fullscreen check starts 2 s after launch. When Blobi's own window is in front the last state is kept.

**Bug:** `fullscreen.ts:222` re-shows any window that is not visible without checking `notchHidden`. A notch hidden by the user comes back at the next foreground change.

### 2.6 What the closed bar shows

Priority (`Collapsed:1017-1043`, plus Flow in `home.tsx:1149ff`):

1. Flow dictation capsule
2. A moment: notification, file, then the generic two-slot layout
3. Recording / build / download, if it is the main live thing
4. Status: a wheel-selected "peek" if two or more things run; else playing; else focus; else idle

`splitLive` (`Collapsed:699-719`), order **recording, build, download, focus**:

- Music playing: the bar stays on music, and the first live thing becomes the satellite.
- No music: the first live thing takes the bar, the second becomes the satellite.
- A finished focus timer always forces the satellite to `focus`.
- Agents have their own satellite, on the other side, and never take the bar except through the peek.

Wheel peek (`lib/barPeek.ts`): order music, focus, recording, build, download, agents. It works only when closed and not tucked. With two or more running things the bar shows `peek[0]` from the start. **Partial:** when recording, build or download owns the bar (no music), scrolling changes the index but nothing visible, because priority 3 wins.

### 2.7 Moments

One slot. A new moment **replaces** the current one; there is no queue (`home.tsx:245-423`). Nothing fires in the first **12 s** after launch.

| Moment | Duration (ms) | Detail |
|---|---|---|
| Default | 1600 | |
| Notification | 4500 | Suppressed while open |
| File received / sent | 5500 | Has Open and Folder buttons |
| Headphones connected | 1600 | Earbuds and charge ring, or a tick if charge is unknown |
| Bluetooth arrival | 1600 | Suppressed for 30 s after headphones, unless charge is known |
| Wi-Fi changed, mic / camera started, focus assist on / off | 1600 | |
| Charging / unplugged | 1600 | |
| Low battery | 1600 | On crossing 20 % and 10 % |
| Full battery | 1600 | At 99.5 % or more |
| Volume | 1600 | Polled every 1200 ms, so it trails a key press by up to 1.2 s; only a change over 0.004 |
| Brightness, download done, update ready | 1600 | |

Low battery colour threshold is 20 % (`LOW_LEVEL`).

---

## 3. Views, panels and surfaces

### 3.1 Closed bar: status (`Collapsed:363-651`)

- Left: date badge (en-US short weekday + day). Playing: art or 3 pulse bars, and the title. Focus: 11 px ring, clock, `PAUSED` pill.
- Right (idle): time (always 12-hour), AI limit pill, or today's screen time, per `collapsedRight`. Privacy dots, 6 px: camera green, then mic orange. Low battery (20 % or less, not charging).
- Playing hides the right side except privacy and low battery.
- Notification: 38 px initials circle, 17 px app badge, "now", 2-line body. File received: rings, name, Open (`phone:open-file`), Folder (`phone:show-in-folder`); a sent file shows Done.
- Channels: `media:*`, `privacy:*`, `battery:*`, `volume:get`, `activity:event`, `phone:file-received`.

### 3.2 Home (`glance`)

Card order comes from `cardOrder`; AI cards are always last. Up to 4 cards. One card alone loses its frame (`AloneContext`). The time card appears only when nothing else would.

**Companion card, 236 px** (`CompanionTile.tsx`), one of four modes:

| Mode | Contents and controls |
|---|---|
| `focus` | 132 px dotted ring. Start / Pause / Resume / Again (:510), Reset (:531), length chevron (:493) opening the lengths face: preset grid (5 columns), min:sec boxes (Enter or Set, 5 s to 3 h), Back (:925). Esc in a box clears both boxes |
| `reminder` | List with remove (:114); empty text "None yet. Pick a time on the right." Opening widens the card to 520: time (default now + 10 min), message (120 chars), quick 10 min / 30 min / 1 h, Set; Enter submits |
| `time` | Clock with blinking colon, a 200 x 44 sun wave with **fixed sunrise 6:00 and sunset 18:00**; click expands to 330 |
| `screen` | Today's screen time |

Also: eyes follow the pointer or the thing being pointed at (`useGaze`, :560), pokes (hearts, reactions), sleep (time mode 22:00-6:00; setting `time` 23:00-6:00; or `idle`) with Zzz, confetti at finish, a detach button (:808, `companion:toggle-desktop`), and drag-out to the desktop (:716-753).

**Media card, 328 px** (`GlanceTiles.tsx:150`): art (click `media:focus`), title (scrolls if long), artist, progress, previous / play / next (`media:key`), lyrics toggle. The play button is 40 px, sides 36.

**Lyrics** (:84, 596 px): a 212 px player column plus the lyrics panel. Lines at emphasis 1 / .5 / .32 / .2 by distance, scale .93 when not active. States: loading (3 shimmer bars), "No lyrics for this song", plain unsynced (scrolls), synced. The progress bar is not seekable.

**Tasks card, 200 px** (:262): first 3 tasks, tick completes after a 420 ms delay, + opens QuickAdd (Enter adds, Esc or blur closes). Empty: "No tasks yet" or "All done".

**Status card, 186 px** (`StatusTile.tsx`): Active / Usage tabs. Active: mic apps, camera apps, battery. Usage: CPU, GPU, memory rings (`usage:get` every 2 s, only on this face). Falls back to Usage when Active is empty.

**AI limits** (`AiOrbs.tsx`): one dotted globe per window, filled by use; 80 % or more turns orange. Hover swaps the label for "N% left · 3h". Errors show a Retry card: "Sign in again" or "Tap to retry".

**Time card, 160 px** (:234).

**Edit mode** (`HomeEditor.tsx`): pencil in the dock. Cards jiggle and drag to reorder (also possible outside edit mode, through a grip that is always visible). Physics: start slop 4 px, rubber band (120, .55), neighbours yield at one third, throws project above 300 px/s, lift 1.05. Arrow keys on the grip move a card (:263). Minus removes widgets only (:276). The 64 px dock below lists widgets to click or drag in.

**Bug:** `HomeDock` receives `full={wouldFit}` (`home.tsx:1068`), the opposite of its meaning. Widgets that fit are disabled with "Home holds four cards. Remove one first"; ones that do not fit can be added and are then filtered out.

### 3.3 Desk (`DeskView.tsx`, 720 x 160)

Tasks list: a text box (Enter adds, 200 chars), rows toggle on click, delete (:94), "N done · hide" (:116), clear done (:119), empty text (:106). Beside it, the companion fixed in focus mode (:163). The `log` prop is unused.

### 3.4 Files (`FileStrip.tsx`, height 116)

- 74 px chips, 14 px gaps. Click opens (`files:open`), right-click reveals (`files:reveal`), × removes, drag-out removes after a drop.
- Wheel scrolls sideways (:206). Clear (:268) and a drag-all handle (:282) when there is more than one.
- Empty: "Drop files here". During a drag: "Drop to keep it here".
- A drop anywhere on the notch adds to the shelf (`shelf:add` event, or a direct write to the store when Files is not mounted).
- Only paths are stored (key `shelf`), never copies.

### 3.5 Apps tray (`AppsRow.tsx`)

4 visible apps (2 on a side), 34 px slots, 14 px gaps, scrolls. Skeletons while loading. `most` = most used (`apps:top`), or favourites with remove (:74) and an add picker (:98; searchable, Esc closes). Click launches (`apps:launch`). An empty `most` list shows nothing. Channels: `apps:top`, `apps:all`, `apps:describe`, `apps:launch`.

### 3.6 Transient cards

| View | Contents | Controls |
|---|---|---|
| Capture (`CaptureView.tsx`) | Thumbnail, name | Drag out (:60), click to open (:64), rename (:99-133, `screenshot:rename`), Save to Shelf (:139, closes after 650 ms), Open (:154), Discard to Recycle Bin (:167, `screenshot:discard`) |
| Done (`DoneView.tsx`) | Avatar, random cheer, confetti | Again (:77), Done (:91) |
| Reminder (`ReminderView.tsx`) | Ringing avatar, text, time | Got it (:79, removes it), Snooze 5 min (:88) |
| Agent ask (`AgentAskView.tsx`) | Command or question, session name, count of others waiting | Allow (:124), Deny (:133), up to 4 options (:101), Later (:74). Multi-select or option-less questions say to answer in the terminal (:98). Then "Sent to Claude" for 900 ms |

The capture hold timer is **not** paused while renaming.

### 3.7 Agent chat (`AgentChatView.tsx`, 620 x 484) and diffs (`DiffCardView.tsx`)

- Header: Back, agent badge, title, source, state dot (Needs you / Working / Done), Chat | Changes segmented control with counts, git branch.
- Session strip when there is more than one session.
- Chat: transcript in Markdown (links are not clickable), loading spinner, "No messages in this session yet.", a banner for a pending question (up to 6 options) or Allow / Deny, and a message box (Enter or button, `agents:send`).
- Changes: diff cards with copy path (2 s tick), open in VS Code (`agents:open-diff-file`), or "No Code Changes Yet".
- No session: "No Active Agent Sessions".
- Polls `agents:transcript` and `agents:get-diffs` every 1500 ms.
- Decisions: `agents:decide(requestId, allow, answers)`.
- Bugs: the open session is a snapshot, so its state, pending request and branch go stale (`home.tsx`, `activeChatSession`); switching sessions keeps the old session's diffs when the new one has none; the step and answers are not reset for a new request.

### 3.8 Satellites (`Satellite.tsx`)

Hover opens the card, click toggles it, and it closes 500 ms after the pointer is over 40 px away (:108). A click right after hover therefore closes it.

| Kind | Circle | Card |
|---|---|---|
| Focus | Ring | Pause / Resume / Reset (:180) |
| Focus finished | 3 ripples | Again / Dismiss (:138) |
| Recording | Pulsing red dot (:205) | Elapsed |
| Build, download | Turning arc | Name, elapsed or size |
| Agents (:262) | Glyph, count badge, amber ring when waiting | List (max 260 px): Chat, Diff, Allow, Deny, Answer, latest diff; a row click opens chat |

After the last agent finishes its circle stays for 3.2 s. The circle has `role=button` and `tabIndex=0` but **no key handler** (:473).

### 3.9 Menu strip and Control Center (`MacControlCenter.tsx`)

- Strip: battery % (hidden when compact), Wi-Fi (opens Windows settings, :163), Control Center (:168), Moon (:186), clock (large viewports only), green dot for mic or camera.
- Control Center (button or Ctrl+Alt+H):
  - Wi-Fi, Bluetooth, Nearby sharing (:314-328): open the Windows settings page; they are not toggles.
  - Media with previous / play / next (:352-363).
  - Focus; two small tiles, "Multitasking settings" and "Display settings", that **both open Display** (:379-382).
  - Brightness (:392, `brightness:get` / `set`, written on release). Volume (:416, `volume:get` / `set` / `mute`).
  - Calculator, Timer, Lock PC, Blobi settings (:434-444). Lock runs `system:control lock`.
- Values are read once on opening; an outside change is not reflected.
- "Blobi settings" only calls `setView('settings')` (`home.tsx:922`). It opens nothing; the old in-notch settings appear the next time the notch opens. This is the **only** route to that surface; the dock's button opens the Settings window (`settings:open`).

### 3.10 Clipboard flyout (`ClipboardFlyout.tsx`)

Click copies ("Copied", 900 ms), pin (:88), remove (:96), clear unpinned, close (:58), drag text out (:71). Empty: "Nothing copied yet — history stays on this PC only." Up to 15 items by default. Channels: `clipboard:list/copy/pin/delete/clear`, event `clipboard:updated`. It has no Esc handler of its own; it closes when the notch does.

### 3.11 Flow dictation (`FlowCapsule.tsx`, `hooks/useFlowDictation.ts`)

Ctrl+Shift+Space (`main/ipc/flow.ts`; always registered, no setting, not mentioned in Settings). Uses `webkitSpeechRecognition`. `flow:paste` writes the clipboard, then sends Ctrl+V through PowerShell after 120 ms, overwriting the user's clipboard.

- The audio level is **invented** (:31-40).
- When recognition ends by itself the phase becomes "transcribing" and nothing finishes it (:143).
- With no recogniser the capsule shows placeholder text, which would be **pasted as if dictated** (:109-112).
- Enter / Esc only work if the strip has focus. Not drawn while the notch is open.
- Whether recognition works at all in Electron: **[needs run]**.

### 3.12 Desktop companion (`pages/desktop-companion.tsx`)

- Compact: glow, 84 px companion, pinned note bubble, task pill, alert orb when an agent waits, hover controls (expand, home, hide). Double-click flies home (380 ms).
- Expanded: rename, home, collapse, close; tabs Tasks (add, filter, %, toggle, delete), Notes (adding also pins; pin, delete), Pal (9 avatars, "Spawn Another Companion").
- Its tasks are separate from the notch's.
- It is never reopened at startup, and nothing calls `companion:delete` or `companion:get-all`. A closed spawned companion stays in `desktop-companions.json` with no way to reach or remove it.
- The detach button always opens the id `primary`, whose stored avatar is Mochi, whatever avatar is chosen.
- The whole compact view is a window drag region, so double-click and poking may never fire on Windows **[needs run]**.

### 3.13 Panels shown only inside Settings

`ScreenTimePanel` (donut, day / week, per app; `screentime:report`, `day`, `icons`), `PhoneRemoteSection` (send files, QR pairing, global tunnel, history; `phone:*`) and `AccountPanel` (static repository link).

### 3.14 Keyboard summary

| Key | Effect |
|---|---|
| Ctrl+Alt+Space / H / B | Notch / Control Center / hide. Each has a setting |
| Ctrl+Shift+Space | Flow; no setting |
| Esc | Folds the notch, except peeks and chat. From QuickAdd, rename, custom length or the app picker it **also** folds the notch, because the event bubbles |
| Enter / Space | Activates a clickable card only when the card itself has focus |
| Arrow keys | Move a card (on its grip); move sliders by .05 |

### 3.15 Drag and drop summary

In: files anywhere (Files); widgets from the edit dock. Out: file chips, all files, screenshot, clipboard text, companion. Under Tauri the shim re-creates HTML5 drops from paths; natively use `IDropTarget` and `DoDragDrop`. The notch must open during a drag even though it is click-through until then.

---

## 4. Animation inventory

### 4.1 Tokens (`lib/motion.ts`; springs are stiffness / damping, mass 1 unless stated)

| Name | Value | Used for |
|---|---|---|
| `notch` | 400 / 38 | Shell open and close |
| `notchMomentum` | 400 / 26 | Close after a flick; may overshoot |
| `body` | 400 / 32 | Cards |
| `pop` | 480 / 26 | Badges, bar slots |
| `press` | 600 / 32 | Press feedback |
| `glide` | 160 / 24 | Rings, progress |
| `contentReveal` | bounce 0, .32 s | Open content |
| `textSwap` | bounce 0, .28 s | Rolling digits (±72 %) |
| `glyphSwap` | .22 s | Icon swaps |
| `calmTween` | .15 s | Reduced motion |
| `easeOut` | cubic-bezier(.23, 1, .32, 1) | Tweens |
| `dockOffset` | bottom y -10; sides x ∓10 | Dock enter |
| `dockExit` | .16 s, opacity .1 s | Dock leave |
| `stagger` | .035 s | Lists |
| `FLICK_SPEED` | 1.2 px/ms | |

`fluid` (380 / 30, mass .8) is unused.

### 4.2 One-shot motions

| Motion | Trigger | Detail |
|---|---|---|
| Shell morph | Open, close, view change | Width, height, bar height and radius on **one** spring in the same tick, retargeting from current position and velocity (`Chassis:270-298`) |
| Content reveal / exit | Open / close | opacity 0, y 12, blur 4; opacity over .18 s / y -12, blur 4, .15 s |
| View switch | Dock | y ±6, .16 s, old leaves before new enters |
| Dock, tray | `showChrome` | scale .92 / .94, delay .04 / .06, origin top |
| Bar slots | Moment change | x -8, `pop`, delay .04-.12 |
| Satellite | Appear / leave | 440 / 26 in, 450 / 28 out, x ∓42, scale .88 |
| Anchored panel | Open / close | y -6 to -10, scale .94-.97; out .14 s. Control Center tiles stagger .028 |
| Card | Mount | opacity 0, scale .94, y 6; hover 1.015, press .97 if clickable |
| Lyrics | Line change | 170 / 26 |
| Drawn check | Download done, full | .35 s, delay .3 |
| Hearts / confetti | Poke, timer done | 6 / 18 pieces, 1.1-1.3 s |
| Desktop companion home | Double-click | 350 / 25, 380 ms |
| Tile background | Hover | .2 s |

### 4.3 Loops, and what they cost

| Loop | Period | Runs when | While nothing is happening? |
|---|---|---|---|
| Glass backdrop follow (`Backdrop.tsx:100`) | Every frame, plus a 15 fps desktop capture | Whole time the glass style is on, even closed | **Yes** (glass only) |
| AI pill ping (`RateLimitPill.tsx:86`) | 1 s | Bar right side is `ai` | **Yes** |
| Pulse bars | ~.5-1 s | Playing without art | While playing |
| Recording halo | 1.4 s | Recording | While recording, bar closed |
| Build hammer, spinner | 2.5 s, .9 s | Building | While building |
| Download bob, spinner | 1.2 s, .9 s | Downloading | While downloading |
| Agent glyph | 8 s turn, 1.6 s ray shimmer; asking 1.5 s | A session is active | While an agent works, bar closed |
| Agent waiting ring | 1.5 s | A request is pending | Until answered |
| File-received rings | 1.8 s | That moment | No |
| Dotted globes and focus ring | Every frame | Home / Desk open | Open only |
| Pal body, blink, reactions | 2.4-4 s; 2.2-5.6 s; 7-12 s | Mounted | Open; **always** for the desktop companion |
| Zzz | 3 s | Sleeping | Open only |
| Clock colon, sun rays | 1 s, 24 s | Clock mode | Open only |
| Edit jiggle | .28 s, ±.5° | Editing | Editing |
| Reminder ring | 1.8 / .7 / .8 s | Ringing | No |
| Ambient video (2.2 MB mp4, opacity .32, hue-shifted to the album) | Video rate | Home open, playing, setting on | No |
| Desktop companion alert orb | .6 s every 1.8 s | An agent waits | Until answered |

### 4.4 Canvas packages

**thinking-orbs**: 2D canvas, DPR capped at 2, one frame loop per orb, paused when off screen or hidden. Only two looks are used:

- `breathing` ring, drawn at 64 and scaled. Preset: speed 3.24, count .25, size .956, spin 0, bandMul 3.627, wobMul .368, face-on. Lanes: 5 at half density rounds to 3, times 3.627 is 11. Segments: 88 halved is 44. 11 x 44 = **484 dots a frame**. Base radius = size / 2 x .78. Wobble = (.16 sin(3a - 1.7t + .22w) + .07 sin(5a + 1.1t)) x wobMul. Lane spacing .075. Dot radius = (1.1 + 1.7 depth)(1 - .25 edge)(size / 300)^.6, min .3.
- The app's own globe (`ui/complication.tsx`): 9 rings, yaw .55t, tilt .35, scale .44, with a fill level.
- `ringFrame` lights dots clockwise up to the fill (radius x1.2) and dims the rest (alpha x.16).
- Dots are sorted by depth. Ink on dark = tint x (1 - white). Reduced motion draws one frame at t = .6.

**bot-avatars**: 2D canvas with a lit extrusion and a per-pixel shader over a baked height field, one shared frame loop. States: default, working, sleeping. Eyes follow the pointer, click hops. The picker offers only **`mech`**, so one bot needs porting. Its shader was not read line by line.

**Pals** (`ui/Pal.tsx`): 9 avatars in SVG with their own loops. Eye follow 140 / 18.

### 4.5 Reduced motion

- `_app.tsx` sets `reducedMotion="user"`: transforms are dropped, opacity stays. Most components also check it themselves ("calm") for .15 s fades and still frames.
- Loops with no check of their own (sun rays, satellite arc, chat spinner) are transforms, so `MotionConfig` stops them. The satellite's recording halo keeps its opacity pulse.
- Ignoring it: the CSS classes `animate-ping`, `animate-pulse` and `animate-spin` (`RateLimitPill`, `AgentChatView`, `PhoneRemoteSection`, `FlowCapsule`). `globals.css` has no `prefers-reduced-motion` rule.
- `prefers-reduced-transparency` turns glass solid. `prefers-contrast` has its own rules in `globals.css`.

---

## 5. Timers and polling

| Interval | What | Active | Source |
|---|---|---|---|
| 60 ms | Cursor hit test | Always while visible, per window | `main/main.ts:146` |
| 300 ms | Foreground watcher (PowerShell) | On by default, because `menuBarAvoidControls` and `hideOnFullscreen` are | `main/fullscreen.ts` |
| 1.5 s | Activity watcher (second PowerShell) | See `main/ipc/activity.ts` | |
| 700 ms | Download size | While downloading | same |
| 60 s | Text scale through `reg` | Always | `main/textScale.ts` |
| 1200 ms | Volume | Always; returns early while open | `home.tsx:377-390` |
| 33 ms | Focus timer | While running, **even closed**; re-renders the whole page | `hooks/useTimer.ts` |
| 1 s | Elapsed labels, seconds clock | While shown | `Collapsed:748`, `Satellite:43` |
| Minute / 30 s | Clocks / menu strip clock | Always / strip shown | |
| 60 s | Screen time | Always (`|| true`) | `home.tsx:495-497` |
| 120 s | AI limits | When enabled | |
| 2 s | CPU / GPU / memory | Usage face only | `StatusTile.tsx:94` |
| 250 ms | Chassis bounds | Open, satellites or dialog | `Chassis:459-498` |
| 250 ms ×2 | Flyout bounds, anchor measure | Panel open | `home.tsx:553` |
| 90 ms | Companion gaze | Hovering the tile | `CompanionTile.tsx:560` |
| 250 ms | Lyrics position | Lyrics open | |
| 1500 ms | Transcript and diffs | Chat open | `AgentChatView.tsx:127` |
| 30 s / 2.8 s | Screen time panel / phone panel | That panel open | |

Every strip window runs its own copy of the renderer timers. With several displays **every window rings the same reminder**, and the focus timer is separate per display. The timer and stopwatch are not saved, so a restart loses them.

---

## 6. Feature matrix

"working" means the path was traced in code, not that it was run.

| # | Feature | Status | Source | Note |
|---|---|---|---|---|
| 1 | Hover to open, intent-based leave | working | Chassis:362-419 | |
| 2 | Open by shortcut, focus moves in | working | Chassis:236-250 | |
| 3 | Esc closes | partial | Chassis:251-261 | Not peeks or chat |
| 4 | Pin open | working | Chassis:697-713 | |
| 5 | Quit from the dock | working | Chassis:173 | No confirmation |
| 6 | Notch align left / centre / right | working | home.tsx:895 | |
| 7 | Dock bottom / side, dock size | working | Chassis:670-770 | |
| 8 | Text size, incl. automatic | working | main/textScale.ts | |
| 9 | One notch per display | partial | main/display.ts | Timers and reminders are duplicated per window |
| 10 | Hide on fullscreen | working | main/fullscreen.ts | |
| 11 | Hide notch (shortcut, tray) | broken | main/fullscreen.ts:222 | Reappears at the next foreground change |
| 12 | Tuck for browsers | working | home.tsx:502 | Off by default |
| 13 | Glass style | working | notch/Backdrop.tsx:67 | Constant frame loop |
| 14 | Colour themes | partial | lib/themes.ts | Latte is light, but most text is hard-coded white |
| 15 | Hide from screen capture | working | main/ipc/system.ts | |
| 16 | Idle bar: date, time / screen time, privacy, low battery | working | Collapsed:335-420 | |
| 17 | Idle bar: AI limit pill | working | notch/RateLimitPill.tsx:86 | |
| 18 | AI limit popover | unreachable | notch/RateLimitPill.tsx:120-230 | Clipped by the 30 px bar, and hover opens the notch and unmounts it |
| 19 | Now playing in the bar | working | Collapsed:490 | |
| 20 | Focus in the bar | working | Collapsed:523-651 | |
| 21 | Recording / build / download in the bar | working | Collapsed:748 | |
| 22 | Wheel to switch activity | partial | home.tsx:656-662, 985 | No visible effect while row 21 owns the bar |
| 23 | Device, network, battery, volume, brightness moments | working | home.tsx:264-400 | No queue |
| 24 | Notification moment | working | Collapsed:854 | |
| 25 | File received / sent moment | working | Collapsed:891 | |
| 26 | Update ready moment | working | home.tsx:393 | |
| 27 | Satellites for live activity | working | Satellite.tsx:92 | Mouse only |
| 28 | Agent satellite with answers | working | Satellite.tsx:262 | Mouse only |
| 29 | Home cards, reorder by drag or arrows | working | HomeEditor.tsx:54-263 | |
| 30 | Add a widget to Home | broken | home.tsx:1068, HomeEditor.tsx:320 | Condition inverted |
| 31 | Remove a widget from Home | working | HomeEditor.tsx:276 | |
| 32 | Media card and controls | working | GlanceTiles.tsx:150 | |
| 33 | Lyrics | working | LyricsPanel.tsx:26 | |
| 34 | Ambient video | working | AmbientVideo.tsx:47 | |
| 35 | Tasks card | working | GlanceTiles.tsx:262 | |
| 36 | Status card | working | StatusTile.tsx:160 | |
| 37 | AI limit cards, retry | working | AiOrbs.tsx:79 | |
| 38 | Focus card (no companion) | unreachable | home.tsx:455, 808 | `showFocus` is forced off on load and has no setting; an imported layout might set it (not verified) |
| 39 | Companion: clock, screen time | working | CompanionTile.tsx:233, 369 | |
| 40 | Companion: focus timer | partial | CompanionTile.tsx:514 | Resume restarts the ring and logs a short session (`keepDuration` never passed) |
| 41 | Companion: reminders | working | CompanionTile.tsx:88-161 | |
| 42 | Companion: gaze, poke, sleep | working | CompanionTile.tsx:560-1000 | |
| 43 | Companion: drag to desktop | broken | CompanionTile.tsx:560-610, 716-753 | Synthetic gaze moves feed the drag in every mode but idle focus: a press of ~90 ms can spawn one |
| 44 | Desktop companion window | partial | main/companionWindow.ts | Not restored at start; ignores the chosen avatar; closed ones unrecoverable |
| 45 | Desktop companion tasks, notes, pal | working | pages/desktop-companion.tsx:134-195 | Own task list |
| 46 | Desk tasks | working | DeskView.tsx:26 | |
| 47 | Desk focus companion | partial | DeskView.tsx:163 | Same resume fault as 40 |
| 48 | File shelf: drop, open, reveal, drag out, clear | working | FileStrip.tsx:39-282 | |
| 49 | Apps tray and favourites | working | AppsRow.tsx:42-249 | |
| 50 | Screenshot catch card | partial | CaptureView.tsx:60-173 | Can close during a rename |
| 51 | Focus done card | working | DoneView.tsx:20 | |
| 52 | Reminder ringing card, snooze | working | ReminderView.tsx:19 | |
| 53 | Agent permission / question card | working | AgentAskView.tsx:27 | Says "Sent to Claude" for every agent |
| 54 | Agent chat | partial | AgentChatView.tsx:58 | Stale session snapshot; cannot be dismissed by leaving or Esc |
| 55 | Agent changes tab | partial | AgentChatView.tsx:127 | Old diffs kept on a session switch |
| 56 | Separate `agent-diff` view | unreachable | home.tsx:867, 1090 | `setView('agent-diff')` is never called |
| 57 | Clipboard history | working | ClipboardFlyout.tsx:21 | |
| 58 | Menu-bar strip | working | MacControlCenter.tsx:135 | |
| 59 | Control Center: volume, brightness, media | working | MacControlCenter.tsx:352-426 | Values read once |
| 60 | Control Center: system shortcuts | partial | MacControlCenter.tsx:314-440 | "Multitasking" opens Display; "Nearby sharing: Everyone" is fixed text |
| 61 | Control Center: Blobi settings | broken | home.tsx:922 | Opens nothing; queues the old panel |
| 62 | Settings from the dock | working | home.tsx:1037 | Separate window |
| 63 | Flow dictation | broken | hooks/useFlowDictation.ts:31-143 | Can hang in "transcribing"; pastes placeholder text without a recogniser |
| 64 | Old Control Center panel | unreachable | notch/ControlCenterPanel.tsx | Not imported |
| 65 | Notification centre | unreachable | notch/NotificationCenterPanel.tsx | Not imported; main still records history |
| 66 | Status rail | unreachable | widgets/StatusRail.tsx | Not imported |

Counts are in the hand-off report and come from this table.

### Dead code that need not be ported

`ControlCenterPanel`, `NotificationCenterPanel` with `useNotificationHistory`, `StatusRail`, `FocusTile` (and `Timer.add`, which only it uses), the `RateLimitPill` popover, `agent-diff`, the in-notch Settings view, `MacControlCenterTrigger`, `useLicense` / `isProFeature`, `useRecentFiles` and pins, `syncedLyricLine`, `COMPANION_OPEN_WIDTH`, `fluid`, `.airdrop-beam`, `notch:playback_session`, `notch:toggle-hidden`, `notch:visibility`, and `pages/index.tsx` (a redirect). The unused modes of thinking-orbs and every bot except `mech` can go too.

---

## 7. Pro and license gating

There is none in this UI. `shared/config/openSource.ts` sets `OPEN_SOURCE = true`. `useLicense` and `isProFeature` (`renderer/lib/pro.ts`) have no callers. `main/license.ts` and the license service still start and expose channels, but nothing here reads them. Port no gating.

---

## 8. Design problems worth fixing

**Duplicate surfaces**
1. Settings exists twice: a window, and an old in-notch panel reachable only by accident.
2. An agent can be answered in three places (satellite card, ask card, chat banner), with different layouts, option limits (4 vs 6) and colours. Claude is `#FF8A65` in the satellite, `#D97757` in the dock and `#FF9500` in chat. Antigravity is `#4C9AFF` or `#0A84FF`.
3. Focus state can appear in the bar, a satellite, Home and the Desk at once.
4. The desktop companion has its own tasks, unrelated to the notch's.
5. The menu strip repeats the Windows taskbar's Wi-Fi, battery and clock.

**Wrong or misleading**
6. "Multitasking settings" opens Display. "Nearby sharing" always says "Everyone". The "recently" privacy chip shows current use. "Sent to Claude" appears for every agent. A `node` build is called "Next.js App".
7. The mic is orange in the bar, but a green dot covers mic or camera in the strip.
8. Sunrise and sunset are fixed at 6 and 18. The clock is always 12-hour and the date en-US, ignoring Windows regional settings.
9. A padlock icon means "keep open", while a similar one in Control Center locks the PC.

**Interaction**
10. Quit sits next to Pin, has no confirmation, and is one slip away.
11. Esc is inconsistent: it does not close peeks, chat or the Control Center, yet in a text box it folds the whole notch.
12. Chat can only be left by Back or the dock.
13. A reminder or finished timer replaces whatever the user is doing in an open notch, including typing.
14. The panel scrim swallows clicks over the top 640 px of the screen.
15. Satellites take focus but ignore the keyboard. Hover-then-click closes them.
16. Drag grips on Home cards are always visible; they are only needed while editing.
17. Flow has a global hotkey nobody is told about and cannot turn off.

**Visual**
18. Low contrast: white at .35 to .5 on near-black at 10-11 px (session label, notes, empty states).
19. Small targets: Status tabs are 18 px high, dock buttons 24, lengths 22, corner and remove buttons about 17-24.
20. Themes recolour the shell, ears, cards and palette, but dock, satellites and flyouts stay black, many colours are hard-coded, and the light theme keeps white text.
21. Flow, the desktop companion and the phone panel use Tailwind indigo, emerald, blue and gradients that match nothing else. The phone panel also carries marketing wording.
22. The status card's fixed colours (`#3B82F6`, `#22C55E`, `#F97316`) differ from the app's iOS palette (`#0a84ff`, `#34c759`, `#ff9500`).
23. `resources/preview.png` is a mock-up that does not match the product, and the other screenshots are of an older version (settings in the notch, no menu strip, no satellites). Do not use them as the target.

### Values to carry over as they are

Type: display 34/600, headline 22, title 15, body 13/450, callout 12/500, caption 11/500, bar 12/600 at .92, bar secondary 10.5/500 at .55, eyebrow 10/600. Geist and Geist Mono. Radii: card 20, control 10, chip 8. Cards: `#18181a`, hover `#212123`, border white .08, padding 14. Palette: red `#ff453a`, orange `#ff9500`, yellow `#ffd60a`, green `#34c759`, teal `#64d2ff`, blue `#0a84ff`, indigo `#5e5ce6`, purple `#bf5af2`, pink `#ff375f`, gray `#8e8e93`.

### Stored state to keep reading

`settings`, `todos`, `reminders`, `shelf`, `notes`, the focus log, and `desktop-companions.json`. The renderer writes the whole `settings` object on each change, so values that main writes itself without announcing them (such as `notchHidden`) can be overwritten by an older copy (`main/ipc/store.ts:22`). Have one owner for settings in the new app. The settings migration in `home.tsx:440-486` must be repeated, or old installs will load wrong values.

---

## 9. Not determined

- Whether speech recognition works in Electron or WebView2; whether double-click and poke fire in the desktop companion's drag region; how strongly the companion drag fault is felt. All need a run.
- Whether an imported layout file can turn `showFocus` on.
- Actual CPU, GPU and memory cost of anything above.
- Not read in full: `main/ipc/agents.ts`, the phone and clipboard back ends, the bot-avatars shader, unused thinking-orbs modes.
