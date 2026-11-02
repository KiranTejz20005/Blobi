/**
 * Lyrics for the track that is playing, from LRCLIB (lrclib.net): a free, open lyrics
 * service that needs no key and carries line-synced lyrics for most songs.
 *
 * The renderer asks only when the person opens the lyrics view, so a track's artist,
 * title, album and length leave the PC only then, and only to lrclib.net. Answers are
 * kept for the session, so skipping back to a song does not ask again.
 */
import { ipcMain } from 'electron'

export interface Lyrics {
  /** Line-synced: each line with the second it starts at. */
  synced: { t: number; text: string }[] | null
  /** Unsynced fallback: just the lines. */
  plain: string[] | null
}

const TIMEOUT_MS = 6000
const HEADERS = { 'User-Agent': 'NotchForYou (https://github.com/KiranTejz20005/NotchForYou)' }

/** What was asked, so a repeat is free. null is a confirmed miss; a failed request is not kept. */
const cache = new Map<string, Lyrics | null>()

/** "[01:23.45] words" lines (a line may carry several stamps) into timed lines. */
const parseSynced = (lrc: string) =>
  lrc
    .split(/\r?\n/)
    .flatMap((line) => {
      const text = line.replace(/\[[^\]]*\]/g, '').trim()
      return [...line.matchAll(/\[(\d+):(\d+(?:\.\d+)?)\]/g)].map((stamp) => ({ t: Number(stamp[1]) * 60 + Number(stamp[2]), text }))
    })
    .filter((line) => line.text)
    .sort((a, b) => a.t - b.t)

interface Record {
  syncedLyrics?: string | null
  plainLyrics?: string | null
}

const toLyrics = (record: Record | undefined): Lyrics | null => {
  if (!record) return null
  const synced = record.syncedLyrics ? parseSynced(record.syncedLyrics) : []
  const plain = record.plainLyrics ? record.plainLyrics.split(/\r?\n/).map((line) => line.trim()) : []
  if (!synced.length && !plain.some(Boolean)) return null
  return { synced: synced.length ? synced : null, plain: plain.some(Boolean) ? plain : null }
}

const getJson = async (url: string): Promise<{ status: number; body: unknown }> => {
  const response = await fetch(url, { headers: HEADERS, signal: AbortSignal.timeout(TIMEOUT_MS) })
  return { status: response.status, body: response.ok ? await response.json() : null }
}

/** "Song (feat. X) - Remastered 2011" is "Song" to a lyrics database. */
const bare = (title: string) => title.replace(/\s*[([].*?[)\]]/g, '').replace(/\s+-\s+.*$/, '').trim() || title

export function registerLyricsIpc() {
  ipcMain.handle('lyrics:get', async (_event, artist: unknown, title: unknown, album: unknown, duration: unknown): Promise<Lyrics | null> => {
    if (typeof artist !== 'string' || typeof title !== 'string' || !title.trim()) return null
    const length = typeof duration === 'number' && Number.isFinite(duration) ? Math.round(duration) : 0
    const key = `${artist}\u0000${title}\u0000${length}`
    if (cache.has(key)) return cache.get(key) ?? null
    try {
      // The exact match first (it uses the length to tell versions apart), then a looser search.
      const exact = new URLSearchParams({ artist_name: artist, track_name: title, album_name: typeof album === 'string' ? album : '' })
      if (length > 0) exact.set('duration', String(length))
      const direct = await getJson(`https://lrclib.net/api/get?${exact}`)
      let found = direct.status === 200 ? toLyrics(direct.body as Record) : null
      if (!found) {
        const loose = await getJson(`https://lrclib.net/api/search?${new URLSearchParams({ track_name: bare(title), artist_name: artist })}`)
        const hits = Array.isArray(loose.body) ? (loose.body as Record[]) : []
        // Lyrics that are timed beat lyrics that are not.
        found = toLyrics(hits.find((hit) => hit.syncedLyrics) ?? hits.find((hit) => hit.plainLyrics))
      }
      cache.set(key, found)
      return found
    } catch {
      // Offline or slow: say nothing, and ask again next time.
      return null
    }
  })
}
