import { BrowserWindow } from 'electron'

export interface StoredNotification {
  id: string
  app: string
  title: string
  body: string
  at: number
}

const MAX = 40
const DEDUPE_MS = 8000

let items: StoredNotification[] = []
const recent = new Map<string, number>()

const broadcast = () => {
  for (const window of BrowserWindow.getAllWindows()) {
    if (!window.isDestroyed()) window.webContents.send('notifications:updated')
  }
}

/** Adds a toast to history; skips duplicates within a short window. */
export function pushNotification(entry: { app: string; title: string; body: string }): StoredNotification | null {
  const title = entry.title.trim()
  const body = entry.body.trim()
  if (!title && !body) return null

  const key = `${entry.app}\0${title}\0${body}`
  const now = Date.now()
  const last = recent.get(key)
  if (last != null && now - last < DEDUPE_MS) return null
  recent.set(key, now)

  const item: StoredNotification = {
    id: `${now}-${Math.random().toString(36).slice(2, 9)}`,
    app: entry.app,
    title: title || entry.app || 'Notification',
    body,
    at: now,
  }
  items = [item, ...items].slice(0, MAX)
  broadcast()
  return item
}

export function listNotifications(): StoredNotification[] {
  return items
}

export function dismissNotification(id: string): void {
  const before = items.length
  items = items.filter((item) => item.id !== id)
  if (items.length !== before) broadcast()
}

export function clearNotifications(): void {
  if (!items.length) return
  items = []
  broadcast()
}
