import { useCallback, useEffect, useState } from 'react'

export interface NotificationItem {
  id: string
  app: string
  title: string
  body: string
  at: number
}

export function useNotificationHistory() {
  const [items, setItems] = useState<NotificationItem[]>([])

  const refresh = useCallback(async () => {
    try {
      const list = await window.bridge?.invoke<NotificationItem[]>('notifications:list')
      if (Array.isArray(list)) setItems(list)
    } catch {
      setItems([])
    }
  }, [])

  useEffect(() => {
    void refresh()
    return window.bridge?.on('notifications:updated', () => void refresh())
  }, [refresh])

  const dismiss = (id: string) => void window.bridge?.invoke('notifications:dismiss', id).then(refresh)
  const clear = () => void window.bridge?.invoke('notifications:clear').then(refresh)

  return { items, refresh, dismiss, clear }
}
