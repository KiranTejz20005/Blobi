import { notchWindows } from './display'
import { readStore, writeStore } from './store'
import { updateTrayMenu } from './tray'

let hidden = readStore().settings?.notchHidden === true

export function isNotchHidden(): boolean {
  return hidden
}

const broadcast = (visible: boolean) => {
  for (const [, win] of notchWindows()) {
    if (!win.isDestroyed()) win.webContents.send('notch:visibility', visible)
  }
}

export function applyNotchVisibility(): void {
  for (const [, win] of notchWindows()) {
    if (win.isDestroyed()) continue
    if (hidden) win.hide()
    else win.show()
  }
  updateTrayMenu()
}

export function setNotchHidden(value: boolean): void {
  hidden = value
  const store = readStore()
  writeStore({ ...store, settings: { ...store.settings, notchHidden: value } })
  applyNotchVisibility()
  broadcast(!value)
}

/** Toggles whether notch windows are shown; returns hidden after toggle. */
export function toggleNotchHidden(): boolean {
  setNotchHidden(!hidden)
  return hidden
}
