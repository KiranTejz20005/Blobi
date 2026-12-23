import { useCallback, useEffect, useRef, useState } from 'react'
import { onStoreChange } from '../lib/store'

/**
 * A value kept on disk under `key` (the same store as the tasks and notes), shared
 * across every notch window. `set` takes the new value or a function of the old one,
 * and saves straight away.
 */
export function useStored<T>(key: string, initial: T): [T, (next: T | ((previous: T) => T)) => void, boolean] {
  const [value, setValue] = useState<T>(initial)
  const [loaded, setLoaded] = useState(false)
  const latest = useRef(value)
  latest.current = value

  useEffect(() => {
    let cancelled = false
    window.bridge
      ?.invoke<T | undefined>('store:get', key)
      .then((stored) => {
        if (!cancelled && stored !== undefined && stored !== null) setValue(stored)
      })
      .catch(() => {})
      .finally(() => !cancelled && setLoaded(true))
    const unsubscribe = onStoreChange<T>(key, setValue)
    return () => {
      cancelled = true
      unsubscribe?.()
    }
  }, [key])

  const set = useCallback(
    (next: T | ((previous: T) => T)) => {
      const resolved = typeof next === 'function' ? (next as (p: T) => T)(latest.current) : next
      latest.current = resolved
      setValue(resolved)
      void window.bridge?.invoke('store:set', key, resolved)
    },
    [key],
  )

  return [value, set, loaded]
}
