import { useEffect, useState } from 'react'

/** Pixels to keep clear of Chrome/Edge/Cursor window controls (Win11 title bar). */
export const MENU_BAR_WINDOW_CONTROLS_GUTTER = 140

/** When a browser or IDE is focused on this display, shift the menu strip left. */
export function useReserveWindowChrome(): boolean {
  const [reserve, setReserve] = useState(false)

  useEffect(() => {
    void window.bridge?.invoke<boolean>('notch:reserve-chrome').then((v) => setReserve(Boolean(v)))
    return window.bridge?.on<boolean>('notch:reserve-chrome', setReserve)
  }, [])

  return reserve
}
