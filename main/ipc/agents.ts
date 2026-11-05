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
import { scanFileAgents, getAgentTranscript, getAgentDiffs } from './agentFiles'
import { buildFileDiff } from '../../shared/diffEngine'
import type { FileDiff } from '../../shared/types/diff'
import { configurePhoneHandlers, broadcastAgentsToPhones } from '../services/phoneRemoteServer'
import { buildAnswerReply } from '../../shared/agentBridge'
import { findActiveClaudeSession, sendToClaudeSocket, getClaudeTranscript } from './claudeIpc'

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
  diffs?: FileDiff[]
  latestDiff?: FileDiff | null
}

const sessions = new Map<string, Session>()
const sessionDiffs = new Map<string, FileDiff[]>()

export const addSessionDiff = (sessionId: string, diff: FileDiff) => {
  const list = sessionDiffs.get(sessionId) ?? []
  list.unshift(diff)
  if (list.length > 40) list.pop()
  sessionDiffs.set(sessionId, list)
}

export interface AgentChatMessage {
  id: string
  role: 'user' | 'assistant' | 'tool'
  text: string
  timestamp: number
}

const sessionMessages = new Map<string, AgentChatMessage[]>()

const addSessionMessage = (sessionId: string, role: 'user' | 'assistant' | 'tool', text: string) => {
  if (!text || !text.trim()) return
  const list = sessionMessages.get(sessionId) ?? []
  list.push({
    id: `${sessionId}-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
    role,
    text: text.trim(),
    timestamp: Date.now(),
  })
  if (list.length > 80) list.shift()
  sessionMessages.set(sessionId, list)
}

export interface AgentResponder {
  reply: (body: object) => void
  onClose?: (cb: () => void) => void
}

interface HeldRequest {
  responder: AgentResponder
  timer: NodeJS.Timeout
  hookEventName?: string
  sessionId?: string
}

const held = new Map<string, HeldRequest>()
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
  if (tool === 'AskUserQuestion') {
    const rawQ = i.questions
    if (Array.isArray(rawQ) && rawQ.length > 0) {
      const q0 = rawQ[0]
      const text = typeof q0 === 'string' ? q0 : (q0 && typeof q0 === 'object' && typeof (q0 as any).question === 'string' ? (q0 as any).question : '')
      if (text) return `Question: ${clip(text, 120)}`
    }
  }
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
    .map((s) => {
      let dList = sessionDiffs.get(s.id) ?? []
      if (!dList.length && s.source === 'antigravity') {
        dList = getAgentDiffs(s.id)
        if (dList.length) sessionDiffs.set(s.id, dList)
      }
      const baseSession =
        s.state === 'working' && !s.pending && s.source !== 'codex' && s.source !== 'antigravity' && Date.now() - s.updated > QUIET_MS
          ? { ...s, state: 'idle' as State }
          : s
      return {
        ...baseSession,
        diffs: dList,
        latestDiff: dList[0] ?? null,
      }
    })
    .sort((a, b) => Number(!!b.pending) - Number(!!a.pending) || b.updated - a.updated)

const broadcastListeners = new Set<(list: any[]) => void>()
export const onAgentBroadcast = (cb: (list: any[]) => void) => {
  broadcastListeners.add(cb)
  return () => broadcastListeners.delete(cb)
}

const broadcast = () => {
  const list = snapshot()
  for (const win of BrowserWindow.getAllWindows()) if (!win.isDestroyed()) win.webContents.send('agents:update', list)
  for (const cb of broadcastListeners) {
    try {
      cb(list)
    } catch {}
  }
  try {
    broadcastAgentsToPhones()
  } catch {}
}

const settle = (requestId: string, body: object) => {
  const entry = held.get(requestId)
  if (!entry) return
  clearTimeout(entry.timer)
  held.delete(requestId)
  entry.responder.reply(body)
}

const apply = (event: Record<string, any>, responder: AgentResponder) => {
  const id = String(event.session_id ?? '')
  const name = String(event.hook_event_name ?? '')
  const reply = (body: object = {}) => {
    responder.reply(body)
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
      addSessionMessage(id, 'user', String(event.prompt ?? ''))
      break
    case 'PreToolUse': {
      const toolName = String(event.tool_name ?? '')
      if (toolName === 'AskUserQuestion') {
        const requestId = `${id}:${Date.now()}`
        session.state = 'waiting'
        const questions = questionsOf(event.tool_input)
        session.pending = { id: requestId, tool: toolName, summary: questions?.[0]?.question ?? summarise(toolName, event.tool_input), questions }
        session.detail = questions?.[0]?.question ? clip(questions[0].question, 60) : 'Has a question'
        heldInput.set(requestId, (event.tool_input as Record<string, unknown> | undefined) ?? {})
        held.set(requestId, {
          responder,
          hookEventName: 'PreToolUse',
          sessionId: id,
          timer: setTimeout(() => settle(requestId, {}), HOLD_MS),
        })
        responder.onClose?.(() => {
          if (!held.has(requestId)) return
          clearTimeout(held.get(requestId)!.timer)
          held.delete(requestId)
          heldInput.delete(requestId)
          if (session.pending?.id === requestId) session.pending = null
          broadcast()
        })
        const firstQ = questions?.[0]?.question
        addSessionMessage(id, 'tool', firstQ ? `AskUserQuestion: ${firstQ}` : `AskUserQuestion: ${summarise(toolName, event.tool_input)}`)
        broadcast()
        return
      }

      // Normal tool execution:
      session.state = 'working'
      session.pending = null
      session.detail = `${toolName || 'Working'} · ${summarise(toolName, event.tool_input)}`
      const diff = buildFileDiff(toolName, event.tool_input as Record<string, unknown>, id)
      if (diff) {
        addSessionDiff(id, diff)
        session.latestDiff = diff
      }
      addSessionMessage(id, 'tool', diff ? `Edited ${diff.fileName} (+${diff.added} -${diff.removed})` : `${toolName || 'Tool'}: ${summarise(toolName, event.tool_input)}`)
      break
    }
    case 'PostToolUse': {
      session.state = 'working'
      session.pending = null
      const toolName = String(event.tool_name ?? '')
      session.detail = `${toolName || 'Working'} · ${summarise(toolName, event.tool_input)}`
      const diff = buildFileDiff(toolName, event.tool_input as Record<string, unknown>, id)
      if (diff) {
        addSessionDiff(id, diff)
        session.latestDiff = diff
      }
      break
    }
    case 'Notification':
      session.state = 'waiting'
      session.detail = clip(event.message) || 'Needs your attention'
      break
    case 'Stop':
      session.state = 'done'
      session.pending = null
      session.detail = clip(event.last_assistant_message) || 'Done'
      if (event.last_assistant_message) {
        addSessionMessage(id, 'assistant', String(event.last_assistant_message))
      }
      break
    case 'PermissionRequest': {
      const tool = String(event.tool_name ?? 'Tool')
      const requestId = `${id}:${Date.now()}`
      session.state = 'waiting'
      const questions = tool === 'AskUserQuestion' ? questionsOf(event.tool_input) : undefined
      session.pending = { id: requestId, tool, summary: questions?.[0]?.question ?? summarise(tool, event.tool_input), questions }
      session.detail = questions?.[0]?.question ? clip(questions[0].question, 60) : `Wants to use ${tool}`
      heldInput.set(requestId, (event.tool_input as Record<string, unknown> | undefined) ?? {})
      held.set(requestId, {
        responder,
        hookEventName: 'PermissionRequest',
        sessionId: id,
        timer: setTimeout(() => settle(requestId, {}), HOLD_MS),
      })
      // If Claude Code gives up first (its own timeout, or the user answered in the terminal), forget it.
      responder.onClose?.(() => {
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
const applyCursor = (event: Record<string, any>, responder: AgentResponder) => {
  // Never block Cursor: every reply lets it carry on.
  responder.reply({ continue: true, permission: 'allow' })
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
      addSessionMessage(id, 'user', String(event.prompt ?? ''))
      break
    case 'afterFileEdit':
      session.state = 'working'
      session.detail = `Edit · ${basename(String(event.file_path ?? ''))}`
      addSessionMessage(id, 'tool', `Edit ${basename(String(event.file_path ?? ''))}`)
      break
    case 'afterShellExecution':
    case 'beforeShellExecution':
      session.state = 'working'
      session.detail = `Shell · ${clip(event.command, 120)}`
      if (name === 'beforeShellExecution') {
        addSessionMessage(id, 'tool', `Shell: ${clip(event.command, 120)}`)
      }
      break
    case 'afterAgentResponse':
      session.detail = clip(event.text) || session.detail
      addSessionMessage(id, 'assistant', String(event.text ?? ''))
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
    if (event === 'PreToolUse') {
      // Ensure AskUserQuestion matcher is present with 600s timeout so questions are held
      const qGroup = groups.find((group) => group.matcher === 'AskUserQuestion' && (group.hooks ?? []).some(ours))
      if (!qGroup) {
        groups.unshift({ matcher: 'AskUserQuestion', hooks: [{ type: 'command', command, timeout: 600 }] })
      } else {
        for (const h of qGroup.hooks ?? []) if (ours(h)) h.timeout = 600
      }

      const genericGroup = groups.find((group) => !group.matcher && (group.hooks ?? []).some(ours))
      if (!genericGroup) {
        groups.push({ hooks: [{ type: 'command', command, timeout: 600 }] })
      } else {
        for (const h of genericGroup.hooks ?? []) if (ours(h)) h.timeout = 600
      }
    } else {
      if (groups.some((group) => (group.hooks ?? []).some(ours))) continue
      groups.push({ hooks: [{ type: 'command', command, timeout: event === 'PermissionRequest' ? 600 : 10 }] })
    }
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
  const httpResponder = (res: ServerResponse): AgentResponder => ({
    reply: (body) => {
      if (!res.headersSent) res.writeHead(200, { 'Content-Type': 'application/json' })
      res.end(JSON.stringify(body))
    },
    onClose: (cb) => res.on('close', cb),
  })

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
        const resp = httpResponder(res)
        if (req.url === '/cursor') applyCursor(event, resp)
        else apply(event, resp)
      } catch {
        res.writeHead(400).end()
      }
    })
  })
  // Loopback only: nothing off this machine can reach it.
  server.on('error', () => {})
  server.listen(AGENTS_PORT, '127.0.0.1')

  // Auto-connect hooks so AskUserQuestion matcher (130s) and permissions are ready
  connect()

  // Ensure phone remote handlers are wired
  configurePhoneHandlers({
    getAgentSessionsSnapshot: () => snapshot(),
    getTranscript: (id) => getSessionTranscript(id),
    resolvePendingAgent: (sessionId, decision, answers) => resolvePendingAgent(sessionId, decision, answers as any),
    sendAgentMessage: (sessionId, text) => sendAgentMessage(sessionId, text),
  })

  syncFileAgents()
  setInterval(syncFileAgents, 2000).unref()

  ipcMain.handle('agents:transcript', async (_event, sessionId: unknown) => {
    if (typeof sessionId !== 'string') return []
    return getSessionTranscript(sessionId)
  })

  ipcMain.handle('agents:send', async (_event, sessionId: unknown, text: unknown) => {
    if (typeof sessionId !== 'string' || typeof text !== 'string') return false
    return sendAgentMessage(sessionId, text)
  })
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
    const given =
      answers && typeof answers === 'object'
        ? (answers as Record<string, string | string[]>)
        : {}
    const input = heldInput.get(requestId)
    heldInput.delete(requestId)
    const entry = held.get(requestId)
    const eventName = entry?.hookEventName || 'PermissionRequest'

    settle(requestId, buildAnswerReply(eventName, Boolean(allow), input, given))

    let matchedSession: Session | undefined
    for (const s of sessions.values()) {
      if (s.pending?.id === requestId || requestId.startsWith(`${s.id}:`)) {
        s.pending = null
        s.state = allow ? 'working' : 'idle'
        s.updated = Date.now()
        matchedSession = s
        break
      }
    }
    broadcast()

    // Forward decision / answers to active Claude Code socket
    if (matchedSession) {
      const activeClaude = findActiveClaudeSession(matchedSession.id, matchedSession.cwd)
      if (activeClaude) {
        const choiceText = Object.values(given).flat().join(', ') || (allow ? 'Approved' : 'Denied')
        void sendToClaudeSocket(activeClaude, choiceText)
      }
    }
  })

  ipcMain.handle('agents:get-diffs', (_event, sessionId: unknown) => {
    if (typeof sessionId !== 'string') return []
    const fromMem = sessionDiffs.get(sessionId)
    if (fromMem && fromMem.length) return fromMem
    if (sessionId.startsWith('antigravity:')) {
      const fileDiffs = getAgentDiffs(sessionId)
      if (fileDiffs.length) sessionDiffs.set(sessionId, fileDiffs)
      return fileDiffs
    }
    return []
  })

  ipcMain.handle('agents:open-diff-file', async (_event, filePath: unknown, line?: unknown) => {
    if (typeof filePath !== 'string' || !filePath) return false
    const lineNum = typeof line === 'number' ? line : undefined
    const target = lineNum ? `${filePath}:${lineNum}` : filePath
    execFile('code', ['-g', target], { windowsHide: true }, (err) => {
      if (err) {
        import('electron').then(({ shell }) => shell.openPath(filePath))
      }
    })
    return true
  })
}

export const applyAgentEvent = (event: Record<string, any>, responder: AgentResponder) => {
  apply(event, responder)
}

export const applyCursorEvent = (event: Record<string, any>, responder: AgentResponder) => {
  applyCursor(event, responder)
}

export const resolvePendingAgent = (
  sessionId: string,
  decision: 'allow' | 'deny',
  responseInput?: Record<string, unknown>,
): boolean => {
  for (const [reqId, entry] of held.entries()) {
    if (reqId.startsWith(`${sessionId}:`) || reqId === sessionId || entry.sessionId === sessionId) {
      clearTimeout(entry.timer)
      held.delete(reqId)
      const input = heldInput.get(reqId)
      heldInput.delete(reqId)

      const eventName = entry.hookEventName || 'PermissionRequest'
      const allow = decision === 'allow'
      const rawAnswers = (responseInput?.answers as Record<string, string | string[]>) || (responseInput as Record<string, string | string[]>) || {}

      entry.responder.reply(buildAnswerReply(eventName, allow, input, rawAnswers))

      const session = sessions.get(sessionId)
      if (session) {
        session.pending = null
        session.state = allow ? 'working' : 'idle'
        session.updated = Date.now()
      }
      broadcast()

      // Forward choice to active Claude Code session socket
      const activeClaude = findActiveClaudeSession(sessionId, session?.cwd)
      if (activeClaude) {
        const choiceText = Object.values(rawAnswers).flat().join(', ') || (allow ? 'Approved' : 'Denied')
        void sendToClaudeSocket(activeClaude, choiceText)
      }

      return true
    }
  }
  return false
}

export const getAgentSessionsSnapshot = () => snapshot()

export const getSessionTranscript = (sessionId: string): AgentChatMessage[] => {
  let fileMsgs: AgentChatMessage[] = []
  if (sessionId.startsWith('antigravity:') || sessionId.startsWith('codex:')) {
    fileMsgs = getAgentTranscript(sessionId)
  } else {
    fileMsgs = getClaudeTranscript(sessionId)
  }
  const tracked = sessionMessages.get(sessionId) ?? []
  if (fileMsgs.length && tracked.length) {
    const lastFileTime = fileMsgs[fileMsgs.length - 1]?.timestamp ?? 0
    const recentTracked = tracked.filter((t) => t.timestamp >= lastFileTime)
    return [...fileMsgs, ...recentTracked]
  }
  if (fileMsgs.length) return fileMsgs
  if (tracked.length) return tracked

  const session = sessions.get(sessionId)
  if (session) {
    const fallback: AgentChatMessage[] = []
    if (session.title) fallback.push({ id: `${sessionId}-0`, role: 'user', text: session.title, timestamp: session.updated })
    if (session.detail) fallback.push({ id: `${sessionId}-1`, role: 'assistant', text: session.detail, timestamp: session.updated })
    return fallback
  }
  return []
}

export const sendAgentMessage = async (sessionId: string, text: string): Promise<boolean> => {
  if (!sessionId || !text || !text.trim()) return false
  const clean = text.trim()
  addSessionMessage(sessionId, 'user', clean)

  // 1. Antigravity session: dispatch message directly to Antigravity CLI/Agent
  if (sessionId.startsWith('antigravity:')) {
    const conversationId = sessionId.replace('antigravity:', '')
    const exePath = join(homedir(), '.gemini', 'bin', 'agy.exe')
    const batPath = join(homedir(), '.gemini', 'antigravity', 'bin', 'agentapi.bat')
    const session = sessions.get(sessionId)
    if (session) {
      session.state = 'working'
      session.detail = clip(clean, 80)
      session.updated = Date.now()
      broadcast()
    }
    if (existsSync(exePath)) {
      execFile(exePath, ['--conversation', conversationId, '--print', clean], { windowsHide: true }, (_e, out) => {
        if (out && out.trim()) {
          addSessionMessage(sessionId, 'assistant', out.trim())
        }
        if (session) {
          session.state = 'done'
          session.updated = Date.now()
          broadcast()
        }
      })
      return true
    } else if (existsSync(batPath)) {
      execFile(batPath, ['send-message', conversationId, clean], { shell: true, windowsHide: true }, (_err, stdout) => {
        if (stdout && stdout.trim()) {
          addSessionMessage(sessionId, 'assistant', stdout.trim())
        }
        if (session) {
          session.state = 'done'
          session.updated = Date.now()
          broadcast()
        }
      })
      return true
    }
  }

  // 2. Check if there is an active held request for this session (either PreToolUse AskUserQuestion or PermissionRequest)
  for (const [reqId, entry] of held.entries()) {
    if (reqId.startsWith(`${sessionId}:`) || reqId === sessionId || entry.sessionId === sessionId) {
      clearTimeout(entry.timer)
      held.delete(reqId)
      const input = heldInput.get(reqId)
      heldInput.delete(reqId)

      const rawQuestions = (input?.questions as any[]) || sessions.get(sessionId)?.pending?.questions || []
      const answers: Record<string, string> = {}
      if (Array.isArray(rawQuestions) && rawQuestions.length > 0) {
        for (const q of rawQuestions) {
          const qText = typeof q === 'string' ? q : (q?.question || '')
          if (qText) answers[qText] = clean
        }
      }
      if (Object.keys(answers).length === 0) {
        answers['response'] = clean
      }

      const eventName = entry.hookEventName || 'PreToolUse'
      entry.responder.reply(buildAnswerReply(eventName, true, input, answers, clean))

      const session = sessions.get(sessionId)
      if (session) {
        session.pending = null
        session.state = 'working'
        session.detail = `Answered: ${clip(clean, 60)}`
        session.updated = Date.now()
      }
      broadcast()

      // Also deliver message into active Claude Code named pipe
      const activeClaude = findActiveClaudeSession(sessionId, session?.cwd)
      if (activeClaude) {
        void sendToClaudeSocket(activeClaude, clean)
      }

      return true
    }
  }

  // 3. If no request was held and it's a Claude Code session:
  const session = sessions.get(sessionId)
  const isClaude = session?.source === 'claude' || !sessionId.includes(':')
  if (isClaude) {
    if (session) {
      session.state = 'working'
      session.detail = clip(clean, 80)
      session.updated = Date.now()
      broadcast()
    }

    // Direct IPC socket connection to running Claude Code instance in VS Code
    const activeClaude = findActiveClaudeSession(sessionId, session?.cwd)
    if (activeClaude) {
      const delivered = await sendToClaudeSocket(activeClaude, clean)
      if (delivered) {
        return true
      }
    }

    // Fallback: Resume session via CLI print mode
    const rawClaudeSessionId = sessionId.replace(/^claude:/, '')
    const cwd = session?.cwd || process.cwd()
    const claudeExe = join(homedir(), '.local', 'bin', 'claude.exe')
    const exe = existsSync(claudeExe) ? claudeExe : 'claude'

    execFile(exe, ['--resume', rawClaudeSessionId, '-p', clean], { cwd, windowsHide: true }, (err, stdout, stderr) => {
      if (err) {
        const errMsg = stderr ? stderr.trim() : err.message
        if (errMsg) {
          addSessionMessage(sessionId, 'assistant', `Error: ${errMsg}`)
        }
      } else if (stdout && stdout.trim()) {
        const out = stdout.trim()
        addSessionMessage(sessionId, 'assistant', out)
      }
      const s = sessions.get(sessionId)
      if (s) {
        s.state = 'done'
        s.updated = Date.now()
        s.detail = 'Done'
        broadcast()
      }
    })
    return true
  }

  const s = sessions.get(sessionId)
  if (s) {
    s.updated = Date.now()
    s.detail = `Prompt: ${clip(clean, 80)}`
    broadcast()
  }
  return true
}

