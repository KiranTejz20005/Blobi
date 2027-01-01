# Feature inventory and migration matrix

What the Electron app does, whether it worked, and what became of it in the native app. The Electron column comes from the audits ([notch](audit-notch-ui.md), [widgets and Settings](audit-widgets-settings.md), [backend](audit-backend.md)), which were made by reading the code.

**Words used**

| In Rust | Means |
|---|---|
| ported | Worked before; built again, same look and behaviour |
| fixed | Did not work, or not fully; does now |
| partly fixed | Some of the fault is gone; the note says what is left |
| kept | Built again with the same fault or limit |
| not ported | Nothing in the original could reach it, or nothing used it |
| removed | Was built again, then taken out on request |

Design oddities were kept on purpose: the aim was the same UI, pixel for pixel.

**How it was checked.** 326 pictures of the native views were compared with the same views in the original React UI, drawn from the same sample data; 310 match and the other 16 are explained in [remaining-issues.md](remaining-issues.md). Behaviour is covered by the tests of the crates, and by a script that works a sandboxed app. What needs real hardware or a person at the PC was not tried; the list is in the same file.

## Summary

| Area | Features | Worked before, ported | Fixed | Partly fixed | Fault or limit kept | Not ported | Removed |
|---|---|---|---|---|---|---|---|
| Notch | 66 | 42 | 7 | 2 | 5 | 6 | 4 |
| Widget sizes | 82 | 65 | 2 | 0 | 15 | 0 | 0 |
| Settings | 58 | 44 | 5 | 0 | 5 | 1 | 3 |
| **Total** | **206** | **151** | **14** | **2** | **25** | **7** | **7** |

Backend: all 148 channels the Electron pages could call, and all 26 events, are answered or sent by the Rust crates. `glass:source` answers with an error by design, because native windows capture the screen themselves, and `notch:bounds` does nothing.

## Notch

| # | Feature | In Electron | In Rust | Note |
|---|---|---|---|---|
| 1 | Hover to open, intent-based leave | working | ported |  |
| 2 | Open by shortcut, focus moves in | working | ported |  |
| 3 | Esc closes | partial | kept | Still not for peeks or chat |
| 4 | Pin open | working | ported |  |
| 5 | Quit from the dock | working | ported |  |
| 6 | Notch align left / centre / right | working | ported |  |
| 7 | Dock bottom / side, dock size | working | ported |  |
| 8 | Text size, incl. automatic | working | ported |  |
| 9 | One notch per display | partial | kept | Each display still has its own focus timer, and a reminder shows on all of them |
| 10 | Hide on fullscreen | working | ported |  |
| 11 | Hide notch (shortcut, tray) | broken | fixed | One state machine decides (`blobi-shell/notch.rs`) |
| 12 | Tuck for browsers | working | ported |  |
| 13 | Glass style | working | ported |  |
| 14 | Colour themes | partial | kept | Latte still has white text in places, as the Electron app draws it |
| 15 | Hide from screen capture | working | ported |  |
| 16 | Idle bar: date, time / screen time, privacy, low battery | working | ported |  |
| 17 | Idle bar: AI limit pill | working | ported |  |
| 18 | AI limit popover | unreachable | not ported | Could not be reached |
| 19 | Now playing in the bar | working | ported |  |
| 20 | Focus in the bar | working | ported |  |
| 21 | Recording / build / download in the bar | working | ported |  |
| 22 | Wheel to switch activity | partial | kept | Same rule |
| 23 | Device, network, battery, volume, brightness moments | working | ported |  |
| 24 | Notification moment | working | ported |  |
| 25 | File received / sent moment | working | ported |  |
| 26 | Update ready moment | working | ported |  |
| 27 | Satellites for live activity | working | ported |  |
| 28 | Agent satellite with answers | working | ported |  |
| 29 | Home cards, reorder by drag or arrows | working | ported |  |
| 30 | Add a widget to Home | broken | fixed | Works. The dimming in the editor no longer runs the wrong way round |
| 31 | Remove a widget from Home | working | ported |  |
| 32 | Media card and controls | working | ported |  |
| 33 | Lyrics | working | ported |  |
| 34 | Ambient video | working | ported |  |
| 35 | Tasks card | working | ported |  |
| 36 | Status card | working | ported |  |
| 37 | AI limit cards, retry | working | ported |  |
| 38 | Focus card (no companion) | unreachable | not ported | Could not be switched on |
| 39 | Companion: clock, screen time | working | ported |  |
| 40 | Companion: focus timer | partial | fixed | The ring and the logged length go on after a pause |
| 41 | Companion: reminders | working | ported |  |
| 42 | Companion: gaze, poke, sleep | working | ported |  |
| 43 | Companion: drag to desktop | broken | fixed | Needs a real drag of 25 px or more |
| 44 | Desktop companion window | partial | partly fixed | The chosen avatar is used, and open ones move when displays change. Still not restored at start |
| 45 | Desktop companion tasks, notes, pal | working | ported |  |
| 46 | Desk tasks | working | ported |  |
| 47 | Desk focus companion | partial | fixed | As 40 |
| 48 | File shelf: drop, open, reveal, drag out, clear | working | ported |  |
| 49 | Apps tray and favourites | working | ported |  |
| 50 | Screenshot catch card | partial | kept | Still closes 4.5 s after it came if the pointer is elsewhere |
| 51 | Focus done card | working | ported |  |
| 52 | Reminder ringing card, snooze | working | ported |  |
| 53 | Agent permission / question card | working | ported | Also takes several answers to a question, and typed ones |
| 54 | Agent chat | partial | partly fixed | Follows the live session. Still closed only by its own back button or another tab |
| 55 | Agent changes tab | partial | fixed | Changes are cleared when another session is picked |
| 56 | Separate `agent-diff` view | unreachable | not ported | Could not be reached; changes show in the chat |
| 57 | Clipboard history | working | ported |  |
| 58 | Menu-bar strip: battery, Wi-Fi, Focus, clock | working | removed | With its settings "Menu bar on the right" and "Avoid window buttons" |
| 59 | Control Center: volume, brightness, media | working | removed | With its shortcut, Ctrl+Alt+H, and the setting for it. The Volume and Brightness widgets are still there |
| 60 | Control Center: system shortcuts | partial | removed |  |
| 61 | Control Center: Blobi settings | broken | removed | Settings opens from the dock and the tray |
| 62 | Settings from the dock | working | ported |  |
| 63 | Flow dictation | broken | fixed | Recognition by Windows, offline. Never tried with a real microphone |
| 64 | Old Control Center panel | unreachable | not ported | Not used by the original |
| 65 | Notification centre | unreachable | not ported | Not used by the original |
| 66 | Status rail | unreachable | not ported | Not used by the original |

## Widgets

| Widget | Sizes | In Electron | In Rust | Note |
|---|---|---|---|---|
| calendar | S | working | ported |  |
| calendar | M, L | partial | kept | Same dots |
| agenda | B | working | ported |  |
| clock | S, M, L | working | ported |  |
| worldclock | M | working | ported |  |
| weather | S, M, L | working | ported |  |
| wind | B | partial | kept | Still says "Loading…" when the forecast fails |
| batteries | S, M, L | partial | kept | Level is read when power is plugged in or out |
| system | S, M, L | working | ported |  |
| storage | S, M, L | working | ported |  |
| notes | S, M, L | working | ported |  |
| reminders | M | working | ported |  |
| tasks | S | working | ported |  |
| timer | B, M, L | working | ported |  |
| stopwatch | B, M, L | working | ported |  |
| progress | B | working | ported |  |
| nowplaying | B | working | ported |  |
| toggles | B | partial | kept | Focus, Screenshot and Lock still have fixed states |
| calculator | M | working | ported |  |
| converter | B | working | ported |  |
| search | B | working | ported |  |
| countdown | S | working | ported |  |
| screen | S | working | ported |  |
| screenweek | M | working | ported |  |
| github | W | partial | kept | CI is still shown for an unnamed repository |
| githubgraph | M, L | working | ported |  |
| gitrepo | M | working | ported |  |
| agents | M | partial | kept | Allow and Deny only; questions are answered in the notch |
| clipboard | M | partial | kept | Copying a pinned entry still unpins it |
| claudetasks | M | working | ported |  |
| cursor | M | working | ported |  |
| downloads | M | working | ported |  |
| brightness | B | partial | fixed | Arrow keys take effect at once |
| network | B | partial | fixed | Reads the counters Windows keeps, in any language, and no longer counts adapters more than once |
| volume | B | partial | kept | Changes made elsewhere show at the next reading |
| events | S, M, L | working | ported |  |
| air | S, M | working | ported |  |
| sun | S, M | working | ported |  |
| crypto | S, M, L | working | ported |  |
| news | M, L | working | ported |  |
| focusstats | S, M, L | working | ported |  |
| habits | S, M, L | partial | kept | Same number of rows |
| water | S, M | working | ported |  |
| nextup | M, B | working | ported |  |
| tip | M | working | ported |  |
| tip | S | broken | kept | Still a sample bill with no field |
| week | M, B | working | ported |  |
| quickapps | S, M, B | working | ported |  |

## Settings

The 58 stored settings are read and written under the same names in the same file. Those not listed here worked before and work the same.

| Setting | In Electron | In Rust | Note |
|---|---|---|---|
| `theme` | partial | kept | See Latte above |
| `showFocus` | unreachable | not ported | Read and saved, no effect |
| `showMenuBarStrip`, `menuBarAvoidControls` | working, partial | removed | Gone with the strip. A saved value stays in the file, unused |
| `widgets` | broken | kept | Saved, not read |
| `homeWidgets` | partial | kept | Same count |
| `cardOrder` | partial | fixed | The preview understands `ai:<tool>` |
| `widgetOrder` | partial | kept | Same order |
| `widgetSizes` | partial | kept | Same count |
| `controlCenterShortcut` | partial | removed | Same |
| `notchHideShortcut` | partial | fixed | "Taken by another app" is read again when either shortcut changes |
| `notchHidden` | partial | fixed | As row 11 above |
| `github_token` | broken | fixed | Encrypted and out of the settings object |
| `gitRepoPath` | broken | fixed | Single keys are written, not the whole object |

The title bar's Export and Import handle every setting, as in Electron. The file no longer holds the GitHub token, but it does hold the private calendar link. General → Layout exports the layout only.

## Moved out of the web page

These existed only in the Electron page and are native now:

| Feature | Now in |
|---|---|
| Speech recognition for dictation | `blobi-win/src/desk/speech.rs` (Windows' offline recogniser; the original used Chrome's) |
| Headphone detection | `blobi-win/src/telemetry/headphones.rs` |
| Live picture behind the Glass style | `blobi-app/src/films.rs` |
| Reminder and focus timers | `blobi-views/src/data/planner.rs` |

## Backend faults from the audit

| Fault | State |
|---|---|
| B1 typed reply approves a permission request | fixed |
| B2 phone token readable without signing in | fixed |
| B3 unreadable agent settings overwritten | fixed |
| B4 changing a setting erases the GitHub token | fixed |
| B5 phone server does not start with the app | kept, on purpose: it starts when the pairing view in Settings opens. Electron started it at launch, so a paired phone has to wait for that after a restart |
| B6 quitting leaves the public tunnel running | fixed: the tunnel ends with the app |
| B7 calendar feed can crash the app | fixed |
| B8, B9 a reply can reach the wrong session or request | fixed |
| B10 network speed counted several times | fixed |
| B11 updates cannot be verified | open: there is no signing key yet |
| B12 `blobi-hook.exe` cannot reach the app | fixed |
| B14 Export writes out the GitHub token | fixed for the token; see the note under Settings |
| B15, B16 dead buttons on expired requests; a stopped run starts all the same | fixed |
| B17 broken settings file replaced without a copy | fixed: the old file is kept beside the new one |
| B18, B19 pipe and media detection stop for good after one error | fixed |
| B13, B20, B21, B22 | only in the Tauri shell (`archive/src-tauri`), which was left as it is |
| B23 a panic anywhere ends the app | kept: the crash is logged and Windows starts Blobi again |
| B24 any answer but "deny" counts as allow | fixed |
| B25 a long transcript read under the global lock | fixed |

