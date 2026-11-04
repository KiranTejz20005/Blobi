/**
 * License IPC Handlers for NotchForYou.
 * Exposes license status, purchase initiation, auth, and device management to the renderer.
 */

import { ipcMain } from 'electron'
import { desktopLicenseService } from '../license'

export function registerLicenseIpc(): void {
  // Get current license status
  ipcMain.handle('license:get-status', async () => {
    return desktopLicenseService.getState()
  })

  // Quick check for Pro features
  ipcMain.handle('license:is-pro', async () => {
    return desktopLicenseService.isProUnlocked()
  })

  // Fetch current live pricing
  ipcMain.handle('license:get-pricing', async () => {
    return await desktopLicenseService.getPricingStatus()
  })

  // Open checkout or initiate store purchase
  ipcMain.handle('license:initiate-purchase', async () => {
    const provider = desktopLicenseService.getPurchaseProvider()
    return await provider.initiatePurchase()
  })

  // Restore purchases
  ipcMain.handle('license:restore-purchases', async () => {
    const provider = desktopLicenseService.getPurchaseProvider()
    return await provider.restorePurchases()
  })

  // Sign in with Supabase Auth token
  ipcMain.handle('license:sign-in', async (_event, payload: { accessToken: string; userEmail: string; userId: string }) => {
    if (!payload?.accessToken || !payload?.userEmail || !payload?.userId) return false
    return await desktopLicenseService.signIn(payload.accessToken, payload.userEmail, payload.userId)
  })

  // Sign out
  ipcMain.handle('license:sign-out', async () => {
    await desktopLicenseService.signOut()
    return true
  })

  // Refresh entitlement status
  ipcMain.handle('license:refresh', async () => {
    return await desktopLicenseService.revalidate()
  })

  // List active devices
  ipcMain.handle('license:list-devices', async () => {
    return await desktopLicenseService.listDevices()
  })

  // Deactivate a device
  ipcMain.handle('license:deactivate-device', async (_event, deviceId: unknown) => {
    if (typeof deviceId !== 'string') return false
    return await desktopLicenseService.deactivateDevice(deviceId)
  })
}
