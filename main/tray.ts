import { app, Menu, nativeImage, Tray } from 'electron'
import fs from 'fs'
import path from 'path'
import { isNotchHidden, toggleNotchHidden } from './notchVisibility'
import { openSettingsWindow } from './settingsWindow'

let tray: Tray | null = null

const iconPath = (): string | null => {
  const root = path.join(process.cwd(), 'resources')
  const candidates = [
    path.join(root, 'icon.png'),
    path.join(root, 'icon.ico'),
    path.join(app.getAppPath(), '..', 'resources', 'icon.png'),
    path.join(app.getAppPath(), '..', 'resources', 'icon.ico'),
    path.join(import.meta.dirname, '..', 'resources', 'icon.png'),
    path.join(import.meta.dirname, '..', 'resources', 'icon.ico'),
  ]
  return candidates.find((candidate) => fs.existsSync(candidate)) ?? null
}

const trayImage = () => {
  const file = iconPath()
  if (file) {
    const image = nativeImage.createFromPath(file)
    if (!image.isEmpty()) {
      const sized = image.getSize().width > 20 ? image.resize({ width: 16, height: 16 }) : image
      if (process.platform === 'win32') sized.setTemplateImage(false)
      return sized
    }
  }
  // Fallback so the tray entry is still visible if paths differ in dev.
  const fallback = nativeImage.createFromDataURL(
    'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAABAAAAAQCAYAAAAf8/9hAAAAF0lEQVQ4T2NkYGD4z0AEYBxVSFUBAO0BBQf+0n5AAAAAAElFTkSuQmCC',
  )
  return fallback.resize({ width: 16, height: 16 })
}

export function updateTrayMenu(): void {
  if (!tray) return
  const hidden = isNotchHidden()
  tray.setToolTip(hidden ? 'Blobi — notch hidden' : 'Blobi — notch visible')
  tray.setContextMenu(
    Menu.buildFromTemplate([
      {
        label: hidden ? 'Show notch' : 'Hide notch',
        click: () => toggleNotchHidden(),
      },
      { type: 'separator' },
      {
        label: 'Settings…',
        click: () => openSettingsWindow(),
      },
      { type: 'separator' },
      {
        label: 'Quit Blobi',
        click: () => app.quit(),
      },
    ]),
  )
}

export function createTray(): void {
  if (tray) return
  tray = new Tray(trayImage())
  tray.setToolTip('Blobi')
  updateTrayMenu()
  tray.on('double-click', () => toggleNotchHidden())
}

export function destroyTray(): void {
  tray?.destroy()
  tray = null
}
