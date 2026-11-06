import { ipcMain } from 'electron'
import { clearNotifications, dismissNotification, listNotifications } from '../services/notificationHistory'

export function registerNotificationsIpc(): void {
  ipcMain.handle('notifications:list', () => listNotifications())
  ipcMain.handle('notifications:dismiss', (_event, id: unknown) => {
    if (typeof id === 'string') dismissNotification(id)
  })
  ipcMain.handle('notifications:clear', () => clearNotifications())
}
