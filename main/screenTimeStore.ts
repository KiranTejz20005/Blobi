/**
 * Where screen time is kept: its own file in the user's data folder, on this PC only, and never
 * trimmed. Nothing here deletes a day; only the user's own "Clear" does.
 *
 * It is written so a crash or a power cut cannot cost the history: every save goes to a temporary
 * file first and is then renamed over the old one, and the previous good copy is kept beside it as
 * `.bak`. On start, if the main file cannot be read the backup is used, and an unreadable file is
 * set aside under a new name, never overwritten.
 */
import { app } from 'electron'
import fs from 'fs'
import path from 'path'
import { readStore, writeStore } from './store'

export type Day = { total: number; apps: Record<string, number>; hours?: number[] }

interface ScreenTimeFile {
  version: 1
  days: Record<string, Day>
  /** Where each counted app lives, by name, so its icon can be shown. */
  apps: Record<string, string>
}

const file = () => path.join(app.getPath('userData'), 'screentime.json')
const backup = () => `${file()}.bak`

let data: ScreenTimeFile | null = null

const parse = (target: string): ScreenTimeFile | null => {
  try {
    const json = JSON.parse(fs.readFileSync(target, 'utf8'))
    return json && typeof json === 'object' && json.days && typeof json.days === 'object' ? { version: 1, days: json.days, apps: json.apps ?? {} } : null
  } catch {
    return null
  }
}

/** Writes the file atomically, keeping the last good copy beside it. */
export const persist = () => {
  if (!data) return
  const target = file()
  const temporary = `${target}.tmp`
  try {
    fs.mkdirSync(path.dirname(target), { recursive: true })
    const fd = fs.openSync(temporary, 'w')
    try {
      fs.writeFileSync(fd, JSON.stringify(data), 'utf8')
      // To the disk, not just to the system's cache.
      fs.fsyncSync(fd)
    } finally {
      fs.closeSync(fd)
    }
    // Only a copy that reads back is worth keeping as the backup.
    if (parse(target)) fs.copyFileSync(target, backup())
    fs.renameSync(temporary, target)
  } catch (error) {
    console.error('[screentime] save failed:', error)
  }
}

/** The history, loaded on first use. Counted before this file existed, it lived in the main store: that is moved here once. */
export const screenTimeData = (): ScreenTimeFile => {
  if (data) return data
  const main = parse(file())
  // A file that is there but unreadable is set aside under a new name, never written over.
  if (!main && fs.existsSync(file())) {
    try {
      fs.renameSync(file(), `${file()}.corrupt-${Date.now()}`)
    } catch {
      // Left where it is; the backup is tried next.
    }
  }
  let loaded = main ?? parse(backup())
  // Read from the backup: write the main file again at once.
  const restored = !main && loaded !== null
  let migrated = false
  if (!loaded) {
    loaded = { version: 1, days: {}, apps: {} }
    const legacy = readStore()
    if (legacy.screenTime && Object.keys(legacy.screenTime).length) {
      loaded = { version: 1, days: { ...legacy.screenTime }, apps: { ...(legacy.screenTimeApps ?? {}) } }
      migrated = true
    }
  }
  data = loaded
  if (restored) persist()
  if (migrated) {
    persist()
    if (parse(file())) writeStore({ ...readStore(), screenTime: undefined, screenTimeApps: undefined })
  }
  return data
}

/** The user's own Clear: the one way history goes. */
export const clearScreenTime = () => {
  data = { version: 1, days: {}, apps: {} }
  persist()
  try {
    fs.rmSync(backup(), { force: true })
  } catch {
    // Nothing to remove.
  }
}
