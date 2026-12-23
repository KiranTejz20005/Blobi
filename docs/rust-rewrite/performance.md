# Performance: Electron against the native app

Measured on 22 and 23 December 2026 on one PC: Windows 10 19045, Ryzen 5 5600X, RTX 3050, 1920 x 1080 at 100%. Both apps ran with all services on and with data of their own, not the user's. The native figures come from a test copy that differs only in where it keeps its data and in leaving out autostart and updates. The app changed after they were taken: see "The build of 23 December, 08:50" for what is different now.

## Result

| Metric | Electron 1.2.0 | Native Rust | Change |
|---|---|---|---|
| Idle RAM, private working set | 300 MB | 4 to 9 MB | at least 97% less |
| Idle RAM, working set | 994 MB (sum of 16 processes) | 9 to 21 MB | see the note on sums |
| Idle RAM, private bytes | 704 MB | 18 to 31 MB | at least 95% less |
| Notch open, private working set | 367 MB | 42 MB | 88% less |
| Peak RAM, working set | 1,121 MB (sum) | 85 MB | see the note on sums |
| Idle CPU, of one core | 5.5% | 0.5% | 91% less |
| Start to a visible notch | 252 ms | 62 ms | 75% less |
| Program size | 286 MB installed | 14.5 MB; 70 MB with `cloudflared.exe` | 75% less |
| Processes | 16 | 1 | |
| Animation FPS | not measured | see below | |

**The target of 50 MB when idle is met** by all three ways of counting. With the notch open the app goes over it, to 83 MB of working set, because the graphics driver is loaded then. The present build keeps it after closing, so that the next opening does not stutter: private bytes stay near 90 MB, while what is in RAM stays below 50 MB.

For its first seconds the app is close to the limit: 48.7 MB of working set 10 seconds after starting, of which 13.0 MB is private.

The new installer puts in `cloudflared.exe` (56 MB), which public sharing needs. The installed Electron app does not have it.

## The build of 23 December, 08:50

Measured with the display on, at 165 Hz, while other programs kept the processor at 100%. That load makes the frame counts lower and the processor figures less exact. MB.

| Moment | Private working set | Working set | Private bytes | CPU, of one core |
|---|---|---|---|---|
| Installed app, closed, two minutes after starting, with the badge for 3 Claude sessions turning | 17 | 38 to 39 | 89 | 26 to 31% |
| Test copy, closed, with music | 32 | | 97 | 10 to 15% |
| Test copy, open, with music | 86 to 92 | | 202 to 252 | 77 to 83% |

At rest with nothing playing, the build before this one used 1 to 2% of a core. This one was not measured that way.

Music was the expensive case: the sound waves and a long title move for as long as it plays, and the open notch plays a video behind it. The build before this one took 89% closed and 134 to 158% open, with 203 to 223 MB. Three things were wrong: scrolling text asked for another frame at once and so escaped the limit for endless motion, the closed bar was drawn on a surface as wide as the screen, and the video was read at four times the size it is shown at.

Frames shown in the 0.6 seconds after switching tabs, of about 99 possible:

| To | Under full load | An earlier build with the same animation fixes, less load |
|---|---|---|
| Widgets | 28 | 46 |
| Tasks | 49 | 78 |
| Files | 75 | 81 |
| Home | 42 | 95 |

Before these fixes, animations often ran at about 4 frames a second: the signal that a frame had reached the screen was lost, and each frame waited a quarter of a second for it.

## What the words mean

- **Working set**: memory that is in RAM, including parts shared with other programs.
- **Private working set**: the part of it only this program uses. It is the fairest number for one process against many, and close to what Task Manager shows.
- **Private bytes**: what the program has asked for, in RAM or not.
- **Sums**: Electron's 16 processes share many pages, and adding up working sets counts those several times. Do not use the two working set rows as a ratio.

All child processes are counted. Electron's 16 are the main process, the graphics, network, audio, video capture and page processes, and five PowerShell helpers with a console host each. The native app has none. It would start `cloudflared.exe` for public sharing, as Electron does.

## Native app, step by step

One run, except where it says otherwise. MB.

| Moment | Working set | Private working set | Private bytes |
|---|---|---|---|
| 10 s after starting | 48.7 | 13.0 | 21.8 |
| Closed, 60 s after starting | 20.8 | 8.7 | 22.6 |
| The same in another run | 9.0 | 3.7 | 17.6 |
| Notch open | 82.9 | 42.3 | 113.8 |
| Closed again | 10.8 | 4.5 | 31.2 |
| Highest working set | 84.6 | | |

19 threads. CPU at rest is 0.485% of one core counted in processor cycles, and 0.08% by Windows' coarser process times. The table at the top uses the higher one.

### The working set is low partly because memory is handed back

About 12 seconds after starting, and again 12 seconds after the notch is closed, the app asks Windows to take back pages it is not using. Without that the closed app has a working set of about 53 MB and a private working set of about 15 MB. So:

- By private memory the target is met either way.
- By plain working set it is met only with the hand-back.

Those pages come back when they are needed. Opening the notch was not slower for it: the first drawing took 42 to 44 ms with it, 27 to 65 ms without.

## Start

Six starts each, with files already in the disk cache.

| | Median | Range |
|---|---|---|
| Electron: window visible | 251.5 ms | 243 to 258 |
| Native: window visible with its first picture in it | 62 ms | 57 to 67 |

The comparison favours Electron, because its window can be visible before the page has drawn anything. A first start after booting was not measured.

## Longer use

A script worked the app without a pause for about 9 minutes: 110 rounds of opening the notch, going through every view and closing it, with Settings opened and closed in 22 of them. This ran in a sandbox, without the agent, tray, shortcut and phone services.

| | Before the fix | After |
|---|---|---|
| Private bytes, start to end of the run | 144, rising to 205 MB | 142 to 163 MB, 153 at the end |
| Private bytes once closed and released | 69.5 MB | 46.6 MB |
| Handles | about 940 | 927 to 952 |

The first run showed a leak: every closed Settings window left about 1.1 MB behind, because timers and pending answers kept its page alive. That is fixed and has a test. A run of hours or days has not been made.

## Not measured, or not comparable

- **Frame rate of Electron.** The display was off when it was measured. The native app has figures above, but nothing to put them beside.
- **CPU while animating.** Electron used 41.7% of a core with the notch open and the display off. That cannot be compared with the figures above.
- **The Tauri shell.** Its exe is 14.7 MB. Its memory was not measured.
- **Other PCs.** Graphics memory depends mostly on the driver.
- Electron's phone server could not start in the copy that was measured, so its real use may be slightly higher.

## How to measure again

`blobi-rs/bench/measure.ps1` reads memory and CPU of a program and everything it started. For the native app:

```powershell
.\bench\measure.ps1 -ExePath .\target\release\Blobi.exe -Schedule 'idle:60:30'
```

That runs it with your own settings. The figures of the UI toolkits that were tried first are in [benchmark-ui-stacks.md](benchmark-ui-stacks.md).
