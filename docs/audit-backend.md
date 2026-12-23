# Backend audit: Electron `main/` against the Rust crates

For engineers building the native (no webview) Blobi who have not read the code. Baseline: commit `6e5b171`, version 1.2.0.

**How this was made.** By reading the code on both sides. The app was not launched, and no tests or builds were run. The only thing executed was one read-only call to `GetIfTable2` (bug B10). "Confirmed" means the full code path was read, not that the bug was reproduced. Not read: `crates/blobi-net/src/phone/tests.rs`, most of `assets/mobile_app.html`, the Android code, `server/`, and `crates/blobi-ui` (it appeared while the audit was in progress).

**Path shorthand**

| Short | Full |
|---|---|
| `net/` | `blobi-rs/crates/blobi-net/src/` |
| `svc/` | `blobi-rs/crates/blobi-services/src/` |
| `win/` | `blobi-rs/crates/blobi-win/src/` |
| `core/` | `blobi-rs/crates/blobi-core/src/` |
| `shell/` | `blobi-rs/src-tauri/src/shell/` |
| `tauri/` | `blobi-rs/src-tauri/src/` |

## Summary

- **Every Electron channel has a Rust handler.** Both sides register the same 148 names (142 `invoke` + 6 `send`), and there are no Rust-only channels. There are also 26 main-to-renderer events, all emitted by Rust.

  | Status | Handlers | Events | Total |
  |---|---|---|---|
  | same | 133 | 20 | 153 |
  | differs | 14 | 6 | 20 |
  | stub | 1 (`glass:source`) | 0 | 1 |
  | missing | 0 | 0 | 0 |
  | **total** | **148** | **26** | **174** |

- **102 of the 148 handlers are already in Tauri-free crates.** The other 46 are in `src-tauri` and have to be re-homed (section 2).
- **Features that exist only in the web page have no Rust backend at all**: speech recognition for Flow dictation, headphone detection, live Glass capture, volume-change detection, and the reminder and focus timers (section 1.4). A channel-by-channel port would miss them.
- **Most serious bugs**: a typed chat reply approves a pending permission request (B1); the phone token is served without authentication (B2); Claude Code's settings file can be overwritten (B3).
- **Biggest idle costs**: a 1.5 s activity loop that makes WMI queries, a 2 s agent file scan, a 60 ms cursor poll, and three tokio runtimes plus a fourth for media (section 3).

---

## 1. IPC channels

Page API (`main/preload.ts`): `invoke(channel, ...args)`, `send(channel, value)` (one value only), `on(channel, cb)`, and `pathOf(file)`, which gives the real path of a dropped file. The native UI needs its own drop target in place of `pathOf`.

In Rust, `Router` (`core/router.rs`) maps a name to an async handler taking `Vec<Value>` and `Caller { window }`. Sync handlers run on whichever thread dispatches them. `Host` (`core/host.rs`) provides `emit_all`, `emit_to`, `emit_except`, `windows` and `user_data_dir`.

Window labels are part of the contract. `flow.rs` looks for labels starting with `notch-`, and `store:set` uses the caller's label so it does not echo back to the sender. A native `Host` must supply stable labels.

A † marks a channel whose literal name does not appear in the renderer source, so it probably has no caller.

### 1.1 Handlers (`invoke`, and `send` where noted)

#### Store, settings, app

| Channel | Args → result | TS | Rust | Status |
|---|---|---|---|---|
| `store:get` | (key) → value | `ipc/store.ts:20` | `tauri/ipc.rs:32` | same |
| `store:set` | (key, value) → `true`. No-op if equal. Otherwise saves and emits `store:changed` to the other windows. Key `settings` also re-applies display, fullscreen, capture protection, shortcuts and text scale | `ipc/store.ts:22` | `tauri/ipc.rs:39` | same |
| `app:is-store` | → bool | `ipc/settings.ts:17` | `shell/app_ipc.rs:88` | same |
| `app:open-repo` † | → null | `ipc/settings.ts:20` | `shell/app_ipc.rs:90` | same |
| `app:open-support` | → null | `ipc/settings.ts:21` | `shell/app_ipc.rs:94` | same |
| `app:quit` (send) | none | `ipc/settings.ts:34` | `shell/app_ipc.rs:112` | same |
| `settings:open-startup` | → null; opens `ms-settings:startupapps` | `ipc/settings.ts:23` | `shell/app_ipc.rs:99` | same |
| `settings:start-on-boot` | (enabled?: bool) → bool. Writes or deletes the HKCU Run value. Always `false` in dev and Store builds | `ipc/settings.ts:25` | `shell/app_ipc.rs:103` | same |
| `settings:export` | (json: string) → bool | `ipc/settings.ts:39` | `shell/app_ipc.rs:119` | same |
| `settings:import` | → object \| null | `ipc/settings.ts:46` | `shell/app_ipc.rs:133` | same |
| `settings:open` / `settings:close` | → `true` | `settingsWindow.ts:69` / `:74` | `shell/settings_window.rs:40` / `:44` | same |
| `shortcut:state` | → `{label, active, controlCenterLabel, controlCenterActive, hideNotchLabel, hideNotchActive}` | `ipc/settings.ts:18` | `shell/shortcut.rs:101` | same |
| `photo:pick` | → data URL \| null. Also saves store key `photo` | `ipc/photo.ts:12` | `shell/app_ipc.rs:145` | same |
| `update:get` | → `{status, version, next?, percent?}`; status is `dev\|store\|idle\|checking\|none\|error\|downloading\|ready` | `updater.ts:52` | `shell/updater.rs:139` | **differs**: same shape, but updating cannot succeed (B11) |
| `update:check` | → null | `updater.ts:53` | `shell/updater.rs:141` | **differs**: as above. Reads `latest.json`, not `latest.yml`; no install on quit |

#### Notch, display, glass

| Channel | Args → result | TS | Rust | Status |
|---|---|---|---|---|
| `notch:bounds` (send) | (`Rect[]` \| `Rect`), Rect = `{x, y, width, height}` in page px | `main.ts:178` | `shell/notch.rs:82` | same |
| `notch:pinned` (send) | (bool): take or give up focus | `main.ts:184` | `shell/notch.rs:94` | same |
| `notch:keyboard` (send) | (bool): same, for keyboard opening | `main.ts:195` | `shell/notch.rs:100` | same |
| `notch:tucked` | → bool | `main.ts:204` | `shell/notch.rs:106` | same |
| `notch:reserve-chrome` | → bool | `main.ts:205` | `shell/notch.rs:107` | same |
| `notch:get-hidden` † | → bool | `main.ts:207` | `shell/notch.rs:109` | same |
| `notch:set-hidden` † | (bool) → bool | `main.ts:208` | `shell/notch.rs:110` | same |
| `notch:toggle-hidden` † | → bool | `main.ts:212` | `shell/notch.rs:116` | same |
| `notch:playback_session` † (send) | (session): re-broadcast to all windows | `main.ts:214` | `shell/notch.rs:118` | same |
| `display:get-all` | → `[{id, label, bounds{x,y,width,height}, workArea{…}, scaleFactor, isPrimary}]` | `ipc/display.ts:5` | `shell/display.rs:111` | **differs**: `id` is an FNV-1a hash of the device name, not Chromium's id, so a saved `selectedDisplayId` from Electron falls back to the primary display. `label` is the adapter's DeviceString |
| `glass:protect` | (on: bool) → null; excludes the window from capture | `ipc/system.ts:90` | `shell/app_ipc.rs:166` | same |
| `glass:source` | → capture source id \| null | `ipc/system.ts:99` | `shell/app_ipc.rs:180` | **stub**: always `null`, so Glass has no live backdrop |

#### Desktop companions

`Companion` = `{id, name, avatar, role?, x, y, tasks[], comments[], activeBubble?, isDocked, createdAt, updatedAt}`; section 7.2 has the nested shapes. All TS lines are in `main/companionWindow.ts`, all Rust lines in `shell/companion.rs`.

| Channel | Args → result | TS | Rust | Status |
|---|---|---|---|---|
| `companion:is-desktop` † | (id = "primary") → bool | 200 | 206 | same |
| `companion:get-all` † | → `Companion[]` | 205 | 207 | **differs**: `x`/`y` are physical px in Rust, DIP in Electron, in the same file |
| `companion:get` | (id) → `Companion \| null` | 209 | 208 | **differs**: units |
| `companion:spawn` | (`{id?, name?, avatar?, x?, y?, port?}`) → id | 213 | 210 | **differs**: units |
| `companion:toggle-desktop` | (port?, id) → bool | 231 | 223 | same |
| `companion:close` | (id) → `true` | 242 | 234 | same |
| `companion:fly-home` | (id) | 247 | 239 | same |
| `companion:resize` | (id, `'compact'\|'expanded'`): 170x190 or 340x500 | 257 | 246 | same |
| `companion:update-position` † | (id, x, y) | 262 | 252 | **differs**: units |
| `companion:update-avatar` | (id, avatar, name?) → `Companion` | 271 | 262 | same |
| `companion:add-task` | (id, title, priority?) → task \| null | 280 | 269 | same |
| `companion:toggle-task` | (id, taskId) → task \| null | 289 | 275 | same |
| `companion:delete-task` | (id, taskId) → bool | 295 | 281 | same |
| `companion:add-comment` | (id, text, pin = false) → comment \| null | 301 | 287 | same |
| `companion:delete-comment` | (id, commentId) → bool | 307 | 293 | same |
| `companion:pin-comment` | (id, commentId \| null) → comment \| null | 313 | 299 | same |
| `companion:delete` † | (id) → bool | 319 | 306 | same |
| `companion:set-ignore-mouse-events` (send) | (ignore: bool) | 330 | 315 | same |

#### Agents, runner, AI limits

```
Session  = {id, source: claude|cursor|codex|antigravity, name, cwd,
            state: idle|working|waiting|done, title, detail, updated,
            pending: {id, tool, summary, questions?: [{question, header,
                      options: [{label, description}], multiSelect}]} | null,
            git: {branch, changed, files[<=6]} | null,
            latestDiff: FileDiff | null, diffs: FileDiff[<=40]}
FileDiff = {id, sessionId, path, fileName, added, removed,
            hunks: [{origStart, newStart, lines: [{kind: context|added|removed,
                     text, origLine, newLine}]}], tooLarge, isNewFile, timestamp}
Run      = {id, cwd, name, state: running|done|failed|stopped, sessionId,
            prompt, activity, answer, started, costUsd}
```

| Channel | Args → result | TS | Rust | Status |
|---|---|---|---|---|
| `agents:get` | → `{sessions: Session[], connected: bool}` | `ipc/agents.ts:614` | `svc/agents/mod.rs:1068` | same |
| `agents:transcript` | (id) → `[{id, role: user\|assistant\|tool, text, timestamp}]` | `:605` | `:1058` | same |
| `agents:send` | (id, text) → bool | `:610` | `:1062` | **differs**: with several held requests Rust answers an arbitrary one, TS the oldest (B9). Both have B1 and B8 |
| `agents:connect` / `agents:disconnect` † | → bool | `:615` / `:619` | `:1069` / `:1073` | same |
| `agents:decide` | (requestId, allow, answers?: `Record<question, string\|string[]>`) | `:623` | `:1077` | same |
| `agents:get-diffs` | (id) → `FileDiff[]` | `:658` | `:1084` | same |
| `agents:open-diff-file` | (path, line?) → bool | `:670` | `:1099` | same |
| `runner:get` | → `{runs: Run[], installed: bool}` | `ipc/runner.ts:133` | `svc/agents/runner.rs:343` | same |
| `runner:pick` | → path \| null | `:134` | `:346` | same |
| `runner:start` | (cwd, prompt) → id \| null | `:138` | `:352` | same |
| `runner:send` | (id, prompt) → bool | `:145` | `:374` | same |
| `runner:stop` / `runner:dismiss` | (id) | `:151` / `:159` | `:384` / `:401` | same |
| `ai:limits` | (force?) → `[{name: Claude\|Codex\|Cursor, limits: [{label: SESSION\|WEEK\|MONTH, used: 0-100, resetsAt: ISO\|null}]} \| {name, error: 'expired'\|'unavailable'}]`. Shows the consent dialog first if `aiConsent` is null | `ipc/limits.ts:374` | `svc/agents/limits.rs:479` | same |

#### GitHub and local git

TS lines are in `main/ipc/github.ts`, Rust lines in `svc/agents/github.rs`.

| Channel | Args → result | TS | Rust | Status |
|---|---|---|---|---|
| `github:get-token` † | → string (falls back to env `GITHUB_TOKEN`) | 54 | 277 | same |
| `github:set-token` | (string) → bool | 58 | 280 | same (both have B4) |
| `github:has-token` | → bool | 68 | 290 | same |
| `github:get-repo-path` | → string | 71 | 294 | same |
| `github:pick-repo` / `github:clear-repo` | → path \| null / `true` | 73 / 81 | 297 / 309 | same (both have B4) |
| `github:get-pulse` | → `{configured, failed?, login?, totalStars, myPRs[], toReview[], mainBranchCI: {repo, branch, state}}`; PR = `{id, number, title, url, repo, isDraft, ci: success\|pending\|failure\|unknown, updatedAt}` | 87 | 315 | same |
| `github:get-activity` | → `{configured, failed?, totalContributions, days[<=371]: {date, count, level: 0-4, weekday}}` | 209 | 331 | same |
| `github:open-url` | (url) → bool | 272 | 345 | same |
| `github:get-local-repo` | → `{state: ready\|unset\|not-a-repo\|no-git, repoName, branch, clean, modifiedCount, stagedCount, untrackedCount, ahead, behind, lastCommit?: {hash, message, relativeTime}}` | 280 | 356 | same |

#### Licence

`OPEN_SOURCE = true`, so everything is unlocked. Only `license:get-status` is named in the renderer. TS lines are in `main/ipc/license.ts`, Rust lines in `svc/data/mod.rs`. All same.

| Channel | Args → result | TS | Rust |
|---|---|---|---|
| `license:get-status` | → `{plan, isPro, userEmail, userId, source, isOfflineGrace, graceExpiresAt, deviceId, lastCheckedAt}` | 11 | 26 |
| `license:is-pro` † | → bool | 16 | 31 |
| `license:get-pricing` † | → `{earlyBirdActive, earlyBirdTotal, earlyBirdUsed, earlyBirdRemaining, priceInCents, currency, displayPrice, standardPrice, planType}` | 21 | 34 |
| `license:initiate-purchase` † | → `{success, checkoutUrl?, orderId?, error?}` | 26 | 40 |
| `license:restore-purchases` † | → null in practice (no token is passed) | 32 | 46 |
| `license:sign-in` † | (`{accessToken, userEmail, userId}`) → bool | 38 | 52 |
| `license:sign-out` † | → `true` | 44 | 64 |
| `license:refresh` † | → bool | 50 | 73 |
| `license:list-devices` † | → `DeviceRecord[]` | 55 | 79 |
| `license:deactivate-device` † | (id) → bool | 60 | 85 |

#### Feeds

| Channel | Args → result | TS | Rust | Status |
|---|---|---|---|---|
| `weather:get` | (lat, lon) → null \| `{code, isDay, temp, high, low, updatedAt, wind{speed, from}, hours[<=18]{at, temp, code, isDay}, humidity\|null, precip\|null, days[<=5]{at, high, low, code}}` | `ipc/weather.ts:121` | `svc/feeds/mod.rs:163` | same |
| `weather:search` | (q) → `[{name, lat, lon}]` | `ipc/weather.ts:140` | `:166` | same |
| `events:get` | (icsUrl) → null \| `{events[<=400]{id, title, start, end, allDay, location?}, updatedAt}` | `ipc/feeds.ts:131` | `:168` | same (Rust can crash, B7) |
| `news:get` | (url) → null \| `{items[<=20]{title, link, at, source}, updatedAt}` | `:150` | `:193` | same |
| `news:open` | (link), only a link already offered | `:163` | `:215` | same |
| `crypto:get` | (ids[<=8], currency) → null \| `[{id, name, symbol, price, change\|null, trend[]}]` | `:167` | `:224` | same |
| `air:get` | (lat, lon) → null \| `{aqi, pm25, pm10, uv, updatedAt}` | `:188` | `:239` | same |

#### Clipboard, files, dictation, screenshots, apps, screen time

| Channel | Args → result | TS | Rust | Status |
|---|---|---|---|---|
| `clipboard:list` / `clipboard:get` | → `[{id, text, pinned, at}]` / `string[]` | `ipc/clipboard.ts:66` / `:67` | `win/desk/clipboard.rs:230` / `:232` | same (event-driven, not a 1 s poll) |
| `clipboard:copy` | (index \| id) | `:69` | `:234` | same |
| `clipboard:pin` / `clipboard:delete` | (id) | `:81` / `:91` | `:249` / `:259` | same |
| `clipboard:clear` | none; keeps pinned items | `:97` | `:267` | same |
| `files:describe` | (paths[]) → `[{path, name, isDir, icon, thumb}]`, data URLs or null | `ipc/files.ts:124` | `win/desk/files.rs:161` | **differs** (minor): thumbnails fit inside 128 px; Electron made an image's shorter side 128 |
| `files:recent` | → same items, up to 12 | `:127` | `:166` | **differs** (minor): same thumbnail rule |
| `files:open` | (path) → `""` \| error text | `:128` | `:167` | same |
| `files:reveal` | (path) | `:129` | `:173` | same |
| `files:drag` | (path \| paths[]) → null \| `{at{x, y}, blocked}` | `:138` | `:182` | **differs**: no drag image; the drag loop runs on a worker thread (S1) |
| `flow:paste` | (text, autoPaste = true) → `{success, error?}` | `ipc/flow.ts:67` | `win/desk/flow.rs:59` | same |
| `flow:copy` † | (text) → `{success}` | `:84` | `:87` | same |
| `flow:get-state` † | → `{state{active, phase: idle\|listening\|transcribing\|done\|error, text, error?}, shortcut, registered}` | `:93` | `:96` | same |
| `flow:set-state` † | (state) → `{success: true}` | `:100` | `:101` | same |
| `screenshot:discard` | (path) → bool; Recycle Bin | `ipc/screenshots.ts:41` | `win/desk/screenshots.rs:115` | same |
| `screenshot:rename` | (path, name) → new path \| null | `:51` | `:129` | same |
| `apps:top` | → `[{id, name, icon}]`, up to 12 | `ipc/apps.ts:186` | `win/desk/apps.rs:278` | same (not pre-warmed at start) |
| `apps:all` | → `[{id, name}]` | `:187` | `:282` | same |
| `apps:describe` | (ids[<=24]) → `[{id, name, icon}]` | `:188` | `:286` | same |
| `apps:launch` | (id), only an id already listed | `:193` | `:293` | same |
| `screentime:get` | → `{installed: true, ms}` | `ipc/screentime.ts:154` | `win/desk/screentime.rs:317` | same |
| `screentime:report` | → `{week[7]{date, ms}, apps[<=6]{name, ms}, weekTop{name, ms}\|null, tracking}` | `:155` | `:323` | same |
| `screentime:day` | (YYYY-MM-DD) → null \| `{date, total, apps, hours[24]\|null}` | `:173` | `:325` | same |
| `screentime:icons` | (names[<=40]) → `{name: dataURL\|null}` | `:182` | `:332` | same |
| `screentime:clear` | none | `:206` | `:371` | same |

#### Media, system, telemetry

| Channel | Args → result | TS | Rust | Status |
|---|---|---|---|---|
| `smtc:get` | → null \| `{sourceAppId, title, artist, album, isPlaying, position, duration, thumbnailUrl}`, seconds | `smtc.ts:125` | `win/media/smtc.rs:75` | same |
| `media:key` | (`play-pause\|next\|previous\|mute\|volume-down\|volume-up`) | `ipc/media.ts:69` | `win/media/keys.rs:112` | same |
| `media:focus` | (sourceAppId) | `:73` | `:119` | same |
| `lyrics:get` | (artist, title, album, duration) → null \| `{synced[{t, text}]\|null, plain[]\|null}` | `ipc/lyrics.ts:57` | `win/media/lyrics.rs:211` | same |
| `volume:get` / `volume:set` / `volume:mute` | () / (level 0-1) / (muted) → `{level, muted}` \| null | `ipc/volume.ts:99-101` | `win/telemetry/volume.rs:60` / `:61` / `:67` | same (uses the Console role, TS used Multimedia) |
| `brightness:get` / `brightness:set` | () / (level 0-1) → 0-1 \| null | `ipc/devtools.ts:85` / `:90` | `win/telemetry/devtools.rs:188` / `:192` | same |
| `cursor:status` | → `{installed, recent: string[<=6]}` | `:65` | `:148` | same |
| `cursor:open` | (folder?) → bool | `:66` | `:152` | same |
| `downloads:get` | → `[{name, path, size, at, active}]`, up to 6 | `:79` | `:172` | same |
| `downloads:reveal` | (path), only one in the list | `:80` | `:176` | same |
| `network:get` | → `{down, up}` bytes/s \| null | `ipc/network.ts:53` | `win/telemetry/network.rs:67` | **differs**: over-counts, 4x on this PC (B10) |
| `usage:get` | → `{cpu: 0-1, memory: 0-1, gpu: 0-100\|null, cpuHistory: number[<=30]}` | `ipc/usage.ts:114` | `win/telemetry/usage.rs:213` | same |
| `battery:get` | → `{level: 0-1, charging, supported}` | `ipc/battery.ts:71` | `win/telemetry/battery.rs:104` | same |
| `privacy:get` | → `{mic, camera, micApps[], cameraApps[], wifi: {name, signal: 0-100}\|null, bluetooth: [{name, battery\|null}]}` | `ipc/privacy.ts:171` | `win/telemetry/privacy.rs:304` | **differs**: app names come only from the registry key. TS looked up the Start-menu name first |
| `notifications:list` | → `[{id, app, title, body, at}]`, up to 40 | `ipc/notifications.ts:5` | `win/telemetry/notifications.rs:116` | same |
| `notifications:dismiss` / `notifications:clear` | (id) / none | `:6` / `:9` | `:117` / `:126` | same |
| `system:stats` | → `{memoryUsed: 0-1, uptimeSeconds}` | `ipc/system.ts:39` | `win/telemetry/system.rs:92` | same |
| `system:disks` | → `[{name: "C:", total, free}]` | `:50` | `:96` | same |
| `system:disk` † | → `{name, total, free}` | `:67` | `:100` | same |
| `system:search` | (query): opens DuckDuckGo | `:73` | `:109` | same |
| `system:control` | (`lock\|snip\|wifi\|bluetooth\|focus\|nearby\|display\|calculator\|timer`) | `:78` | `:117` | same |

#### Phone remote

`Info` = `{enabled, url, ip, port, token, qrDataUrl, clientCount, globalSharing, publicUrl, publicQrDataUrl, tunnelProvider}`. `Transfer` = `{id, name, size, mimeType, sender, timestamp, filePath?, downloadUrl}`.

| Channel | Args → result | TS (`ipc/phone.ts`) | Rust (`net/phone/mod.rs`) | Status |
|---|---|---|---|---|
| `phone:get-info` | → `Info` | 14 | 397 | **differs**: the server is not running after launch (B5) |
| `phone:toggle-global-sharing` | (bool) → `Info` | 18 | 403 | same |
| `phone:regenerate-token` | → `Info` | 22 | 409 | same |
| `phone:toggle` † | (bool) → `Info` | 26 | 415 | same |
| `phone:get-transfers` | → `Transfer[]` | 35 | 428 | same |
| `phone:send-file` | (paths?) → `Transfer[]` | 39 | 431 | same |
| `phone:open-file` | (path) → `""` \| error \| false | 62 | 461 | same |
| `phone:show-in-folder` | (path) | 67 | 475 | same |
| `phone:open-drops-folder` | none | 73 | 489 | same |

### 1.2 Events (main → renderer)

| Event | Payload | TS | Rust | Status |
|---|---|---|---|---|
| `store:changed` | (key, value) | `ipc/store.ts:15` | `tauri/ipc.rs:43`, `shell/app_ipc.rs:153`, `svc/agents/limits.rs:438` | same |
| `notch:cursor` | `{x, y}` page px | `main.ts:136` | `shell/notch.rs:168` | same (`native.rs:100` adds synthetic ones after waking) |
| `notch:tucked` / `notch:reserve-chrome` | bool | `fullscreen.ts:227` / `:234` | `shell/fullscreen.rs:141` / `:145` | same |
| `notch:visibility` | bool; no listener found | `notchVisibility.ts:13` | `shell/visibility.rs:13` | same |
| `notch:toggle` / `notch:control-center-toggle` | none | `shortcut.ts:26` / `:31` | `shell/shortcut.rs:74` / `:75` | same |
| `notch:playback_session` | session; no listener found | `main.ts:215` | `shell/notch.rs:119` | same |
| `display:changed` | display list | `display.ts:90` | `shell/display.rs:215` | **differs**: ids |
| `companion:updated` | `{id, companion}` | `companionWindow.ts:44` | `shell/companion.rs:41` | **differs**: position units |
| `companion:updated:<id>` | `Companion` | `:45` | `:42` | **differs**: position units |
| `companion:returned-home` | id | `:251` | `:242` | same |
| `companion:deleted` | id; no listener found | `:324` | `:310` | same |
| `update:state` | same as `update:get` | `updater.ts:43` | `shell/updater.rs:66` | **differs**: B11 |
| `agents:update` | `Session[]` | `ipc/agents.ts:207` | `svc/agents/mod.rs:383` | same |
| `runner:update` | `Run[]` | `ipc/runner.ts:44` | `svc/agents/runner.rs:130` | same |
| `activity:event` | `{kind:'brightness', level}`, `{kind:'recording', app\|null}`, `{kind:'build', name\|null}`, `{kind:'notification', app, title, body}` or `{kind:'download', name, state:'active'\|'done', bytes}` | `ipc/activity.ts:49` | `win/telemetry/activity.rs:299` | same |
| `battery:state` | as `battery:get`, on AC/battery change only | `ipc/battery.ts:63` | `win/telemetry/battery.rs:65` | same |
| `privacy:state` | as `privacy:get` | `ipc/privacy.ts:160` | `win/telemetry/privacy.rs:255` | **differs**: app names |
| `notifications:updated` | none | `services/notificationHistory.ts:19` | `win/telemetry/notifications.rs:89` | same |
| `clipboard:updated` | none | `ipc/clipboard.ts:20` | `win/desk/clipboard.rs:204` | same |
| `screenshot:new` | path | `ipc/screenshots.ts:84` | `win/desk/screenshots.rs:188` | same |
| `smtc:now-playing` | as `smtc:get` | `smtc.ts:89` | `win/media/smtc.rs:314` | same |
| `flow:toggle` | none | `ipc/flow.ts:35` | `win/desk/flow.rs:33` | **differs**: goes to the first notch, not the one nearest the cursor |
| `flow:state-changed` | state; no listener found | `ipc/flow.ts:23` | `win/desk/flow.rs:105` | same |
| `phone:file-received` | `Transfer` | `services/phoneRemoteServer.ts:123` | `net/phone/mod.rs:230` | same |

### 1.3 Other entry points

- **Hook server**, `127.0.0.1:47821`: `POST /hook` (Claude Code) and `POST /cursor`. No authentication or origin check.
- **Named pipe**, `\\.\pipe\blobi` (`net/pipe.rs`): one line in, one line out. Commands: ping, list/get_sessions, approve/decision, cursor_event, agent_event. Same protocol as `shared/pipe.ts`.
- **Phone server**, `0.0.0.0:51820`, moving to the next port if busy: `/`, `/sw.js`, `/manifest.json`, `/icon.svg`, `/icon-192.png`, `/icon-512.png`, `/events` (SSE), `/api/transcript`, `/api/decision`, `/api/message`, `/api/upload`, `/api/upload-folder-done`, `/api/files/:id`, `/api/transfers`.

### 1.4 Behaviour that only exists in the page

None of this is behind a channel, so the crates do not provide it.

| Behaviour | Where | Native needs |
|---|---|---|
| Flow speech-to-text | `hooks/useFlowDictation.ts:108` uses `webkitSpeechRecognition` | A recogniser. Rust only has the hotkey and paste halves |
| Headphones connected | `hooks/useHeadphones.ts` uses `enumerateDevices` and `devicechange` | `IMMNotificationClient` |
| Volume change shown on the bar | `pages/home.tsx:375-390` polls `volume:get` every 1.2 s while closed | `IAudioEndpointVolumeCallback` |
| Live Glass backdrop | `components/notch/Backdrop.tsx:29` uses `getUserMedia` | Windows.Graphics.Capture, or a compositor effect |
| Reminders coming due, focus timer, focus log | `hooks/useReminders.ts`, `useTimer.ts`, `useFocusLog.ts` | Native timers |
| Autostart at launch | `pages/home.tsx:470-473` and `:511` call `settings:start-on-boot` | An explicit decision by the shell |
| Settings migrations | `pages/home.tsx:442-480` | `notchStyle`: translucent → glass, mica → black. `companionMode`: ai → screen, tasks → reminder, unknown → default. `showFocus` forced to false. Unknown avatar → mochi |
| Refresh cadence | Page timers | AI limits 2 min; weather 30 min; GitHub 30 s; local git 5 s; usage and Control Center 2 s; screen time 30-60 s |

---

## 2. Shell code to re-home from `src-tauri`

46 handlers live here: store 2, `app_ipc` 11, companion 18, notch 9, settings window 2, updater 2, display 1, shortcut 1.

| Module | Does | Needs from Tauri | Effort |
|---|---|---|---|
| `tauri/ipc.rs` | `store:get`, `store:set` | Nothing beyond `Router`, `Host` and `Store`; calls `shell::on_settings_changed` | Move into a crate |
| `tauri/host.rs` | Implements `Host` | Window list, `emit` | Rewrite on native windows |
| `tauri/wiring.rs` | Connects pipe and phone to agents; quit clean-up | `block_on`; `rfd` dialogs | Move. Fix B5 and B6 here |
| `tauri/main.rs` | Single instance, AppUserModelID, tokio limits, store flush on exit | Plugin, run loop | Named mutex plus a message to the first instance |
| `shell/notch.rs` | Notch windows, 60 ms hit test, focus | `WebviewWindowBuilder`, `set_ignore_cursor_events` | Rewrite. The window now owns its hit testing |
| `shell/native.rs` | GDI pill, sleep and wake of the webview | `run_on_main_thread` | **Delete**: it exists only because the webview is expensive |
| `shell/display.rs` | Display list, sync, WM_DISPLAYCHANGE handling | Monitor list, main-thread dispatch | `EnumDisplayMonitors`; keep the id hash |
| `shell/fullscreen.rs` | Hide in fullscreen, tuck, reserve title-bar space | Only show/hide and `emit`; the detection is pure Win32 | Move as is |
| `shell/visibility.rs` | Hidden flag, topmost | `get_webview_window` | Small |
| `shell/shortcut.rs` | Ctrl+Alt+Space, Ctrl+Alt+B, Ctrl+Alt+H | `tauri-plugin-global-shortcut`; an 1800 ms wait for the webview to wake | `RegisterHotKey`; drop the wait |
| `shell/textscale.rs` | Text size setting and Windows text scale | `set_zoom` | Keep the registry watch; feed it to layout |
| `shell/tray.rs` | Tray icon and menu | `tauri::tray`, `menu`, `image` | `Shell_NotifyIcon` |
| `shell/settings_window.rs` | Settings window | `WebviewWindowBuilder` | Rewrite in the native UI |
| `shell/companion.rs` | Companion windows and channels | `WebviewWindowBuilder`, window events | Rewrite windows. Handlers are thin |
| `shell/companion_store.rs` | `desktop-companions.json` | Nothing | Move as is |
| `shell/updater.rs` | Check, download, install when idle | `tauri-plugin-updater`, `package_info` | Replace |
| `shell/app_ipc.rs` | Autostart, import/export, photo, capture protection, quit | `tauri-plugin-dialog`, `app.exit`, `is_dev` | Registry code is plain `winreg`; use `IFileDialog` |

Trap: `rfd` shows custom button labels only with its `common-controls-v6` feature, which today is switched on by `tauri-plugin-dialog`. Drop that plugin and the consent dialog's "Allow / Not now" becomes OK / Cancel. Enable the feature directly and ship a Common Controls v6 manifest.

---

## 3. Running costs

"Launch" means the current Tauri app as wired today.

### 3.1 Threads and loops

| What | Interval | Runs | Event-driven replacement |
|---|---|---|---|
| **Activity tick** (`win/telemetry/activity.rs:362`) | **1.5 s** | Launch → exit | Most expensive loop. Each tick: process snapshot, toast list, a **new WMI connection** for brightness (laptop panels) and a **WMI `Win32_Process` query whenever any `node.exe` runs**. Options: `WmiMonitorBrightnessEvent`; check builds and recorders every 10-15 s and cache command lines per pid |
| Agent file scan (`svc/agents/mod.rs:1049`) | **2 s** | Launch → exit | Scans Codex and Antigravity folders. Use `ReadDirectoryChangesW`, and skip when neither tool is installed |
| Notch hit test (`shell/notch.rs:130`) | **60 ms** (250 ms when none visible) | Launch → exit | `WM_NCHITTEST`, or a window region matching the notch |
| Notch idle/sleep check (`shell/native.rs:146`) | 2 s | Launch → exit | Delete with the pill |
| Pill clock (`shell/native.rs`) | 1 s per display | While asleep | One timer aligned to the next minute |
| Screen time (`win/desk/screentime.rs:298`) | 5 s (30 s when off) | Launch → exit | `EVENT_SYSTEM_FOREGROUND` plus an idle check. Save interval: 30 s when changed |
| Downloads keep-alive (`activity.rs:354`) | 1 s | Launch → exit | Only keeps a watcher alive; store the watcher in a static |
| Downloads size poll (`activity.rs:326`) | 700 ms | During a browser download | Acceptable |
| Privacy watcher (`win/telemetry/privacy.rs:234`) | Registry event; Wi-Fi 10 s; Bluetooth 30 s | First `privacy:get` → exit | `WlanRegisterNotification`; device-change notifications |
| CPU history (`win/telemetry/usage.rs:194`) | 2 s | First `usage:get` → exit; **never stops** | Sample only while visible |
| GPU sampler / network sampler | 1 s | While asked, + 6 s | Already lazy |
| Companion hit test (`shell/companion.rs:161`) | 40 ms | While a companion ignores the mouse | `WM_NCHITTEST` |
| Text-scale watch (`shell/textscale.rs:77`) | Event; 60 s retry if the key is missing | Launch → exit | Fine |
| Fullscreen watch (`shell/fullscreen.rs:268`) | Event | About 2 s after launch, if a setting needs it | Fine |
| `desk-msgwin` (`win/desk/msgwin.rs:59`) | Event | Launch → exit | Fine. Holds clipboard, Flow hotkey, lock and suspend |
| Battery window (`win/telemetry/battery.rs:84`) | Event | First `battery:get` → exit | Merge into `desk-msgwin` |
| SMTC (`win/media/smtc.rs:333`) | Event, 40 ms coalescing | Launch → exit | Fine, but every timeline update resends the album art as base64 |
| Store writer (`core/store.rs:90`) | Event, 400 ms debounce | Launch → exit | Fine |
| Folder watchers (`notify`) | Event | Launch → exit; 1 Downloads, up to 2 Screenshots | Fine |

### 3.2 Tokio runtimes and tasks

| Runtime | Workers | Why |
|---|---|---|
| Main (`tauri/main.rs:37`) | 2, up to 8 blocking | Shared |
| `blobi-agents` (`svc/agents/mod.rs:96`) | 2 | Fallback, used because services register outside a runtime |
| `blobi-license` (`svc/data/license.rs:504`) | 1 | Same reason; runs a 4 h loop that does nothing under `OPEN_SOURCE` |
| Inside the SMTC thread (`win/media/smtc.rs:337`) | current thread | Local |

Registering every service inside one entered runtime removes two runtimes and fixes B5.

Tasks: hook server; pipe accept loop plus one task per connection; one 9-minute timer per held request; updater (60 s after launch, then every 6 h, plus a 15 s idle poll while an installer is held **in RAM**); SSE ping every 15 s per phone.

### 3.3 Child processes

`cloudflared` or `ssh` while sharing publicly; `claude` per runner job or resumed message; `git status` per agent session (at most one per 4 s per session); `git` for the local repo widget; `where claude` for `runner:get`; `agy.exe` or `agentapi.bat` for Antigravity messages; `rundll32` and `calc`. No PowerShell remains.

### 3.4 Caches

- **Bounded**: lyrics (256), notifications (40), clipboard history (5-50 items, 5000 characters each), diffs (40 per session), CPU history (30).
- **Unbounded**: weather and feed maps, offered news links, app icons, screen-time icons, seen toast ids, and agent sessions, messages and diffs (old sessions are hidden, never dropped).
- **Large**: `photo` is a full-size base64 image held in the store and rewritten to disk on every store save.

---

## 4. Side effects outside `%APPDATA%\Blobi`

### 4.1 From starting the app

| Effect | Where | Notes |
|---|---|---|
| **Writes `~/.claude/settings.json`** | `svc/agents/mod.rs:1045`, `setup.rs:132` | On every launch, unconditionally. Adds `curl` hooks for SessionStart, UserPromptSubmit, PreToolUse, Notification, Stop, SessionEnd and PermissionRequest |
| **Writes `~/.cursor/hooks.json`** | `setup.rs` | On every launch, if `~/.cursor` exists |
| Creates `<file>.blobi.bak` beside each | `setup.rs:48` | First time only |
| Listens on `127.0.0.1:47821` | `mod.rs:1046` | A bind failure is silent |
| Listens on `\\.\pipe\blobi` | `tauri/wiring.rs:74` | |
| Registers Ctrl+Alt+Space, Ctrl+Alt+H, Ctrl+Alt+B, Ctrl+Shift+Space | `shell/shortcut.rs`, `win/desk/msgwin.rs` | The last (Flow) cannot be turned off |
| Asks for notification access, then reads all toasts | `activity.rs:187` | No setting controls this |
| Reads the clipboard and listens for changes | `win/desk/clipboard.rs` | On by default; memory only |
| Records foreground app and active time | `win/desk/screentime.rs` | On by default |
| Watches Downloads and the Screenshots folders | `activity.rs`, `screenshots.rs` | |
| Reads Codex and Antigravity session files | `svc/agents/files.rs` | Read-only |
| Reads `HKLM` MachineGuid | `svc/data/license.rs` | Hashed as a device id |
| Subscribes to media sessions; adds a tray icon | `smtc.rs`, `tray.rs` | |
| Checks GitHub for updates after 60 s | `shell/updater.rs` | The only network call made by launch alone |
| Deletes the autostart value | `app_ipc.rs:84` | **Dev builds only** |

Electron does the same, and also opens the **phone server on all interfaces** at launch. The Rust code intends to and does not (B5). Fixing B5 naively would restore a LAN listener on every PC; starting it only when Phone Remote is switched on is safer.

### 4.2 When the notch page first loads

In Electron this is at launch. In the Tauri shell it is the first wake from sleep.

- **Autostart**: writes `HKCU\…\Run`, value `com.devezio.desknotch`. `startOnBoot` defaults to `true`, so a first run enables it. It also deletes the matching `StartupApproved` value, which overrides a "Disabled" set in Task Manager.
- **AI limits**: `showAiUsage` defaults to `true`, so the consent dialog appears if Claude, Codex or Cursor is signed in. After consent it reads their credentials and calls the providers.

### 4.3 Only on use

| Trigger | Effect |
|---|---|
| AI limits, after consent | Reads `~/.claude/.credentials.json`, `~/.codex/auth.json` and Cursor's `auth.json` or `state.vscdb` (copied to `%TEMP%`, then deleted). Calls api.anthropic.com, chatgpt.com, api2.cursor.sh, cursor.com |
| Answering or messaging an agent | Writes to the Claude session's pipe using the token in `~/.claude/sessions`, or runs `claude --resume` |
| Phone Remote | Opens the port; saves to `~/Downloads/NotchDrops`; zips in `%TEMP%\Blobi-zips`; public sharing starts a tunnel |
| Widgets | api.met.no, photon.komoot.io, api.coingecko.com, open-meteo.com, lrclib.net, api.github.com, the user's `.ics` and RSS links |
| Purchase or pricing | notchforyou.com (no caller found) |
| Files and screenshots | Recycle Bin, rename, open |
| Flow, media keys | Synthetic key presses; Flow overwrites the clipboard |

---

## 5. Bugs and risks

### 5.1 Confirmed by reading the whole path

"Both" means Electron behaves the same way, so it is an inherited fault rather than a porting mistake.

**High**

**B1. A typed reply approves a pending permission request. Both.**
`svc/agents/mod.rs:920-950` (TS `ipc/agents.ts:803-824`). `send_agent_message` takes any held request for the session, including a plain `PermissionRequest`, and answers with `build_answer_reply(…, true, …)`.
*Scenario*: Claude asks to run `rm -rf build`. The user types "no, don't do that" in the notch chat (`AgentChatView.tsx:166`) or on the phone. Blobi replies `behavior: "allow"` and the command runs.
*Fix*: only answer held requests that contain questions; for the rest, deny with the text as the message, or refuse to send.

**B2. The phone token is public. Both.**
`net/phone/server.rs:80-82` serves `/manifest.json` before the token check, and its `start_url` contains the token (`assets/manifest.json`).
*Scenario*: while the server runs, anyone on the same Wi-Fi, or with the public tunnel address, fetches `/manifest.json`, then posts to `/api/decision` or `/api/message`. That can approve tool calls and send prompts to Claude Code on the PC.
*Fix*: remove the token from the manifest and rely on the cookie.

**B3. An unreadable agent config is replaced with only Blobi's hooks. Both.**
`svc/agents/setup.rs:39-44` returns an empty object for any read or parse failure; `connect_at` (`:132-161`) then writes it back, at every launch.
*Scenario*: `~/.claude/settings.json` has a trailing comma, a byte-order mark, or is being written when Blobi starts. All other settings are gone. A `.blobi.bak` is made only if none exists, so it may be months old. The write is not atomic.
*Fix*: if the file exists but does not parse, leave it alone. Write through a temp file, and only when something changed.

**B4. Saving any setting can erase the GitHub token. Both.**
`svc/agents/github.rs:43` writes `settings.github_token` without announcing the change. The page saves the **whole** settings object from its own copy (`pages/settings.tsx:48`, `pages/home.tsx:510`).
*Scenario*: paste a token in Settings, then flip any switch in the same window. The saved object has no token. `gitRepoPath` is lost the same way, and `notchHidden` reverts to its old value.
*Fix*: update single keys, and move the token out of `settings`.

**B5. The phone server never starts at launch. Rust only.**
`net/phone/mod.rs:499-507` starts it only if `Handle::try_current()` succeeds, but services are registered outside any runtime (`tauri/main.rs`, before `block_on`).
*Scenario*: after a restart, a paired phone on the same Wi-Fi cannot connect. No caller of `phone:toggle` was found in the page; the button that starts the server is the public-sharing switch, which also opens an internet tunnel.

**B6. Quitting leaves the public tunnel running. Rust only.**
`tauri/wiring.rs:78-83` stops the pipe, runner, screen time and screenshots, but not the phone service. `kill_on_drop` does not help, because the process exits without dropping the child.
*Scenario*: turn on global sharing and quit. `cloudflared` keeps running with a live public address for port 51820, which works again the next time something listens there.
*Fix*: stop the service on quit, and put the child in a job object that closes with the app.

**B7. A calendar feed can crash the app. Rust only.**
`svc/feeds/ics.rs:237`, `:242`, `:256` and `:268` add `interval × n` days with no upper bound; `parse_rule` only enforces a minimum of 1. chrono panics on overflow, and the release profile uses `panic = "abort"`.
*Scenario*: a feed contains `RRULE:FREQ=DAILY;INTERVAL=999999999` on an event that starts before the end of the window. The process ends, and again each time the Events widget loads.
*Fix*: use `checked_add_signed` and cap the interval.

**Medium**

**B8. Text can reach the wrong Claude session. Both.** `svc/agents/claude.rs:88-105`: if neither id nor folder matches, `pick_session` returns the first active session. *Scenario*: a reply for a closed session is typed into another project's session, and `agents:send` reports success.

**B9. With several held requests, the wrong one may be answered. Rust only.** `svc/agents/mod.rs:738` takes the first match from a `HashMap`, whose order is arbitrary; the TS `Map` gave the oldest. This affects the phone, the pipe and chat replies; `agents:decide` names its request and is safe. Ids are `<session>:<ms>`, so two requests in the same millisecond overwrite each other.

**B10. Network speed is over-counted. Rust only.** `win/telemetry/network.rs:29-35` sums every `GetIfTable2` row except loopback, including filter-driver rows that repeat the real adapter's counters. Measured on this PC: 7,360,323,224 bytes over all rows against 1,840,080,806 without filter rows, which is 4.0 times. *Fix*: skip rows with the `FilterInterface` flag.

**B11. Auto-update cannot work. Rust only.** `src-tauri/tauri.conf.json:18` still has the public key `REPLACE_WITH_TAURI_UPDATER_PUBLIC_KEY`, so no signature can be verified.

**B12. `blobi-hook.exe` cannot reach the app. Rust only.** `crates/blobi-hook/src/main.rs:7` uses `\.\pipe\blobi` with one leading backslash instead of two. It waits 1.5 s and fails. Its own test uses the same form. The PowerShell version in `scripts/` is correct.

**B13. Reminders and timers stop while the notch sleeps. Rust only.** They live in the page, which `shell/native.rs` closes when idle. Only the pointer, the shell hotkeys and agent activity wake it. The Flow hotkey does not. The native app fixes this only if it owns the timers.

**B14. The Settings window's Export includes secrets. Both.** `pages/settings.tsx:68-70` exports the whole settings object, including the GitHub token and private calendar link if loaded. The layout export in `GeneralSection.tsx:99` filters correctly; copy that one.

**B15. An expired request stays on screen. Both.** After 9 minutes `settle` (`svc/agents/mod.rs:396`) answers with an empty reply but does not clear the session's `pending`, so the buttons remain and do nothing.

**B16. Stopping a run early does not stop it. Both.** `svc/agents/runner.rs:187-201`: `runner:stop` during the search for `claude` marks the run stopped, then `launch` sets it to running and starts it.

**Low**

- **B17. A corrupt store is replaced with defaults and no backup. Both.** `core/store.rs:66-71`. A failed write is also never retried, because the dirty flag is already cleared (`:130`).
- **B18. The pipe server stops for good after one error.** `net/pipe.rs:233-238` leaves the loop on any connect or create failure.
- **B19. Media detection stops for good if its first request fails.** `win/media/smtc.rs:249`, `:341`.
- **B20. Only one pill's clock updates with several displays.** `shell/native.rs:39`, `:328`.
- **B21. Dragging a companion rewrites its file on every move.** `shell/companion.rs:105`.
- **B22. File dialogs block a tokio worker.** `shell/app_ipc.rs:119-160`; there are only two workers.
- **B23. `catch_unwind` in `broadcast` has no effect** under `panic = "abort"` (`svc/agents/mod.rs:388`). Any panic anywhere ends the app.
- **B24. A pipe decision that is not exactly "deny" counts as allow. Both.** `net/pipe.rs`.
- **B25. The agent snapshot can read a whole Antigravity transcript while holding the global lock.** `svc/agents/mod.rs:354-366`.

There is also no way in the interface to remove the Claude and Cursor hooks: `agents:disconnect` has no caller, and `connect()` runs again at the next launch.

### 5.2 Suspicions, not confirmed

- **S1.** `files:drag` runs `SHDoDragDrop` on a worker thread that never received the mouse press, so the drag may not track. Call it on the UI thread.
- **S2.** `cursor:open` and `downloads:reveal` ask for a single-threaded COM apartment on tokio's shared pool (`devtools.rs:106`, `:119`). If `volume:get` used that thread first, it is already multi-threaded and the folder dialog may misbehave. `winutil::blocking` avoids this.
- **S3.** The privacy watcher re-registers `RegNotifyChangeKeyValue` about every 10 s without the previous one having fired (`privacy.rs:264`). Pending registrations may build up.
- **S4.** `claude` or `code` installed as a `.cmd` shim may not be found, or may reject multi-line prompts (`runner.rs:206-213`).
- **S5.** The clipboard reader looks for a terminator without checking the block's size (`clipboard.rs:36-39`); malformed data could be over-read.
- **S6.** Clipboard history does not check the "exclude from history" formats password managers set. Both.
- **S7.** The hook server accepts any local request, so a web page might be able to inject fake sessions. Both.
- **S8.** Feed redirects can reach private addresses, since only the first URL is checked. `github:open-url` accepts `https://github.com.example…`. Both.
- **S9.** The end of a download can be missed if a new one starts as polling stops (`activity.rs:314`, `:325`).

---

## 6. Dependencies

`Cargo.lock` has 606 packages, counting all platforms.

| Dependency | Used for | Suggestion |
|---|---|---|
| `windows` 0.62 and 0.101 | 0.62: `blobi-win`, `src-tauri`, Tauri. 0.101: only `blobi-services` | Move `blobi-services` to one version |
| `windows-sys`, 5 versions | Direct use: 0.101 in `blobi-services` for job objects | Use `windows` |
| `reqwest` in two crates | `blobi-services` with trimmed features; `blobi-win` (lyrics) with **default features**, which feature unification applies to both | Set `default-features = false`; share one client. There are 5 clients today |
| `axum` | Hook server and phone server | Keep if Phone Remote stays |
| `rusqlite` with bundled SQLite | Only to read Cursor's token (`limits.rs`) | Consider the `winsqlite3.dll` that ships with Windows |
| `image` | One QR code PNG, in `blobi-net` | `png` is already used by `blobi-win` |
| `chrono-tz` | Calendar time zones | Bundles the zone database; keep unless size matters |
| `regex` | Three crates | Keep one version. `node_build` recompiles patterns on every call |
| `aes-gcm`, `sha2`, `windows` crypto | Licence cache, inactive under `OPEN_SOURCE` | Removable with the licence module |
| `notify` | Three folder watches | Fine |
| `zip` | Folder transfers from the phone | Fine |
| `rfd` and `tauri-plugin-dialog` | Dialogs | Keep one; see the trap in section 2 |
| `base64` 0.22 and 0.23 | 0.22 is only `src-tauri` | Goes away with it |
| `tauri` and its plugins | Shell | Removed |

`cargo tree` was not run, so which transitive packages reach the Windows build is not stated here. The lock file lists both `ring` and `aws-lc-rs` under `rustls`; which one is compiled was not determined.

---

## 7. Data files

All in `%APPDATA%\Blobi`. On first run, `desknotch-store.json`, `limits-cache.json` and `screentime.json` are copied from `%APPDATA%\DeskNotch` if present.

### 7.1 `desknotch-store.json`

| Key | Type | Default |
|---|---|---|
| `todos` | `[{id, label, done}]` | 3 welcome tasks on first run, else `[]` |
| `settings` | object, below | `{}` |
| `photo` | data URL \| null | `null` |
| `shelf` | `string[]` paths | `[]` |
| `pins` | `string[]` paths | `[]` |
| `focusLog` | `[{at: ms, minutes}]`, 90 days | `[]` |
| `reminders` | `[{id, at: ms, message}]` | `[]` |
| `notes` | string | `""` |
| `aiConsent` | bool \| null | `null` (not asked) |
| `habits` | `[{id, name, days: ["YYYY-MM-DD"]}]`, up to 8 | absent, read as `[]` |
| `water` | `{day, count}` | absent, read as today and 0 |
| `screenTime`, `screenTimeApps` | Legacy, moved to `screentime.json` | absent, or null after migration |

`habits` and `water` are written by the page (`NewWidgets.tsx:493`, `:607`) and are missing from the TypeScript store type. The native store must keep keys it does not know.

#### `settings`

The backend stores only what the page saves; defaults come from `DEFAULT_SETTINGS` in `renderer/components/settings/types.ts`. "Backend" marks keys Rust reads.

| Key | Type | Default | Backend |
|---|---|---|---|
| `theme` | `apple-dark\|catppuccin-mocha\|catppuccin-macchiato\|catppuccin-latte\|tokyo-night\|nord\|dracula\|rose-pine` | `apple-dark` | |
| `showMusic`, `showTasks`, `showAvatar` | bool | `true` | |
| `showFocus` | bool | `false` (forced) | |
| `showAiUsage` | bool | `true` | yes |
| `showStatus`, `showStack` | bool | `false` | |
| `showAgents` | bool | `false` | |
| `ambientVideo` | bool | `true` | |
| `startOnBoot` | bool | `true` | through the page |
| `notchStyle` | `black\|glass` | `black` | |
| `notchAlign` | `left\|center\|right` | `center` | |
| `dockSide` | `left\|right\|bottom` | `bottom` | |
| `dockSize` | `default\|large\|larger` (1, 1.25, 1.5) | `default` | |
| `hiddenViews` | string[] | `[]` | |
| `collapsedRight` | `time\|ai\|screen` | `time` | yes |
| `catchScreenshots` | bool | `true` | |
| `deskApps` | `most\|favorites\|off` | `most` | |
| `favoriteApps` | string[] app ids | `[]` | |
| `appsOn` | string[] | `["files"]` | |
| `appsSide` | `auto\|left\|right\|bottom` | `auto` | |
| `avatar` | mochi, bun, pip, toasty, jelly, cloudy, boba, pengu, waffle, `mech`, or `photo` | `mochi` | |
| `companionMode` | `focus\|reminder\|time\|screen` | `time` | |
| `companionSleeps` | `time\|idle\|never` | `time` | |
| `focusMinutes` | number | `25` | |
| `hiddenLimits` | string[], e.g. `Claude-SESSION` | `[]` | |
| `selectedDisplayId` | `primary\|all\|<id>` | `primary` | yes |
| `hideOnFullscreen` | bool | `true` | yes |
| `tuckForBrowsers` | bool | `false` | yes |
| `showMenuBarStrip` | bool | `true` | |
| `menuBarAvoidControls` | bool | `true` | yes |
| `hideInScreenshots` | bool | `false` | yes |
| `widgets` | WidgetId[] | all, in catalogue order | |
| `homeWidgets` | WidgetId[] | `[]` | |
| `cardOrder`, `widgetOrder` | string[] | absent | |
| `widgetSizes` | `{widgetId: S\|B\|M\|W\|L}` | absent (native size) | |
| `worldClocks` | IANA zones, up to 4 | Los Angeles, New York, London, Tokyo | |
| `weatherPlace` | `{name, lat, lon}` \| null | `null` | |
| `tempUnit` | `c\|f` | `c` | |
| `icsUrl`, `newsFeed` | string | absent (nothing fetched) | |
| `cryptoCoins` | string[], up to 6 | absent, read as bitcoin, ethereum, solana | |
| `cryptoCurrency` | `usd\|eur\|gbp\|inr` | absent, read as `usd` | |
| `waterGoal` | number | absent, read as `8` | |
| `countdownLabel`, `countdownDate` | string | `""` | |
| `textSize` | `auto\|default\|large\|larger\|largest` | `auto` | yes |
| `keyboardShortcut`, `controlCenterShortcut`, `notchHideShortcut` | bool | `true` | yes |
| `clipboardHistoryEnabled` | bool | `true` | yes |
| `clipboardHistoryMax` | number, clamped 5-50 | `15` | yes |
| `trackScreenTime` | bool | absent, read as `true` | yes |
| `notchHidden` | bool | absent, read as `false` | yes |
| `github_token` | string, **plain text**; not in the TS type | absent | yes |
| `gitRepoPath` | string; not in the TS type | absent | yes |

The last Settings section opened is in the page's `localStorage` (`settings-section`), not in this file.

### 7.2 `desktop-companions.json`

```
{version: 1, companions: [{
  id, name, avatar, role?, x, y,
  tasks:    [{id, title, done, createdAt, completedAt?, priority?: low|normal|high}],
  comments: [{id, text, createdAt, pinned?}],
  activeBubble?, isDocked, createdAt, updatedAt}]}
```

Default: one companion, `primary` / "Mochi" / `mochi` / "Desktop Pal", at 200,200 with 2 tasks and 1 pinned comment. New ones use avatar `bun`, role "Companion", at 250,250.

### 7.3 Other files

| File | Shape | Notes |
|---|---|---|
| `screentime.json` | `{version: 1, days: {"YYYY-MM-DD": {total, apps: {name: ms}, hours?: number[24]}}, apps: {name: exePath}}` | Also `.bak`, `.tmp`, `.corrupt-<ts>`. Never trimmed. Each save rewrites the whole file and its backup |
| `limits-cache.json` | `{Claude\|Codex\|Cursor: {at, value}}` | Last good reading |
| `license-dpapi-cache.dat` | Encrypted `{userId, userEmail, plan, source, deviceId, lastOnlineValidation, graceUntil, signedToken?}` | 7-day grace; deleted if unreadable or from another device |

---

## 8. Claims in `doc/HowItWorks.md` that do not match the code

- Screen time is said to read ScreenWise's database through `main/ipc/desktime.ts`. That file does not exist; the app tracks the foreground window itself.
- The document describes PowerShell helpers throughout. That is true of Electron only.
- Privacy dots are said to be polled every 1.5 s. In Rust they follow registry changes.
- Its cost table omits the activity loop and the agent file scan, two of the costliest background jobs.
- "No refresh is attempted" and "credentials are never passed to the renderer" hold for the AI logins. The GitHub token is different: `store:get settings` returns it to the page.

## 9. Suggested order of work

1. Fix B1, B2 and B3 before anything ships.
2. Move `store:*`, the companion store, fullscreen detection and wiring into crates.
3. Register all services inside one runtime (removes two runtimes, fixes B5), and stop everything on quit (B6).
4. Replace whole-object settings saves with single-key updates (B4).
5. Rework the activity loop and agent scan, which dominate idle CPU by design.
6. Fix B7 to B12, which are small.
7. Decide on Flow speech recognition and Glass, which have no Rust starting point.
