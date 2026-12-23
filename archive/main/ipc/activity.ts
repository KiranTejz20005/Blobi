/**
 * What is happening on the PC that the closed notch can show, as events:
 * brightness changes, a screen recorder running, a build running, a new
 * notification, and a download starting or finishing.
 *
 * - Brightness, recorders, builds, notifications: one PowerShell stays alive and
 *   prints a JSON line every 1.5 s (activityScript.ts). Brightness comes from WMI,
 *   so only a laptop's own panel reports it; a desktop monitor never does.
 *   Notifications use Windows' UserNotificationListener; if the user has denied
 *   notification access, none arrive.
 * - Recorders and builds are recognised by process name (OBS, ScreenToGif, MSBuild,
 *   cargo, `next build` ...), not by anything they say; an unlisted tool is not seen.
 * - Downloads: the Downloads folder is watched for the partial files browsers write
 *   (.crdownload, .part, .opdownload, .download); the partial's name going away is "done".
 */
import { app, BrowserWindow } from 'electron'
import { type ChildProcess, spawn } from 'child_process'
import fs from 'fs'
import path from 'path'
import { pushNotification } from '../services/notificationHistory'
import { ACTIVITY_SCRIPT } from './activityScript'

export type ActivityEvent =
  | { kind: 'brightness'; level: number }
  | { kind: 'recording'; app: string | null }
  | { kind: 'build'; name: string | null }
  | { kind: 'notification'; app: string; title: string; body: string }
  | { kind: 'download'; name: string; state: 'active' | 'done'; bytes: number }

interface Tick {
  brightness: number | null
  recording: string | null
  build: string | null
  notifications: { app?: string; title?: string; body?: string }[]
}

const PARTIAL = /\.(crdownload|part|opdownload|download)$/i
/** Chrome's stand-in name ("Unconfirmed 70278.crdownload") until the real one is known. */
const PLACEHOLDER = /^Unconfirmed \d+\./i

let proc: ChildProcess | null = null
let watcher: fs.FSWatcher | null = null
let poll: ReturnType<typeof setInterval> | undefined

const emit = (event: ActivityEvent) => {
  if (event.kind === 'notification') {
    pushNotification({ app: event.app, title: event.title, body: event.body })
  }
  for (const window of BrowserWindow.getAllWindows()) if (!window.isDestroyed()) window.webContents.send('activity:event', event)
}

const startHelper = () => {
  const child = spawn('powershell.exe', ['-NoProfile', '-NonInteractive', '-EncodedCommand', Buffer.from(ACTIVITY_SCRIPT, 'utf16le').toString('base64')], {
    windowsHide: true,
    stdio: ['ignore', 'pipe', 'ignore'],
  })
  proc = child
  let buffer = ''
  let brightness: number | null = null
  let recording: string | null = null
  let build: string | null = null
  child.stdout?.setEncoding('utf8')
  child.stdout?.on('data', (chunk: string) => {
    buffer += chunk
    const lines = buffer.split(/\r?\n/)
    buffer = lines.pop() ?? ''
    for (const line of lines) {
      if (!line.startsWith('{')) continue
      let tick: Tick
      try {
        tick = JSON.parse(line)
      } catch {
        continue
      }
      if (tick.brightness != null && tick.brightness !== brightness) {
        // The first reading is the starting state, not a change.
        if (brightness !== null) emit({ kind: 'brightness', level: tick.brightness / 100 })
        brightness = tick.brightness
      }
      if (tick.recording !== recording) emit({ kind: 'recording', app: (recording = tick.recording) })
      if (tick.build !== build) emit({ kind: 'build', name: (build = tick.build) })
      // PowerShell collapses a one-item array to an object on some versions.
      const fresh = Array.isArray(tick.notifications) ? tick.notifications : tick.notifications ? [tick.notifications] : []
      for (const n of fresh) emit({ kind: 'notification', app: n.app ?? '', title: n.title ?? '', body: n.body ?? '' })
    }
  })
  child.on('exit', () => {
    if (proc === child) proc = null
  })
}

/** Partial downloads currently seen, by their partial file name. */
const active = new Map<string, { name: string; bytes: number }>()

const checkDownloads = (dir: string) => {
  for (const [partial, info] of active) {
    let size: number | null = null
    try {
      size = fs.statSync(path.join(dir, partial)).size
    } catch {}
    if (size === null) {
      active.delete(partial)
      // Gone because it finished (the final file exists), not because it was cancelled.
      let final: number | null = null
      try {
        final = fs.statSync(path.join(dir, info.name)).size
      } catch {}
      if (final !== null) emit({ kind: 'download', name: info.name, state: 'done', bytes: final })
    } else if (size !== info.bytes) {
      info.bytes = size
      emit({ kind: 'download', name: info.name, state: 'active', bytes: size })
    }
  }
  if (!active.size) {
    clearInterval(poll)
    poll = undefined
  }
}

const startDownloads = () => {
  const dir = app.getPath('downloads')
  try {
    watcher = fs.watch(dir, (_type, file) => {
      if (!file || !PARTIAL.test(file) || PLACEHOLDER.test(file) || active.has(file)) return
      active.set(file, { name: file.replace(PARTIAL, ''), bytes: -1 })
      poll ??= setInterval(() => checkDownloads(dir), 700)
      checkDownloads(dir)
    })
    watcher.on('error', () => {})
  } catch {}
}

export function registerActivityIpc() {
  startHelper()
  startDownloads()
}

export const stopActivityIpc = () => {
  proc?.kill()
  proc = null
  watcher?.close()
  watcher = null
  clearInterval(poll)
}
