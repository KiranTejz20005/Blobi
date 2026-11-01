/**
 * Screen time, counted here. Every few seconds one PowerShell, kept alive, says which app is in
 * front and how long since the last key or mouse move (GetLastInputInfo). Time counts while you
 * are using the PC: not while it is idle for three minutes, locked, or asleep.
 *
 * What is kept is, per day, the total, the time per hour and the time per app name, on this PC
 * only, in its own file (see screenTimeStore.ts) and never trimmed: only the user's Clear removes
 * it. Window titles are never read. Turn it off, or clear it, in Settings → General.
 */
import { app as electronApp, ipcMain, powerMonitor } from 'electron'
import { type ChildProcess, spawn } from 'node:child_process'
import { readStore } from '../store'
import { clearScreenTime, persist, screenTimeData, type Day } from '../screenTimeStore'

const TICK_MS = 5000
/** No input for this long and the PC counts as unattended. */
const IDLE_MS = 3 * 60 * 1000
/** A tick can credit at most this much, so waking from sleep never counts the night. */
const MAX_CREDIT_MS = 2 * TICK_MS
/** How often what was counted is written to disk: little is ever at risk. */
const SAVE_EVERY_MS = 30_000

/** Processes that mean the PC is locked or the screen is not being used. */
const AWAY = new Set(['lockapp', 'logonui', 'idle'])

const SCRIPT = (parent: number) => `
Add-Type @'
using System; using System.Runtime.InteropServices;
public class Fg {
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [StructLayout(LayoutKind.Sequential)] struct LASTINPUTINFO { public uint cbSize; public uint dwTime; }
  [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref LASTINPUTINFO p);
  public static uint Idle() { var i = new LASTINPUTINFO(); i.cbSize = (uint)Marshal.SizeOf(i); GetLastInputInfo(ref i); return (uint)Environment.TickCount - i.dwTime; }
  public static uint Pid() { uint p; GetWindowThreadProcessId(GetForegroundWindow(), out p); return p; }
}
'@
while ($true) {
  if (-not (Get-Process -Id ${parent} -ErrorAction SilentlyContinue)) { exit }
  $p = Get-Process -Id ([Fg]::Pid()) -ErrorAction SilentlyContinue
  $path = try { $p.Path } catch { "" }
  [Console]::Out.WriteLine("$([Fg]::Idle())|$($p.ProcessName)|$path"); [Console]::Out.Flush()
  Start-Sleep -Milliseconds ${TICK_MS}
}`

/** A few well-known process names, as people say them; anything else is capitalised as it is. */
const FRIENDLY: Record<string, string> = {
  chrome: 'Chrome',
  msedge: 'Edge',
  firefox: 'Firefox',
  code: 'VS Code',
  cursor: 'Cursor',
  explorer: 'File Explorer',
  windowsterminal: 'Terminal',
  powershell: 'PowerShell',
  slack: 'Slack',
  discord: 'Discord',
  spotify: 'Spotify',
  teams: 'Teams',
  winword: 'Word',
  excel: 'Excel',
  powerpnt: 'PowerPoint',
  notepad: 'Notepad',
  claude: 'Claude',
}
const friendly = (raw: string) => {
  const name = raw.replace(/\.(root|exe)$/i, '')
  return FRIENDLY[name.toLowerCase()] ?? name.charAt(0).toUpperCase() + name.slice(1)
}

const dayKey = (d = new Date()) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`

let helper: ChildProcess | null = null
let lastTick = 0
let dirty = false
let saveTimer: ReturnType<typeof setInterval> | undefined

const iconCache = new Map<string, string | null>()

const days = (): Record<string, Day> => screenTimeData().days

const enabled = () => readStore().settings.trackScreenTime !== false

const save = () => {
  if (!dirty) return
  dirty = false
  persist()
}

const credit = (idleMs: number, name: string, path: string) => {
  const now = Date.now()
  const elapsed = lastTick ? Math.min(now - lastTick, MAX_CREDIT_MS) : TICK_MS
  lastTick = now
  if (idleMs >= IDLE_MS || !name || AWAY.has(name.toLowerCase())) return
  const day = (days()[dayKey()] ??= { total: 0, apps: {} })
  day.total += elapsed
  const app = friendly(name)
  day.apps[app] = (day.apps[app] ?? 0) + elapsed
  const hours = (day.hours ??= new Array(24).fill(0))
  hours[new Date().getHours()] += elapsed
  // Remember where the app is, once, for its icon.
  const known = screenTimeData().apps
  if (path && !known[app]) known[app] = path
  dirty = true
}

const stop = () => {
  helper?.kill()
  helper = null
  lastTick = 0
}

const start = () => {
  if (helper) return
  const child = spawn('powershell.exe', ['-NoProfile', '-NonInteractive', '-EncodedCommand', Buffer.from(SCRIPT(process.pid), 'utf16le').toString('base64')], {
    windowsHide: true,
    stdio: ['ignore', 'pipe', 'ignore'],
  })
  helper = child
  let buffer = ''
  child.stdout?.on('data', (chunk: Buffer) => {
    buffer += chunk.toString()
    const lines = buffer.split(/\r?\n/)
    buffer = lines.pop() ?? ''
    for (const line of lines) {
      if (!enabled()) return stop()
      const [idle, name = '', ...rest] = line.split('|')
      const idleMs = Number(idle)
      if (Number.isFinite(idleMs)) credit(idleMs, name.trim(), rest.join('|').trim())
    }
  })
  child.on('exit', () => {
    if (helper === child) helper = null
  })
}

/** Today's total, in ms. */
export const screenTimeToday = () => days()[dayKey()]?.total ?? 0

export function registerScreenTimeIpc() {
  // Loaded now, so a damaged file is found at start, not when it is first needed.
  screenTimeData()
  if (enabled()) start()
  // Before the PC sleeps, whatever has been counted goes to disk.
  powerMonitor.on('suspend', save)
  powerMonitor.on('lock-screen', save)
  saveTimer = setInterval(() => {
    save()
    // The setting can change while the app runs.
    if (enabled()) start()
    else stop()
  }, SAVE_EVERY_MS)

  ipcMain.handle('screentime:get', () => ({ installed: true, ms: screenTimeToday() }))
  ipcMain.handle('screentime:report', () => {
    const all = days()
    const week = Array.from({ length: 7 }, (_, i) => {
      const d = new Date()
      d.setDate(d.getDate() - (6 - i))
      return { date: dayKey(d), ms: all[dayKey(d)]?.total ?? 0 }
    })
    const apps = Object.entries(all[dayKey()]?.apps ?? {})
      .map(([name, ms]) => ({ name, ms }))
      .sort((a, b) => b.ms - a.ms)
      .slice(0, 6)
    // The week's busiest app, across all seven days.
    const totals: Record<string, number> = {}
    for (const { date } of week) for (const [name, ms] of Object.entries(all[date]?.apps ?? {})) totals[name] = (totals[name] ?? 0) + ms
    const [top] = Object.entries(totals).sort((a, b) => b[1] - a[1])
    return { week, apps, weekTop: top ? { name: top[0], ms: top[1] } : null, tracking: enabled() }
  })
  // One day, every app, for the panel's list.
  ipcMain.handle('screentime:day', (_event, date: unknown) => {
    if (typeof date !== 'string' || !/^\d{4}-\d{2}-\d{2}$/.test(date)) return null
    const day = days()[date]
    const apps = Object.entries(day?.apps ?? {})
      .map(([name, ms]) => ({ name, ms }))
      .sort((a, b) => b.ms - a.ms)
    return { date, total: day?.total ?? 0, apps, hours: day?.hours ?? null }
  })
  // Icons, by app name: the app's own, as Windows shows it. Looked up once each.
  ipcMain.handle('screentime:icons', async (_event, names: unknown) => {
    const out: Record<string, string | null> = {}
    if (!Array.isArray(names)) return out
    await Promise.all(
      names
        .filter((name): name is string => typeof name === 'string')
        .slice(0, 40)
        .map(async (name) => {
          if (iconCache.has(name)) return void (out[name] = iconCache.get(name) ?? null)
          const path = screenTimeData().apps[name]
          let url: string | null = null
          if (path) {
            try {
              url = (await electronApp.getFileIcon(path, { size: 'large' })).toDataURL()
            } catch {
              url = null
            }
          }
          iconCache.set(name, url)
          out[name] = url
        }),
    )
    return out
  })
  ipcMain.handle('screentime:clear', () => {
    clearScreenTime()
    iconCache.clear()
    dirty = false
  })
}

export const stopScreenTime = () => {
  clearInterval(saveTimer)
  save()
  stop()
}
