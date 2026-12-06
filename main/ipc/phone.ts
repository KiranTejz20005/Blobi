import { ipcMain, shell, dialog } from 'electron'
import {
  startPhoneRemoteServer,
  stopPhoneRemoteServer,
  regeneratePhoneToken,
  getPhoneRemoteInfo,
  getTransfers,
  registerOutboundPath,
  getDropDirectory,
  toggleGlobalSharing,
} from '../services/phoneRemoteServer'

export function registerPhoneIpc() {
  ipcMain.handle('phone:get-info', async () => {
    return getPhoneRemoteInfo()
  })

  ipcMain.handle('phone:toggle-global-sharing', async (_event, enable: boolean) => {
    return toggleGlobalSharing(enable)
  })

  ipcMain.handle('phone:regenerate-token', async () => {
    return regeneratePhoneToken()
  })

  ipcMain.handle('phone:toggle', async (_event, enable: boolean) => {
    if (enable) {
      return startPhoneRemoteServer()
    } else {
      stopPhoneRemoteServer()
      return getPhoneRemoteInfo()
    }
  })

  ipcMain.handle('phone:get-transfers', async () => {
    return getTransfers()
  })

  ipcMain.handle('phone:send-file', async (_event, filePaths?: string[]) => {
    let paths = filePaths
    if (!paths || paths.length === 0) {
      const result = await dialog.showOpenDialog({
        title: 'AirDrop: Send File to Mobile Phone',
        properties: ['openFile', 'multiSelections'],
      })
      if (result.canceled || !result.filePaths.length) return []
      paths = result.filePaths
    }
    const sent = []
    const errors: string[] = []
    for (const p of paths) {
      const r = await registerOutboundPath(p)
      sent.push(...r.items)
      errors.push(...r.errors)
    }
    if (errors.length) {
      dialog.showMessageBox({ type: 'warning', title: 'Transfer problem', message: errors.join('\n') }).catch(() => {})
    }
    return sent
  })

  ipcMain.handle('phone:open-file', async (_event, filePath: string) => {
    if (!filePath) return false
    return shell.openPath(filePath)
  })

  ipcMain.handle('phone:show-in-folder', async (_event, filePath: string) => {
    if (!filePath) return false
    shell.showItemInFolder(filePath)
    return true
  })

  ipcMain.handle('phone:open-drops-folder', async () => {
    const dir = getDropDirectory()
    return shell.openPath(dir)
  })
}
