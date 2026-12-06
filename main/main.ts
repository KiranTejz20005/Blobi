import path from 'path'
import { app, BrowserWindow, ipcMain, screen } from 'electron'
import serve from 'electron-serve'
import { startSmtc, stopSmtc } from './smtc'
import { registerIpc } from './ipc'
import { stopMediaIpc } from './ipc/media'
import { stopPrivacyIpc } from './ipc/privacy'
import { stopUsageIpc } from './ipc/usage'
import { stopRunner } from './ipc/runner'
import { stopScreenTime } from './ipc/screentime'
import { stopNetworkIpc } from './ipc/network'
import { stopVolumeIpc } from './ipc/volume'
import { stopActivityIpc } from './ipc/activity'
import { startScreenshotWatch, stopScreenshotWatch } from './ipc/screenshots'
import { notchWindows, setupNotchWindows } from './display'
import { applyContentProtection } from './ipc/system'
import { startUpdater } from './updater'
import { checkAndApplyFullscreenState, isTucked, shouldReserveWindowChrome, stopFullscreenWatch } from './fullscreen'
import { applyNotchVisibility, isNotchHidden, setNotchHidden, toggleNotchHidden } from './notchVisibility'
import { applyShortcut, stopShortcut } from './shortcut'
import { createTray, destroyTray } from './tray'
import { applyTextScale, startTextScale, stopTextScale } from './textScale'
import { registerSettingsWindowIpc } from './settingsWindow'
import { registerCompanionIpc } from './companionWindow'
import { desktopLicenseService } from './license'
import { startNamedPipeServer, stopNamedPipeServer } from './services/namedPipeServer'
import { startPhoneRemoteServer, stopPhoneRemoteServer, broadcastAgentsToPhones } from './services/phoneRemoteServer'
import {
  applyAgentEvent,
  applyCursorEvent,
  resolvePendingAgent,
  getAgentSessionsSnapshot,
  onAgentBroadcast,
  sendAgentMessage,
  getSessionTranscript,
} from './ipc/agents'

const isProd = process.env.NODE_ENV === 'production'

/** Tall enough for the tallest view and its dock at the largest text size. */
const STRIP_HEIGHT = 640

if (isProd) {
  serve({ directory: 'app' })
}

// Memory trims, set before Electron is ready. Each window is its own renderer,
// so the V8 heap is capped per process and idle Chromium services are left off.
app.commandLine.appendSwitch('js-flags', '--max-old-space-size=160 --max-semi-space-size=4 --optimize-for-size')
app.commandLine.appendSwitch(
  'disable-features',
  'SpareRendererForSitePerProcess,OptimizationHints,MediaRouter,Translate,AutofillServerCommunication,CalculateNativeWinOcclusion',
)
app.commandLine.appendSwitch('disable-background-networking')
app.commandLine.appendSwitch('disable-component-update')
app.commandLine.appendSwitch('no-pings')

const gotTheLock = app.requestSingleInstanceLock()
if (!gotTheLock) {
  app.quit()
}

// The notch, and the rail beside it while open: every rectangle that takes
// clicks, per window (keyed by webContents id), as its renderer reports them.
type Rect = { x: number; y: number; width: number; height: number }
const notchBounds = new Map<number, Rect[]>()

/** One notch strip across the top of a display. */
const createNotchWindow = (bounds: Rect) => {
  const window = new BrowserWindow({
    ...bounds,
    // The fullscreen watcher (fullscreen.ts) knows its own window by this title.
    title: 'Blobi',
    transparent: true,
    hasShadow: false,
    frame: false,
    resizable: false,
    movable: false,
    fullscreenable: false,
    skipTaskbar: true,
    // A tool window: Windows never lists these on the taskbar or in Alt+Tab,
    // even after it takes focus (plain skipTaskbar can be lost then).
    type: 'toolbar',
    alwaysOnTop: true,
    webPreferences: {
      preload: path.join(import.meta.dirname, 'preload.js'),
      // Stated rather than left to defaults: the page can't reach Node, and the
      // preload is the only bridge to the main process.
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
      spellcheck: false,
    },
  })

  // The notch only ever shows its own pages. Anything that tries to leave them
  // (a link, a form, a window.open) is refused here, not opened in the notch.
  window.webContents.on('will-navigate', (event) => event.preventDefault())
  window.webContents.setWindowOpenHandler(() => ({ action: 'deny' }))

  window.setAlwaysOnTop(true, 'screen-saver')
  window.setVisibleOnAllWorkspaces(true)

  window.setIgnoreMouseEvents(true, { forward: true })
  // A notch made later (a display plugged in) honours Hide in screenshots too.
  applyContentProtection()

  // The strip spans the whole screen width, so it must never take clicks for
  // anything but the notch itself. The renderer reports the notch's bounds and
  // the cursor is polled against them: setIgnoreMouseEvents(false) would hand
  // the entire strip clicks, swallowing anything the user aimed at underneath.
  const contentsId = window.webContents.id
  let interactive = false
  let lastCursor = ''

  const applyCursorHitTest = () => {
    if (window.isDestroyed() || !window.isVisible()) return

    const { x, y } = screen.getCursorScreenPoint()
    const windowBounds = window.getBounds()
    // The page's coordinates are zoomed by the text size; the screen's are not.
    const zoom = window.webContents.getZoomFactor()
    const pageX = (x - windowBounds.x) / zoom
    const pageY = (y - windowBounds.y) / zoom

    const inside = (notchBounds.get(contentsId) ?? []).some(
      (r) => pageX >= r.x && pageX <= r.x + r.width && pageY >= r.y && pageY <= r.y + r.height,
    )

    // Where the pointer is, relative to the strip, whenever it moves: the
    // notch decides whether a pointer that left it has really gone. DOM events
    // cannot tell it, since the window stops taking the mouse past the edge.
    const at = `${pageX},${pageY}`
    if (at !== lastCursor) {
      lastCursor = at
      window.webContents.send('notch:cursor', { x: pageX, y: pageY })
    }

    if (inside === interactive) return
    interactive = inside
    window.setIgnoreMouseEvents(!inside, { forward: true })
  }

  // 60ms is under the threshold where a click feels like it missed, and cheap
  // enough to leave running.
  const hitTestTimer = setInterval(applyCursorHitTest, 60)
  window.webContents.on('did-finish-load', applyTextScale)
  window.on('closed', () => {
    clearInterval(hitTestTimer)
    notchBounds.delete(contentsId)
  })

  if (isProd) {
    void window.loadURL('app://./home')
  } else {
    const port = process.argv.slice(2).find((arg) => /^\d+$/.test(arg)) || '8888'
    void window.loadURL(`http://localhost:${port}/home`)
  }

  return window
}

app.whenReady().then(() => {
  if (!gotTheLock) return

  app.on('second-instance', () => {
    for (const [, window] of notchWindows()) {
      if (!window.isDestroyed()) {
        window.show()
      }
    }
  })

  if (process.platform === 'win32') {
    app.setAppUserModelId('com.devezio.desknotch')
  }

  ipcMain.on('notch:bounds', (event, bounds: Rect[] | Rect) => {
    notchBounds.set(event.sender.id, Array.isArray(bounds) ? bounds : [bounds])
  })

  // Only take keyboard focus when the notch is pinned open, so merely hovering
  // it does not steal focus from whatever the user was typing in.
  ipcMain.on('notch:pinned', (event, isPinned: boolean) => {
    const window = BrowserWindow.fromWebContents(event.sender)
    if (!window || window.isDestroyed()) return
    if (isPinned) window.focus()
    else window.blur()
    // Focus can put a window back on the taskbar; keep it off.
    window.setSkipTaskbar(true)
  })

  // Opened from the keyboard: it has to take focus for Tab and Esc to reach it,
  // and hand it back on closing.
  ipcMain.on('notch:keyboard', (event, open: boolean) => {
    const window = BrowserWindow.fromWebContents(event.sender)
    if (!window || window.isDestroyed()) return
    if (open) window.focus()
    else window.blur()
    window.setSkipTaskbar(true)
  })

  // A notch that just loaded asks whether it starts tucked behind a browser.
  ipcMain.handle('notch:tucked', (event) => isTucked(BrowserWindow.fromWebContents(event.sender)?.id ?? -1))
  ipcMain.handle('notch:reserve-chrome', (event) => shouldReserveWindowChrome(BrowserWindow.fromWebContents(event.sender)?.id ?? -1))

  ipcMain.handle('notch:get-hidden', () => isNotchHidden())
  ipcMain.handle('notch:set-hidden', (_event, hidden: unknown) => {
    if (typeof hidden === 'boolean') setNotchHidden(hidden)
    return isNotchHidden()
  })
  ipcMain.handle('notch:toggle-hidden', () => toggleNotchHidden())

  ipcMain.on('notch:playback_session', (_event, session: any) => {
    for (const window of BrowserWindow.getAllWindows()) window.webContents.send('notch:playback_session', session)
  })

  // Handlers first, so a window created later (another display, or 'All')
  // finds them ready.
  registerIpc()
  registerSettingsWindowIpc(process.argv.slice(2).find((arg) => /^\d+$/.test(arg)) || '8888')
  registerCompanionIpc()
  void desktopLicenseService.initialize()
  startUpdater()
  startSmtc()
  startScreenshotWatch()
  void startPhoneRemoteServer({
    resolvePendingAgent,
    getAgentSessionsSnapshot,
    sendAgentMessage,
    getTranscript: getSessionTranscript,
  })
  onAgentBroadcast(() => {
    broadcastAgentsToPhones()
  })
  startNamedPipeServer({
    applyAgentEvent,
    applyCursorEvent,
    resolvePendingAgent,
    getAgentSessionsSnapshot,
  })
  setupNotchWindows(createNotchWindow, STRIP_HEIGHT)
  createTray()
  applyNotchVisibility()
  applyShortcut()
  startTextScale()
  screen.on('display-metrics-changed', applyTextScale)
  // Its PowerShell compiles C# on start; let the notch paint first.
  setTimeout(checkAndApplyFullscreenState, 2000)
})

app.on('window-all-closed', () => {
  desktopLicenseService.dispose()
  stopSmtc()
  stopMediaIpc()
  stopPrivacyIpc()
  stopUsageIpc()
  stopRunner()
  stopScreenTime()
  stopNetworkIpc()
  stopVolumeIpc()
  stopActivityIpc()
  stopScreenshotWatch()
  stopFullscreenWatch()
  stopShortcut()
  destroyTray()
  stopNamedPipeServer()
  stopPhoneRemoteServer()
  stopTextScale()
  app.quit()
})
