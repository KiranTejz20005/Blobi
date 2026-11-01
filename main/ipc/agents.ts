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

export const AGENTS_PORT = 47821
const HOOK_URL = `http://127.0.0.1:${AGENTS_PORT}/hook`
/** Answer the terminal's own prompt after this long, so Claude Code is never left waiting on a closed notch. */
const HOLD_MS = 9 * 60 * 1000
const STALE_MS = 6 * 60 * 60 * 1000

type State = 'idle' | 'working' | 'waiting' | 'done'

interface Pending {
  id: string
  tool: string
  /** One line on what it wants to do. */
  summary: string
}

interface GitState {
  branch: string
  changed: number
  /** The first few changed files, as git prints them: status then path. */
  files: string[]
}

interface Session {
  id: string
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

const clip = (text: unknown, max = 140) => {
  const flat = String(text ?? '').replace(/\s+/g, ' ').trim()
  return flat.length > max ? `${flat.slice(0, max - 1)}…` : flat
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
  const session: Session = sessions.get(id) ?? { id, name: basename(cwd) || 'Claude Code', cwd, state: 'idle', title: '', detail: '', updated: 0, pending: null, git: null }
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
      session.pending = { id: requestId, tool, summary: summarise(tool, event.tool_input) }
      session.detail = `Wants to use ${tool}`
      held.set(requestId, { res, timer: setTimeout(() => settle(requestId, {}), HOLD_MS) })
      // If Claude Code gives up first (its own timeout, or the user answered in the terminal), forget it.
      res.on('close', () => {
        if (!held.has(requestId)) return
        clearTimeout(held.get(requestId)!.timer)
        held.delete(requestId)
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

const connect = () => {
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
    if (req.method !== 'POST' || req.url !== '/hook') {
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
        apply(JSON.parse(body), res)
      } catch {
        res.writeHead(400).end()
      }
    })
  })
  // Loopback only: nothing off this machine can reach it.
  server.on('error', () => {})
  server.listen(AGENTS_PORT, '127.0.0.1')

  ipcMain.handle('agents:get', () => ({ sessions: snapshot(), connected: connected() }))
  ipcMain.handle('agents:connect', () => {
    connect()
    return connected()
  })
  ipcMain.handle('agents:disconnect', () => {
    disconnect()
    return connected()
  })
  ipcMain.handle('agents:decide', (_event, requestId: unknown, allow: unknown) => {
    if (typeof requestId !== 'string') return
    settle(
      requestId,
      allow
        ? { hookSpecificOutput: { hookEventName: 'PermissionRequest', decision: { behavior: 'allow' } } }
        : { hookSpecificOutput: { hookEventName: 'PermissionRequest', decision: { behavior: 'deny', message: 'Denied from NotchForYou' } } },
    )
    for (const s of sessions.values()) if (s.pending?.id === requestId) (s.pending = null), (s.state = 'working')
    broadcast()
  })
}
