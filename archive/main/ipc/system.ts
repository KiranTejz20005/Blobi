/** Readings about the machine itself. */
import { BrowserWindow, desktopCapturer, ipcMain, screen, shell } from 'electron'
import { execFile } from 'child_process'
import fs from 'fs'
import os from 'os'
import path from 'path'
import { readStore } from '../store'

/** What the Control Center widget can do. A fixed list, not an address from the
 *  page: the renderer can ask for these and nothing else. */
const CONTROLS: Record<string, () => void> = {
  lock: () => execFile('rundll32.exe', ['user32.dll,LockWorkStation'], { windowsHide: true }),
  snip: () => void shell.openExternal('ms-screenclip:'),
  wifi: () => void shell.openExternal('ms-settings:network-wifi'),
  bluetooth: () => void shell.openExternal('ms-settings:bluetooth'),
  focus: () => void shell.openExternal('ms-settings:quiethours'),
  nearby: () => void shell.openExternal('ms-settings:network-shared'),
  display: () => void shell.openExternal('ms-settings:display'),
  calculator: () => execFile('calc.exe', [], { windowsHide: true }),
  timer: () => void shell.openExternal('ms-clock:'),
}

/** Notch windows whose Glass backdrop is live. */
const glassOn = new Set<number>()

/**
 * Leaves the notch out of screenshots and screen sharing (WDA_EXCLUDEFROMCAPTURE):
 * always under Glass, which needs to capture what is behind it, and whenever
 * the Hide in screenshots setting is on. Called when either changes and when
 * a notch window is made.
 */
export const applyContentProtection = () => {
  const hide = readStore().settings?.hideInScreenshots === true
  for (const window of BrowserWindow.getAllWindows()) window.setContentProtection(hide || glassOn.has(window.id))
}

export function registerSystemIpc() {
  /** Memory pressure and uptime, read from Node rather than a native module. */
  ipcMain.handle('system:stats', () => {
    const total = os.totalmem()
    const free = os.freemem()

    return {
      memoryUsed: (total - free) / total,
      uptimeSeconds: os.uptime(),
    }
  })

  /** Every drive with a letter, for the larger Storage widgets. Probes A–Z with statfs, no shell. */
  ipcMain.handle('system:disks', async () => {
    const found: { name: string; total: number; free: number }[] = []
    await Promise.all(
      'CDEFGHIJKLMNOPQRSTUVWXYZ'.split('').map(async (letter) => {
        try {
          const stats = await fs.promises.statfs(`${letter}:\\`)
          const total = stats.blocks * stats.bsize
          if (total > 0) found.push({ name: `${letter}:`, total, free: stats.bavail * stats.bsize })
        } catch {
          // No such drive, or an empty card reader.
        }
      }),
    )
    return found.sort((a, b) => a.name.localeCompare(b.name))
  })

  /** How full the drive Windows is on is, for the Storage widget. */
  ipcMain.handle('system:disk', async () => {
    const root = path.parse(os.homedir()).root
    const stats = await fs.promises.statfs(root)
    return { name: root.replace(/[\\/]+$/, ''), total: stats.blocks * stats.bsize, free: stats.bavail * stats.bsize }
  })

  ipcMain.handle('system:search', (_event, query: unknown) => {
    const text = typeof query === 'string' ? query.trim().slice(0, 200) : ''
    if (text) void shell.openExternal(`https://duckduckgo.com/?q=${encodeURIComponent(text)}`)
  })

  ipcMain.handle('system:control', (_event, id: unknown) => {
    if (typeof id === 'string' && Object.hasOwn(CONTROLS, id)) CONTROLS[id]()
  })

  /**
   * Glass: the notch shows a live, blurred view of what is behind it. For
   * that, Windows is asked to leave this window out of screen capture
   * (`setContentProtection`, WDA_EXCLUDEFROMCAPTURE), so capturing the screen
   * returns what is underneath the notch rather than the notch itself. The
   * cost, said plainly in Settings: while Glass is on, the notch does not
   * appear in screenshots or screen shares.
   */
  ipcMain.handle('glass:protect', (event, on: unknown) => {
    const window = BrowserWindow.fromWebContents(event.sender)
    if (!window) return
    if (on === true) glassOn.add(window.id)
    else glassOn.delete(window.id)
    applyContentProtection()
  })

  /** The capture source for the display the notch is on, for the renderer to stream. */
  ipcMain.handle('glass:source', async (event) => {
    const window = BrowserWindow.fromWebContents(event.sender)
    if (!window) return null
    const display = screen.getDisplayMatching(window.getBounds())
    const sources = await desktopCapturer.getSources({ types: ['screen'], thumbnailSize: { width: 0, height: 0 } })
    return (sources.find((s) => s.display_id === String(display.id)) ?? sources[0])?.id ?? null
  })
}

