import path from 'path'
import { BrowserWindow, ipcMain, screen } from 'electron'

const isProd = process.env.NODE_ENV === 'production'
let companionWindow: BrowserWindow | null = null

export function getCompanionWindow(): BrowserWindow | null {
  return companionWindow && !companionWindow.isDestroyed() ? companionWindow : null
}

export function openCompanionWindow(port?: string) {
  if (companionWindow && !companionWindow.isDestroyed()) {
    companionWindow.show()
    return companionWindow
  }

  const primaryDisplay = screen.getPrimaryDisplay()
  const { width, height } = primaryDisplay.workAreaSize

  // Place initially on bottom right of screen with 40px margin
  const winX = Math.round(width - 180)
  const winY = Math.round(height - 180)

  companionWindow = new BrowserWindow({
    width: 150,
    height: 150,
    x: winX,
    y: winY,
    transparent: true,
    frame: false,
    alwaysOnTop: true,
    resizable: false,
    skipTaskbar: true,
    hasShadow: false,
    focusable: false,
    backgroundColor: '#00000000',
    webPreferences: {
      preload: path.join(import.meta.dirname, 'preload.js'),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
    },
  })

  companionWindow.setAlwaysOnTop(true, 'screen-saver')
  companionWindow.setVisibleOnAllWorkspaces(true, { visibleOnFullScreen: true })

  companionWindow.webContents.on('will-navigate', (event) => event.preventDefault())
  companionWindow.webContents.setWindowOpenHandler(() => ({ action: 'deny' }))

  companionWindow.once('ready-to-show', () => {
    if (companionWindow && !companionWindow.isDestroyed()) {
      companionWindow.show()
    }
  })

  companionWindow.on('closed', () => {
    companionWindow = null
  })

  if (isProd) {
    void companionWindow.loadURL('app://./desktop-companion')
  } else {
    const devPort = port || process.argv[2] || '8888'
    void companionWindow.loadURL(`http://localhost:${devPort}/desktop-companion`)
  }

  return companionWindow
}

export function closeCompanionWindow() {
  if (companionWindow && !companionWindow.isDestroyed()) {
    companionWindow.close()
    companionWindow = null
  }
}

export function registerCompanionIpc() {
  ipcMain.handle('companion:is-desktop', () => {
    return Boolean(companionWindow && !companionWindow.isDestroyed())
  })

  ipcMain.handle('companion:toggle-desktop', (_event, port?: string) => {
    if (companionWindow && !companionWindow.isDestroyed()) {
      closeCompanionWindow()
      return false
    } else {
      openCompanionWindow(port)
      return true
    }
  })

  ipcMain.handle('companion:fly-home', () => {
    closeCompanionWindow()
    // Broadcast to main windows that companion has returned home
    for (const win of BrowserWindow.getAllWindows()) {
      if (!win.isDestroyed()) {
        win.webContents.send('companion:returned-home')
      }
    }
    return true
  })

  ipcMain.on('companion:set-ignore-mouse-events', (_event, ignore: boolean, forward = true) => {
    if (companionWindow && !companionWindow.isDestroyed()) {
      companionWindow.setIgnoreMouseEvents(ignore, { forward })
    }
  })
}
