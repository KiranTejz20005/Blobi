/**
 * The way to the notch without a mouse: a global shortcut toggles it on the
 * display the pointer is on, and the renderer then takes keyboard focus (Tab
 * moves through it, Esc closes it).
 */
import { globalShortcut, screen } from 'electron'
import { notchWindows } from './display'
import { readStore } from './store'

const ACCELERATOR = 'Control+Alt+Space'

let registered = false

const toggle = () => {
  const here = String(screen.getDisplayNearestPoint(screen.getCursorScreenPoint()).id)
  const windows = notchWindows()
  // With a notch on one display only, it opens there wherever the pointer is.
  const window = (windows.find(([id]) => id === here) ?? windows[0])?.[1]
  // Hidden for a fullscreen app: nothing to open.
  if (window?.isVisible()) window.webContents.send('notch:toggle')
}

/** Follows the setting; called at start and whenever settings are saved. */
export const applyShortcut = () => {
  const wanted = readStore().settings?.keyboardShortcut !== false
  if (wanted === registered) return
  if (wanted) registered = globalShortcut.register(ACCELERATOR, toggle)
  else {
    globalShortcut.unregister(ACCELERATOR)
    registered = false
  }
}

/** For Settings: `active` is false when another app already holds the keys. */
export const shortcutState = () => ({ label: 'Ctrl + Alt + Space', active: registered })

export const stopShortcut = () => {
  globalShortcut.unregisterAll()
  registered = false
}
