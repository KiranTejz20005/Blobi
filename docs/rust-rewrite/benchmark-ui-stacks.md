# UI stack benchmark

Measured 22-23 December 2026 on Windows 10 19045, Ryzen 5 5600X (12 threads), RTX 3050 (driver 621.47), 1920x1080, 100% scaling, Rust 1.100 MSVC.

**What this can and cannot decide.** Memory, exe size and hybrid open latency are solid: three or more runs each. CPU and startup are indicative. Frame pacing at 165 Hz was not measured in usable form, for two reasons:

- Other build jobs loaded the CPU for most of the session.
- The monitor went to sleep partway through (inferred: no input for 40 minutes, 15-minute display timeout, `nvidia-smi` reporting the display inactive). DWM then composes at about 60 Hz instead of 165, which caps every candidate.

## Result

| Candidate | Idle, fresh: WS / private WS / private bytes | Closed after use | Open | Open latency | Correct output |
|---|---|---|---|---|---|
| d2d-hw (device kept) | 37.7 / 12.3 / 53.9 | 43.0 / 16.8 / 59.6 | 42.9 / 16.7 / 59.6 | device is already there | yes |
| **d2d-hw-hybrid (device released)** | 12.5 / 2.9 / 5.2 | 22.1 / 6.4 / 13.2 | 46.8 / 18.8 / 63.4 | **163 ms, up to 353** | yes |
| d2d-warp (kept) | 15.6 / 3.0 / 6.1 | 26.3 / 12.9 / 16.9 | 26.5 / 13.1 / 17.6 | device is already there | yes |
| **d2d-warp-hybrid (released)** | 12.6 / 3.0 / 5.5 | 16.2 / 5.2 / 8.4 | 22.0 / 8.3 / 13.5 | 16 ms, up to 43 | yes |
| d2d-soft | 12.5 / 2.9 / 5.3 | 16.3 / 5.7 / 8.9 | 20.5 / 7.2 / 11.6 | 16-31 ms | yes |
| tinyskia | 6.6 / 0.9 / 1.5 | 7.9 / 1.9 / 2.5 | 10.7 / 3.3 / 3.9 | 12-17 ms | yes |
| slint-sw-ulw | 12.1 / 2.8 / 3.5 | 13.2 / 3.3 / 4.1 | 13.3 / 3.5 / 4.3 | 15-32 ms | yes |
| slint-winit-sw | 14.5 / 3.3 / 4.2 | 15.5 / 3.9 / 4.8 | 15.6 / 4.1 / 5.0 | 6-7 ms | yes |
| wgpu-dx12 | 93.2 / 58.2 / 142.0 | 101.7 / 65.6 / 150.7 | 101.7 / 65.6 / 150.8 | device is already there | yes |
| egui-glow | 61.2 / 36.7 / 67.5 | 76.1 / 51.6 / 84.8 | 76.2 / 51.6 / 84.9 | not measured | **no** |
| slint-winit-gl | 59.9 / 33.8 / 62.8 | 73.1 / 46.5 / 78.1 | 73.2 / 46.6 / 78.4 | not measured | **no** |

All values are medians in MB, one process each. The spreads are in the full tables below.

Findings:

- **The GPU driver is the memory cost.** The same Direct2D code goes from 5 to 54 MB of private bytes when it opens the NVIDIA device. d2d-hw stays under 50 MB by working set but not by private bytes.
- **Releasing the device works.** The NVIDIA user-mode driver (`nvwgf2umx.dll`) unloads, and private bytes fall from 63 to 13 MB. They do not return to 5 MB. Some of the rest is this machine's NVIDIA capture hook (`nvspcap64.dll`), `d3d11.dll` and cached text layouts, all still loaded.
- **Recreating the hardware device is slow every time, not just the first.** Creation alone takes 121-334 ms (median 148). Created on the UI thread, that is a visible stall on every open.
- **Turning off driver worker threads (d2d-hw-slim) does not help memory:** 53.0 against 53.9 MB of private bytes, with 13 threads instead of 24.
- **WARP had long stalls.** Its p99 drawing time was 48-78 ms in the calmer runs, against 0.4-0.7 ms at p50. The cause was not investigated, and the monitor was asleep.

## Presentation paths

| Candidate | Rasteriser | Presented through | GPU device |
|---|---|---|---|
| d2d-hw | Direct2D on D3D11 hardware | flip swapchain (premultiplied alpha), DirectComposition | kept for the process lifetime |
| d2d-hw-hybrid | pill: Direct2D software; open: as d2d-hw | pill: UpdateLayeredWindow; open: DirectComposition | created on open, released after 2 s closed |
| d2d-warp, d2d-warp-hybrid | the same two on a WARP (CPU) device | the same | the same |
| d2d-hw-slim | d2d-hw with D3D11's single-threaded and no-internal-threading flags | as d2d-hw | kept |
| d2d-soft | Direct2D software, DC render target | UpdateLayeredWindow | none |
| tinyskia | tiny-skia + cosmic-text (Segoe UI regular and semibold only, no fallback fonts) | UpdateLayeredWindow | none |
| slint-sw-ulw | Slint software renderer in our own window | UpdateLayeredWindow | none |
| slint-winit-sw | Slint software renderer, stock winit backend | softbuffer | none |
| wgpu-dx12 | wgpu 30 (DX12) + glyphon, winit | flip swapchain, DirectComposition | kept |
| egui-glow | eframe 0.38, OpenGL | OpenGL swap | kept |
| slint-winit-gl | Slint FemtoVG, OpenGL | OpenGL swap | kept |

## What failed, and what was not measured

- **egui (OpenGL) and Slint's OpenGL renderer build but never showed the scene.** I made three attempts each. As click-through layered windows both were invisible in the screen capture, with or without layer attributes set. Without the layered style, egui was an opaque white rectangle and Slint still showed nothing. This is judged from a GDI screen capture, not by eye. Their memory rows show what an OpenGL context costs here, not a usable candidate. egui's wgpu renderer was not tried.
- **Smoothness at 165 Hz:** no usable reading. Four runs happened while the monitor was still awake, all with the CPU heavily loaded:

| Candidate | fps | p50 ms | p95 ms | p99 ms | max ms | CPU, % of one core | Background load, % (of 1200) |
|---|---|---|---|---|---|---|---|
| d2d-hw | 125.2 | 2.58 | 33.77 | 76.31 | 161.7 | 11.4 | 1196 |
| d2d-hw-hybrid | 161.3 | 6.04 | 14.18 | 28.44 | 52.0 | 18.3 | 826 |
| d2d-soft | 58.7 | 12.44 | 36.45 | 48.60 | 97.1 | 17.5 | 1183 |
| tinyskia | 153.7 | 6.07 | 8.37 | 14.54 | 113.3 | 19.7 | 880 |

  They ran under different loads, so they do not rank the candidates.
- **Idle CPU on a quiet machine:** one run per candidate, all under load. The values are 0.02-0.18% of one core with the clock redrawn every second.
- **CPU for egui and Slint** at idle, and any pacing for the two OpenGL candidates: not measured. egui used 120% of one core while animating in one short run (background load 560%).
- **GPU engine use:** one two-second sample only, d2d-hw animating: 4.3% 3D, 11.6 MB dedicated GPU memory.
- **Effect of a working-set trim:** not measured. `measure.ps1 -Trim` can do it.
- **The real UI's hard parts:** the scene has no blur, squircles, gradients or variable-font text, so nothing here shows what those cost or whether they match Chrome. Segoe UI Variable is not installed on this PC, so all text is Segoe UI.
- **DWM's own cost:** UpdateLayeredWindow and swapchains both move work into `dwm.exe`, which is not counted.

## Recommendation

Use Direct2D + DirectWrite with the hybrid life cycle: draw the pill in software through UpdateLayeredWindow, and hold a D3D11 device only while open. It is the only option here with both a small idle footprint and a GPU path for blur and effects. As far as I know, Direct2D's effects need a device context, which the d2d-soft target does not provide; that was not tested.

**Main weakness:** the 120-330 ms hardware device creation on every open. Create the device on a worker thread and let the software path draw the first frames of the spring. At the median, d2d-soft's draw and present calls took 1.4 ms per frame against a 6.06 ms budget. That handover is **not built or measured**, so prototype it first. The fallback is WARP, which opens in about 16 ms, but its stalls and blur cost need checking.

If parity work shows software drawing is enough, d2d-soft avoids the problem entirely.

## Method

- **Scene:** a click-through, no-activate, topmost window. Closed is a 240x30 pill with an HH:MM:SS clock redrawn each second, which is a worse case than a minute clock. Open is 760x420 with 8 rounded cards, 40 text runs, a 256x256 image and 3 ring meters. One spring drives it, and the anim phase flips the target every 0.7 s. All candidates share the scene data and driver code (`common/`).
- **Output check:** `verify.ps1` puts a two-colour backdrop behind each window and captures it closed and open.
- **Memory:** `GetProcessMemoryInfo`, summed over the process and its descendants. Every candidate is a single process, and nothing was trimmed by the tools. Runs marked `mem` used a shorter timeline, with up to four different candidates running at once.
- **Working set versus private bytes:** Windows trims working sets when other jobs need memory. It happened once, to wgpu-dx12 (93 to 23 MB while private bytes stayed at 142 MB). A working set that drops while private bytes do not was trimmed, not freed.
- **CPU:** percent of one logical core (the CPU totals 1200), from `QueryProcessCycleTime`.
- **`*` in the tables:** runs overlapped a compiler, or the rest of the system used more than 300% of one core. CPU, pacing and startup use only uncontended runs where there are any; memory and latency use every run.
- **Startup:** kernel process-creation time to the first present call returning. egui and Slint-winit have no such hook, so they count one pass later.
- **Open latency:** from the open trigger to the first frame with a grown body. Candidates that draw through UpdateLayeredWindow, and both hybrids, include one wait for DWM (about 16 ms with the monitor asleep, about 6 ms at 165 Hz). d2d-hw, d2d-warp and wgpu count only until the present call returns, so their sub-millisecond values are not on-screen latency.
- **Exe size:** the three Direct2D presenters share one exe, and so do the three Slint modes.

First frame over all runs, contended ones included (median [min-max] ms): d2d-hw 281 [160-713], d2d-hw-hybrid 23 [16-186], d2d-warp 29 [18-238], d2d-warp-hybrid 21 [15-186], d2d-soft 25 [16-72], tinyskia 13 [11-29], slint-sw-ulw 28 [24-59], slint-winit-sw 36 [32-38], wgpu-dx12 494 [408-799], egui-glow 304 [213-307], slint-winit-gl 207 [197-344].

### Reproduce

```powershell
cd blobi-rs\bench\ui-stacks
cargo build --release
.\verify.ps1 -Exe target\release\ui-d2d.exe -ExeArgs '--hybrid' -Out $env:TEMP\hybrid
.\run-all.ps1 -Runs 3                      # keep the monitor awake for 165 Hz pacing
python summarise.py
..\measure.ps1 -ExePath C:\path\to\app.exe # any app, child processes included
```

Raw runs are in `blobi-rs/bench/ui-stacks/results/runs.jsonl` (git-ignored).

## Full tables

Median [min-max].

### Memory: Idle closed, 15 s after a fresh start (MB)

| Candidate | Working set | Private working set | Private bytes | Peak working set | Threads | Runs |
|---|---|---|---|---|---|---|
| d2d-hw | 37.7 [37.5-37.9] | 12.3 [12.1-12.5] | 53.9 [53.3-54.7] | 37.8 [37.7-38.0] | 24 [23-25] | 4 |
| d2d-hw-hybrid | 12.5 [12.4-12.5] | 2.9 [2.8-2.9] | 5.2 [5.1-5.4] | 12.6 [12.5-12.6] | 8 [8-9] | 4 |
| d2d-warp | 15.6 [15.4-15.8] | 3.0 [2.5-3.2] | 6.1 [5.6-6.4] | 15.7 [15.5-15.8] | 13 [10-14] | 4 |
| d2d-warp-hybrid | 12.6 [12.4-12.7] | 3.0 [2.8-3.1] | 5.5 [5.3-5.6] | 12.7 [12.6-12.7] | 9 [9-9] | 4 |
| d2d-soft | 12.5 [12.3-12.5] | 2.9 [2.6-2.9] | 5.3 [5.2-5.5] | 12.6 [12.5-12.6] | 9 [8-9] | 4 |
| d2d-hw-slim | 36.6 [36.6-36.7] | 11.4 [11.3-11.5] | 53.0 [52.1-53.5] | 36.6 [36.6-36.7] | 13 [13-14] | 4 |
| tinyskia | 6.6 [6.5-6.6] | 0.9 [0.8-0.9] | 1.5 [1.4-1.5] | 6.6 [6.5-6.6] | 4 [3-4] | 4 |
| slint-sw-ulw | 12.1 [12.1-12.1] | 2.8 [2.7-2.8] | 3.5 [3.5-3.5] | 12.1 [12.1-12.1] | 4 [3-4] | 3 |
| slint-winit-sw | 14.5 [14.5-14.5] | 3.3 [3.3-3.4] | 4.2 [4.2-4.4] | 14.5 [14.5-14.5] | 8 [7-8] | 3 |
| wgpu-dx12 | 93.2 [91.5-93.3] | 58.2 [54.8-58.3] | 142.0 [140.7-142.6] | 105.3 [104.8-105.6] | 17 [17-17] | 4 |
| egui-glow | 61.2 [61.1-61.2] | 36.7 [36.6-36.7] | 67.5 [67.4-67.7] | 62.2 [62.0-62.2] | 13 [13-13] | 3 |
| slint-winit-gl | 59.9 [59.8-60.0] | 33.8 [33.8-33.8] | 62.8 [62.8-62.9] | 61.0 [60.6-61.6] | 13 [12-13] | 3 |

### Memory: During continuous open/close animation (MB)

| Candidate | Working set | Private working set | Private bytes | Peak working set | Threads | Runs |
|---|---|---|---|---|---|---|
| d2d-hw | 42.8 [42.6-43.1] | 16.6 [16.4-16.8] | 59.4 [59.0-60.2] | 42.9 [42.7-43.1] | 26 [25-27] | 4 |
| d2d-hw-hybrid | 46.4 [45.8-46.6] | 18.4 [17.8-18.6] | 62.8 [62.3-63.6] | 46.5 [45.8-47.2] | 30 [29-31] | 4 |
| d2d-warp | 25.4 [25.1-30.4] | 12.0 [11.7-17.0] | 16.0 [14.9-22.9] | 25.5 [25.4-31.1] | 14 [13-17] | 4 |
| d2d-warp-hybrid | 21.2 [21.0-21.3] | 7.5 [7.3-7.6] | 11.8 [11.7-13.6] | 21.3 [21.1-22.8] | 16 [14-19] | 4 |
| d2d-soft | 20.6 [19.9-20.7] | 7.0 [6.2-7.5] | 11.5 [8.9-12.4] | 21.6 [20.9-22.0] | 16 [10-17] | 4 |
| d2d-hw-slim | 45.1 [44.3-46.0] | 19.0 [16.5-20.0] | 61.8 [60.8-63.3] | 45.2 [44.4-46.4] | 14 [13-15] | 4 |
| tinyskia | 10.5 [10.5-10.6] | 3.2 [2.9-3.3] | 3.8 [3.7-3.9] | 10.6 [10.5-10.7] | 4 [1-4] | 4 |
| slint-sw-ulw | 13.3 [13.2-13.3] | 3.5 [3.4-3.5] | 4.3 [4.2-4.3] | 13.3 [13.2-13.3] | 4 [3-4] | 3 |
| slint-winit-sw | 15.6 [15.6-15.6] | 4.0 [4.0-4.1] | 5.0 [4.9-5.1] | 15.6 [15.6-15.6] | 8 [7-8] | 3 |
| wgpu-dx12 | 101.9 [100.8-102.5] | 66.7 [63.9-67.3] | 150.8 [149.8-151.7] | 105.3 [104.8-105.6] | 17 [16-17] | 4 |
| egui-glow | 75.9 [72.8-76.1] | 51.4 [48.2-51.5] | 84.4 [81.3-84.6] | 76.8 [73.4-77.3] | 13 [13-13] | 3 |
| slint-winit-gl | 73.0 [72.5-73.0] | 46.3 [46.0-46.4] | 77.9 [77.6-79.9] | 73.3 [73.0-73.9] | 13 [12-13] | 3 |

### Memory: Open, static (MB)

| Candidate | Working set | Private working set | Private bytes | Peak working set | Threads | Runs |
|---|---|---|---|---|---|---|
| d2d-hw | 42.9 [42.8-43.3] | 16.7 [16.6-17.1] | 59.6 [59.2-60.4] | 43.0 [42.9-43.3] | 26 [25-27] | 4 |
| d2d-hw-hybrid | 46.8 [46.5-47.1] | 18.8 [18.5-19.1] | 63.4 [62.4-64.0] | 46.9 [46.5-47.2] | 30 [29-31] | 4 |
| d2d-warp | 26.5 [26.3-30.9] | 13.1 [12.9-17.5] | 17.6 [16.6-23.3] | 26.6 [26.6-31.1] | 15 [15-19] | 4 |
| d2d-warp-hybrid | 22.0 [21.4-22.8] | 8.3 [7.7-9.1] | 13.5 [13.2-13.7] | 22.1 [21.5-22.9] | 16 [14-19] | 4 |
| d2d-soft | 20.5 [19.5-20.6] | 7.2 [6.3-7.5] | 11.6 [8.6-12.6] | 21.9 [20.9-22.1] | 16 [10-17] | 4 |
| d2d-hw-slim | 45.1 [44.6-46.3] | 19.1 [16.8-20.2] | 61.9 [61.1-63.5] | 45.2 [44.7-46.4] | 13 [13-14] | 4 |
| tinyskia | 10.7 [10.6-10.7] | 3.3 [3.1-3.3] | 3.9 [3.8-3.9] | 10.7 [10.6-10.7] | 4 [1-4] | 4 |
| slint-sw-ulw | 13.3 [13.2-13.3] | 3.5 [3.4-3.5] | 4.3 [4.2-4.3] | 13.3 [13.2-13.3] | 4 [3-4] | 3 |
| slint-winit-sw | 15.6 [15.6-15.6] | 4.1 [4.0-4.1] | 5.0 [4.9-5.1] | 15.6 [15.6-15.6] | 8 [7-8] | 3 |
| wgpu-dx12 | 101.7 [93.3-102.5] | 65.6 [58.1-67.3] | 150.8 [141.7-151.7] | 105.3 [104.8-105.6] | 17 [13-17] | 4 |
| egui-glow | 76.2 [76.1-77.0] | 51.6 [51.6-52.4] | 84.9 [84.7-85.6] | 77.3 [76.8-78.5] | 13 [13-13] | 3 |
| slint-winit-gl | 73.2 [72.3-73.5] | 46.6 [45.8-46.8] | 78.4 [77.7-80.0] | 73.6 [73.4-73.9] | 13 [12-13] | 3 |

### Memory: Closed again, about 16 s after use (MB)

| Candidate | Working set | Private working set | Private bytes | Peak working set | Threads | Runs |
|---|---|---|---|---|---|---|
| d2d-hw | 43.0 [42.9-43.4] | 16.8 [16.7-17.1] | 59.6 [59.3-60.6] | 43.0 [43.0-43.4] | 27 [25-28] | 4 |
| d2d-hw-hybrid | 22.1 [22.0-22.2] | 6.4 [6.3-6.6] | 13.2 [12.7-13.4] | 47.0 [46.5-47.2] | 12 [11-12] | 4 |
| d2d-warp | 26.3 [26.2-30.7] | 12.9 [12.8-17.3] | 16.9 [16.5-22.2] | 26.6 [26.6-31.1] | 16 [15-19] | 4 |
| d2d-warp-hybrid | 16.2 [16.0-16.9] | 5.2 [4.9-5.8] | 8.4 [8.2-9.1] | 22.1 [21.5-22.9] | 17 [14-19] | 4 |
| d2d-soft | 16.3 [15.4-16.5] | 5.7 [4.9-6.0] | 8.9 [7.2-9.2] | 21.9 [20.9-22.1] | 17 [10-17] | 4 |
| d2d-hw-slim | 45.5 [44.9-45.6] | 19.5 [17.1-19.6] | 62.2 [61.3-62.8] | 46.0 [45.5-46.5] | 14 [13-15] | 4 |
| tinyskia | 7.9 [7.9-8.0] | 1.9 [1.7-1.9] | 2.5 [2.4-2.5] | 10.7 [10.6-10.7] | 1 [1-1] | 4 |
| slint-sw-ulw | 13.2 [13.1-13.2] | 3.3 [3.3-3.4] | 4.1 [4.1-4.2] | 13.3 [13.2-13.3] | 1 [1-3] | 3 |
| slint-winit-sw | 15.5 [15.4-15.5] | 3.9 [3.8-3.9] | 4.8 [4.7-4.9] | 15.6 [15.6-15.6] | 5 [5-5] | 3 |
| wgpu-dx12 | 101.7 [23.4-102.5] | 65.6 [6.9-67.3] | 150.7 [141.7-151.6] | 105.3 [104.8-105.6] | 16 [12-16] | 4 |
| egui-glow | 76.1 [76.1-77.0] | 51.6 [51.5-52.4] | 84.8 [84.6-85.7] | 77.3 [76.8-78.5] | 10 [10-12] | 3 |
| slint-winit-gl | 73.1 [72.3-73.2] | 46.5 [45.8-46.7] | 78.1 [77.7-80.0] | 73.6 [73.4-73.9] | 12 [11-12] | 3 |

### CPU, percent of one core; then the background load it was measured under, same unit

| Candidate | Idle closed, 30 s | Animating, 10 s | Open static, 4 s | Closed again, 4 s |
|---|---|---|---|---|
| d2d-hw | 0.15 (n=1) *; load 1187-1187 | 5.44 (n=1); load 127-127 | 0.18 (n=1) *; load 1146-1146 | 0.13 (n=1) *; load 867-867 |
| d2d-hw-hybrid | 0.08 (n=1) *; load 615-615 | 7.14 [6.81-18.31] *; load 120-826 | 0.15 (n=1) *; load 1255-1255 | 0.10 (n=1) *; load 1157-1157 |
| d2d-warp | 0.08 (n=1) *; load 571-571 | 7.06 (n=1); load 130-130 | 0.20 (n=1) *; load 738-738 | 0.07 (n=1); load 228-228 |
| d2d-warp-hybrid | 0.08 (n=1) *; load 678-678 | 8.01 [7.85-8.18]; load 254-277 | 0.21 (n=1) *; load 929-929 | 0.09 (n=1) *; load 1200-1200 |
| d2d-soft | 0.09 (n=1) *; load 821-821 | 13.21 [11.13-17.53] *; load 90-1183 | 0.29 (n=1) *; load 1198-1198 | 0.07 (n=1) *; load 1200-1200 |
| d2d-hw-slim | 0.11 (n=1) *; load 696-696 | 2.85 (n=1); load 243-243 | 0.14 (n=1) *; load 382-382 | 0.11 (n=1) *; load 647-647 |
| tinyskia | 0.02 (n=1) *; load 428-428 | 4.70 (n=1); load 110-110 | 0.18 (n=1) *; load 1015-1015 | 0.02 (n=1) *; load 1207-1207 |
| slint-sw-ulw | not measured | 5.24 [4.81-5.68] *; load 542-825 | not measured | not measured |
| slint-winit-sw | not measured | 11.38 (n=1) *; load 386-386 | not measured | not measured |
| wgpu-dx12 | 0.18 (n=1) *; load 796-796 | 3.16 (n=1); load 138-138 | 0.18 (n=1) *; load 535-535 | 0.13 (n=1) *; load 198-198 |
| egui-glow | not measured | not measured | not measured | not measured |
| slint-winit-gl | not measured | not measured | not measured | not measured |

### Frame pacing while animating, ms

| Candidate | DWM rate | Runs | Background load, % | fps | p50 | p95 | p99 | max | Later than 1.5 refreshes, % |
|---|---|---|---|---|---|---|---|---|---|
| d2d-hw | 60 Hz | 1 | 127 (n=1) | 56.1 (n=1) | 15.88 (n=1) | 30.91 (n=1) | 34.19 (n=1) | 43.6 (n=1) | 10.84 (n=1) |
| d2d-hw-hybrid * | 60 Hz | 2 | 406 [120-693] | 59.8 [59.6-60.1] | 15.72 [15.68-15.75] | 30.91 [30.83-30.99] | 32.00 [31.86-32.14] | 41.2 [39.9-42.6] | 8.62 [8.62-8.63] |
| d2d-warp | 60 Hz | 1 | 130 (n=1) | 57.8 (n=1) | 15.65 (n=1) | 31.97 (n=1) | 94.57 (n=1) | 122.7 (n=1) | 10.25 (n=1) |
| d2d-warp-hybrid | 60 Hz | 2 | 265 [254-277] | 59.4 [58.4-60.5] | 15.80 [15.78-15.82] | 31.54 [31.32-31.76] | 70.85 [63.12-78.58] | 87.8 [79.9-95.8] | 11.12 [9.57-12.68] |
| d2d-soft * | 60 Hz | 2 | 278 [90-466] | 58.0 [56.1-59.9] | 15.69 [15.65-15.73] | 30.76 [30.67-30.84] | 38.18 [31.64-44.73] | 58.6 [32.2-85.1] | 9.04 [6.81-11.26] |
| d2d-hw-slim | 60 Hz | 1 | 243 (n=1) | 59.4 (n=1) | 15.92 (n=1) | 30.89 (n=1) | 31.48 (n=1) | 32.2 (n=1) | 8.04 (n=1) |
| tinyskia | 60 Hz | 1 | 110 (n=1) | 57.2 (n=1) | 15.72 (n=1) | 30.64 (n=1) | 31.49 (n=1) | 46.7 (n=1) | 7.00 (n=1) |
| slint-sw-ulw * | 60 Hz | 2 | 684 [542-825] | 59.3 [58.5-60.0] | 15.66 [15.55-15.76] | 30.36 [30.33-30.39] | 31.25 [31.22-31.28] | 37.6 [31.5-43.6] | 7.80 [7.45-8.16] |
| slint-winit-sw * | 60 Hz | 1 | 386 (n=1) | 144.5 (n=1) | 6.10 (n=1) | 7.02 (n=1) | 9.36 (n=1) | 346.0 (n=1) | 0.54 (n=1) |
| wgpu-dx12 | 60 Hz | 1 | 138 (n=1) | 56.7 (n=1) | 15.71 (n=1) | 31.18 (n=1) | 32.10 (n=1) | 32.3 (n=1) | 13.01 (n=1) |

### CPU-side work per animated frame, ms (the budget at 165 Hz is 6.06)

| Candidate | What is timed | p50 | p99 |
|---|---|---|---|
| d2d-hw | draw calls only | 0.21 (n=1) | 0.59 (n=1) |
| d2d-hw-hybrid * | draw calls only | 0.35 [0.23-0.41] | 5.71 [0.74-7.94] |
| d2d-warp | draw calls only | 0.40 (n=1) | 78.21 (n=1) |
| d2d-warp-hybrid | draw calls only | 0.67 [0.61-0.73] | 55.30 [47.70-62.91] |
| d2d-soft * | draw + UpdateLayeredWindow | 1.44 [1.24-1.65] | 15.83 [2.56-29.10] |
| d2d-hw-slim | draw calls only | 0.32 (n=1) | 0.65 (n=1) |
| tinyskia | draw + UpdateLayeredWindow | 0.81 (n=1) | 1.91 (n=1) |
| slint-sw-ulw * | draw + UpdateLayeredWindow | 0.77 [0.73-0.81] | 2.25 [2.25-2.26] |
| slint-winit-sw * | draw calls only | not measured | not measured |
| wgpu-dx12 | draw calls only | not measured | not measured |
| egui-glow * | draw calls only | not measured | not measured |
| slint-winit-gl * | draw calls only | not measured | not measured |

### Startup and size

| Candidate | Process start to first frame, ms | Exe, MB |
|---|---|---|
| d2d-hw | 160 (n=1) | 0.22 |
| d2d-hw-hybrid | 16 (n=1) | 0.22 |
| d2d-warp | 26 (n=1) | 0.22 |
| d2d-warp-hybrid | 18 [16-20] | 0.22 |
| d2d-soft | 25 (n=1) | 0.22 |
| d2d-hw-slim | 166 (n=1) | 0.22 |
| tinyskia | 12 [12-12] | 2.16 |
| slint-sw-ulw | 31 (n=1) | 9.19 |
| slint-winit-sw * | 32 (n=1) | 9.19 |
| wgpu-dx12 | 409 [408-410] | 5.93 |
| egui-glow * | not measured | 4.30 |
| slint-winit-gl * | not measured | 9.19 |

### Open latency from rest: trigger to the first grown frame, ms

| Candidate | Runs | First open | Later opens | Device creation | Device release |
|---|---|---|---|---|---|
| d2d-hw * | 1 | 0.8 (n=1) | 0.4 [0.3-0.4] | 380.4 (n=1) | not measured |
| d2d-hw-hybrid * | 3 | 171.7 [165.5-202.1] | 163.1 [141.6-352.9] | 148.1 [120.9-334.4] | 17.3 [15.6-36.3] |
| d2d-warp * | 1 | 0.3 (n=1) | 0.4 [0.3-0.4] | 7.5 (n=1) | not measured |
| d2d-warp-hybrid * | 3 | 16.2 [16.0-42.7] | 16.2 [15.6-31.5] | 3.4 [2.5-7.5] | 1.2 [1.0-1.9] |
| d2d-soft * | 1 | 15.6 (n=1) | 20.1 [15.9-31.4] | not measured | not measured |
| d2d-hw-slim | 1 | 0.4 (n=1) | 0.5 [0.4-0.7] | 158.9 (n=1) | not measured |
| tinyskia * | 1 | 15.4 (n=1) | 16.4 [11.7-16.6] | not measured | not measured |
| slint-sw-ulw * | 1 | 16.3 (n=1) | 23.1 [15.3-31.5] | not measured | not measured |
| slint-winit-sw * | 1 | 6.5 (n=1) | 6.4 [6.0-7.0] | not measured | not measured |
| wgpu-dx12 * | 1 | 0.7 (n=1) | 1.0 [0.6-1.2] | not measured | not measured |
