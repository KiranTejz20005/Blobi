/**
 * Clipboard history for the Clipboard widget: the text you copy while NotchForYou runs, newest
 * first. It lives in memory only (never written to disk) and is gone when the app quits.
 */
import { clipboard, ipcMain } from 'electron'

const MAX = 15
const LONGEST = 5000
let history: string[] = []
let last = ''

const poll = () => {
  const text = clipboard.readText()
  if (!text || text === last) return
  last = text
  if (!text.trim() || text.length > LONGEST) return
  history = [text, ...history.filter((entry) => entry !== text)].slice(0, MAX)
}

export function registerClipboardIpc() {
  last = clipboard.readText()
  setInterval(poll, 1000)
  ipcMain.handle('clipboard:get', () => history)
  ipcMain.handle('clipboard:copy', (_event, index: unknown) => {
    const text = typeof index === 'number' ? history[index] : undefined
    if (text === undefined) return
    last = text
    clipboard.writeText(text)
    history = [text, ...history.filter((entry) => entry !== text)]
  })
  ipcMain.handle('clipboard:clear', () => {
    history = []
  })
}
