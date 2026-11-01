/** Settings that have to be applied to the OS, not just remembered. */
import { app, dialog, ipcMain, shell } from 'electron'
import { readFile, writeFile } from 'node:fs/promises'
import { shortcutState } from '../shortcut'

/** The Microsoft Store build, which Windows starts through a declared startup
 *  task (electron-builder.yml `addAutoLaunchExtension`), not a login item. */
const store = process.windowsStore === true

export function registerSettingsIpc() {
  // A dev run is electron.exe plus a dev server: registered at login, Windows
  // launches bare electron.exe and shows Electron's default app instead of the
  // notch. So only the installed app registers, and a dev run clears any entry
  // an earlier dev run left behind.
  if (!app.isPackaged) app.setLoginItemSettings({ openAtLogin: false })

  ipcMain.handle('app:is-store', () => store)
  ipcMain.handle('shortcut:state', () => shortcutState())
  // A fixed address, not one from the page: the renderer can only open this.
  ipcMain.handle('app:open-repo', () => shell.openExternal('https://github.com/KiranTejz20005/NotchForYou'))
  ipcMain.handle('app:open-support', () => shell.openExternal('https://github.com/sponsors/KiranTejz20005'))
  // The Store build's switch: Windows' own Startup apps page, where its task is.
  ipcMain.handle('settings:open-startup', () => shell.openExternal('ms-settings:startupapps'))

  ipcMain.handle('settings:start-on-boot', (_event, enabled?: unknown) => {
    if (!app.isPackaged || store) return false
    if (typeof enabled === 'boolean') {
      app.setLoginItemSettings({ openAtLogin: enabled, path: process.execPath })
    }
    return app.getLoginItemSettings({ path: process.execPath }).openAtLogin
  })

  /** Close NotchForYou until the user opens it again. */
  ipcMain.on('app:quit', () => app.quit())
}

/** Save and load a layout file: the settings as JSON, through the system's own file dialogs. */
export function registerSettingsFileIpc() {
  ipcMain.handle('settings:export', async (_event, json: unknown) => {
    if (typeof json !== 'string') return false
    const { canceled, filePath } = await dialog.showSaveDialog({ title: 'Export layout', defaultPath: 'NotchForYou layout.json', filters: [{ name: 'Layout', extensions: ['json'] }] })
    if (canceled || !filePath) return false
    await writeFile(filePath, json, 'utf8')
    return true
  })
  ipcMain.handle('settings:import', async () => {
    const { canceled, filePaths } = await dialog.showOpenDialog({ title: 'Import layout', properties: ['openFile'], filters: [{ name: 'Layout', extensions: ['json'] }] })
    if (canceled || !filePaths[0]) return null
    try {
      const parsed = JSON.parse(await readFile(filePaths[0], 'utf8'))
      return parsed && typeof parsed === 'object' && !Array.isArray(parsed) ? parsed : null
    } catch {
      return null
    }
  })
}
