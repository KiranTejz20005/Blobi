# Architecture of the native app

For engineers who will work on Blobi's native Windows app. It is one process, written in Rust, with no Electron, Node, Chromium or WebView. The UI looks and behaves like the Electron app's.

Building needs Rust and the Visual C++ build tools:

```powershell
cargo build --release -p blobi-app -p blobi-hook    # target\release\Blobi.exe, blobi-hook.exe
cargo test --workspace
.\installer\build.ps1                                # target\dist\Blobi-Setup-<version>.exe
```

A build run directly uses the real settings, starts with Windows if that is switched on, and connects to Claude Code. To try one without touching any of that, give it a folder of its own: `Blobi.exe --sandbox C:\some\folder`.

## Crates

All are in `crates`. Each one only uses those below it.

| Crate | Does | Knows nothing of |
|---|---|---|
| `blobi-app` | The program: windows, input, the message loop, when to draw | what is in a view |
| `blobi-views` | Every surface: notch, widgets, Settings, companions | windows, files, the network |
| `blobi-ui` | The toolkit under the views: layout, text, drawing, motion, state | Blobi |
| `blobi-shell` | What the Electron main process did apart from showing pages: displays, tray, shortcuts, fullscreen, autostart, updates | how anything looks |
| `blobi-services`, `blobi-win`, `blobi-net` | Agents, feeds and GitHub; Windows' own data; the phone server and tunnel | the UI |
| `blobi-core` | The settings store, paths, the table of channels | everything else |
| `blobi-hook` | A small program coding agents call; it passes their events to Blobi | |

`archive/` holds the Electron app, the website, the Android remote and an older Tauri shell (`src-tauri`). Nothing here builds from it. The shell is kept for reading: it no longer builds where it is.

## How the parts talk

The Electron pages called the main process through named channels such as `notes:save`. The native app kept those names and argument lists.

1. A view calls `app.invoke("volume:set", …)` or `app.ask(…, reply)`.
2. `blobi-app/bridge.rs` passes it to `Shell::invoke`.
3. The shell looks the name up in the router and runs the handler on a tokio thread.
4. The answer, or an event from a service, is queued. `post.rs` wakes the UI thread, which hands it to the page.

So a channel can be traced from the old TypeScript to the new Rust by its name.

All windows, pages and drawing are on one UI thread. Services share one tokio runtime. Anything that may block (file dialogs, COM, WMI) has a thread of its own.

## The toolkit

The original is written in React with Tailwind classes. To get the same pixels, `blobi-ui` reads the same class strings: `tools/generate.mjs` takes the compiled stylesheet and writes a Rust table of what each class means. A ported component is close to a line-by-line translation; [porting-guide.md](porting-guide.md) has the pairs.

| Part | How |
|---|---|
| Layout | `taffy`, for flexbox and grid |
| Shapes, shadows, blur | Direct2D |
| Text | DirectWrite |
| State | hooks on `Cx`: `state`, `effect`, `store`, `on`, … |
| Motion | springs solved exactly from the time passed, so they look the same at any refresh rate and after a dropped frame |

`Page` runs one window's views. It builds again only when state changed, and `Page::step` says when it next needs a frame, if at all.

After a class is used that the table does not have, run the generator again.

### Why Direct2D

[benchmark-ui-stacks.md](benchmark-ui-stacks.md) has the measurements. tiny-skia needed the least memory, but Direct2D and DirectWrite give the text and effects Chrome draws on Windows. Its cost is the graphics driver, which is what the next section avoids.

## Drawing and memory

- **Closed**, the notch is drawn in software, on a surface that covers only the middle 720 pixels of the screen's top unless something reaches further (`REACH` in `win.rs`). Handing over a surface as wide as the screen took longer than drawing the bar.
- **About 1.5 seconds after starting**, a thread makes the graphics device, and one practice frame is drawn on it, so that the first opening does not wait for either. Whatever is large is drawn on it; until it is ready, in software.
- **12 seconds after** nothing large is on show, the device gives back what memory it can, but is kept. Letters, paths and pictures are kept too. The app then hands unused memory pages back to Windows, once.
- **Nothing moves**: the UI thread sleeps in `MsgWaitForMultipleObjectsEx`. There is no frame loop.
- **Something moves**: each window has two frames under way, and waits for the signal that one has reached the screen. Waiting uses that signal up, so the loop tells the window which one came (`Win::came`); asking again would wait for ever. Things are shown at times one refresh apart, not at the time the thread happened to wake (`steady` in `win.rs`).
- **Layout** starts from the boxes of the last one. A box that is the same as before, with everything in it, keeps its result (`Arena::recall` in `blobi-ui/ui/layout.rs`), so a notch that changes size does not lay out all its widgets in every frame. In tests, each of these layouts is compared with one made from nothing.
- **What is scrolled out of view is not drawn**, layers of their own included.
- **What goes round for ever**, such as a spinner, is drawn at about 60 frames a second or fewer, whatever the display does. A film's next picture, and text that wants to be drawn sharp after moving, wait for that frame.
- **The glow while music plays** is a smaller copy of Electron's video (`blobi-app/assets/glow.mp4`), read in software on a thread of its own.
- **An event after a rest** first brings the page's clock up to date (`Win::rouse`). Otherwise what it sets off would count from the last frame and be over at once.
- **The display is off**: nothing is drawn.

The software and graphics paths run the same drawing code (`blobi-app/stage.rs`, `blobi-ui/gfx`).

## Windows

Each notch and companion is two windows. The one you see lets every click through. An invisible one under it covers just the parts that take clicks, and is moved as the shape changes. Clicks beside the notch reach whatever is below without Blobi being asked.

A window procedure only writes down what happened. The app looks at it afterwards, so no code runs inside another call (`hwnd.rs`).

| Need | Where |
|---|---|
| Displays, scaling, sleep, sign-out | `blobi-shell/window.rs`, `display.rs` |
| Fullscreen and browser windows in front | `foreground.rs`: two event hooks, no polling |
| Which notches show | `notch.rs`: one state machine |
| Tray, shortcuts, autostart, one instance | `tray.rs`, `hotkeys.rs`, `autostart.rs`, `instance.rs` |
| Updates | `updater.rs`: only installs what is signed with Blobi's key |

## Data

Files and formats are the Electron app's, in `%APPDATA%\Blobi`, so an upgrade keeps everything.

- Writes go to a temporary file, are flushed to disk, and then replace the old one.
- A file that cannot be read is copied aside (`….corrupt-<time>.json`) before a new one is written.
- The GitHub token is encrypted with the Windows account and is not part of the settings object.

## When something goes wrong

- A fault writes `crash.log` and Windows starts Blobi again, unless it had only just started (`crash.rs`). Release builds stop at the first panic; unwinding made the program 7 MB larger.
- A lost graphics device or failed drawing falls back to software and tries again half a second later.

## `unsafe`

It is only used to call Windows. Most of it is in `blobi-app`, `blobi-ui/gfx`, `blobi-shell` and `blobi-win`. `blobi-services` needs it for encryption, and `blobi-views` for the way Windows writes dates and time zones.

## Command line

| Option | Does |
|---|---|
| `--quit` | Ends the Blobi that is running. Exit code 1 if it would not |
| `--unhook` | Takes Blobi's hooks out of Claude Code and Cursor. For the uninstaller |
| `--sandbox FOLDER` | Keeps settings in `FOLDER`. Leaves out shortcuts, tray, updates, agent hooks and the phone server |
| `--script FILE` | With `--sandbox`: works the app from a file. Commands are listed in `blobi-app/src/script.rs` |

## Tests

| What | How |
|---|---|
| Units and views | `cargo test --workspace`. A view is tested on a `Desk`: a page without a window, where a test can press, type and read |
| The shell in a sandbox | `crates/blobi-shell/tests/sandbox.rs` |
| Looks | `cargo run -p blobi-views --example parity -- NAME…` compares a view with its picture in `parity/ref`, which came from the React app |
| The real windows | `Blobi.exe --sandbox … --script …` |
| Memory and CPU | `bench/measure.ps1`, which counts child processes too |

To take new reference pictures after a change to the React UI, export it and run `parity/capture.mjs`.
