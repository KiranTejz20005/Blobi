import { useCallback, useEffect, useState } from 'react'

export interface ClipboardEntry {
  id: string
  text: string
  pinned: boolean
  at: number
}

export function useClipboardHistory() {
  const [items, setItems] = useState<ClipboardEntry[]>([])

  const refresh = useCallback(async () => {
    try {
      const list = await window.bridge?.invoke<ClipboardEntry[]>('clipboard:list')
      if (Array.isArray(list)) setItems(list)
    } catch {
      setItems([])
    }
  }, [])

  useEffect(() => {
    void refresh()
    return window.bridge?.on('clipboard:updated', () => void refresh())
  }, [refresh])

  const copy = (id: string) => void window.bridge?.invoke('clipboard:copy', id).then(refresh)
  const pin = (id: string) => void window.bridge?.invoke('clipboard:pin', id).then(refresh)
  const remove = (id: string) => void window.bridge?.invoke('clipboard:delete', id).then(refresh)
  const clear = () => void window.bridge?.invoke('clipboard:clear').then(refresh)

  return { items, refresh, copy, pin, remove, clear }
}
