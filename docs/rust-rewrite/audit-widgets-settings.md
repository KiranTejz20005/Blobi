# Audit: widget grid and Settings

Scope: `renderer/lib/widgets.ts`, the 46 widgets, `renderer/pages/settings.tsx`, `renderer/components/settings/**`, and the hooks and main-process handlers they use. Notch shell, Home, desk, shelf, agent chat and companion views are covered elsewhere.

How this was made: by reading the source. Nothing was run, so layout statements that come from arithmetic (for example "clipped") are marked *computed*. Behaviour is that of the Electron app (`main/`, `renderer/`). The Rust backend in `blobi-rs/` uses the same channel names; where it was checked, a note says so, and section 5.3 lists which defects it shares.

Short file names in this document:

| Short | File |
|---|---|
| Device | `renderer/components/widgets/DeviceWidgets.tsx` |
| Reference | `renderer/components/widgets/ReferenceWidgets.tsx` |
| Life | `renderer/components/widgets/LifeWidgets.tsx` |
| New | `renderer/components/widgets/NewWidgets.tsx` |
| System | `renderer/components/widgets/SystemWidgets.tsx` |
| Dev | `renderer/components/widgets/DevWidgets.tsx` |
| Timer | `renderer/components/widgets/TimerWidget.tsx` |
| Panel | `renderer/components/widgets/SettingsPanel.tsx` |
| sections/ | `renderer/components/settings/sections/` |
| types | `renderer/components/settings/types.ts` |
| widgets.ts | `renderer/lib/widgets.ts` |
| home | `renderer/pages/home.tsx` |

---

## 1. The grid

### 1.1 Units and sizes

`UNIT` = 63 px, `GAP` = 10 px, `span(n) = 63n + 10(n − 1)` (widgets.ts:3-6).

| Units | 1 | 2 | 4 | 6 | 10 |
|---|---|---|---|---|---|
| px | 63 | 136 | 282 | 428 | 720 |

| Key | Name | Units | Pixels |
|---|---|---|---|
| S | Small | 2×2 | 136×136 |
| B | Bar | 4×1 | 282×63 |
| M | Medium | 4×2 | 282×136 |
| W | Wide | 6×2 | 428×136 |
| L | Large | 4×4 | 282×282 |

- Size order everywhere: S, B, M, W, L (widgets.ts:81).
- Native size comes from `w`/`h` in the registry (widgets.ts:9-56). `EXTRA_SIZES` (87-110) adds the others.
- `sizeFor(id, chosen)` = the saved pick if the widget still offers it, else native (128-131).
- 46 widgets, 82 widget-sizes: 46 native + 36 extra (14 widgets with two extras = 28, 8 with one = 8).

### 1.2 Which widgets show, and in what order

- `orderedWidgets(widgetOrder)`: saved ids that exist, first occurrence only, then every missing widget in registry order (widgets.ts:61-64). New widgets therefore appear at the end for existing users.
- `availableWidgets` (197-198) drops only `screen` when screen time is not installed (it is always reported installed, so this never happens) and `agents` unless `showAgents === true`.
- **Every other widget is always in the Widgets tab. A user cannot remove one.** The `widgets` setting looks like an on/off list but nothing reads it. The "No widgets on. Pick some in Settings." state (WidgetsView.tsx:42-47, 320 px wide) can't be reached.

### 1.3 View size and packing

From WidgetsView.tsx:10-55:

```
area    = Σ w·h                              (in units, at the chosen sizes)
columns = min(10, max(2, widest w, ceil(area / 4)))
rows    = min(4,  max(2, tallest h, ceil(area · 1.1 / columns)))
size    = (CHROME_X + span(columns)) × (CHROME_Y + span(rows))
scrolls = area > columns · rows
```

- With all widgets on: native area is 284 units (276 without `agents`), so 10 columns × 4 visible rows (720×282 content). 284 / 10 ≈ 28.4 rows, about seven screenfuls of vertical scroll.
- Packing is CSS grid `row dense`. For each widget in order, scan from the top-left in row-major order and take the first hole of its size. Later small widgets fill earlier holes, so visual order is not the saved order.
- Rows are a fixed 63 px; the grid is centred horizontally.
- Cells clip their content.

### 1.4 Scrolling

- Vertical wheel scroll, scrollbar hidden. No pages, filter, search or snap.
- While `scrolls` and not at the end, a mask fades the bottom 24 px. "At end" = `scrollTop + clientHeight ≥ scrollHeight − 1`.
- Scroll position is not kept: the view unmounts when the notch closes (NotchChassis.tsx:633) or the tab changes (home:1046-1048).
- Widgets with their own scrolling (`clipboard`, `claudetasks`, `cursor`, `downloads`, `agents`, `notes`) sit inside the scrolling grid. Nested scroll needs a rule: inner first, then outer at the limit.

### 1.5 Resizing in the tab

- Right-click a widget offering more than one size opens a picker over the cell. A right-click inside a text field keeps the field's own menu (WidgetsView.tsx:74-79).
- Picker (115-160): black 80% scrim, widget name, one button per size with a miniature box (`w·5+2` × `h·5+2` px) and a letter ("Bar" for B). The current size is lit white and focused. Pick, click elsewhere or Esc closes it.
- Saves `widgetSizes[id]`. Nothing hints that right-click exists.
- *Computed*: the picker needs about 68 px, a Bar cell is 63 px, so it is probably clipped when opened from Bar size. A popover outside the cell avoids this.

### 1.6 Motion

- Enter: opacity 0→1, scale .92→1, spring 400/32, delay `index × 0.028 s`. The same delay is applied to layout moves.
- Reorder or resize: cells glide, position only; contents are never stretched.
- Reduced motion: no enter animation, spring 1000/50 for moves.
- Shared springs (`renderer/lib/motion.ts`): body 400/32, pop 480/26, glide 160/24, press 600/32, easeOut cubic-bezier(.23,1,.32,1), calm tween 150 ms.

### 1.7 Arranging (Settings → Widgets)

`WidgetArranger.tsx` is the only place to change order; there is no dragging in the tab itself.

- **On Home** zone: vertical reorder list with a remove button per row. Empty text "Drag widgets here to put them on Home." Full text "Home holds four cards. Remove one to add another."
- **All widgets** pool: widgets not on Home. Drag to reorder; drop within ±12 px of the Home zone to add; Add button (disabled when full or unavailable); a pill group of sizes for widgets with more than one.
- Rows in the Home zone have no size control.
- Reordering the pool saves `[...pool, ...home widgets]` (line 95), so **widgets on Home are always moved to the end of the Widgets tab**.
- Changing the Home zone rewrites `cardOrder` with all widgets after all other cards (WidgetsSection.tsx:39), which undoes any mixing the user did in the Home preview.
- `agents` unavailable text says "Turn on Claude sessions in Glance settings" (line 32); that section is now called Home.

### 1.8 Widgets on Home, and the Smart Stack

- A Home widget is drawn at its chosen size. Two adjacent bars of the same width share one card, stacked with a 10 px gap (home:822-846). While editing they stay separate.
- Home holds four cards (`MAX_CARDS`, `renderer/lib/glance.ts:5`).
- **`homeCardCount` ignores chosen sizes** (widgets.ts:201-204): it always uses native size. A Timer resized to Bar is counted as a full card; Next up as Bar likewise.
- **Large on Home**: Home's row is 136 px high (home:83) and nothing stops an L widget (282 px) being there, so it cannot fit (*computed*). Restrict Home to heights 1 and 2, or give Home its own size choice.
- Smart Stack (WidgetsView.tsx:167-252): widgets currently at S, one mounted at a time. The wheel advances one per gesture, with 280 ms of quiet needed between gestures; wraps; slides ±136 px on spring 380/36. A scrollable text area scrolls first. A 12 px dot strip on the right (5 px dots, active is a 14 px pill). Position not kept. Its background is a hard-coded `#18181a`, so it ignores the theme.

### 1.9 The card

`renderer/components/ui/tile.tsx`: 136 high, padding 14 (many widgets use 10), radius 20 with superellipse 1.5, 1 px `--card-border`, face `--card-bg`. Optional glow gradient under the face. Hover shade and scale (1.015, press .97) only when the card is clickable. When a card is the only one on Home its face becomes transparent. Bar = 282×63, padding 10.

Shared parts (`renderer/components/ui/widgetParts.tsx`, `AppleSlider.tsx`):

- `Title`: 600 weight in the widget's colour.
- `Ring`: track white 14%, stroke `max(4, size × .1)`, starts at 12 o'clock, glide spring.
- `Rolling`: digits keyed from the right; only changed digits roll ±72% over .28 s.
- `Burst`: hearts (6) or confetti (18), 1.4 s.
- `Round`: round button, tap scale .96.
- `AppleSlider`: 22 px capsule, pointer capture. `onChange` on down and move, `onCommit` on release. Arrow keys step 5% and call both.

---

## 2. Widgets

"Tick" means a local clock timer. All feeds return the last good value on failure where noted. Text in quotes is the exact copy.

### 2.1 Time and planning

**calendar** (Device:207-306) — S, M (native), L
- Data: minute tick; `events:get(icsUrl)` every 10 min; reminders.
- S: weekday in red, date at 46 px, then the next item (title, when) or "November 2026" style month.
- M: left column 92 px (weekday, date 38 px, next item or month name) and a month grid with 15 px cells.
- L: month and year, grid with 21 px cells, then the next two items or "Nothing coming up".
- Week starts on the locale's first day; letters from the locale. Today is a filled red circle.
- Next item has a left edge: blue = calendar, orange = reminder.
- A 3 px dot marks days with calendar events. Reminders never get a dot, only an event's first day does, and past days have none because the feed starts today (Device:222).
- Interactions: none.

**agenda** (Reference:367-395) — B
- Date chip (day, short month), next two upcoming items with their times, "+N" when more.
- Title colour is by position (first blue, second purple), not by source.
- Empty, loading and failed all say "No events today", though the list covers 31 days.

**clock** (Device:88-173) — S (native), M, L
- Tick 1 s.
- S: 116 px dial with numerals and an orange second hand. M: 106 px dial, time with AM/PM apart, long date. L: 118 px dial, time, and up to four city dials (50 px) with an offset ("Same time", "+5:30", "−8h").
- Face is white when the hour is 6-17, else `#1c1c1e`. Hour hand `(h mod 12 + m/60) × 30°`.
- Time is always 12-hour (`renderer/lib/time.ts`).

**worldclock** (Device:175-205) — M
- Minute tick. Up to four 54 px dials from `worldClocks`, label and offset from this PC. No empty state is needed (minimum one city).

**countdown** (Device:810-830) — S
- `days = round((target midnight − today midnight) / 86 400 000)`; "Today", "day to go", "days to go", "day ago", "days ago".
- Unset: "Pick a date in Settings, under Widgets."

**progress** (Reference:577-597) — B
- `(day − 1 + minutes/1440) / days in month`. One 7 px dot per day in 16 columns: past white, today 60%, future 18%. Month name and percent.

**week** (Life:189-251) — M (native), B
- Seven days, always Monday first (the calendar widget follows the locale). Today blue, past days dim. No events.

**nextup** (Life:32-77) — M (native), B
- First of reminders + events. 1 s tick. Title, "when" line (M only), orange pill with time left.
- The pill rounds minutes (Life:21-29) while the line under the title rounds up, so they can disagree by a minute.
- Empty: "Nothing scheduled. Add a reminder or connect a calendar."

**events** (New:69-149) — S, M (native), L
- `events:get(url)` every 10 min. https and webcal only, 4 MB limit, today to +31 days.
- S: next event. M: three rows. L: eight rows grouped by day; anything past the box is cut, with no scroll.
- An event under way says "Now"; all-day says "All day".
- Unset, loading, failed and empty states through the shared `Needs` card (New:32).

**reminders** (Reference:303-333) — M
- Pending reminders, then open tasks; the first four. A tick fills, then acts after 320 ms (removes a reminder, completes a task).
- When: 24-hour time, "Overdue" in orange, "Tomorrow", or a date.
- Empty: "All clear. Nothing to do." No way to add, and no "+N".
- Keys: `reminders`, `todos`.

**tasks** (Reference:335-363) — S
- Open count and four rows with ticks. "All done" / "No tasks yet". Key `todos`.

Upcoming list rule (`renderer/hooks/useFeeds.ts:92-109`): reminders with `at > now`, plus events with `end > now`; sort by `max(start, now)`.

### 2.2 Telemetry and controls

**system**, labelled "CPU" (Device:621-703) — S (native), M, L
- `usage:get` every 2 s. CPU history of 30 points is kept in main and never stops once started (`main/ipc/usage.ts:102-119`); memory and GPU trails exist only while mounted.
- S: CPU %, sparkline, memory and GPU figures. M: CPU sparkline and two rings. L: three sparkline panels and "Up 3d 4h" (`system:stats`, once).
- GPU comes from English performance-counter names; null shows "—".

**storage** (Device:740-808) — S (native), M, L
- `system:disks` every 5 min; C: first. Values are 1024³ but labelled GB. Red above 90% used.
- S: one ring. M: up to three rings. L: up to six bars, "x GB free of y GB". Loading: "Reading…".

**batteries** (Device:477-582) — S (native), M, L
- `battery:get` + `battery:state`; Bluetooth levels from `privacy:get` / `privacy:state`. PC first, then devices reporting a level.
- S: a list with 40 px rings for one or two, a 2×2 of 36 px rings for three or four. M: up to four 44 px rings. L: up to six rows with bars.
- Red at ≤ 20% when not charging. Empty: "Plugged in. No battery to show."
- The PC level is read on mount and on AC plug/unplug only (`main/ipc/battery.ts:71-77`).

**network** (System:22-68) — B
- `network:get` every 2 s, all adapters summed. "Loading…" until a reading; "Unavailable" only if the call throws.
- Main returns null, not an error, when the English counter names don't exist, so other-language Windows stays on "Loading…".

**volume** (System:76-124) — B
- `volume:get` once on mount, `volume:set` on release, `volume:mute`. Changes made elsewhere don't show until remount.

**brightness** (Dev:250-288) — B
- `brightness:get` once, `brightness:set` on release. Null: "This screen can’t be dimmed from Windows."
- Keyboard fault: `commit()` reads the `drag` state from before the key press (Dev:259-264, AppleSlider.tsx:81-94). The first arrow press writes nothing; the next writes the previous value.

**toggles** (Reference:401-439) — B
- Five 40 px round buttons: Wi-Fi, Bluetooth, Focus, Screenshot, Lock, through `system:control`.
- Wi-Fi and Bluetooth light from real state but only open a Windows settings page. Focus and Screenshot are hard-coded on, Lock off (405-407).

**nowplaying** (Reference:217-265) — B
- `smtc:get` / `smtc:now-playing`. Art 43 px, title, artist, progress line, previous, play/pause, next through `media:key`. "Nothing playing". Shown whatever `showMusic` says.

**screen** (Device:894-917) — S
- Today's total from `screentime:get` (every 60 s, polled by Home). "3h 44m" and the date.

**screenweek** (System:209-264) — M
- `screentime:report` every 30 s. Seven bars (minimum 3% high), today purple; today's top three apps.
- "Loading screen time…" / "Tracking is off. Turn it on in Settings → General." / "Nothing counted yet today."

**downloads** (Dev:206-247) — M
- `downloads:get` every 3 s (a folder read each time). Six newest; browser temp extensions count as "Downloading"; header shows "N downloading". Click reveals the file. "No downloads yet."

**quickapps** (Life:253-353) — S (4 apps), M (native, 8), B (5)
- `apps:top` once per mount, from Windows' UserAssist, cached 30 min in main. Click launches. A letter tile replaces a missing icon. "Loading apps…", "No recent apps yet…".

### 2.3 Developer and feeds

**github** (GitHubPulseWidget.tsx:40-135) — W
- `github:get-pulse` and `github:get-activity`, both every 30 s. No cache in main.
- Left: login, stars, newest own PR and count, first review request and count, a CI line. Right: 20-week heatmap (7 px cells, 2 px gaps); hovering a cell shows its day and count.
- The CI line is the first of 50 repositories with any check, and shows only a branch name ("main"). The query never asks for the repository's name (`main/ipc/github.ts:100`), so the code's `nameWithOwner` is always missing (158).
- GraphQL errors come back as HTTP 200 and are read as zeros.
- States: "Reading GitHub…", "Add a GitHub token in Settings to see your pull requests, reviews and contributions.", "Can't read GitHub. Check your token in Settings, or your connection."

**githubgraph** (GitHubGraphWidget.tsx) — M (native), L
- Same two channels, same interval. Inner width 252 px. `weeks = floor((252 + gap) / (cell + gap))`: M 6/2 px → 31 weeks; L 8/3 px → 23 weeks.
- M: grid, year total, legend, streak pill. L adds Today, Last 30 days, Current streak, Longest streak.
- Cell placement and streaks: `renderer/lib/githubGrid.ts` (pure, tested in `tests/github_grid.test.ts`). A zero today doesn't end a streak.
- Levels: white 9%, `#0e4429`, `#006d32`, `#26a641`, `#30d158` (GitParts.tsx:11).
- With both GitHub widgets in the tab: 4 GraphQL calls every 30 s.

**gitrepo** (GitRepoWidget.tsx) — M
- `github:get-local-repo` every 5 s, three git processes each time.
- Name, branch, ahead/behind pills; "Working tree clean" or Modified / Staged / Untracked counts; last commit hash, message, age. States: not chosen, git missing, not a repository, "No commits yet".

**agents** (AgentsWidget.tsx) — M
- `agents:get`, pushed `agents:update`, `agents:connect`, `agents:decide`. Present only when `showAgents` is on.
- A scrolling list: state dot (pulsing while working), title, source · state, detail, branch and changed count. A pending permission shows Deny and Allow.
- A pending *question* (`AskUserQuestion`) also gets only Deny and Allow; its options are not shown, so it can't be answered here (lines 75-96).
- "Connect Claude Code" when not connected; "No sessions running. Start a coding agent."

**claudetasks** (Dev:27-152) — M
- `runner:get`, `runner:pick`, `runner:start`, `runner:send`, `runner:stop`, `runner:dismiss`; pushed `runner:update`.
- Form: folder picker and prompt (4000 chars). Rows: state dot, name, up to three lines of output, stop/dismiss, follow-up field (2000). The run's cost is available but never shown.
- "Claude Code isn’t installed."

**cursor** (Dev:155-193) — M
- `cursor:status` once per mount; up to six recent folders; `cursor:open`. Blank until the first answer. "Cursor isn’t installed." / "No recent folders."

**weather** (Device:337-475) — S, M (native), L
- `weather:get(lat, lon)` every 30 min; MET Norway, coordinates rounded to 2 decimals, main cache 30 min, last reading kept on failure (`main/ipc/weather.ts`).
- S: city, icon, temperature 40 px, condition, high and low. M: header and six hours ("Now", "3 PM"). L adds humidity, rain in mm, wind, and five days with range bars (minimum 8% wide).
- High and low cover the next 24 hourly steps, not the calendar day. °F = C × 9/5 + 32; wind km/h = m/s × 3.6.
- Sky from WMO-style codes with day and night gradients (Device:311-323). Main emits only 0, 1, 2, 3, 45, 61, 71, 95, so the Drizzle branch never runs.
- Hours, days and some day/night choices use this PC's clock, not the city's.
- M and L say how old a reading is after 90 min; S does not.
- States: "Choose a city in Settings, under Widgets.", "Can't reach the forecast right now.", "Loading…".

**wind** (Reference:542-574) — B
- Same data. km/h (× 3.6) or, with °F, mph (× 2.236936). Compass point `round(deg/45) mod 8`; the arrow points where the wind is going (from + 180°), spring 60/14.
- Ignores the failure flag, so a failed read says "Loading…" until one succeeds.

**air** (New:151-207) — S (native), M
- `air:get(lat, lon)` every 30 min, Open-Meteo. US AQI bands at 50/100/150/200/300, UV at 3/6/8/11. Ring share = AQI / 300.

**sun** (New:209-283) — S (native), M
- Computed locally from the weather city; `renderer/lib/sun.ts`, tested in `tests/sun.test.ts`:

```
jd  = local noon as Julian date;  n = ceil(jd − 2451545 + 0.0008);  t = n − lon/360
M   = (357.5291 + 0.98560028·t) mod 360
C   = 1.9148·sin M + 0.02·sin 2M + 0.0003·sin 3M
λ   = (M + C + 180 + 102.9372) mod 360
transit = 2451545 + t + 0.0053·sin M − 0.0069·sin 2λ
sin δ   = sin λ · sin 23.4397°
cos H   = (sin(−0.833°) − sin φ · sin δ) / (cos φ · cos δ)
rise/set = transit ∓ H/360     cos H > 1: polar night;  cos H < −1: polar day
```

- M draws the sun on an arc (254×74). Times are in this PC's zone.

**crypto** (New:311-363) — S (first coin), M (3, native), L (6)
- `crypto:get(coins, currency)` every 2 min, CoinGecko. Decimals: 0 at ≥ 100, 2 at ≥ 1, 4 below. Seven-day trend line and change.

**news** (New:365-405) — M (3, native), L (6, two-line titles)
- `news:get(url)` every 10 min; `news:open` opens only links main has offered. Unset, loading, failed and empty states.

Feeds: a failed first read isn't retried until the next interval, up to 30 min (`renderer/hooks/useFeeds.ts:39-64`); main backs off 60 s after a failure.

### 2.4 Interactive and stored

**timer** (Timer:369-433) — M (native), B, L
- Shares the focus timer held by Home (`renderer/hooks/useTimer.ts`): a deadline plus a 33 ms tick that updates state at the root of the notch while running. Not saved across restarts. Finishing a run goes to `focusLog`.
- Idle: a minute ruler 0-60 under a fixed caret. 8 px per minute (6 in Bar), long tick and label every 5, elastic .18 past the ends, edges faded 12%. A flick lands at `x + (v/1000 × .998 / .002)`, rounded to a minute, then spring 400/32 with the release velocity.
- Starts at `focusMinutes` rounded (25 if ≤ 0); changing it here is not written back.
- Running: a depleting track, Cancel and Pause; paused, a green Resume; done, "00:00" and Restart. Start is disabled at 0.

**stopwatch** (Reference:83-215) — M (native), B, L
- State in Home, not saved. 32 ms redraw while running. `mm:ss.cc`, `h:mm:ss.cc` past an hour.
- B: digits and two buttons. M: 34 px digits, Lap or Reset, Start/Stop. L adds the lap list: best green, worst red once there are two or more. Reset disabled at 0.

**calculator** (Device:855-892, `renderer/lib/calculator.ts`) — M
- Four functions, immediate execution, no precedence. Ten digits; results use ten significant digits, exponent form (4 places) past 12 characters.
- A second operator only replaces the first. Equals clears the operator, so repeated equals does nothing. % divides by 100. Division by zero shows "Error"; any operator or % then resets.
- The clear key reads AC or C, but both reset everything. No keyboard input, not kept. Font 26/21/17 px as the number passes 6 and 8 characters.

**converter** (Reference:443-508) — B
- km→mi × .621371, kg→lb × 2.204623, cm→in × .393701, L→gal × .264172, °C→°F. Swap reverses. Either unit pill moves to the next pair. A comma works as a decimal point; six significant digits; "—" if not a number. Starts at "1", not kept.

**search** (Reference:510-536) — B
- Enter or the button sends `system:search` (200 chars), which opens DuckDuckGo in the browser, then clears.

**tip** (Life:80-186) — M (native), S
- M: bill field (starts "48.50"), 15/18/20/25%, split 1-12, tip, total, each. Always US dollars.
- S: only "each" and "18% · 2 people", no controls. State is local and lost on unmount, so a freshly opened S always shows the sample bill.

**notes** (Device:705-724, `renderer/hooks/useNotes.ts`) — S (native), M, L
- One plain text field, 2000 chars, saved 400 ms after typing and on unmount to `notes`. The three sizes differ only in room.

**habits** (New:490-597, `renderer/lib/habits.ts`) — M (native), S, L
- Key `habits`: up to 8, name 28 chars, days as `YYYY-MM-DD`, 366 kept. Tap to toggle today; streak flame; last seven days as dots (not on S). A streak isn't broken until today ends.
- Shows the first 2 / 3 / 7 rows (S/M/L) with no scroll and no "+N" (line 503). Habits past that are counted in "x/y today" but can't be seen, ticked or removed. S has no remove button at all.
- Empty: "Add something you want to do every day."

**water** (New:603-662) — S (native), M
- Key `water` `{day, count}`, resets on a new day; 0-40 glasses of 250 ml; goal from `waterGoal`. S: ring, turns green at the goal. M: droplets, "x L of y L", "N to go" / "Goal reached".
- M droplets fit two rows of ten (*computed*); more than 20 glasses are clipped.

**focusstats**, labelled "Focus" (New:409-486) — S (native), M, L
- From `focusLog` (90 days kept). S: today's focus time and sessions. M adds the week's bars, Monday first. L has taller bars, the week's total, "Active N of 7 days" and the daily average.

**clipboard** (System:127-204) — M
- `clipboard:get` every 1.5 s plus `clipboard:updated`; click copies (tick for 900 ms); the bin clears all but pinned entries. "Nothing copied yet."
- Copying a pinned entry unpins it (`main/ipc/clipboard.ts:76`). Pins aren't marked here. When history is switched off, it still says "Nothing copied yet."
- Main polls the clipboard every 1 s, text only, up to 5000 chars, memory only.

---

## 3. Settings

### 3.1 Where Settings lives

1. **Settings window** (`renderer/pages/settings.tsx`): 940×700, minimum 760×560, own title bar with Export and Import, 210 px sidebar with search. Opened by the gear. Esc closes it.
2. **In-notch panel**: the same `SettingsPanel` in the notch (home:1132), reached only from the Control Center's settings button (`onOpenSettings`, home:922; MacControlCenter.tsx:447). No search, export or import. The gear closes it in favour of the window.

`resources/screenshots/settings.png` and `look.png` show an older in-notch version: they lack About and Phone Remote and still have a GitHub link in the sidebar. Use them for tone, not for structure.

Last section is kept in `localStorage['settings-section']`, default `notch` (Home).

Persisted keys: 56 in the `Settings` type (types:25-125) plus two untyped, `github_token` and `gitRepoPath` = **58**. Of the 56 typed, five have no control in Settings (`showFocus`, `focusMinutes`, `favoriteApps`, `notchHidden`, `widgets`): 51 + 2 = 53 can be changed there.

Rows by section: Home 12, Widgets 13 (plus the arranger), Companion 3, Look 14, General 14 = **56 rows**.

### 3.2 Saving

Any change sends the whole settings object: `store:set('settings', …)`. Main compares, writes, tells the other windows (`store:changed`), then re-applies display windows, fullscreen watcher, capture protection, shortcuts and text scale (`main/ipc/store.ts:22-36`). `settings:start-on-boot` is also sent on every change. Text fields save on Enter or blur, never per key.

In the rewrite, save by key. The whole-object save causes defect 1 in section 5.3.

Other store keys used here: `todos`, `reminders`, `notes`, `focusLog`, `habits`, `water`, `photo`.

### 3.3 Sections, in sidebar order

**About** — app card, "Source on GitHub" link, two statements. No settings.

**Home** — a live miniature of Home on top (drag a card, or focus it and use the arrow keys; saves `cardOrder`).

*Cards*

| Row | Key | Control | Default | Rules |
|---|---|---|---|---|
| Companion | `showAvatar` | switch | on | A |
| Now playing | `showMusic` | switch | on | A |
| Tasks | `showTasks` | switch | on | A |
| Status | `showStatus` | switch | off | A; card appears only while there is something to report |
| Widgets on Home | `homeWidgets` | 46 chips | none | chip disabled when adding it would pass four cards |
| Claude sessions | `showAgents` | switch | off | also offers the Agents widget |
| Smart Stack | `showStack` | switch | off | A |
| AI usage | `showAiUsage`, `hiddenLimits` | switch, then chips | on, none hidden | A; chips only when on and limits exist; at most two tools |

Rule A: disabled while turning it on would pass four cards. Above four, a note says "Only 4 cards fit. Turn one off."

*Closed notch*

| Row | Key | Control | Default |
|---|---|---|---|
| Right side | `collapsedRight` | Time · AI usage · Screen time | time |
| Open on screenshot | `catchScreenshots` | switch | on |
| Clipboard history | `clipboardHistoryEnabled` | switch | on |
| History size | `clipboardHistoryMax` | 10 · 15 · 25 · 40 | 15; hidden when history is off |

**Widgets** — the arranger (`homeWidgets`, `widgetOrder`, `widgetSizes`, `cardOrder`, `widgets`), then folded cards. A card needing setup shows an orange dot and status.

| Card | Key | Control | Default and limits |
|---|---|---|---|
| Weather | `weatherPlace` | city search | none; asks after 350 ms and two letters, five results |
| Weather | `tempUnit` | °C · °F | c |
| Events | `icsUrl` | link field | none; https or webcal |
| GitHub | `github_token` | password field, Remove | none; saved by `github:set-token` |
| GitHub | — | "Create a token" link | — |
| GitHub | `gitRepoPath` | Choose / Change / Clear | none; saved by `github:pick-repo` |
| News | `newsFeed` | six sources, or a link | none; https |
| Crypto | `cryptoCoins` | ten chips | bitcoin, ethereum, solana; 1-6 |
| Crypto | `cryptoCurrency` | USD · EUR · GBP · INR | usd |
| World clock | `worldClocks` | twelve chips | Cupertino, New York, London, Tokyo; 1-4 |
| Countdown | `countdownLabel` | text, 20 chars | empty |
| Countdown | `countdownDate` | date | empty |
| Water | `waterGoal` | stepper | 8; 1-20 |

A chosen city can't be cleared, only replaced. A failed city search shows nothing.

**Companion** — preview, then:

| Row | Key | Control | Default |
|---|---|---|---|
| Character | `avatar` | nine pals, Mech, own photo | mochi |
| Mode | `companionMode` | Timer · Reminder · Clock · Screen time | time |
| Sleep | `companionSleeps` | 11 PM – 6 AM · When idle · Never | time |

**Phone Remote** (`PhoneRemoteSection.tsx`) — not settings but a tool: transfer, pairing (QR, LAN address, public tunnel switch) and history tabs. Polls `phone:get-info` and `phone:get-transfers` every 2.8 s while open. It creates no settings key. Its look (blur, glows, gradients) differs from every other section.

**Look**

| Row | Key | Control | Default |
|---|---|---|---|
| Theme | `theme` | eight swatches: apple-dark, catppuccin-mocha, -macchiato, -latte, tokyo-night, nord, dracula, rose-pine | apple-dark |
| Notch position | `notchAlign` | Left · Center · Right | center |
| Style | `notchStyle` | Default · Glass | black |
| Text size | `textSize` | Auto · 100 · 115 · 130 · 150% | auto (follows Windows); capped by screen width |
| Music glow | `ambientVideo` | switch | on |

*Tabs* (folded)

| Row | Key | Control | Default |
|---|---|---|---|
| Home, Widgets, Focus & tasks, Files | `hiddenViews` | four switches | all shown; hiding all falls back to Home |
| Size | `dockSize` | Default · Large · Larger (1, 1.25, 1.5) | default |
| Position | `dockSide` | Left · Bottom · Right | bottom; disabled: the apps bar's side, and the screen edge the notch is on |

*Apps bar* (folded)

| Row | Key | Control | Default |
|---|---|---|---|
| Show | `deskApps` | Most used · Favourites · Off | most |
| Position | `appsSide` | Auto · Left · Bottom · Right | auto; disabled: the tabs' side and the edge; hidden when Off |
| Show on | `appsOn` | four chips | files; at least one; hidden when Off |

**Screen time** (`ScreenTimePanel.tsx`) — report, no settings. `screentime:report` every 30 s; `screentime:day(date)` every 30 s for today, once for other days; `screentime:icons` per new app. Donut (top four + Other), comparison with the average, seven tappable bars with an average line, 24 hourly bars, weekly total, most-used app, every app with icon, time and share.

**General**

| Row | Key | Control | Default |
|---|---|---|---|
| Blobi vX | — | Check for updates (`update:*`) | — |
| Open with keyboard | `keyboardShortcut` | switch | on, Ctrl+Alt+Space |
| Control Center shortcut | `controlCenterShortcut` | switch | on, Ctrl+Alt+H |
| Hide notch shortcut | `notchHideShortcut` | switch | on, Ctrl+Alt+B |
| Layout | — | Export, Import | 14 keys (types:23) |
| Screen time | `trackScreenTime` | switch | on when unset |
| Clear screen time | — | two taps within 3.5 s | — |
| Start with Windows | `startOnBoot` | switch; Store build: button to Windows' page | on |
| Display | `selectedDisplayId` | segmented up to three options, else a list | primary; only with two or more monitors |

*More options* (folded)

| Row | Key | Default | Rules |
|---|---|---|---|
| Hide in fullscreen | `hideOnFullscreen` | on | |
| Hide in screenshots | `hideInScreenshots` | off | shown on and disabled under Glass |
| Shrink over browsers | `tuckForBrowsers` | off | |
| Menu bar on the right | `showMenuBarStrip` | on | |
| Avoid window buttons | `menuBarAvoidControls` | on | hidden when the menu bar is off |

A **Support** button sits at the bottom of the sidebar, except in the Store build.

### 3.4 Search

`renderer/components/settings/search.ts`, tested in `tests/settings_search.test.ts`.

- 52 entries: Home 12, Widgets 10, Companion 3, Phone/About/Screen time 3, Look 10, General 14.
- Accents and case folded. Every word must match. Per word: title starts with it 4, a word in the title starts with it 3, title contains it 2, a keyword or section name starts with it 1. Stable sort by total.
- Ctrl+K or Ctrl+F focuses it; arrows move, Enter or click opens, hover selects, Esc clears.
- Opening a result switches section, waits 340 ms (60 reduced), scrolls the row to the middle and flashes it blue for 1.5 s. If the row is missing, it opens every folded block and tries once more after 280 ms.
- Rows hidden by a rule are still found but then silently not shown: apps-position, apps-on, clipboard-retention, display, menu-bar-inset. The rewrite should say why a row isn't there.
- Not indexed: the four tab switches.

---

## 4. Timers and polling

The Widgets view unmounts when the notch closes or the tab changes, so everything marked "tab" stops then. But while the tab is open **every widget is mounted, visible or not**, so all of these run at once. A widget on Home or showing in the Smart Stack runs its own copy.

| Widget | Work | Interval | Runs |
|---|---|---|---|
| clock, nextup | redraw | 1 s | tab |
| calendar, agenda, worldclock, progress, week, habits, water, weather (labels) | redraw | on the minute | tab |
| timer | root state update | 33 ms | while counting, even with the notch closed |
| stopwatch | redraw | 32 ms | while running and mounted |
| system | `usage:get` | 2 s | tab; main's CPU sampler (2 s) never stops once started |
| network | `network:get` | 2 s | tab; helper ends 6 s after the last ask |
| clipboard | `clipboard:get` + push | 1.5 s | tab; main's own 1 s poll always runs |
| downloads | `downloads:get` | 3 s | tab |
| gitrepo | `github:get-local-repo` | 5 s | tab |
| github, githubgraph | pulse + activity, each | 30 s | tab |
| screenweek | `screentime:report` | 30 s | tab |
| screen | `screentime:get` | 60 s | from Home, not the widget |
| crypto | `crypto:get` | 2 min | tab |
| storage | `system:disks` | 5 min | tab |
| calendar, agenda, nextup, events | `events:get`, one each | 10 min | tab |
| news | `news:get` | 10 min | tab |
| weather, wind, air | `weather:get` ×2, `air:get` | 30 min | tab |
| batteries | push only | — | on AC change; Bluetooth about every 30 s |
| volume, brightness, cursor, quickapps | once | — | on mount |
| agents, claudetasks, nowplaying | push only | — | — |

For the rewrite: one shared source per channel, subscribed only by widgets on screen; redraw a widget only when a value it draws has changed.

---

## 5. Feature matrix

**working**: does what it says, reading the code. **partial**: works with a traced fault. **broken**: does not do its job. **unreachable**: no path to it.

### 5.1 Widget sizes (82)

| Widget | Size | Status | Source | Note |
|---|---|---|---|---|
| calendar | S | working | Device:224 | |
| calendar | M | partial | Device:222 | multi-day events dot only their first day; no dots before today |
| calendar | L | partial | Device:261 | same |
| agenda | B | working | Reference:367 | empty text misleading |
| clock | S | working | Device:93 | |
| clock | M | working | Device:116 | |
| clock | L | working | Device:88 | |
| worldclock | M | working | Device:175 | |
| weather | S | working | Device:363 | no stale note |
| weather | M | working | Device:337 | hours in PC time |
| weather | L | working | Device:417 | |
| wind | B | partial | Reference:542, 569 | failure shows "Loading…" |
| batteries | S | partial | Device:477 | PC level goes stale; `main/ipc/battery.ts:71-77` |
| batteries | M | partial | Device:529 | same |
| batteries | L | partial | Device:500 | same |
| system | S | working | Device:621 | GPU "—" on non-English Windows |
| system | M | working | Device:657 | same |
| system | L | working | Device:635 | same |
| storage | S | working | Device:740 | |
| storage | M | working | Device:748 | |
| storage | L | working | Device:748 | |
| notes | S | working | Device:705 | |
| notes | M | working | Device:705 | |
| notes | L | working | Device:705 | |
| reminders | M | working | Reference:303 | no "+N" |
| tasks | S | working | Reference:335 | |
| timer | B | working | Timer:409 | |
| timer | M | working | Timer:369 | |
| timer | L | working | Timer:410 | |
| stopwatch | B | working | Reference:125 | |
| stopwatch | M | working | Reference:184 | |
| stopwatch | L | working | Reference:209 | |
| progress | B | working | Reference:577 | |
| nowplaying | B | working | Reference:217 | |
| toggles | B | partial | Reference:405-407 | three of five states are hard-coded |
| calculator | M | working | Device:855 | |
| converter | B | working | Reference:472 | |
| search | B | working | Reference:510 | |
| countdown | S | working | Device:810 | |
| screen | S | working | Device:894 | |
| screenweek | M | working | System:209 | |
| github | W | partial | GitHubPulseWidget.tsx:102; `main/ipc/github.ts:100,158` | CI of an unnamed repository |
| githubgraph | M | working | GitHubGraphWidget.tsx:102 | |
| githubgraph | L | working | GitHubGraphWidget.tsx:75 | |
| gitrepo | M | working | GitRepoWidget.tsx:12 | its setting is broken, see 5.2 |
| agents | M | partial | AgentsWidget.tsx:75-96 | can't answer questions |
| clipboard | M | partial | System:127; `main/ipc/clipboard.ts:76` | copying unpins; no "off" state |
| claudetasks | M | working | Dev:94 | |
| cursor | M | working | Dev:155 | |
| downloads | M | working | Dev:206 | |
| brightness | B | partial | Dev:259-264 | arrow keys one step behind |
| network | B | partial | System:55; `main/ipc/network.ts:53` | stuck on "Loading…" on non-English Windows |
| volume | B | partial | System:81-90 | outside changes not shown |
| events | S | working | New:79 | |
| events | M | working | New:69 | |
| events | L | working | New:98 | overflow cut |
| air | S | working | New:151 | |
| air | M | working | New:159 | |
| sun | S | working | New:209 | |
| sun | M | working | New:224 | |
| crypto | S | working | New:317 | |
| crypto | M | working | New:333 | |
| crypto | L | working | New:333 | |
| news | M | working | New:372 | |
| news | L | working | New:372 | |
| focusstats | S | working | New:434 | |
| focusstats | M | working | New:409 | |
| focusstats | L | working | New:446 | |
| habits | S | partial | New:503, 579 | 3rd habit on hidden; no remove |
| habits | M | partial | New:503 | 4th habit on hidden |
| habits | L | partial | New:503 | 8th habit hidden |
| water | S | working | New:646 | |
| water | M | working | New:632 | clips past 20 glasses |
| nextup | M | working | Life:32 | pill and line can differ by a minute |
| nextup | B | working | Life:38 | |
| tip | S | broken | Life:83, 95-107 | always the sample bill, no input |
| tip | M | working | Life:109 | US dollars only |
| week | M | working | Life:189 | |
| week | B | working | Life:193 | |
| quickapps | S | working | Life:258 | |
| quickapps | M | working | Life:253 | |
| quickapps | B | working | Life:257 | |

### 5.2 Settings (58)

"Read" is where the value takes effect.

| Key | Type | Status | Control | Read | Note |
|---|---|---|---|---|---|
| `theme` | ThemeId | partial | LookSection.tsx:25 | themes.ts:297 | Latte (light): widgets hard-code white text and nothing uses `data-theme-light` |
| `showMusic` | bool | working | GlanceSection.tsx:18 | home:609 | |
| `showTasks` | bool | working | GlanceSection.tsx:21 | home:647 | |
| `showAvatar` | bool | working | GlanceSection.tsx:15 | home:579 | |
| `showFocus` | bool | unreachable | none | home:642 | forced off on load, home:455 |
| `showAiUsage` | bool | working | GlanceSection.tsx:74 | home:433 | |
| `showStatus` | bool | working | GlanceSection.tsx:24 | home:770 | |
| `ambientVideo` | bool | working | LookSection.tsx:95 | home:945 | |
| `startOnBoot` | bool | working | GeneralSection.tsx:138 | `main/ipc/settings.ts:25` | no effect in a dev run |
| `notchStyle` | black, glass | working | LookSection.tsx:77 | NotchChassis.tsx:101 | |
| `notchAlign` | left, center, right | working | LookSection.tsx:66 | home:528 | |
| `dockSide` | left, bottom, right | working | TabsSection.tsx:43 | home:530 | |
| `hiddenViews` | string[] | working | TabsSection.tsx:16 | home:518 | |
| `collapsedRight` | time, ai, screen | working | ClosedSection.tsx:20 | home:432 | |
| `catchScreenshots` | bool | working | ClosedSection.tsx:26 | home:514 | |
| `deskApps` | most, favorites, off | working | AppsSection.tsx:20 | home:972 | |
| `favoriteApps` | string[] | working | apps bar's + button | home:976 | not in Settings |
| `appsOn` | string[] | working | AppsSection.tsx:52 | home:972 | |
| `appsSide` | auto or a side | working | AppsSection.tsx:35 | home:532 | |
| `avatar` | id or photo | working | CompanionSection.tsx:27 | CollapsedStatus.tsx:303 | |
| `companionMode` | 4 values | working | CompanionSection.tsx:65 | home:460 | |
| `companionSleeps` | 3 values | working | CompanionSection.tsx:71 | home:797 | |
| `focusMinutes` | number | working | desk and companion | home:623 | not in Settings |
| `hiddenLimits` | string[] | working | GlanceSection.tsx:69 | home:574 | |
| `selectedDisplayId` | primary, all, id | working | GeneralSection.tsx:150 | `main/display.ts:57` | |
| `hideOnFullscreen` | bool | working | GeneralSection.tsx:171 | `main/fullscreen.ts:207` | |
| `tuckForBrowsers` | bool | working | GeneralSection.tsx:187 | `main/fullscreen.ts:208` | |
| `showMenuBarStrip` | bool | working | GeneralSection.tsx:197 | home:898 | |
| `menuBarAvoidControls` | bool | partial | GeneralSection.tsx:205 | `main/fullscreen.ts:179` | hidden with the strip, yet still keeps the watcher running (~80 MB by the code's own comment) |
| `hideInScreenshots` | bool | working | GeneralSection.tsx:183 | `main/ipc/system.ts:33` | |
| `dockSize` | 3 values | working | TabsSection.tsx:31 | home:984 | |
| `widgets` | WidgetId[] | broken | written by WidgetsSection.tsx:38 | nothing | no widget can be switched off |
| `showStack` | bool | working | GlanceSection.tsx:49 | home:640 | |
| `showAgents` | bool | working | GlanceSection.tsx:46 | home:615 | |
| `trackScreenTime` | bool | working | GeneralSection.tsx:116 | `main/ipc/screentime.ts:82` | |
| `homeWidgets` | WidgetId[] | partial | GlanceSection.tsx:40 | home:643 | card count ignores sizes; Agents can be picked while off and then doesn't show |
| `cardOrder` | string[] | partial | Panel:368 | home:818 | preview uses `ai`, Home uses `ai:<tool>`: moving AI usage does nothing |
| `widgetOrder` | WidgetId[] | partial | WidgetsSection.tsx:42 | home:615 | Home widgets forced last, WidgetArranger.tsx:95 |
| `widgetSizes` | map | partial | WidgetsSection.tsx:44 | home:758 | ignored by the card count, widgets.ts:201; L doesn't fit Home |
| `icsUrl` | link | working | WidgetsSection.tsx:83 | Device:217 | |
| `cryptoCoins` | string[] | working | WidgetsSection.tsx:130 | home:633 | |
| `cryptoCurrency` | 4 values | working | WidgetsSection.tsx:136 | home:634 | |
| `newsFeed` | link | working | WidgetsSection.tsx:105 | home:635 | |
| `waterGoal` | 1-20 | working | WidgetsSection.tsx:187 | home:637 | |
| `worldClocks` | zone[] | working | WidgetsSection.tsx:151 | home:629 | |
| `weatherPlace` | place | working | WidgetsSection.tsx:59 | home:630 | can't be cleared |
| `tempUnit` | c, f | working | WidgetsSection.tsx:68 | home:631 | also switches wind to mph |
| `countdownLabel` | text | working | WidgetsSection.tsx:169 | home:627 | |
| `countdownDate` | date | working | WidgetsSection.tsx:177 | home:627 | |
| `textSize` | 5 values | working | LookSection.tsx:91 | `main/textScale.ts:34` | |
| `keyboardShortcut` | bool | working | GeneralSection.tsx:66 | `main/shortcut.ts:37` | |
| `clipboardHistoryEnabled` | bool | working | ClosedSection.tsx:29 | `main/ipc/clipboard.ts:26` | |
| `clipboardHistoryMax` | number | working | ClosedSection.tsx:42 | `main/ipc/clipboard.ts:27` | |
| `controlCenterShortcut` | bool | partial | GeneralSection.tsx:77 | `main/shortcut.ts:38` | "taken by another app" isn't refreshed on change, Panel:98-100 |
| `notchHideShortcut` | bool | partial | GeneralSection.tsx:88 | `main/shortcut.ts:56` | same |
| `notchHidden` | bool | partial | tray, shortcut | `main/notchVisibility.ts:29` | the fullscreen watcher shows a hidden notch again, `main/fullscreen.ts:222` |
| `github_token` | text | broken | GitHubOptions.tsx:42 | `main/ipc/github.ts:88` | can be erased by the next settings change |
| `gitRepoPath` | path | broken | GitHubOptions.tsx:79 | `main/ipc/github.ts:281` | same |

### 5.3 Defects, traced

1. **GitHub token and repository are erased.** `github:set-token`, `pick-repo` and `clear-repo` write the store without telling any window (`main/ipc/github.ts:58-85`). Open windows hold whole-settings copies without the new value, and the next change to any setting writes that copy back. The reverse also happens: a removed token can return. Reopening Settings before changing anything else loads the right copy, so it isn't lost every time. *The Rust port has the same fault* (`blobi-rs/crates/blobi-services/src/agents/github.rs:43-50` doesn't announce).
2. **The window's Export leaks secrets.** The title bar's "Export layout" writes every setting, including `github_token` (when the window holds it) and the private `icsUrl`, as plain text (settings.tsx:68-71). Its Import does `{...defaults, ...file}` (76), so importing a layout file resets every other setting. General → Layout does both correctly (GeneralSection.tsx:99-103).
3. **`widgets` is never read.**
4. **`showFocus` can't be on.** The Focus card code in Home is dead.
5. **`cardOrder`** key mismatch for AI usage (SettingsPreview.tsx:33 against home:851).
6. **A hidden notch comes back** on the next foreground change. *Fixed in the Rust port* (`blobi-rs/src-tauri/src/shell/fullscreen.rs`, checks `visibility::is_hidden()`).
7. **Card counting ignores sizes** (widgets.ts:201, SettingsPreview.tsx:30).
8. **Shortcut "taken" state** refreshes only when the first shortcut changes.
9. **Tip S** shows sample data as if it were real.
10. **Habits** hides entries with no way to reach them.
11. **Brightness arrow keys** are one step behind.
12. **Clipboard** copy unpins. *Same in the Rust port* (`blobi-win/src/desk/clipboard.rs:167`).
13. **Battery level** goes stale between plug events. *Same in the Rust port* (`blobi-win/src/telemetry/battery.rs:70-76` handles only the AC/DC notification).
14. **Network speed** depends on English counter names. *Not in the Rust port*, which reads interface byte counters.
15. **Wind** never shows a failure.
16. **Latte theme**: white text on light cards (`#eff1f5`) across the widgets.
17. Dead branches: every `desktimeInstalled` / `screenTime.installed` check is always true.

---

## 6. Duplicates and design problems

### 6.1 Widgets that overlap

| Widgets | Overlap | Suggestion |
|---|---|---|
| calendar, agenda, nextup, events | all show the next events; three also merge reminders | one Up next widget (B, S, M, L), one Calendar |
| week, calendar, progress | where we are in the month | make week a Calendar bar; drop progress or make it a style |
| clock, worldclock | Clock L already shows the cities | one Clock widget |
| weather, wind | the same reading | wind as Weather's bar |
| screen, screenweek | the same data | one Screen time, S and M |
| github, githubgraph | the same heatmap, polled twice | one GitHub widget, or one shared source |
| agents, claudetasks | sessions and runs, two similar lists | shared list; keep both sources |
| tasks, reminders | reminders includes tasks | one To do, S and M |

Overlap with other views: quickapps and the apps bar; clipboard and the clipboard flyout; nowplaying and the music card; volume, brightness and toggles and Control Center; focusstats, timer and the desk.

Merging changes parity. Keep the old ids as aliases so saved `homeWidgets`, `widgetOrder` and `widgetSizes` still work.

### 6.2 Problems worth fixing

1. **Forty-five widgets in one scroll.** No way to hide, search or group. Make the tab the user's own set with a gallery to add from; that gives `widgets` its meaning back.
2. **Arranging happens far from the widgets.** Drag to reorder in the tab, with a visible edit mode. Right-click for size is undiscoverable.
3. **Three places choose Home widgets**: the chips in Home, the arranger in Widgets, and Home's own edit mode. They follow different rules for order. Keep one, link the others to it.
4. **One size for two places.** `widgetSizes` drives both the tab and Home, but Home fits only heights 1 and 2.
5. **Empty states look like content.** Weather, wind, air, sun, events, news, crypto, GitHub and countdown show instructions until set up. "Choose a city in Settings, under Widgets." should be a button that opens that card.
6. **Controls that pretend.** Toggles look like switches but open Windows' settings. Draw them as shortcuts, or give them real state.
7. **Colour is inconsistent.** The arranger's icon tint differs from the widget's own title colour for system, agents, cursor, downloads, storage, air, focusstats and countdown. Define each widget's colour once.
8. **Icons repeat**: timer, stopwatch and countdown share one; so do github and githubgraph, and agents and claudetasks.
9. **Mixed formats.** Clocks are 12-hour while reminders are 24-hour; the calendar follows the locale's week start while week and focusstats use Monday; tip is dollars only; storage labels GiB as GB.
10. **Small text.** 9-11 px labels at 40-60% white are common. The contrast wasn't measured; check it against each theme.
11. **Silent failure.** City search, first feed reads, volume and cursor show nothing when they fail. Show the state and offer a retry.
12. **Widgets lose input on close.** Calculator, converter, tip and the Claude prompt reset when the notch closes, because the view unmounts. Keep their state above the view.
13. **Copy is stale.** "Glance settings" (now Home); notes that say "only while this widget is on" though no widget can be off; Phone Remote uses Apple product names (AirDrop, Continuity) for Blobi's own transfer.
14. **Phone Remote and Screen time aren't settings.** They sit in Settings because there's nowhere else.
15. **Look is overloaded**: theme, position, tabs and apps bar, two of them folded.

### 6.3 What the native UI needs for these widgets

Text input with caret, selection, IME and clipboard (notes multi-line; search, converter, tip, habits, claudetasks, settings fields single-line); nested scrolling with fade; rings, arcs, sparklines, bars and heatmaps; rolling digits; a drag surface with velocity; sliders; an icon set to replace lucide; keyboard focus and screen-reader roles for all of it. Geist is variable (weights 100-900, tabular figures); see `renderer/styles/globals.css` for the type scale and tokens.

---

## 7. Splitting the work in four

First, one person builds the shared parts: grid and packing, card, title, ring, bars, sparkline, rolling digits, buttons, slider, text field, scroll area, and the data layer that shares one source per channel.

| Group | Widgets | Count | Sizes | Shared |
|---|---|---|---|---|
| A. Time and planning | calendar, agenda, clock, worldclock, countdown, progress, week, nextup, events, reminders, tasks | 11 | 19 | dial drawing, the upcoming list, ticks |
| B. Telemetry and controls | system, storage, batteries, network, volume, brightness, toggles, nowplaying, screen, screenweek, downloads, quickapps | 12 | 20 | rings, bars, sparklines, sliders, app icons |
| C. Developer and feeds | github, githubgraph, gitrepo, agents, claudetasks, cursor, weather, wind, air, sun, crypto, news | 12 | 20 | heatmap, live lists, feed states, the weather city |
| D. Interactive and stored | timer, stopwatch, calculator, converter, search, tip, notes, habits, water, focusstats, clipboard | 11 | 23 | text input, saved state, the focus timer |
| | **Total** | **46** | **82** | |

C carries the most design work. If it falls behind, move wind, air and sun to A.

Settings is a fifth piece of its own: 56 rows, the arranger, the Home preview, search, Phone Remote and the Screen time report.

Hardest, in order:

1. **notes**: real multi-line editing, natively.
2. **claudetasks** and **agents**: live lists with input and buttons inside a small nested scroll.
3. **timer**: the ruler's drag, flick and snap, and a 33 ms tick that mustn't redraw the whole notch.
4. **weather** L and **calendar** L: the densest layouts.
5. **githubgraph**: 160-plus hoverable cells.

Pure logic to port with its existing tests: `calculator.ts`, `habits.ts`, `sun.ts`, `githubGrid.ts`, `search.ts`, and the size and order functions in `widgets.ts` (`tests/widgets.test.ts`, `sun.test.ts`, `github_grid.test.ts`, `settings_search.test.ts`).

---

## 8. Not determined

- Nothing was run: actual rendering, contrast, frame pacing and memory weren't checked.
- How an L widget on Home, and the size picker on a Bar, really look.
- The Rust backend was read only in part (store, settings IPC, GitHub settings, battery, volume, fullscreen, and searches elsewhere). Channel names match those the UI calls; payload shapes weren't compared one by one.
- Whether `usage` in the Rust port reads the GPU on non-English Windows.
- The screenshots are from an older build and show only part of the Widgets tab.
