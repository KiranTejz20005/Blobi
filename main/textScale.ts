/**
 * Text size. The notch is laid out in fixed pixels, so it scales as a whole,
 * as iOS's Display Zoom does: words and the cards around them grow together and
 * nothing overflows. 'auto' follows Windows' Accessibility > Text size.
 *
 * A page zoom means the renderer's coordinates are no longer screen ones;
 * main.ts converts them where the two meet (the hit test, the pointer).
 */
import { execFile } from 'child_process'
import { notchWindows } from './display'
import { readStore } from './store'

const LEVELS: Record<string, number> = { default: 1, large: 1.15, larger: 1.3, largest: 1.5 }
const MAX = 1.5
/** The widest the notch's views get before scaling; a narrow screen scales less so they still fit. */
const WIDEST_VIEW = 1060
/** Windows sends no event when its text size changes. */
const RECHECK_MS = 60_000

let windowsScale = 1
let timer: ReturnType<typeof setInterval> | undefined

/** Windows' text scale, 1–2.25; the value is absent until it has been changed. */
const readWindowsScale = () =>
  new Promise<number>((resolve) => {
    execFile('reg', ['query', 'HKCU\\Software\\Microsoft\\Accessibility', '/v', 'TextScaleFactor'], { windowsHide: true }, (error, stdout) => {
      const percent = error ? NaN : Number.parseInt(/TextScaleFactor\s+REG_DWORD\s+(0x[0-9a-f]+)/i.exec(stdout)?.[1] ?? '', 16)
      resolve(Number.isFinite(percent) ? percent / 100 : 1)
    })
  })

/** Sets each notch's zoom from the setting; called at load and on every settings save. */
export const applyTextScale = () => {
  const chosen = String(readStore().settings?.textSize ?? 'auto')
  const wanted = Math.min(MAX, LEVELS[chosen] ?? windowsScale)
  for (const [, window] of notchWindows()) {
    const fit = window.getBounds().width / WIDEST_VIEW
    const zoom = Math.max(1, Math.min(wanted, fit))
    if (window.webContents.getZoomFactor() !== zoom) window.webContents.setZoomFactor(zoom)
  }
}

export const startTextScale = () => {
  const check = () =>
    void readWindowsScale().then((scale) => {
      if (scale === windowsScale) return
      windowsScale = scale
      applyTextScale()
    })
  check()
  timer = setInterval(check, RECHECK_MS)
}

export const stopTextScale = () => clearInterval(timer)
