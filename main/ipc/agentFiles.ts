/**
 * Sessions of coding tools that have no hook we can use (Codex, Antigravity), found by the
 * files they write while they work. A file written to a moment ago means the agent is working;
 * once it goes quiet the session reads as done. These are read-only: nothing can be answered.
 */
import { closeSync, openSync, readSync, readdirSync, statSync, existsSync, readFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { basename, join } from 'node:path'
import { buildFileDiff } from '../../shared/diffEngine'
import type { FileDiff } from '../../shared/types/diff'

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

export interface FileAgentMessage {
  id: string
  role: 'user' | 'assistant' | 'tool'
  text: string
  timestamp: number
}

export const getAgentTranscript = (sessionId: string): FileAgentMessage[] => {
  if (sessionId.startsWith('antigravity:')) {
    const conversationId = sessionId.replace('antigravity:', '')
    const msgs: FileAgentMessage[] = []
    for (const product of ['antigravity-ide', 'antigravity']) {
      const logsDir = join(homedir(), '.gemini', product, 'brain', conversationId, '.system_generated', 'logs')
      const fullFile = join(logsDir, 'transcript_full.jsonl')
      const file = existsSync(fullFile) ? fullFile : join(logsDir, 'transcript.jsonl')
      if (!existsSync(file)) continue
      try {
        const lines = readFileSync(file, 'utf8').split('\n').filter(Boolean)
        for (const line of lines.slice(-80)) {
          try {
            const row = JSON.parse(line)
            const time = row.created_at ? new Date(row.created_at).getTime() : Date.now()
            if (row.type === 'USER_INPUT' && typeof row.content === 'string') {
              const ask = /<USER_REQUEST>\s*([\s\S]*?)\s*<\/USER_REQUEST>/.exec(row.content)
              let text = ask ? ask[1].trim() : row.content.trim()
              text = text.replace(/<truncated\s+\d+\s+bytes>/gi, '').trim()
              if (text) msgs.push({ id: `ag-${row.step_index ?? Math.random()}-u`, role: 'user', text, timestamp: time })
            } else if (row.type === 'PLANNER_RESPONSE') {
              if (row.content && typeof row.content === 'string') {
                const text = row.content.replace(/<truncated\s+\d+\s+bytes>/gi, '').trim()
                if (text) msgs.push({ id: `ag-${row.step_index ?? Math.random()}-a`, role: 'assistant', text, timestamp: time })
              } else if (Array.isArray(row.tool_calls) && row.tool_calls.length) {
                const summary = row.tool_calls
                  .map((tc: any) => tc.args?.toolSummary || tc.args?.CommandLine || tc.name)
                  .filter(Boolean)
                  .join(' · ')
                if (summary) msgs.push({ id: `ag-${row.step_index ?? Math.random()}-t`, role: 'tool', text: summary, timestamp: time })
              }
            }
          } catch {}
        }
      } catch {}
      if (msgs.length) return msgs
    }
    return msgs
  }

  if (sessionId.startsWith('codex:')) {
    const filename = sessionId.replace('codex:', '')
    const root = join(homedir(), '.codex', 'sessions')
    const msgs: FileAgentMessage[] = []
    for (const y of list(root)) {
      for (const m of list(join(root, y))) {
        for (const d of list(join(root, y, m))) {
          const file = join(root, y, m, d, filename)
          if (!existsSync(file)) continue
          try {
            const lines = readFileSync(file, 'utf8').split('\n').filter(Boolean)
            for (let i = 0; i < lines.length; i++) {
              try {
                const row = JSON.parse(lines[i])
                const p = row.payload ?? {}
                const time = row.timestamp ? new Date(row.timestamp).getTime() : Date.now()
                if (p.type === 'user_message' && typeof p.message === 'string' && p.message.trim()) {
                  msgs.push({ id: `cdx-${i}-u`, role: 'user', text: p.message.trim(), timestamp: time })
                } else if (p.type === 'message' && p.role === 'user' && Array.isArray(p.content)) {
                  const text = p.content.map((c: any) => c?.text ?? '').join('\n').trim()
                  if (text && !text.startsWith('<')) msgs.push({ id: `cdx-${i}-u`, role: 'user', text, timestamp: time })
                } else if (p.type === 'assistant_message' || (p.type === 'message' && p.role === 'assistant')) {
                  const text = typeof p.message === 'string' ? p.message : Array.isArray(p.content) ? p.content.map((c: any) => c?.text ?? '').join('\n') : ''
                  if (text.trim()) msgs.push({ id: `cdx-${i}-a`, role: 'assistant', text: text.trim(), timestamp: time })
                }
              } catch {}
            }
          } catch {}
          if (msgs.length) return msgs
        }
      }
    }
    return msgs
  }

  return []
}

export const getAgentDiffs = (sessionId: string): FileDiff[] => {
  if (sessionId.startsWith('antigravity:')) {
    const conversationId = sessionId.replace('antigravity:', '')
    const diffs: FileDiff[] = []
    for (const product of ['antigravity-ide', 'antigravity']) {
      const logsDir = join(homedir(), '.gemini', product, 'brain', conversationId, '.system_generated', 'logs')
      const fullFile = join(logsDir, 'transcript_full.jsonl')
      const file = existsSync(fullFile) ? fullFile : join(logsDir, 'transcript.jsonl')
      if (!existsSync(file)) continue
      try {
        const lines = readFileSync(file, 'utf8').split('\n').filter(Boolean)
        for (const line of lines.slice(-120)) {
          try {
            const row = JSON.parse(line)
            if (row.type === 'PLANNER_RESPONSE' && Array.isArray(row.tool_calls)) {
              for (const tc of row.tool_calls) {
                if (tc.name === 'edit_file' || tc.name === 'write_file' || tc.name === 'Edit' || tc.name === 'Write') {
                  const d = buildFileDiff(tc.name, tc.args, sessionId)
                  if (d) diffs.unshift(d)
                }
              }
            }
          } catch {}
        }
      } catch {}
      if (diffs.length) return diffs.slice(0, 40)
    }
    return diffs
  }

  return []
}
