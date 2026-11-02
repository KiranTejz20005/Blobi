/**
 * Sessions of coding tools that have no hook we can use (Codex, Antigravity), found by the
 * files they write while they work. A file written to a moment ago means the agent is working;
 * once it goes quiet the session reads as done. These are read-only: nothing can be answered.
 */
import { closeSync, openSync, readSync, readdirSync, statSync } from 'node:fs'
import { homedir } from 'node:os'
import { basename, join } from 'node:path'

export type FileSource = 'codex' | 'antigravity'

export interface FileAgent {
  id: string
  source: FileSource
  name: string
  cwd: string
  title: string
  /** When its file last changed. */
  mtime: number
}

/** A session quiet for longer than this is over, not running. */
const RECENT_MS = 90 * 1000

const mtimeOf = (file: string) => {
  try {
    return statSync(file).mtimeMs
  } catch {
    return 0
  }
}

const list = (dir: string) => {
  try {
    return readdirSync(dir).sort().reverse()
  } catch {
    return []
  }
}

const head = (file: string, bytes = 16384) => {
  try {
    const fd = openSync(file, 'r')
    try {
      const buf = Buffer.alloc(bytes)
      return buf.subarray(0, readSync(fd, buf, 0, bytes, 0)).toString('utf8')
    } finally {
      closeSync(fd)
    }
  } catch {
    return ''
  }
}

const clip = (text: string, max = 60) => {
  const flat = text.replace(/\s+/g, ' ').trim()
  return flat.length > max ? `${flat.slice(0, max - 1)}…` : flat
}

const codexMeta = new Map<string, { cwd: string; title: string }>()

/** cwd and first prompt from the head of a Codex rollout file (JSON lines). */
const readCodexMeta = (file: string) => {
  const known = codexMeta.get(file)
  if (known?.title) return known
  let cwd = known?.cwd ?? ''
  let title = ''
  for (const line of head(file).split('\n')) {
    if (!line.startsWith('{')) continue
    try {
      const row = JSON.parse(line)
      const p = row.payload ?? {}
      if (!cwd && typeof p.cwd === 'string') cwd = p.cwd
      if (!title && p.type === 'user_message' && typeof p.message === 'string') title = clip(p.message)
      if (!title && p.type === 'message' && p.role === 'user' && Array.isArray(p.content)) {
        const text = p.content.map((c: any) => c?.text ?? '').find((t: string) => t && !t.startsWith('<'))
        if (text) title = clip(text)
      }
    } catch {}
  }
  const meta = { cwd, title }
  codexMeta.set(file, meta)
  return meta
}

const codexSessions = (): FileAgent[] => {
  const root = join(homedir(), '.codex', 'sessions')
  const found: FileAgent[] = []
  let days = 0
  // sessions/YYYY/MM/DD/rollout-*.jsonl: only the newest couple of days can hold a live one.
  for (const y of list(root)) {
    for (const m of list(join(root, y))) {
      for (const d of list(join(root, y, m))) {
        if (days++ >= 2) return found
        const dir = join(root, y, m, d)
        for (const f of list(dir)) {
          if (!f.endsWith('.jsonl')) continue
          const file = join(dir, f)
          const mtime = mtimeOf(file)
          if (Date.now() - mtime > RECENT_MS) continue
          const meta = readCodexMeta(file)
          found.push({ id: `codex:${f}`, source: 'codex', name: basename(meta.cwd) || 'Codex', cwd: meta.cwd, title: meta.title, mtime })
        }
      }
    }
  }
  return found
}

const agTitles = new Map<string, { title: string; cwd: string }>()

/** The first request and the active file's folder, from the head of an Antigravity transcript. */
const readAgMeta = (file: string) => {
  const known = agTitles.get(file)
  if (known?.title) return known
  let title = ''
  let cwd = ''
  for (const line of head(file, 32768).split('\n')) {
    if (!line.startsWith('{')) continue
    try {
      const row = JSON.parse(line)
      if (row.type !== 'USER_INPUT' || typeof row.content !== 'string') continue
      const ask = /<USER_REQUEST>\s*([\s\S]*?)\s*<\/USER_REQUEST>/.exec(row.content)
      if (ask) title = clip(ask[1])
      const doc = /Active Document: (.+?) \(/.exec(row.content)
      // The nearest folder holding the file; its parent folder is usually the project.
      if (doc) cwd = doc[1].replace(/[\\/][^\\/]*$/, '')
      break
    } catch {}
  }
  const meta = { title, cwd }
  agTitles.set(file, meta)
  return meta
}

/** Antigravity writes brain/<conversation>/.system_generated/logs/transcript.jsonl as the agent works. */
const antigravitySessions = (): FileAgent[] => {
  const found: FileAgent[] = []
  for (const product of ['antigravity-ide', 'antigravity']) {
    const brain = join(homedir(), '.gemini', product, 'brain')
    for (const conversation of list(brain)) {
      const file = join(brain, conversation, '.system_generated', 'logs', 'transcript.jsonl')
      const mtime = mtimeOf(file)
      if (!mtime || Date.now() - mtime > RECENT_MS) continue
      const meta = readAgMeta(file)
      found.push({ id: `antigravity:${conversation}`, source: 'antigravity', name: basename(meta.cwd) || 'Antigravity', cwd: '', title: meta.title, mtime })
    }
  }
  return found
}

export const scanFileAgents = (): FileAgent[] => {
  const all = [...codexSessions(), ...antigravitySessions()]
  // Codex without a sessions folder (the desktop app): its log database changing is the only sign.
  if (!all.some((a) => a.source === 'codex')) {
    const mtime = Math.max(...['sqlite/codex.db-wal', 'sqlite/codex.db', 'logs_2.sqlite-wal'].map((f) => mtimeOf(join(homedir(), '.codex', f))))
    // A closed Codex writes nothing; an open one writes while it works.
    if (Date.now() - mtime < 25_000) all.push({ id: 'codex:app', source: 'codex', name: 'Codex', cwd: '', title: '', mtime })
  }
  return all
}
