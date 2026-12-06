import path from 'path'
import { BrowserWindow, ipcMain } from 'electron'

const isProd = process.env.NODE_ENV === 'production'
let settingsWindow: BrowserWindow | null = null

export function getSettingsWindow(): BrowserWindow | null {
  return settingsWindow && !settingsWindow.isDestroyed() ? settingsWindow : null
}

export function openSettingsWindow(port?: string) {
  if (settingsWindow && !settingsWindow.isDestroyed()) {
    if (settingsWindow.isMinimized()) settingsWindow.restore()
    settingsWindow.show()
    settingsWindow.focus()
    return settingsWindow
  }

  settingsWindow = new BrowserWindow({
    width: 940,
    height: 700,
    minWidth: 760,
    minHeight: 560,
    center: true,
    title: 'Blobi Settings',
    backgroundColor: '#0c0c0e',
    show: false,
    autoHideMenuBar: true,
    titleBarStyle: 'hidden',
    titleBarOverlay: process.platform === 'win32' ? {
      color: '#0c0c0e',
      symbolColor: '#e5e5ea',
      height: 38,
    } : undefined,
    webPreferences: {
      preload: path.join(import.meta.dirname, 'preload.js'),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
      spellcheck: false,
    },
  })

  settingsWindow.webContents.on('will-navigate', (event) => event.preventDefault())
  settingsWindow.webContents.setWindowOpenHandler(() => ({ action: 'deny' }))

  settingsWindow.once('ready-to-show', () => {
    if (settingsWindow && !settingsWindow.isDestroyed()) {
      settingsWindow.show()
      settingsWindow.focus()
    }
  })

  settingsWindow.on('closed', () => {
    settingsWindow = null
  })

  if (isProd) {
    void settingsWindow.loadURL('app://./settings')
  } else {
    const devPort = port || process.argv[2] || '8888'
    void settingsWindow.loadURL(`http://localhost:${devPort}/settings`)
  }

  return settingsWindow
}

export function registerSettingsWindowIpc(port?: string) {
  ipcMain.handle('settings:open', () => {
    openSettingsWindow(port)
    return true
  })

  ipcMain.handle('settings:close', () => {
    if (settingsWindow && !settingsWindow.isDestroyed()) {
      settingsWindow.close()
    }
    return true
  })
}
