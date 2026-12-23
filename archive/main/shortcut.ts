/**
 * Global shortcuts: toggle the notch (Ctrl+Alt+Space) and Control Center
 * (Ctrl+Alt+H) on the display under the cursor.
 */
import { globalShortcut, screen } from 'electron'
import { notchWindows } from './display'
import { toggleNotchHidden } from './notchVisibility'
import { readStore } from './store'

const NOTCH_ACCEL = 'Control+Alt+Space'
const HUD_ACCEL = 'Control+Alt+H'
const HIDE_ACCEL = 'Control+Alt+B'

let notchRegistered = false
let hudRegistered = false
let hideRegistered = false

const windowAtCursor = () => {
  const here = String(screen.getDisplayNearestPoint(screen.getCursorScreenPoint()).id)
  const windows = notchWindows()
  return (windows.find(([id]) => id === here) ?? windows[0])?.[1]
}

const toggleNotch = () => {
  const window = windowAtCursor()
  if (window?.isVisible()) window.webContents.send('notch:toggle')
}

const toggleHud = () => {
  const window = windowAtCursor()
  if (window?.isVisible()) window.webContents.send('notch:control-center-toggle')
}

/** Follows settings; called at start and whenever settings are saved. */
export const applyShortcut = () => {
  const settings = readStore().settings ?? {}
  const wantNotch = settings.keyboardShortcut !== false
  const wantHud = settings.controlCenterShortcut !== false

  if (wantNotch !== notchRegistered) {
    if (wantNotch) notchRegistered = globalShortcut.register(NOTCH_ACCEL, toggleNotch)
    else {
      globalShortcut.unregister(NOTCH_ACCEL)
      notchRegistered = false
    }
  }

  if (wantHud !== hudRegistered) {
    if (wantHud) hudRegistered = globalShortcut.register(HUD_ACCEL, toggleHud)
    else {
      globalShortcut.unregister(HUD_ACCEL)
      hudRegistered = false
    }
  }

  const wantHide = settings.notchHideShortcut !== false
  if (wantHide !== hideRegistered) {
    if (wantHide) hideRegistered = globalShortcut.register(HIDE_ACCEL, () => void toggleNotchHidden())
    else {
      globalShortcut.unregister(HIDE_ACCEL)
      hideRegistered = false
    }
  }
}

/** For Settings: `active` is false when another app already holds the keys. */
export const shortcutState = () => ({
  label: 'Ctrl + Alt + Space',
  active: notchRegistered,
  controlCenterLabel: 'Ctrl + Alt + H',
  controlCenterActive: hudRegistered,
  hideNotchLabel: 'Ctrl + Alt + B',
  hideNotchActive: hideRegistered,
})

export const stopShortcut = () => {
  globalShortcut.unregisterAll()
  notchRegistered = false
  hudRegistered = false
  hideRegistered = false
}
