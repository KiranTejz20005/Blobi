import { ipcMain } from 'electron'
import {
  startPhoneRemoteServer,
  stopPhoneRemoteServer,
  regeneratePhoneToken,
  getPhoneRemoteInfo,
} from '../services/phoneRemoteServer'

export function registerPhoneIpc() {
  ipcMain.handle('phone:get-info', async () => {
    return getPhoneRemoteInfo()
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
}
