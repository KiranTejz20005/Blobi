/**
 * Cursor, the Downloads folder and the screen's brightness: three small, real readings.
 *
 * - Cursor has no public API for its agents, so this detects the install, lists the folders it
 *   has opened lately (from its own storage.json) and opens a folder in it. That is all it claims.
 * - Downloads: the newest files in the Downloads folder, with a browser's unfinished ones marked.
 * - Brightness: Windows' WMI brightness classes, which exist on laptop panels only.
 */
import { app, dialog, ipcMain, shell } from 'electron'
import { execFile, spawn } from 'node:child_process'
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const cursorExe = () => {
  const local = process.env.LOCALAPPDATA
  const path = local ? join(local, 'Programs', 'cursor', 'Cursor.exe') : ''
  return path && existsSync(path) ? path : null
}

const cursorRecent = (): string[] => {
  const appData = process.env.APPDATA
  if (!appData) return []
  try {
    const storage = JSON.parse(readFileSync(join(appData, 'Cursor', 'User', 'globalStorage', 'storage.json'), 'utf8'))
    return Object.keys(storage.profileAssociations?.workspaces ?? {})
      .filter((uri) => uri.startsWith('file://'))
      .map((uri) => fileURLToPath(uri))
      .filter((path) => existsSync(path))
      .slice(-6)
      .reverse()
  } catch {
    return []
  }
}

const IN_PROGRESS = /\.(crdownload|part|tmp|download|partial)$/i

const downloads = () => {
  const dir = app.getPath('downloads')
  try {
    return readdirSync(dir)
      .map((name) => {
        try {
          const stat = statSync(join(dir, name))
          return stat.isFile() ? { name, path: join(dir, name), size: stat.size, at: stat.mtimeMs, active: IN_PROGRESS.test(name) } : null
        } catch {
          return null
        }
      })
      .filter((file): file is NonNullable<typeof file> => file !== null)
      .sort((a, b) => b.at - a.at)
      .slice(0, 6)
  } catch {
    return []
  }
}

const powershell = (script: string) =>
  new Promise<string>((resolve) =>
    execFile('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', script], { windowsHide: true, timeout: 8000 }, (error, stdout) => resolve(error ? '' : stdout.trim())),
  )

export function registerDevtoolsIpc() {
  ipcMain.handle('cursor:status', () => ({ installed: cursorExe() !== null, recent: cursorRecent() }))
  ipcMain.handle('cursor:open', async (_event, folder: unknown) => {
    const exe = cursorExe()
    if (!exe) return false
    let target = typeof folder === 'string' ? folder : null
    if (!target) {
      const { canceled, filePaths } = await dialog.showOpenDialog({ title: 'Open in Cursor', properties: ['openDirectory'] })
      if (canceled) return false
      target = filePaths[0]
    }
    spawn(exe, [target], { detached: true, stdio: 'ignore', windowsHide: true }).unref()
    return true
  })

  ipcMain.handle('downloads:get', () => downloads())
  ipcMain.handle('downloads:reveal', (_event, path: unknown) => {
    // Only a file that is in the list: the page cannot ask for any other path.
    if (typeof path === 'string' && downloads().some((file) => file.path === path)) shell.showItemInFolder(path)
  })

  ipcMain.handle('brightness:get', async () => {
    const out = await powershell('(Get-CimInstance -Namespace root/wmi -ClassName WmiMonitorBrightness -ErrorAction Stop | Select-Object -First 1).CurrentBrightness')
    const level = Number(out)
    return out !== '' && Number.isFinite(level) ? level / 100 : null
  })
  ipcMain.handle('brightness:set', async (_event, level: unknown) => {
    if (typeof level !== 'number') return null
    const percent = Math.round(Math.max(0, Math.min(1, level)) * 100)
    await powershell(`Get-CimInstance -Namespace root/wmi -ClassName WmiMonitorBrightnessMethods -ErrorAction Stop | Invoke-CimMethod -MethodName WmiSetBrightness -Arguments @{Timeout=1; Brightness=${percent}} | Out-Null`)
    return percent / 100
  })
}
