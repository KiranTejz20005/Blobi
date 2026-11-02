/**
 * Claude Code sessions, live. Claude Code runs a "hook" command on its events; ours posts the
 * event to a small server here, on this machine only. A permission request is held open until
 * the notch answers it, and the answer goes back to Claude Code as the hook's output.
 */
import { BrowserWindow, ipcMain } from 'electron'
import { createServer, type ServerResponse } from 'node:http'
import { execFile } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, writeFileSync, copyFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { basename, dirname, join } from 'node:path'
import { scanFileAgents } from './agentFiles'

export const AGENTS_PORT = 47821
const HOOK_URL = `http://127.0.0.1:${AGENTS_PORT}/hook`
/** Answer the terminal's own prompt after this long, so Claude Code is never left waiting on a closed notch. */
const HOLD_MS = 9 * 60 * 1000
const STALE_MS = 6 * 60 * 60 * 1000
const QUIET_MS = 10 * 60 * 1000

type State = 'idle' | 'working' | 'waiting' | 'done'

/** A question Claude asks (the AskUserQuestion tool): what it asks, and the answers it offers. */
interface Question {
  question: string
  header: string
  options: { label: string; description: string }[]
  multiSelect: boolean
}

interface Pending {
  id: string
  tool: string
  /** One line on what it wants to do. */
  summary: string
  /** Set when this is a question rather than a permission. */
  questions?: Question[]
}

interface GitState {
  branch: string
  changed: number
  /** The first few changed files, as git prints them: status then path. */
  files: string[]
}

type Source = 'claude' | 'cursor' | 'codex' | 'antigravity'

interface Session {
  id: string
  /** Which coding tool this is. */
  source: Source
  name: string
  cwd: string
  state: State
  /** What the session was asked to do: its first prompt, which is its name in the notch. */
  title: string
  /** What it is doing, or what it said last. */
  detail: string
  updated: number
  pending: Pending | null
  /** The repository the session is working in, when it is one. */
  git: GitState | null
}

const sessions = new Map<string, Session>()
const held = new Map<string, { res: ServerResponse; timer: NodeJS.Timeout }>()
/** What each held request asked to run, so an answer can be handed back as part of it. */
const heldInput = new Map<string, Record<string, unknown>>()

const clip = (text: unknown, max = 140) => {
  const flat = String(text ?? '').replace(/\s+/g, ' ').trim()
  return flat.length > max ? `${flat.slice(0, max - 1)}…` : flat
}

/** The questions in an AskUserQuestion request, in the shape the notch shows. */
const questionsOf = (input: Record<string, unknown> | undefined): Question[] | undefined => {
  const raw = input?.questions
  if (!Array.isArray(raw)) return undefined
  const questions = raw
    .map((q): Question | null => {
      if (!q || typeof q !== 'object') return null
      const item = q as Record<string, unknown>
      const options = Array.isArray(item.options)
        ? item.options.flatMap((o) => (o && typeof o === 'object' && typeof (o as Record<string, unknown>).label === 'string' ? [{ label: clip((o as Record<string, unknown>).label, 60), description: clip((o as Record<string, unknown>).description, 100) }] : []))
        : []
      return typeof item.question === 'string' ? { question: clip(item.question, 240), header: clip(item.header, 24), options, multiSelect: item.multiSelect === true } : null
    })
    .filter((q): q is Question => q !== null)
  return questions.length ? questions : undefined
}

const summarise = (tool: string, input: Record<string, unknown> | undefined) => {
  const i = input ?? {}
  const pick = i.command ?? i.file_path ?? i.path ?? i.url ?? i.pattern ?? i.description ?? i.prompt
  return clip(pick ?? JSON.stringify(i), 160) || tool
}

/** git status for a session's folder, at most once every few seconds per session. */
const gitChecked = new Map<string, number>()
const refreshGit = (session: Session) => {
  if (!session.cwd || Date.now() - (gitChecked.get(session.id) ?? 0) < 4000) return
  gitChecked.set(session.id, Date.now())
  execFile('git', ['-C', session.cwd, 'status', '--porcelain=v1', '-b'], { timeout: 5000, windowsHide: true }, (error, stdout) => {
    const next: GitState | null = error
      ? null
      : (() => {
          const lines = stdout.split(/\r?\n/).filter(Boolean)
          const head = lines.shift() ?? ''
          const branch = head.replace(/^## /, '').replace(/^No commits yet on /, '').split('...')[0]
          return { branch, changed: lines.length, files: lines.slice(0, 6).map((line) => line.trim()) }
        })()
    if (JSON.stringify(next) === JSON.stringify(session.git)) return
    session.git = next
    broadcast()
  })
}

const snapshot = () =>
  [...sessions.values()]
    .filter((s) => Date.now() - s.updated < STALE_MS)
    // A session that stopped reporting mid-work (its terminal was closed) is not running.
    .map((s) => (s.state === 'working' && !s.pending && s.source !== 'codex' && s.source !== 'antigravity' && Date.now() - s.updated > QUIET_MS ? { ...s, state: 'idle' as State } : s))
    .sort((a, b) => Number(!!b.pending) - Number(!!a.pending) || b.updated - a.updated)

const broadcast = () => {
  const list = snapshot()
  for (const win of BrowserWindow.getAllWindows()) if (!win.isDestroyed()) win.webContents.send('agents:update', list)
}

const settle = (requestId: string, body: object) => {
  const entry = held.get(requestId)
  if (!entry) return
  clearTimeout(entry.timer)
  held.delete(requestId)
  entry.res.writeHead(200, { 'Content-Type': 'application/json' })
  entry.res.end(JSON.stringify(body))
}

const apply = (event: Record<string, any>, res: ServerResponse) => {
  const id = String(event.session_id ?? '')
  const name = String(event.hook_event_name ?? '')
  const reply = (body: object = {}) => {
    res.writeHead(200, { 'Content-Type': 'application/json' })
    res.end(JSON.stringify(body))
  }
  if (!id) return reply()

  if (name === 'SessionEnd') {
    sessions.delete(id)
    broadcast()
    return reply()
  }

  const cwd = String(event.cwd ?? sessions.get(id)?.cwd ?? '')
  const session: Session = sessions.get(id) ?? { id, source: 'claude', name: basename(cwd) || 'Claude Code', cwd, state: 'idle', title: '', detail: '', updated: 0, pending: null, git: null }
  session.cwd = cwd
  session.name = basename(cwd) || session.name
  session.updated = Date.now()
  sessions.set(id, session)
  refreshGit(session)

  switch (name) {
    case 'SessionStart':
      session.state = 'idle'
      session.detail = 'Ready'
      break
    case 'UserPromptSubmit':
      session.state = 'working'
      session.detail = clip(event.prompt)
      if (!session.title) session.title = clip(event.prompt, 60)
      session.pending = null
      break
    case 'PreToolUse':
    case 'PostToolUse':
      // A tool running means any earlier request was answered in the terminal.
      session.state = 'working'
      session.pending = null
      session.detail = `${event.tool_name ?? 'Working'} · ${summarise(String(event.tool_name ?? ''), event.tool_input)}`
      break
    case 'Notification':
      session.state = 'waiting'
      session.detail = clip(event.message) || 'Needs your attention'
      break
    case 'Stop':
      session.state = 'done'
      session.pending = null
      session.detail = clip(event.last_assistant_message) || 'Done'
      break
    case 'PermissionRequest': {
      const tool = String(event.tool_name ?? 'Tool')
      const requestId = `${id}:${Date.now()}`
      session.state = 'waiting'
      const questions = tool === 'AskUserQuestion' ? questionsOf(event.tool_input) : undefined
      session.pending = { id: requestId, tool, summary: questions?.[0]?.question ?? summarise(tool, event.tool_input), questions }
      session.detail = questions ? 'Has a question' : `Wants to use ${tool}`
      heldInput.set(requestId, (event.tool_input as Record<string, unknown> | undefined) ?? {})
      held.set(requestId, { res, timer: setTimeout(() => settle(requestId, {}), HOLD_MS) })
      // If Claude Code gives up first (its own timeout, or the user answered in the terminal), forget it.
      res.on('close', () => {
        if (!held.has(requestId)) return
        clearTimeout(held.get(requestId)!.timer)
        held.delete(requestId)
        heldInput.delete(requestId)
        if (session.pending?.id === requestId) session.pending = null
        broadcast()
      })
      broadcast()
      return
    }
    default:
      return reply()
  }
  broadcast()
  reply()
}

/** A Cursor hook event. Cursor names the session `conversation_id` and its folders `workspace_roots`. */
const applyCursor = (event: Record<string, any>, res: ServerResponse) => {
  // Never block Cursor: every reply lets it carry on.
  res.writeHead(200, { 'Content-Type': 'application/json' })
  res.end(JSON.stringify({ continue: true, permission: 'allow' }))
  const raw = String(event.conversation_id ?? event.session_id ?? '')
  if (!raw) return
  const id = `cursor:${raw}`
  const name = String(event.hook_event_name ?? '')
  const roots = Array.isArray(event.workspace_roots) ? event.workspace_roots : []
  const cwd = String(roots[0] ?? sessions.get(id)?.cwd ?? '')
  const session: Session = sessions.get(id) ?? { id, source: 'cursor', name: 'Cursor', cwd, state: 'idle', title: '', detail: '', updated: 0, pending: null, git: null }
  session.cwd = cwd
  session.name = basename(cwd) || session.name
  session.updated = Date.now()
  sessions.set(id, session)
  refreshGit(session)
  switch (name) {
    case 'beforeSubmitPrompt':
      session.state = 'working'
      session.detail = clip(event.prompt) || 'Working'
      if (!session.title) session.title = clip(event.prompt, 60)
      break
    case 'afterFileEdit':
      session.state = 'working'
      session.detail = `Edit · ${basename(String(event.file_path ?? ''))}`
      break
    case 'afterShellExecution':
    case 'beforeShellExecution':
      session.state = 'working'
      session.detail = `Shell · ${clip(event.command, 120)}`
      break
    case 'afterAgentResponse':
      session.detail = clip(event.text) || session.detail
      break
    case 'stop':
      session.state = 'done'
      session.detail = session.detail || 'Done'
      break
  }
  broadcast()
}

/** Codex and Antigravity: sessions inferred from the files they write (see agentFiles.ts). */
const WORKING_MS = 20_000
const syncFileAgents = () => {
  const seen = new Set<string>()
  let changed = false
  for (const a of scanFileAgents()) {
    seen.add(a.id)
    const state: State = Date.now() - a.mtime < WORKING_MS ? 'working' : 'done'
    const detail = state === 'working' ? 'Working' : 'Finished'
    const prev = sessions.get(a.id)
    if (prev && prev.state === state && prev.updated === a.mtime && prev.title === (a.title || prev.title)) continue
    const label = a.source === 'codex' ? 'Codex' : 'Antigravity'
    sessions.set(a.id, {
      id: a.id,
      source: a.source,
      name: a.name || label,
      cwd: a.cwd,
      state,
      title: a.title || prev?.title || label,
      detail,
      updated: a.mtime,
      pending: null,
      git: prev?.git ?? null,
    })
    changed = true
  }
  for (const [id, s] of sessions) {
    if ((s.source === 'codex' || s.source === 'antigravity') && !seen.has(id)) {
      sessions.delete(id)
      changed = true
    }
  }
  if (changed) broadcast()
}

// --- Setting Claude Code up ---

const settingsPath = () => join(homedir(), '.claude', 'settings.json')
const HOOKED = ['SessionStart', 'UserPromptSubmit', 'PreToolUse', 'Notification', 'Stop', 'SessionEnd', 'PermissionRequest']
const command = `curl -s -m 600 -X POST ${HOOK_URL} -H "Content-Type: application/json" --data-binary @-`
const ours = (hook: { command?: string }) => typeof hook?.command === 'string' && hook.command.includes(HOOK_URL)

const readSettings = (): Record<string, any> => {
  try {
    return JSON.parse(readFileSync(settingsPath(), 'utf8'))
  } catch {
    return {}
  }
}

const connected = () => {
  const hooks = readSettings().hooks ?? {}
  return HOOKED.every((event) => (hooks[event] ?? []).some((group: any) => (group.hooks ?? []).some(ours)))
}

const write = (settings: Record<string, any>) => {
  const file = settingsPath()
  mkdirSync(dirname(file), { recursive: true })
  // The user's own file: keep a copy of what was there before the first change.
  if (existsSync(file) && !existsSync(`${file}.notchforyou.bak`)) copyFileSync(file, `${file}.notchforyou.bak`)
  writeFileSync(file, `${JSON.stringify(settings, null, 2)}\n`)
}

// Cursor reads ~/.cursor/hooks.json: { version: 1, hooks: { event: [{ command }] } }.
const CURSOR_HOOKED = ['beforeSubmitPrompt', 'afterFileEdit', 'afterShellExecution', 'afterAgentResponse', 'stop']
const CURSOR_URL = `http://127.0.0.1:${AGENTS_PORT}/cursor`
const cursorCommand = `curl -s -m 10 -X POST ${CURSOR_URL} -H "Content-Type: application/json" --data-binary @-`
const cursorFile = () => join(homedir(), '.cursor', 'hooks.json')

const readCursor = (): Record<string, any> => {
  try {
    return JSON.parse(readFileSync(cursorFile(), 'utf8'))
  } catch {
    return {}
  }
}

const writeCursor = (config: Record<string, any>) => {
  const file = cursorFile()
  mkdirSync(dirname(file), { recursive: true })
  if (existsSync(file) && !existsSync(`${file}.notchforyou.bak`)) copyFileSync(file, `${file}.notchforyou.bak`)
  writeFileSync(file, `${JSON.stringify(config, null, 2)}\n`)
}

const connectCursor = () => {
  // Only where Cursor is installed.
  if (!existsSync(join(homedir(), '.cursor'))) return
  const config = readCursor()
  config.version ??= 1
  const hooks = (config.hooks ??= {})
  for (const event of CURSOR_HOOKED) {
    const list: any[] = (hooks[event] ??= [])
    if (!list.some((h) => typeof h?.command === 'string' && h.command.includes(CURSOR_URL))) list.push({ command: cursorCommand })
  }
  writeCursor(config)
}

const disconnectCursor = () => {
  if (!existsSync(cursorFile())) return
  const config = readCursor()
  const hooks = config.hooks ?? {}
  for (const event of Object.keys(hooks)) {
    hooks[event] = (hooks[event] as any[]).filter((h) => !(typeof h?.command === 'string' && h.command.includes(CURSOR_URL)))
    if (!hooks[event].length) delete hooks[event]
  }
  writeCursor(config)
}

const connect = () => {
  connectCursor()
  const settings = readSettings()
  const hooks = (settings.hooks ??= {})
  for (const event of HOOKED) {
    const groups: any[] = (hooks[event] ??= [])
    if (groups.some((group) => (group.hooks ?? []).some(ours))) continue
    groups.push({ hooks: [{ type: 'command', command, timeout: event === 'PermissionRequest' ? 600 : 10 }] })
  }
  write(settings)
}

const disconnect = () => {
  disconnectCursor()
  const settings = readSettings()
  const hooks = settings.hooks ?? {}
  for (const event of Object.keys(hooks)) {
    hooks[event] = (hooks[event] as any[])
      .map((group) => ({ ...group, hooks: (group.hooks ?? []).filter((hook: any) => !ours(hook)) }))
      .filter((group) => group.hooks.length)
    if (!hooks[event].length) delete hooks[event]
  }
  if (!Object.keys(hooks).length) delete settings.hooks
  write(settings)
}

export function registerAgentsIpc() {
  const server = createServer((req, res) => {
    if (req.method !== 'POST' || (req.url !== '/hook' && req.url !== '/cursor')) {
      res.writeHead(404).end()
      return
    }
    let body = ''
    req.on('data', (chunk) => {
      body += chunk
      if (body.length > 2_000_000) req.destroy()
    })
    req.on('end', () => {
      try {
        const event = JSON.parse(body)
        if (req.url === '/cursor') applyCursor(event, res)
        else apply(event, res)
      } catch {
        res.writeHead(400).end()
      }
    })
  })
  // Loopback only: nothing off this machine can reach it.
  server.on('error', () => {})
  server.listen(AGENTS_PORT, '127.0.0.1')

  syncFileAgents()
  setInterval(syncFileAgents, 2000).unref()

  ipcMain.handle('agents:get', () => ({ sessions: snapshot(), connected: connected() }))
  ipcMain.handle('agents:connect', () => {
    connect()
    return connected()
  })
  ipcMain.handle('agents:disconnect', () => {
    disconnect()
    return connected()
  })
  ipcMain.handle('agents:decide', (_event, requestId: unknown, allow: unknown, answers?: unknown) => {
    if (typeof requestId !== 'string') return
    // An answered question: the answers go back as part of the tool's own input, keyed by the
    // question they answer. If this Claude Code does not read them it asks again in the terminal.
    const given =
      answers && typeof answers === 'object'
        ? Object.fromEntries(Object.entries(answers as Record<string, unknown>).filter(([, v]) => typeof v === 'string'))
        : null
    const input = heldInput.get(requestId)
    heldInput.delete(requestId)
    settle(
      requestId,
      allow
        ? {
            hookSpecificOutput: {
              hookEventName: 'PermissionRequest',
              decision: given && Object.keys(given).length ? { behavior: 'allow', updatedInput: { ...(input ?? {}), answers: given } } : { behavior: 'allow' },
            },
          }
        : { hookSpecificOutput: { hookEventName: 'PermissionRequest', decision: { behavior: 'deny', message: 'Denied from NotchForYou' } } },
    )
    for (const s of sessions.values()) if (s.pending?.id === requestId) (s.pending = null), (s.state = 'working')
    broadcast()
  })
}
