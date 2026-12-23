import path from 'path'
import { BrowserWindow, ipcMain, screen } from 'electron'
import {
  getAllCompanions,
  getCompanion,
  createCompanion,
  updateCompanion,
  deleteCompanion,
  addTask,
  toggleTask,
  deleteTask,
  addComment,
  deleteComment,
  pinComment,
  updatePosition,
  setDocked,
  type DesktopCompanionItem,
} from './services/companionStore'

const isProd = process.env.NODE_ENV === 'production'

// Map of companion ID -> active BrowserWindow
const companionWindows = new Map<string, BrowserWindow>()

export function getCompanionWindow(id = 'primary'): BrowserWindow | null {
  const win = companionWindows.get(id)
  return win && !win.isDestroyed() ? win : null
}

export function getAllCompanionWindows(): BrowserWindow[] {
  const list: BrowserWindow[] = []
  for (const win of companionWindows.values()) {
    if (win && !win.isDestroyed()) {
      list.push(win)
    }
  }
  return list
}

export function broadcastCompanionUpdate(companionId: string, updated?: DesktopCompanionItem | null) {
  const item = updated || getCompanion(companionId)
  for (const win of BrowserWindow.getAllWindows()) {
    if (!win.isDestroyed()) {
      win.webContents.send('companion:updated', { id: companionId, companion: item })
      win.webContents.send(`companion:updated:${companionId}`, item)
    }
  }
}

export function openCompanionWindow(
  companionId = 'primary',
  targetX?: number,
  targetY?: number,
  port?: string
): BrowserWindow {
  let existing = companionWindows.get(companionId)
  if (existing && !existing.isDestroyed()) {
    if (typeof targetX === 'number' && typeof targetY === 'number') {
      existing.setPosition(Math.round(targetX), Math.round(targetY))
    }
    existing.show()
    existing.focus()
    return existing
  }

  // Ensure companion exists in store
  let companion = getCompanion(companionId)
  if (!companion) {
    if (companionId === 'primary') {
      // Initialize store
      getAllCompanions()
      companion = getCompanion('primary')
    } else {
      companion = createCompanion({ name: companionId })
    }
  }

  const primaryDisplay = screen.getPrimaryDisplay()
  const { width, height } = primaryDisplay.workAreaSize

  let winX = companion?.x ?? Math.round(width - 200)
  let winY = companion?.y ?? Math.round(height - 220)

  if (typeof targetX === 'number' && typeof targetY === 'number') {
    winX = Math.round(targetX)
    winY = Math.round(targetY)
  }

  // Clamp within displays
  const displays = screen.getAllDisplays()
  const displayContaining = displays.find((d) => {
    const b = d.bounds
    return winX >= b.x - 50 && winX <= b.x + b.width && winY >= b.y - 50 && winY <= b.y + b.height
  })

  if (!displayContaining) {
    // Fallback to primary work area
    winX = Math.round(width - 200)
    winY = Math.round(height - 220)
  }

  updatePosition(companionId, winX, winY)
  setDocked(companionId, false)

  const win = new BrowserWindow({
    width: 170,
    height: 190,
    x: winX,
    y: winY,
    transparent: true,
    frame: false,
    alwaysOnTop: true,
    resizable: false,
    skipTaskbar: true,
    hasShadow: false,
    focusable: true,
    backgroundColor: '#00000000',
    webPreferences: {
      preload: path.join(import.meta.dirname, 'preload.js'),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
      spellcheck: false,
    },
  })

  companionWindows.set(companionId, win)

  win.setAlwaysOnTop(true, 'screen-saver')
  win.setVisibleOnAllWorkspaces(true, { visibleOnFullScreen: true })

  win.webContents.on('will-navigate', (event) => event.preventDefault())
  win.webContents.setWindowOpenHandler(() => ({ action: 'deny' }))

  win.once('ready-to-show', () => {
    if (!win.isDestroyed()) {
      win.show()
    }
  })

  win.on('moved', () => {
    if (!win.isDestroyed()) {
      const [curX, curY] = win.getPosition()
      updatePosition(companionId, curX, curY)
    }
  })

  win.on('closed', () => {
    companionWindows.delete(companionId)
    setDocked(companionId, true)
    broadcastCompanionUpdate(companionId)
  })

  const query = `id=${encodeURIComponent(companionId)}`
  if (isProd) {
    void win.loadURL(`app://./desktop-companion?${query}`)
  } else {
    const devPort = port || process.argv[2] || '8888'
    void win.loadURL(`http://localhost:${devPort}/desktop-companion?${query}`)
  }

  return win
}

export function closeCompanionWindow(companionId = 'primary') {
  const win = companionWindows.get(companionId)
  if (win && !win.isDestroyed()) {
    win.close()
  }
  companionWindows.delete(companionId)
  setDocked(companionId, true)
  broadcastCompanionUpdate(companionId)
}

export function closeAllCompanionWindows() {
  for (const [id, win] of companionWindows.entries()) {
    if (win && !win.isDestroyed()) {
      win.close()
    }
    setDocked(id, true)
  }
  companionWindows.clear()
}

export function resizeCompanionWindow(companionId: string, mode: 'compact' | 'expanded') {
  const win = companionWindows.get(companionId)
  if (!win || win.isDestroyed()) return

  const [curX, curY] = win.getPosition()

  if (mode === 'expanded') {
    win.setSize(340, 500)
  } else {
    win.setSize(170, 190)
  }
  win.setPosition(curX, curY)
}

export function registerCompanionIpc() {
  ipcMain.handle('companion:is-desktop', (_event, companionId = 'primary') => {
    const win = companionWindows.get(companionId)
    return Boolean(win && !win.isDestroyed())
  })

  ipcMain.handle('companion:get-all', () => {
    return getAllCompanions()
  })

  ipcMain.handle('companion:get', (_event, companionId = 'primary') => {
    return getCompanion(companionId)
  })

  ipcMain.handle(
    'companion:spawn',
    (_event, params: { id?: string; name?: string; avatar?: string; x?: number; y?: number; port?: string }) => {
      let companionId = params.id
      if (!companionId) {
        const created = createCompanion({
          name: params.name,
          avatar: params.avatar,
          x: params.x,
          y: params.y,
        })
        companionId = created.id
      }
      openCompanionWindow(companionId, params.x, params.y, params.port)
      return companionId
    }
  )

  ipcMain.handle('companion:toggle-desktop', (_event, port?: string, companionId = 'primary') => {
    const win = companionWindows.get(companionId)
    if (win && !win.isDestroyed()) {
      closeCompanionWindow(companionId)
      return false
    } else {
      openCompanionWindow(companionId, undefined, undefined, port)
      return true
    }
  })

  ipcMain.handle('companion:close', (_event, companionId = 'primary') => {
    closeCompanionWindow(companionId)
    return true
  })

  ipcMain.handle('companion:fly-home', (_event, companionId = 'primary') => {
    closeCompanionWindow(companionId)
    for (const win of BrowserWindow.getAllWindows()) {
      if (!win.isDestroyed()) {
        win.webContents.send('companion:returned-home', companionId)
      }
    }
    return true
  })

  ipcMain.handle('companion:resize', (_event, companionId: string, mode: 'compact' | 'expanded') => {
    resizeCompanionWindow(companionId, mode)
    return true
  })

  ipcMain.handle('companion:update-position', (_event, companionId: string, x: number, y: number) => {
    updatePosition(companionId, x, y)
    const win = companionWindows.get(companionId)
    if (win && !win.isDestroyed()) {
      win.setPosition(Math.round(x), Math.round(y))
    }
    return true
  })

  ipcMain.handle('companion:update-avatar', (_event, companionId: string, avatar: string, name?: string) => {
    const updated = updateCompanion(companionId, {
      avatar,
      ...(name ? { name } : {}),
    })
    broadcastCompanionUpdate(companionId, updated)
    return updated
  })

  ipcMain.handle(
    'companion:add-task',
    (_event, companionId: string, title: string, priority?: 'low' | 'normal' | 'high') => {
      const task = addTask(companionId, title, priority)
      broadcastCompanionUpdate(companionId)
      return task
    }
  )

  ipcMain.handle('companion:toggle-task', (_event, companionId: string, taskId: string) => {
    const task = toggleTask(companionId, taskId)
    broadcastCompanionUpdate(companionId)
    return task
  })

  ipcMain.handle('companion:delete-task', (_event, companionId: string, taskId: string) => {
    const res = deleteTask(companionId, taskId)
    broadcastCompanionUpdate(companionId)
    return res
  })

  ipcMain.handle('companion:add-comment', (_event, companionId: string, text: string, pin = false) => {
    const comment = addComment(companionId, text, pin)
    broadcastCompanionUpdate(companionId)
    return comment
  })

  ipcMain.handle('companion:delete-comment', (_event, companionId: string, commentId: string) => {
    const res = deleteComment(companionId, commentId)
    broadcastCompanionUpdate(companionId)
    return res
  })

  ipcMain.handle('companion:pin-comment', (_event, companionId: string, commentId: string | null) => {
    const comment = pinComment(companionId, commentId)
    broadcastCompanionUpdate(companionId)
    return comment
  })

  ipcMain.handle('companion:delete', (_event, companionId: string) => {
    closeCompanionWindow(companionId)
    const res = deleteCompanion(companionId)
    for (const win of BrowserWindow.getAllWindows()) {
      if (!win.isDestroyed()) {
        win.webContents.send('companion:deleted', companionId)
      }
    }
    return res
  })

  ipcMain.on('companion:set-ignore-mouse-events', (event, ignore: boolean, forward = true) => {
    const senderWin = BrowserWindow.fromWebContents(event.sender)
    if (senderWin && !senderWin.isDestroyed()) {
      senderWin.setIgnoreMouseEvents(ignore, { forward })
    }
  })
}
