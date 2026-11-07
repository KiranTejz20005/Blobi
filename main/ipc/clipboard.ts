/**
 * Clipboard history for the widget and notch flyout. Text only, in memory until quit.
 */
import { BrowserWindow, clipboard, ipcMain } from 'electron'
import { readStore } from '../store'

export interface ClipboardEntry {
  id: string
  text: string
  pinned: boolean
  at: number
}

const LONGEST = 5000
let history: ClipboardEntry[] = []
let last = ''

const broadcast = () => {
  for (const window of BrowserWindow.getAllWindows()) {
    if (!window.isDestroyed()) window.webContents.send('clipboard:updated')
  }
}

const settings = () => {
  const raw = readStore().settings ?? {}
  const enabled = raw.clipboardHistoryEnabled !== false
  const maxRaw = typeof raw.clipboardHistoryMax === 'number' ? raw.clipboardHistoryMax : 15
  const max = Math.max(5, Math.min(50, Math.round(maxRaw)))
  return { enabled, max }
}

const sortHistory = () => {
  history.sort((a, b) => {
    if (a.pinned !== b.pinned) return a.pinned ? -1 : 1
    return b.at - a.at
  })
}

const trim = () => {
  const { max } = settings()
  const pinned = history.filter((entry) => entry.pinned)
  const unpinned = history.filter((entry) => !entry.pinned)
  history = [...pinned, ...unpinned.slice(0, Math.max(0, max - pinned.length))]
  sortHistory()
}

const orderedTexts = () => history.map((entry) => entry.text)

const poll = () => {
  const { enabled } = settings()
  if (!enabled) return
  const text = clipboard.readText()
  if (!text || text === last) return
  last = text
  if (!text.trim() || text.length > LONGEST) return
  history = history.filter((entry) => entry.text !== text)
  history.unshift({ id: `${Date.now()}-${Math.random().toString(36).slice(2, 9)}`, text, pinned: false, at: Date.now() })
  trim()
  broadcast()
}

export function registerClipboardIpc() {
  last = clipboard.readText()
  setInterval(poll, 1000)

  ipcMain.handle('clipboard:list', () => [...history])
  ipcMain.handle('clipboard:get', () => orderedTexts())

  ipcMain.handle('clipboard:copy', (_event, target: unknown) => {
    let text: string | undefined
    if (typeof target === 'number') text = orderedTexts()[target]
    else if (typeof target === 'string') text = history.find((entry) => entry.id === target)?.text
    if (text === undefined) return
    last = text
    clipboard.writeText(text)
    history = [{ id: `${Date.now()}-copy`, text, pinned: false, at: Date.now() }, ...history.filter((entry) => entry.text !== text)]
    trim()
    broadcast()
  })

  ipcMain.handle('clipboard:pin', (_event, id: unknown) => {
    if (typeof id !== 'string') return
    const entry = history.find((item) => item.id === id)
    if (!entry) return
    entry.pinned = !entry.pinned
    entry.at = Date.now()
    trim()
    broadcast()
  })

  ipcMain.handle('clipboard:delete', (_event, id: unknown) => {
    if (typeof id !== 'string') return
    history = history.filter((entry) => entry.id !== id)
    broadcast()
  })

  ipcMain.handle('clipboard:clear', () => {
    history = history.filter((entry) => entry.pinned)
    broadcast()
  })
}
