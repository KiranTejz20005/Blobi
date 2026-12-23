import { useEffect, useState } from 'react'
import type { NowPlaying } from './useNowPlaying'

/** Mirrors Lyrics in main/ipc/lyrics.ts. */
export interface Lyrics {
  synced: { t: number; text: string }[] | null
  plain: string[] | null
}

/** SMTC reports seconds from most players; a few report milliseconds. Normalised to seconds. */
const seconds = (value: number, duration: number) => (duration > 36000 ? value / 1000 : value)

/** Index of the lyric line currently being sung. */
export const activeLyricIndex = (lines: { t: number }[], position: number) => {
  let active = -1
  for (let i = 0; i < lines.length; i++) {
    if (lines[i].t <= position + 0.2) active = i
    else break
  }
  return active
}

/** One synced line for compact bar display. */
export const syncedLyricLine = (lines: { t: number; text: string }[] | null, position: number): string | null => {
  if (!lines?.length) return null
  const idx = Math.max(0, activeLyricIndex(lines, position))
  const text = lines[idx]?.text?.trim()
  return text || null
}

/**
 * The lyrics of the track playing, once asked for. `enabled` is the person opening the
 * lyrics view: nothing is looked up before that. `undefined` while it loads, null when
 * there are none.
 */
export function useLyrics(media: NowPlaying, enabled: boolean): Lyrics | null | undefined {
  const [lyrics, setLyrics] = useState<Lyrics | null | undefined>(undefined)

  useEffect(() => {
    if (!enabled) return
    let live = true
    setLyrics(undefined)
    void window.bridge
      ?.invoke<Lyrics | null>('lyrics:get', media.artist, media.title, media.album, seconds(media.duration, media.duration))
      .then((found) => live && setLyrics(found))
      .catch(() => live && setLyrics(null))
    return () => {
      live = false
    }
  }, [enabled, media.artist, media.title, media.album])

  return lyrics
}

/**
 * Where the track is now, in seconds. The player reports its position only when something
 * changes, so between reports it is carried forward by the clock while the music plays.
 */
export function useLivePosition(media: NowPlaying, active: boolean): { position: number; duration: number } {
  const duration = seconds(media.duration, media.duration)
  const reported = seconds(media.position, media.duration)
  const [now, setNow] = useState(() => performance.now())
  const [from, setFrom] = useState({ at: now, position: reported })

  // A fresh report: start counting from it.
  useEffect(() => {
    const at = performance.now()
    setFrom({ at, position: reported })
    setNow(at)
  }, [reported, media.isPlaying, media.title])

  useEffect(() => {
    if (!active || !media.isPlaying) return
    const tick = setInterval(() => setNow(performance.now()), 250)
    return () => clearInterval(tick)
  }, [active, media.isPlaying])

  const position = media.isPlaying ? from.position + (now - from.at) / 1000 : from.position
  return { position: duration > 0 ? Math.min(position, duration) : position, duration }
}
