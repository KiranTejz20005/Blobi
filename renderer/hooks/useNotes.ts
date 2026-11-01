import { useEffect, useRef, useState } from 'react'
import { onStoreChange } from '../lib/store'

const SAVE_AFTER_MS = 400

/** The Notes widget's text. Saved a beat after typing stops, and on the way
 *  out, so folding the notch away mid-sentence loses nothing. */
export function useNotes() {
  const [text, setText] = useState('')
  const unsaved = useRef<string | null>(null)
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)

  const flush = () => {
    clearTimeout(timer.current)
    if (unsaved.current === null) return
    void window.bridge?.invoke('store:set', 'notes', unsaved.current)
    unsaved.current = null
  }

  useEffect(() => {
    window.bridge
      ?.invoke<string>('store:get', 'notes')
      .then((stored) => setText(stored ?? ''))
      .catch(() => {})
    const unsubscribe = onStoreChange<string>('notes', setText)
    return () => {
      unsubscribe?.()
      flush()
    }
  }, [])

  const edit = (next: string) => {
    setText(next)
    unsaved.current = next
    clearTimeout(timer.current)
    timer.current = setTimeout(flush, SAVE_AFTER_MS)
  }

  return { text, edit }
}
