/**
 * Flow Voice Push-to-Talk Dictation IPC & Hotkey Service.
 * Allows instant speech-to-text with auto-paste into the active window.
 */
import { clipboard, globalShortcut, ipcMain, screen } from 'electron'
import { exec } from 'child_process'
import { notchWindows } from '../display'
import type { FlowState } from '../../shared/types/flow'

const FLOW_ACCELERATOR = 'Control+Shift+Space'
let registered = false

let currentState: FlowState = {
  active: false,
  phase: 'idle',
  text: '',
}

/** Broadcasts an event to all notch windows */
const broadcast = (channel: string, data?: unknown) => {
  for (const [, win] of notchWindows()) {
    if (win && !win.isDestroyed()) {
      win.webContents.send(channel, data)
    }
  }
}

/** Toggles or activates Flow dictation */
const triggerFlow = () => {
  const here = String(screen.getDisplayNearestPoint(screen.getCursorScreenPoint()).id)
  const windows = notchWindows()
  const window = (windows.find(([id]) => id === here) ?? windows[0])?.[1]

  if (window && !window.isDestroyed()) {
    window.webContents.send('flow:toggle')
  }
}

/** Simulates keyboard paste (Ctrl+V) into active application on Windows */
const simulatePaste = () => {
  if (process.platform === 'win32') {
    // Delay slightly so focus returns to the target window
    setTimeout(() => {
      exec(
        `powershell -NoProfile -Command "Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.SendKeys]::SendWait('^v')"`,
        (err) => {
          if (err) {
            console.error('[Flow] Failed to simulate Ctrl+V:', err.message)
          }
        },
      )
    }, 120)
  }
}

export function registerFlowIpc() {
  // Register global push-to-talk hotkey
  try {
    if (!registered) {
      registered = globalShortcut.register(FLOW_ACCELERATOR, triggerFlow)
    }
  } catch (e) {
    console.warn('[Flow] Failed to register shortcut:', e)
  }

  // Paste text into active window
  ipcMain.handle('flow:paste', async (_event, text: string, autoPaste = true) => {
    if (typeof text !== 'string' || !text.trim()) {
      return { success: false, error: 'Empty text' }
    }

    try {
      clipboard.writeText(text)
      if (autoPaste) {
        simulatePaste()
      }
      return { success: true }
    } catch (err: any) {
      return { success: false, error: err?.message ?? 'Clipboard error' }
    }
  })

  // Copy text to clipboard only
  ipcMain.handle('flow:copy', async (_event, text: string) => {
    if (typeof text === 'string') {
      clipboard.writeText(text)
      return { success: true }
    }
    return { success: false }
  })

  // Get current Flow status and shortcut
  ipcMain.handle('flow:get-state', async () => ({
    state: currentState,
    shortcut: FLOW_ACCELERATOR,
    registered,
  }))

  // Update Flow state from renderer
  ipcMain.handle('flow:set-state', async (_event, nextState: FlowState) => {
    currentState = nextState
    broadcast('flow:state-changed', currentState)
    return { success: true }
  })
}

export function stopFlowShortcut() {
  if (registered) {
    try {
      globalShortcut.unregister(FLOW_ACCELERATOR)
    } catch {}
    registered = false
  }
}
